use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::services::inventory::{find_zone_by_type_tx, stock_in_tx};
use crate::services::workflow::submit_workflow_tx;
use crate::state::AppState;

// ===== 1. 销售退回申请 (QR-038, 走审批流 + 防超退) + 消毒 (QR-037) + 退货验收重入库 (QR-043) =====

#[derive(Debug, Deserialize)]
pub struct ReturnApplyReq {
    pub outbound_id: Uuid,
    pub outbound_item_id: Uuid,
    pub return_qty: Decimal,
    pub reason: String,
    pub warehouse_id: Option<Uuid>,
    pub pay_method: Option<String>,
    pub freight_amount: Option<Decimal>,
    pub transport_equipment: Option<String>,
    pub temp_record: Option<String>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct ReturnApplyDbRow {
    id: Uuid,
    return_no: String,
    outbound_id: Uuid,
    outbound_no: String,
    customer_name: Option<String>,
    warehouse_id: Option<Uuid>,
    warehouse_name: Option<String>,
    pay_method: Option<String>,
    freight_amount: Decimal,
    transport_equipment: Option<String>,
    temp_record: Option<String>,
    apply_date: NaiveDate,
    reason: String,
    status: String,
    workflow_instance_id: Option<Uuid>,
    applicant_name: String,
    created_at: DateTime<Utc>,
    disinfection_count: i64,
}

pub async fn list_return_applies(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:return:manage", "sales:order:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<ReturnApplyDbRow> = sqlx::query_as(
        r#"SELECT r.id, r.return_no, r.outbound_id, r.outbound_no, c.name AS customer_name,
                  r.warehouse_id, w.name AS warehouse_name, r.pay_method, r.freight_amount,
                  r.transport_equipment, r.temp_record, r.apply_date, r.reason, r.status,
                  r.workflow_instance_id, r.applicant_name, r.created_at,
                  (SELECT COUNT(*) FROM return_disinfection_logs d WHERE d.return_apply_id = r.id) AS disinfection_count
           FROM sales_return_applies r
           LEFT JOIN customers c ON c.id = r.customer_id
           LEFT JOIN warehouses w ON w.id = r.warehouse_id
           ORDER BY r.created_at DESC"#,
    ).fetch_all(pool).await?;

    let mut out = Vec::new();
    for r in rows {
        let items: Vec<(Uuid, Option<String>, String, NaiveDate, Decimal, Decimal, Decimal)> = sqlx::query_as(
            r#"SELECT i.id, p.name, i.batch_no, i.expiry_date, i.return_qty, i.qualified_qty, i.unqualified_qty
               FROM sales_return_apply_items i LEFT JOIN products p ON p.id = i.product_id WHERE i.return_apply_id = $1"#,
        ).bind(r.id).fetch_all(pool).await?;
        let mut v = serde_json::to_value(&r).unwrap_or_else(|_| json!({}));
        if let Some(obj) = v.as_object_mut() {
            obj.insert(
                "items".to_string(),
                json!(items.into_iter().map(|(iid, pn, bno, ed, rq, qq, uq)| json!({
                    "id": iid, "product_name": pn, "batch_no": bno, "expiry_date": ed,
                    "return_qty": rq, "qualified_qty": qq, "unqualified_qty": uq
                })).collect::<Vec<_>>()),
            );
        }
        out.push(v);
    }
    Ok(Json(out))
}

pub async fn create_return_apply(State(state): State<AppState>, actor: AuthUser, Json(req): Json<ReturnApplyReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("quality:return:manage")?;
    if req.return_qty <= Decimal::ZERO {
        return Err(ApiError::BadRequest("退货数量必须大于 0".to_string()));
    }

    let no = state.redis.next_doc_no(actor.account_set, "THSQ").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;

    let ob: (String, Uuid) = sqlx::query_as("SELECT outbound_no, customer_id FROM sales_outbounds WHERE id = $1")
        .bind(req.outbound_id).fetch_one(&mut *tx).await?;
    let item: Option<(Uuid, Uuid, String, NaiveDate, Decimal, Decimal, Decimal)> = sqlx::query_as(
        "SELECT product_id, batch_id, batch_no, expiry_date, qty, returned_qty, unit_cost FROM sales_outbound_items WHERE id = $1 AND outbound_id = $2 FOR UPDATE",
    )
    .bind(req.outbound_item_id).bind(req.outbound_id).fetch_optional(&mut *tx).await?;
    let (pid, bid, bno, ed, sold_qty, returned_qty, ucost) =
        item.ok_or_else(|| ApiError::NotFound("原销售出库明细不存在".to_string()))?;

    let returnable = sold_qty - returned_qty;
    if req.return_qty > returnable {
        return Err(ApiError::unprocessable(
            format!("防超退硬拦截：批号「{}」申请退货 {}，超过原出库单剩余可退数量 {}", bno, req.return_qty, returnable),
            Some(json!({ "reason": "OVER_RETURN_BLOCKED", "requested": req.return_qty, "returnable": returnable })),
        ));
    }

    sqlx::query(
        r#"INSERT INTO sales_return_applies
            (id, return_no, outbound_id, outbound_no, customer_id, warehouse_id, pay_method,
             freight_amount, transport_equipment, temp_record, reason, status, applicant_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,'DRAFT',$12)"#,
    )
    .bind(id).bind(&no).bind(req.outbound_id).bind(&ob.0).bind(ob.1)
    .bind(req.warehouse_id).bind(req.pay_method.as_deref())
    .bind(req.freight_amount.unwrap_or(Decimal::ZERO))
    .bind(req.transport_equipment.as_deref()).bind(req.temp_record.as_deref())
    .bind(req.reason.trim()).bind(&actor.real_name)
    .execute(&mut *tx).await?;

    sqlx::query(
        r#"INSERT INTO sales_return_apply_items (id, return_apply_id, outbound_item_id, product_id, batch_id, batch_no, expiry_date, return_qty, unit_cost, reason)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)"#,
    )
    .bind(Uuid::new_v4()).bind(id).bind(req.outbound_item_id).bind(pid).bind(bid).bind(&bno).bind(ed).bind(req.return_qty).bind(ucost).bind(req.reason.trim())
    .execute(&mut *tx).await?;

    // 预扣原出库明细可退额，防并发重复申请超退
    sqlx::query("UPDATE sales_outbound_items SET returned_qty = returned_qty + $1 WHERE id = $2")
        .bind(req.return_qty).bind(req.outbound_item_id).execute(&mut *tx).await?;

    record_user_audit_tx(&mut tx, &actor, "CREATE", "sales_return_apply", Some(id.to_string()), None, Some(json!({ "return_no": no, "outbound_no": ob.0, "batch_no": bno, "return_qty": req.return_qty, "status": "DRAFT" }))).await?;
    tx.commit().await?;

    Ok(Json(json!({ "id": id, "return_no": no, "status": "DRAFT", "message": "销售退回申请草稿已创建，请提交审批（QR-038）" })))
}

pub async fn submit_return_apply(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("quality:return:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String)> = sqlx::query_as("SELECT return_no, status FROM sales_return_applies WHERE id = $1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (no, status) = row.ok_or_else(|| ApiError::NotFound("销售退回申请单不存在".to_string()))?;
    if !matches!(status.as_str(), "DRAFT" | "RETURNED" | "REJECTED") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不允许提交审批", status)));
    }
    let wf = submit_workflow_tx(&mut tx, &actor, "SALES_RETURN_APPLY", id, &no, &format!("销售退回申请 {}", no)).await?;
    sqlx::query("UPDATE sales_return_applies SET status=$1, workflow_instance_id=$2, updated_at=NOW() WHERE id=$3")
        .bind(&wf.status).bind(wf.instance_id).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "return_no": no, "status": wf.status, "auto_passed": wf.auto_passed, "message": wf.message })))
}

pub async fn list_disinfections(State(state): State<AppState>, actor: AuthUser, Path(apply_id): Path<Uuid>) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:return:manage", "sales:order:view"])?;
    let rows: Vec<(Uuid, NaiveDate, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT id, disinfect_date, method, area_name, operator_name, note FROM return_disinfection_logs WHERE return_apply_id=$1 ORDER BY created_at DESC",
    ).bind(apply_id).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, dt, m, a, op, n)| json!({
        "id": id, "disinfect_date": dt, "method": m, "area_name": a, "operator_name": op, "note": n
    })).collect()))
}

#[derive(Debug, Deserialize)]
pub struct DisinfectReq {
    pub method: String,
    pub area_name: Option<String>,
    pub note: Option<String>,
}

pub async fn add_disinfection_log(State(state): State<AppState>, actor: AuthUser, Path(apply_id): Path<Uuid>, Json(req): Json<DisinfectReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("quality:return:manage")?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("INSERT INTO return_disinfection_logs (id, return_apply_id, method, area_name, operator_name, note) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(id).bind(apply_id).bind(req.method.trim()).bind(req.area_name.as_deref().unwrap_or("退货消毒区")).bind(&actor.real_name).bind(req.note.as_deref())
        .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DISINFECT", "return_disinfection", Some(id.to_string()), None, Some(json!({ "apply_id": apply_id, "method": req.method }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "退换货清洁消毒记录已保存（QR-037）" })))
}

#[derive(Debug, Deserialize)]
pub struct InspectReturnReq {
    pub qualified_qty: Decimal,
    pub unqualified_qty: Decimal,
}

pub async fn inspect_sales_return(State(state): State<AppState>, actor: AuthUser, Path(apply_id): Path<Uuid>, Json(req): Json<InspectReturnReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("quality:return:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let (r_no, st): (String, String) = sqlx::query_as("SELECT return_no, status FROM sales_return_applies WHERE id = $1 FOR UPDATE").bind(apply_id).fetch_one(&mut *tx).await?;
    if st != "APPROVED" {
        return Err(ApiError::unprocessable(format!("仅已审批通过（APPROVED）的退回申请单允许重验入库，当前状态：[{}]", st), None));
    }
    let item: (Uuid, Uuid, String, NaiveDate, Decimal, Decimal) = sqlx::query_as(
        "SELECT id, product_id, batch_no, expiry_date, return_qty, unit_cost FROM sales_return_apply_items WHERE return_apply_id = $1 LIMIT 1",
    ).bind(apply_id).fetch_one(&mut *tx).await?;

    if req.qualified_qty + req.unqualified_qty != item.4 {
        return Err(ApiError::unprocessable("合格数量 + 不合格数量 必须等于退货申请数量", None));
    }

    if req.qualified_qty > Decimal::ZERO {
        let (wh, z) = find_zone_by_type_tx(&mut tx, "QUALIFIED").await?;
        stock_in_tx(&mut tx, &actor, wh, z, item.1, None, &item.2, "", None, None, None, item.3, item.5, req.qualified_qty, "NORMAL", None, "IN_SALES_RETURN", &r_no, Some(apply_id), Some("销售退回重验合格入库")).await?;
    }
    if req.unqualified_qty > Decimal::ZERO {
        let (wh, z) = find_zone_by_type_tx(&mut tx, "UNQUALIFIED").await?;
        stock_in_tx(&mut tx, &actor, wh, z, item.1, None, &item.2, "", None, None, None, item.3, item.5, req.unqualified_qty, "UNQUALIFIED", Some("销售退回重验不合格"), "IN_UNQUALIFIED", &r_no, Some(apply_id), Some("销售退回重验不合格隔离")).await?;
    }
    sqlx::query("UPDATE sales_return_apply_items SET qualified_qty=$1, unqualified_qty=$2 WHERE id=$3").bind(req.qualified_qty).bind(req.unqualified_qty).bind(item.0).execute(&mut *tx).await?;
    sqlx::query("UPDATE sales_return_applies SET status='INSPECTED', updated_at=NOW() WHERE id=$1").bind(apply_id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "INSPECT_RETURN", "sales_return_apply", Some(apply_id.to_string()), None, Some(json!({ "qualified": req.qualified_qty, "unqualified": req.unqualified_qty }))).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({ "message": "退货重验入库完成（已生成 QR-043 退换货信息记录）" })))
}

// ===== 2. 疑问器械控制 / 不合格报告单 (QR-008) & 报废销毁单 (QR-039 走审批流) =====

#[derive(Debug, Deserialize)]
pub struct CreateHoldReq {
    pub batch_id: Uuid,
    pub reason: String,
    pub disposition: Option<String>,
    pub warehouse_name: Option<String>,
    pub source_supplier: Option<String>,
    pub investigation_result: Option<String>,
    pub corrective_action: Option<String>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct QualityHoldDbRow {
    id: Uuid,
    hold_no: String,
    batch_id: Uuid,
    product_name: Option<String>,
    batch_no: String,
    warehouse_name: Option<String>,
    source_supplier: Option<String>,
    production_date: Option<NaiveDate>,
    sterilization_batch: Option<String>,
    expiry_date: Option<NaiveDate>,
    qty: Decimal,
    unit_cost: Decimal,
    loss_amount: Decimal,
    reason: String,
    disposition: String,
    investigation_result: Option<String>,
    corrective_action: Option<String>,
    status: String,
    workflow_instance_id: Option<Uuid>,
    reporter_name: String,
    comment: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_quality_holds(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:doubt:manage", "quality:nonconforming:manage", "warehouse:inventory:view"])?;
    let rows: Vec<QualityHoldDbRow> = sqlx::query_as(
        r#"SELECT h.id, h.hold_no, h.batch_id, p.name AS product_name, h.batch_no,
                  h.warehouse_name, h.source_supplier, h.production_date, h.sterilization_batch,
                  h.expiry_date, h.qty, h.unit_cost, h.loss_amount, h.reason, h.disposition,
                  h.investigation_result, h.corrective_action, h.status, h.workflow_instance_id,
                  h.reporter_name, h.comment, h.created_at
           FROM quality_holds h LEFT JOIN products p ON p.id = h.product_id
           ORDER BY h.created_at DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

pub async fn create_quality_hold(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateHoldReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:doubt:manage", "quality:nonconforming:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "BHG").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let b: (Uuid, String, Decimal, Decimal, Option<NaiveDate>, Option<String>, NaiveDate, Option<String>, Option<String>) = sqlx::query_as(
        r#"SELECT b.product_id, b.batch_no, b.qty_on_hand, b.unit_cost,
                  b.production_date, b.sterilization_batch, b.expiry_date,
                  w.name, s.name
           FROM inventory_batches b
           LEFT JOIN warehouses w ON w.id=b.warehouse_id
           LEFT JOIN suppliers s ON s.id=b.supplier_id
           WHERE b.id = $1 FOR UPDATE OF b"#,
    ).bind(req.batch_id).fetch_one(&mut *tx).await?;
    let loss_amt = (b.2 * b.3).round_dp(2);
    sqlx::query("UPDATE inventory_batches SET status='LOCKED', lock_reason=$1, locked_by=$2, locked_at=NOW(), updated_at=NOW() WHERE id=$3")
        .bind(req.reason.trim()).bind(actor.user_id).bind(req.batch_id).execute(&mut *tx).await?;
    sqlx::query(
        r#"INSERT INTO quality_holds
            (id, hold_no, batch_id, product_id, batch_no, warehouse_name, source_supplier,
             production_date, sterilization_batch, expiry_date, qty, unit_cost, loss_amount,
             reason, disposition, investigation_result, corrective_action, status, reporter_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,'LOCKED',$18)"#,
    )
    .bind(id).bind(&no).bind(req.batch_id).bind(b.0).bind(&b.1)
    .bind(req.warehouse_name.as_deref().or(b.7.as_deref()))
    .bind(req.source_supplier.as_deref().or(b.8.as_deref()))
    .bind(b.4).bind(b.5.as_deref()).bind(b.6)
    .bind(b.2).bind(b.3).bind(loss_amt)
    .bind(req.reason.trim()).bind(req.disposition.as_deref().unwrap_or("HOLD"))
    .bind(req.investigation_result.as_deref()).bind(req.corrective_action.as_deref())
    .bind(&actor.real_name)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "QUALITY_HOLD", "quality_hold", Some(id.to_string()), None, Some(json!({ "hold_no": no, "batch_no": b.1, "loss_amount": loss_amt, "reason": req.reason }))).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({ "id": id, "hold_no": no, "message": "已登记不合格/疑问报告单（QR-008）并锁定该批次禁止出库" })))
}

#[derive(Debug, Deserialize)]
pub struct ReleaseHoldReq {
    pub comment: Option<String>,
}

pub async fn submit_hold_release(State(state): State<AppState>, actor: AuthUser, Path(hold_id): Path<Uuid>, Json(req): Json<ReleaseHoldReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:doubt:manage", "quality:nonconforming:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String, String)> = sqlx::query_as("SELECT hold_no, batch_no, status FROM quality_holds WHERE id = $1 FOR UPDATE")
        .bind(hold_id).fetch_optional(&mut *tx).await?;
    let (no, bno, st) = row.ok_or_else(|| ApiError::NotFound("不合格/疑问报告单不存在".to_string()))?;
    if !matches!(st.as_str(), "LOCKED" | "RETURNED") {
        return Err(ApiError::unprocessable(format!("报告单「{}」当前状态为 [{}]，无法提交放行审批", no, st), None));
    }
    if let Some(c) = req.comment.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        sqlx::query("UPDATE quality_holds SET comment=$1, status='PENDING_RELEASE', updated_at=NOW() WHERE id=$2")
            .bind(c).bind(hold_id).execute(&mut *tx).await?;
    } else {
        sqlx::query("UPDATE quality_holds SET status='PENDING_RELEASE', updated_at=NOW() WHERE id=$1")
            .bind(hold_id).execute(&mut *tx).await?;
    }
    let wf = submit_workflow_tx(&mut tx, &actor, "QUALITY_HOLD", hold_id, &no, &format!("疑问器械放行审批 {} ({})", no, bno)).await?;
    if wf.status == "IN_APPROVAL" {
        sqlx::query("UPDATE quality_holds SET workflow_instance_id=$1, updated_at=NOW() WHERE id=$2")
            .bind(wf.instance_id).bind(hold_id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({ "id": hold_id, "hold_no": no, "status": wf.status, "auto_passed": wf.auto_passed, "message": wf.message })))
}

pub async fn release_quality_hold(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(hold_id): Path<Uuid>,
    Json(req): Json<ReleaseHoldReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("quality:doubt:manage")?;
    let mut tx = actor.pool(&state).begin().await?;

    let hold: Option<(String, Uuid, String, String)> = sqlx::query_as(
        "SELECT hold_no, batch_id, batch_no, status FROM quality_holds WHERE id = $1 FOR UPDATE",
    )
    .bind(hold_id)
    .fetch_optional(&mut *tx)
    .await?;

    let (hold_no, batch_id, batch_no, cur_status) =
        hold.ok_or_else(|| ApiError::NotFound("不合格/疑问报告单不存在".to_string()))?;

    if cur_status != "LOCKED" && cur_status != "PENDING_RELEASE" {
        return Err(ApiError::unprocessable(
            format!("报告单「{}」当前状态为 [{}]，仅锁定/待放行状态允许批准解锁", hold_no, cur_status),
            Some(json!({ "status": cur_status })),
        ));
    }

    let note = req
        .comment
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("经质量调查确认无异常，批准解锁放行");

    let batch_qty: Option<(Decimal,)> = sqlx::query_as("SELECT qty_on_hand FROM inventory_batches WHERE id = $1 FOR UPDATE")
        .bind(batch_id).fetch_optional(&mut *tx).await?;
    if batch_qty.is_none() {
        return Err(ApiError::NotFound("关联库存批次不存在".to_string()));
    }

    sqlx::query("UPDATE quality_holds SET status='RELEASED', disposition='RELEASE', comment=$1, updated_at=NOW() WHERE id=$2")
        .bind(note).bind(hold_id).execute(&mut *tx).await?;
    sqlx::query("UPDATE inventory_batches SET status='NORMAL', lock_reason=NULL, locked_by=NULL, locked_at=NULL, updated_at=NOW() WHERE id=$1")
        .bind(batch_id).execute(&mut *tx).await?;

    record_user_audit_tx(
        &mut tx, &actor, "QUALITY_HOLD_RELEASE", "quality_hold", Some(hold_id.to_string()),
        Some(json!({ "hold_no": hold_no, "batch_no": batch_no, "status": cur_status })),
        Some(json!({ "hold_no": hold_no, "batch_no": batch_no, "status": "RELEASED", "comment": note })),
    ).await?;

    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;

    Ok(Json(json!({
        "id": hold_id, "hold_no": hold_no, "batch_id": batch_id, "batch_no": batch_no, "status": "RELEASED",
        "message": format!("报告单「{}」已批准解锁，批次「{}」已恢复正常可售状态", hold_no, batch_no)
    })))
}

#[derive(Debug, Deserialize)]
pub struct CreateDisposalReq {
    pub batch_id: Uuid,
    pub qty: Decimal,
    pub reason: String,
    pub method: Option<String>,
    pub location: Option<String>,
    pub disposal_date: Option<NaiveDate>,
    pub disposal_org: Option<String>,
    pub supervisor_dept: Option<String>,
    pub approver_name: Option<String>,
    pub evidence_no: Option<String>,
    pub supervisor_name: String,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct DisposalDbRow {
    id: Uuid,
    disposal_no: String,
    product_name: Option<String>,
    batch_no: String,
    qty: Decimal,
    loss_amount: Decimal,
    disposal_date: NaiveDate,
    disposal_org: Option<String>,
    supervisor_dept: Option<String>,
    approver_name: Option<String>,
    evidence_no: Option<String>,
    reason: String,
    method: String,
    location: String,
    destroyer_name: String,
    supervisor_name: String,
    status: String,
    workflow_instance_id: Option<Uuid>,
    created_at: DateTime<Utc>,
}

pub async fn list_disposals(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:destroy:manage", "quality:nonconforming:manage"])?;
    let rows: Vec<DisposalDbRow> = sqlx::query_as(
        r#"SELECT d.id, d.disposal_no, p.name AS product_name, d.batch_no, d.qty,
                  d.loss_amount, d.disposal_date, d.disposal_org, d.supervisor_dept,
                  d.approver_name, d.evidence_no, d.reason, d.method, d.location,
                  d.destroyer_name, d.supervisor_name, d.status, d.workflow_instance_id, d.created_at
           FROM product_disposals d LEFT JOIN products p ON p.id = d.product_id ORDER BY d.created_at DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

pub async fn create_and_post_disposal(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateDisposalReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("quality:destroy:manage")?;
    if req.supervisor_name.trim().is_empty() {
        return Err(ApiError::unprocessable("GSP 要求双人监销：必须填写「监销人」姓名", None));
    }
    if req.qty <= Decimal::ZERO {
        return Err(ApiError::BadRequest("销毁数量必须大于 0".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "XH").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let (pid, bno, on_hand, ucost): (Uuid, String, Decimal, Decimal) = sqlx::query_as("SELECT product_id, batch_no, qty_on_hand, unit_cost FROM inventory_batches WHERE id = $1 FOR UPDATE")
        .bind(req.batch_id).fetch_one(&mut *tx).await?;
    if req.qty > on_hand {
        return Err(ApiError::unprocessable(format!("销毁数量 {} 超过批次「{}」当前库存 {}", req.qty, bno, on_hand), None));
    }
    let loss_amt = (req.qty * ucost).round_dp(2);
    sqlx::query(
        r#"INSERT INTO product_disposals
            (id, disposal_no, batch_id, product_id, batch_no, qty, loss_amount,
             disposal_date, disposal_org, supervisor_dept, approver_name, evidence_no,
             reason, method, location, destroyer_name, supervisor_name, status)
           VALUES ($1,$2,$3,$4,$5,$6,$7,COALESCE($8,CURRENT_DATE),$9,$10,$11,$12,$13,$14,$15,$16,$17,'DRAFT')"#,
    )
    .bind(id).bind(&no).bind(req.batch_id).bind(pid).bind(&bno).bind(req.qty).bind(loss_amt)
    .bind(req.disposal_date).bind(req.disposal_org.as_deref()).bind(req.supervisor_dept.as_deref())
    .bind(req.approver_name.as_deref()).bind(req.evidence_no.as_deref())
    .bind(req.reason.trim()).bind(req.method.as_deref().unwrap_or("专业医疗废物无害化销毁"))
    .bind(req.location.as_deref().unwrap_or("指定危废处置点"))
    .bind(&actor.real_name).bind(req.supervisor_name.trim())
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "product_disposal", Some(id.to_string()), None, Some(json!({ "disposal_no": no, "batch_no": bno, "qty": req.qty, "loss_amount": loss_amt, "supervisor": req.supervisor_name, "status": "DRAFT" }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "disposal_no": no, "status": "DRAFT", "message": "报废销毁单草稿已创建，请提交审批通过后扣减库存（QR-039）" })))
}

pub async fn submit_disposal(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("quality:destroy:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String)> = sqlx::query_as("SELECT disposal_no, status FROM product_disposals WHERE id = $1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (no, status) = row.ok_or_else(|| ApiError::NotFound("报废销毁单不存在".to_string()))?;
    if !matches!(status.as_str(), "DRAFT" | "RETURNED" | "REJECTED") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不允许提交审批", status)));
    }
    let wf = submit_workflow_tx(&mut tx, &actor, "DISPOSAL", id, &no, &format!("报废销毁审批 {}", no)).await?;
    if wf.status == "IN_APPROVAL" {
        sqlx::query("UPDATE product_disposals SET status='IN_APPROVAL', workflow_instance_id=$1 WHERE id=$2")
            .bind(wf.instance_id).bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({ "id": id, "disposal_no": no, "status": wf.status, "auto_passed": wf.auto_passed, "message": wf.message })))
}

// ===== 3. 不良事件 (QR-019)、召回反查与实施报告 (QR-020/040)、质量事故 (QR-029)、风险会商 (QR-045) =====

#[derive(Debug, Deserialize)]
pub struct AdverseEventReq {
    pub severity: Option<String>,
    pub customer_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
    pub batch_no: Option<String>,
    pub use_unit_name: Option<String>,
    pub occur_place: Option<String>,
    pub reg_cert_no: Option<String>,
    pub manufacturer_name: Option<String>,
    pub injury_level: Option<String>,
    pub national_report_no: Option<String>,
    pub reported_date: Option<NaiveDate>,
    pub follow_up_action: Option<String>,
    pub description: String,
    pub conclusion: Option<String>,
    pub report_status: Option<String>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct AdverseEventDbRow {
    id: Uuid,
    event_no: String,
    event_date: NaiveDate,
    severity: String,
    customer_id: Option<Uuid>,
    customer_name: Option<String>,
    product_id: Option<Uuid>,
    product_name: Option<String>,
    batch_no: Option<String>,
    use_unit_name: Option<String>,
    occur_place: Option<String>,
    reg_cert_no: Option<String>,
    manufacturer_name: Option<String>,
    injury_level: Option<String>,
    national_report_no: Option<String>,
    reported_date: Option<NaiveDate>,
    follow_up_action: Option<String>,
    description: String,
    conclusion: Option<String>,
    report_status: String,
    reporter_name: String,
}

pub async fn list_adverse_events(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:adverse:manage", "quality:recall:manage", "dashboard:view"])?;
    let rows: Vec<AdverseEventDbRow> = sqlx::query_as(
        r#"SELECT a.id, a.event_no, a.event_date, a.severity, a.customer_id, c.name AS customer_name,
                  a.product_id, p.name AS product_name, a.batch_no,
                  a.use_unit_name, a.occur_place, a.reg_cert_no, a.manufacturer_name,
                  a.injury_level, a.national_report_no, a.reported_date, a.follow_up_action,
                  a.description, a.conclusion, a.report_status, a.reporter_name
           FROM adverse_events a LEFT JOIN customers c ON c.id = a.customer_id LEFT JOIN products p ON p.id = a.product_id
           ORDER BY a.created_at DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

pub async fn create_adverse_event(State(state): State<AppState>, actor: AuthUser, Json(req): Json<AdverseEventReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("quality:adverse:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "BLSJ").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO adverse_events
            (id, event_no, severity, customer_id, product_id, batch_no,
             use_unit_name, occur_place, reg_cert_no, manufacturer_name,
             injury_level, national_report_no, reported_date, follow_up_action,
             description, conclusion, reporter_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)"#,
    )
    .bind(id).bind(&no).bind(req.severity.as_deref().unwrap_or("GENERAL"))
    .bind(req.customer_id).bind(req.product_id).bind(req.batch_no.as_deref())
    .bind(req.use_unit_name.as_deref()).bind(req.occur_place.as_deref())
    .bind(req.reg_cert_no.as_deref()).bind(req.manufacturer_name.as_deref())
    .bind(req.injury_level.as_deref()).bind(req.national_report_no.as_deref())
    .bind(req.reported_date).bind(req.follow_up_action.as_deref())
    .bind(req.description.trim()).bind(req.conclusion.as_deref()).bind(&actor.real_name)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "adverse_event", Some(id.to_string()), None, Some(json!({ "event_no": no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "event_no": no, "message": "不良事件信息单（QR-019）已上报登记" })))
}

pub async fn update_adverse_event(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<AdverseEventReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("quality:adverse:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"UPDATE adverse_events
           SET severity=COALESCE($1,severity), description=$2, conclusion=$3,
               report_status=COALESCE($4,report_status),
               use_unit_name=COALESCE($5,use_unit_name), occur_place=COALESCE($6,occur_place),
               reg_cert_no=COALESCE($7,reg_cert_no), manufacturer_name=COALESCE($8,manufacturer_name),
               injury_level=COALESCE($9,injury_level), national_report_no=COALESCE($10,national_report_no),
               reported_date=COALESCE($11,reported_date), follow_up_action=COALESCE($12,follow_up_action)
           WHERE id=$13"#,
    )
    .bind(req.severity.as_deref()).bind(req.description.trim()).bind(req.conclusion.as_deref())
    .bind(req.report_status.as_deref()).bind(req.use_unit_name.as_deref()).bind(req.occur_place.as_deref())
    .bind(req.reg_cert_no.as_deref()).bind(req.manufacturer_name.as_deref()).bind(req.injury_level.as_deref())
    .bind(req.national_report_no.as_deref()).bind(req.reported_date).bind(req.follow_up_action.as_deref()).bind(id)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "adverse_event", Some(id.to_string()), None, Some(json!({ "report_status": req.report_status }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "不良事件记录已更新" })))
}

#[derive(Debug, Deserialize)]
pub struct RecallReq {
    pub recall_level: Option<String>,
    pub initiator: Option<String>,
    pub notify_date: Option<NaiveDate>,
    pub plan_complete_date: Option<NaiveDate>,
    pub authority_filing_no: Option<String>,
    pub notify_method: Option<String>,
    pub product_id: Uuid,
    pub batch_no: String,
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateRecallReq {
    pub plan_summary: Option<String>,
    pub notify_count: Option<i32>,
    pub actual_recovered_qty: Option<Decimal>,
    pub disposal_method: Option<String>,
    pub conclusion: Option<String>,
    pub authority_filing_no: Option<String>,
    pub notify_method: Option<String>,
    pub status: Option<String>, // IN_PROGRESS | COMPLETED
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct RecallDbRow {
    id: Uuid,
    recall_no: String,
    recall_level: String,
    initiator: String,
    notify_date: Option<NaiveDate>,
    plan_complete_date: Option<NaiveDate>,
    authority_filing_no: Option<String>,
    notify_method: Option<String>,
    product_name: Option<String>,
    batch_no: String,
    reason: String,
    status: String,
    affected_customers: Option<Value>,
    owner_name: String,
    plan_summary: Option<String>,
    notify_count: i32,
    actual_recovered_qty: Decimal,
    disposal_method: Option<String>,
    conclusion: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_recalls(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:recall:manage", "quality:adverse:manage", "dashboard:view"])?;
    let rows: Vec<RecallDbRow> = sqlx::query_as(
        r#"SELECT r.id, r.recall_no, r.recall_level, r.initiator, r.notify_date,
                  r.plan_complete_date, r.authority_filing_no, r.notify_method,
                  p.name AS product_name, r.batch_no, r.reason, r.status,
                  r.affected_json AS affected_customers, r.owner_name,
                  r.plan_summary, r.notify_count, r.actual_recovered_qty,
                  r.disposal_method, r.conclusion, r.created_at
           FROM product_recalls r LEFT JOIN products p ON p.id = r.product_id ORDER BY r.created_at DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

pub async fn create_recall(State(state): State<AppState>, actor: AuthUser, Json(req): Json<RecallReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("quality:recall:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "ZH").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;

    let affected_rows: Vec<(Uuid, String, String, NaiveDate, Decimal)> = sqlx::query_as(
        r#"SELECT o.customer_id, c.name, o.outbound_no, o.outbound_date, i.qty
           FROM sales_outbound_items i
           INNER JOIN sales_outbounds o ON o.id = i.outbound_id
           INNER JOIN customers c ON c.id = o.customer_id
           WHERE i.product_id = $1 AND i.batch_no = $2
           ORDER BY o.outbound_date DESC"#,
    )
    .bind(req.product_id).bind(req.batch_no.trim()).fetch_all(&mut *tx).await?;

    let affected_json: Vec<Value> = affected_rows
        .into_iter()
        .map(|(cid, cname, ob_no, od, qty)| json!({ "customer_id": cid, "customer_name": cname, "outbound_no": ob_no, "outbound_date": od, "qty": qty }))
        .collect();

    sqlx::query(
        r#"INSERT INTO product_recalls
            (id, recall_no, recall_level, initiator, notify_date, plan_complete_date,
             authority_filing_no, notify_method, product_id, batch_no, reason,
             affected_json, notify_count, owner_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)"#,
    )
    .bind(id).bind(&no).bind(req.recall_level.as_deref().unwrap_or("LEVEL_2"))
    .bind(req.initiator.as_deref().unwrap_or("企业主动"))
    .bind(req.notify_date).bind(req.plan_complete_date)
    .bind(req.authority_filing_no.as_deref()).bind(req.notify_method.as_deref())
    .bind(req.product_id).bind(req.batch_no.trim()).bind(req.reason.trim())
    .bind(json!(affected_json)).bind(affected_json.len() as i32).bind(&actor.real_name)
    .execute(&mut *tx).await?;

    record_user_audit_tx(&mut tx, &actor, "CREATE_RECALL", "product_recall", Some(id.to_string()), None, Some(json!({ "recall_no": no, "batch_no": req.batch_no, "affected_count": affected_json.len() }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "recall_no": no, "affected_customers": affected_json, "message": format!("召回事件已发起，自动反查出 {} 条受影响客户出库记录", affected_json.len()) })))
}

pub async fn update_recall(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<UpdateRecallReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("quality:recall:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let completed = req.status.as_deref() == Some("COMPLETED");
    sqlx::query(
        "UPDATE product_recalls SET plan_summary=COALESCE($1,plan_summary), notify_count=COALESCE($2,notify_count),
         actual_recovered_qty=COALESCE($3,actual_recovered_qty), recovered_qty=COALESCE($3,recovered_qty),
         disposal_method=COALESCE($4,disposal_method), conclusion=COALESCE($5,conclusion),
         status=COALESCE($6,status), completed_at=CASE WHEN $7 THEN NOW() ELSE completed_at END WHERE id=$8",
    )
    .bind(req.plan_summary.as_deref()).bind(req.notify_count).bind(req.actual_recovered_qty)
    .bind(req.disposal_method.as_deref()).bind(req.conclusion.as_deref()).bind(req.status.as_deref()).bind(completed).bind(id)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE_RECALL", "product_recall", Some(id.to_string()), None, Some(json!({ "status": req.status }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "召回计划实施情况报告已保存（QR-040）" })))
}

// 质量事故调查 (QR-029)
#[derive(Debug, Deserialize)]
pub struct AccidentReq {
    pub occur_date: Option<NaiveDate>,
    pub title: String,
    pub description: String,
    pub root_cause: Option<String>,
    pub capa_plan: Option<String>,
    pub status: Option<String>, // OPEN | CLOSED
}

pub async fn list_accidents(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:adverse:manage", "quality:nonconforming:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, NaiveDate, String, String, Option<String>, Option<String>, String, String)> = sqlx::query_as(
        "SELECT id, accident_no, occur_date, title, description, root_cause, capa_plan, status, owner_name FROM quality_accidents ORDER BY occur_date DESC, created_at DESC",
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, dt, t, desc, rc, cp, st, on)| json!({
        "id": id, "accident_no": no, "occur_date": dt, "title": t, "description": desc,
        "root_cause": rc, "capa_plan": cp, "status": st, "owner_name": on
    })).collect()))
}

pub async fn create_accident(State(state): State<AppState>, actor: AuthUser, Json(req): Json<AccidentReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:adverse:manage", "quality:nonconforming:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "ZLSG").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "INSERT INTO quality_accidents (id, accident_no, occur_date, title, description, root_cause, capa_plan, status, owner_name)
         VALUES ($1,$2,COALESCE($3,CURRENT_DATE),$4,$5,$6,$7,$8,$9)",
    )
    .bind(id).bind(&no).bind(req.occur_date).bind(req.title.trim()).bind(req.description.trim())
    .bind(req.root_cause.as_deref()).bind(req.capa_plan.as_deref()).bind(req.status.as_deref().unwrap_or("OPEN")).bind(&actor.real_name)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "quality_accident", Some(id.to_string()), None, Some(json!({ "accident_no": no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "accident_no": no, "message": "质量事故调查报告已登记（QR-029）" })))
}

pub async fn update_accident(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<AccidentReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:adverse:manage", "quality:nonconforming:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("UPDATE quality_accidents SET title=$1, description=$2, root_cause=$3, capa_plan=$4, status=COALESCE($5,status) WHERE id=$6")
        .bind(req.title.trim()).bind(req.description.trim()).bind(req.root_cause.as_deref()).bind(req.capa_plan.as_deref()).bind(req.status.as_deref()).bind(id)
        .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "quality_accident", Some(id.to_string()), None, Some(json!({ "status": req.status }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "质量事故调查报告已更新" })))
}

#[derive(Debug, Deserialize)]
pub struct RiskReq {
    pub attendees: String,
    pub topic: String,
    pub assessment: String,
    pub decision: Option<String>,
}

pub async fn list_risk_consultations(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:adverse:manage", "gsp_system:audit:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, NaiveDate, String, String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT id, consult_no, consult_date, attendees, topic, assessment, decision, owner_name FROM risk_consultations ORDER BY created_at DESC",
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, dt, att, tp, as_, dc, on)| json!({
        "id": id, "consult_no": no, "consult_date": dt, "attendees": att, "topic": tp, "assessment": as_, "decision": dc, "owner_name": on
    })).collect()))
}

pub async fn create_risk_consultation(State(state): State<AppState>, actor: AuthUser, Json(req): Json<RiskReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:adverse:manage", "gsp_system:audit:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "FXHS").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("INSERT INTO risk_consultations (id, consult_no, attendees, topic, assessment, decision, owner_name) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(id).bind(&no).bind(req.attendees.trim()).bind(req.topic.trim()).bind(req.assessment.trim()).bind(req.decision.as_deref()).bind(&actor.real_name)
        .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "risk_consultation", Some(id.to_string()), None, Some(json!({ "consult_no": no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "consult_no": no, "message": "质量安全风险会商记录（QR-045）已保存" })))
}

pub async fn update_risk_consultation(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<RiskReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:adverse:manage", "gsp_system:audit:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("UPDATE risk_consultations SET attendees=$1, topic=$2, assessment=$3, decision=$4 WHERE id=$5")
        .bind(req.attendees.trim()).bind(req.topic.trim()).bind(req.assessment.trim()).bind(req.decision.as_deref()).bind(id)
        .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "risk_consultation", Some(id.to_string()), None, Some(json!({ "topic": req.topic }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "风险会商记录已更新" })))
}
