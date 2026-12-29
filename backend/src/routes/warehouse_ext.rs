use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::domain::expiry::validate_outbound_batch;
use crate::services::inventory::{get_expiry_settings_tx, stock_in_tx, stock_out_tx};
use crate::services::workflow::submit_workflow_tx;
use crate::state::AppState;

// ===== 1. 调拨申请 (DBSQ) — 审批流 + 原子跨区/跨货位执行 =====

#[derive(Debug, Deserialize)]
pub struct TransferApplyItemInput {
    pub batch_id: Uuid,
    pub qty: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct CreateTransferApplyReq {
    pub to_warehouse_id: Uuid,
    pub to_zone_id: Uuid,
    pub to_bin_code: Option<String>,
    pub reason: String,
    pub items: Vec<TransferApplyItemInput>,
}

pub async fn list_transfer_applies(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "warehouse:inventory:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, Uuid, String, Uuid, String, Option<String>, String, String, Option<Uuid>, String, Option<DateTime<Utc>>, DateTime<Utc>)> =
        sqlx::query_as(
            r#"SELECT t.id, t.apply_no, t.to_warehouse_id, w.name, t.to_zone_id, z.name,
                      t.to_bin_code, t.reason, t.status, t.workflow_instance_id, t.applicant_name,
                      t.executed_at, t.created_at
               FROM transfer_applies t
               JOIN warehouses w ON w.id = t.to_warehouse_id
               JOIN warehouse_zones z ON z.id = t.to_zone_id
               ORDER BY t.created_at DESC"#,
        )
        .fetch_all(pool)
        .await?;
    let mut out = Vec::new();
    for (id, no, tw, twn, tz, tzn, bin, reason, st, wfid, app, ea, ca) in rows {
        let items: Vec<(Uuid, Uuid, Uuid, Option<String>, String, Decimal)> = sqlx::query_as(
            "SELECT i.id, i.batch_id, i.product_id, p.name, i.batch_no, i.qty
             FROM transfer_apply_items i LEFT JOIN products p ON p.id=i.product_id WHERE i.apply_id=$1",
        )
        .bind(id)
        .fetch_all(pool)
        .await?;
        out.push(json!({
            "id": id, "apply_no": no, "to_warehouse_id": tw, "to_warehouse_name": twn,
            "to_zone_id": tz, "to_zone_name": tzn, "to_bin_code": bin, "reason": reason,
            "status": st, "workflow_instance_id": wfid, "applicant_name": app,
            "executed_at": ea, "created_at": ca,
            "items": items.into_iter().map(|(iid, bid, pid, pn, bn, q)| json!({
                "id": iid, "batch_id": bid, "product_id": pid, "product_name": pn, "batch_no": bn, "qty": q
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

pub async fn create_transfer_apply(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateTransferApplyReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "warehouse:inventory:view"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("调拨申请至少需要一条明细".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "DBSQ").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO transfer_applies (id, apply_no, to_warehouse_id, to_zone_id, to_bin_code, reason, status, applicant_name)
           VALUES ($1,$2,$3,$4,$5,$6,'DRAFT',$7)"#,
    )
    .bind(id)
    .bind(&no)
    .bind(req.to_warehouse_id)
    .bind(req.to_zone_id)
    .bind(req.to_bin_code.as_deref())
    .bind(req.reason.trim())
    .bind(&actor.real_name)
    .execute(&mut *tx)
    .await?;

    for it in &req.items {
        let meta: Option<(Uuid, String)> = sqlx::query_as("SELECT product_id, batch_no FROM inventory_batches WHERE id=$1")
            .bind(it.batch_id)
            .fetch_optional(&mut *tx)
            .await?;
        let (pid, bno) = meta.ok_or_else(|| ApiError::NotFound("批次不存在".to_string()))?;
        sqlx::query(
            "INSERT INTO transfer_apply_items (id, apply_id, batch_id, product_id, batch_no, qty) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(id)
        .bind(it.batch_id)
        .bind(pid)
        .bind(&bno)
        .bind(it.qty)
        .execute(&mut *tx)
        .await?;
    }
    record_user_audit_tx(&mut tx, &actor, "CREATE", "transfer_apply", Some(id.to_string()), None, Some(json!({ "apply_no": no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "apply_no": no, "status": "DRAFT", "message": "调拨申请草稿已创建" })))
}

pub async fn submit_transfer_apply(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "warehouse:inventory:view"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String)> = sqlx::query_as("SELECT apply_no, status FROM transfer_applies WHERE id=$1 FOR UPDATE")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let (no, st) = row.ok_or_else(|| ApiError::NotFound("调拨申请不存在".to_string()))?;
    if !matches!(st.as_str(), "DRAFT" | "RETURNED") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不可提交审批", st)));
    }
    let wf = submit_workflow_tx(&mut tx, &actor, "TRANSFER_APPLY", id, &no, &format!("库存调拨申请 {}", no)).await?;
    if wf.status == "IN_APPROVAL" {
        sqlx::query("UPDATE transfer_applies SET status='IN_APPROVAL', workflow_instance_id=$1, updated_at=NOW() WHERE id=$2")
            .bind(wf.instance_id)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({
        "id": id, "apply_no": no, "status": wf.status, "auto_passed": wf.auto_passed,
        "workflow_instance_id": wf.instance_id, "message": wf.message
    })))
}

pub async fn execute_transfer_apply(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:transfer:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, Uuid, Uuid, Option<String>, String, String)> = sqlx::query_as(
        "SELECT apply_no, to_warehouse_id, to_zone_id, to_bin_code, reason, status FROM transfer_applies WHERE id=$1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (no, to_wh, to_zone, to_bin, reason, st) = row.ok_or_else(|| ApiError::NotFound("调拨申请不存在".to_string()))?;
    if st != "APPROVED" {
        return Err(ApiError::unprocessable(format!("仅已批准(APPROVED)的调拨申请可执行，当前状态为 [{}]", st), None));
    }

    let to_zone_meta: (String, String) = sqlx::query_as("SELECT zone_type, color_label FROM warehouse_zones WHERE id=$1")
        .bind(to_zone)
        .fetch_one(&mut *tx)
        .await?;
    let to_is_qualified = to_zone_meta.0 == "QUALIFIED" || to_zone_meta.1 == "GREEN";

    let to_bin_id: Option<Uuid> = match to_bin.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(code) => sqlx::query_scalar("SELECT id FROM warehouse_bins WHERE warehouse_id=$1 AND bin_code=$2 LIMIT 1")
            .bind(to_wh)
            .bind(code.trim())
            .fetch_optional(&mut *tx)
            .await?,
        None => None,
    };

    let (near_days, block_expired) = get_expiry_settings_tx(&mut tx).await?;
    let today = Local::now().date_naive();

    let items: Vec<(Uuid, Decimal)> = sqlx::query_as("SELECT batch_id, qty FROM transfer_apply_items WHERE apply_id=$1")
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
    for (bid, qty) in items {
        let meta: (Option<Uuid>, String, Option<String>, Option<String>, Option<NaiveDate>, NaiveDate, String, String) = sqlx::query_as(
            "SELECT supplier_id, serial_no, sterilization_batch, udi_code, production_date, expiry_date, status, batch_no FROM inventory_batches WHERE id=$1",
        )
        .bind(bid)
        .fetch_one(&mut *tx)
        .await?;
        if to_is_qualified {
            if meta.6 != "NORMAL" {
                return Err(ApiError::unprocessable(
                    "禁止将锁定/不合格/已过期批次直接调入合格品区，请先走质量控制解锁或不合格处置流程".to_string(),
                    Some(json!({ "reason": "NON_NORMAL_BATCH_TO_QUALIFIED", "batch_no": meta.7, "status": meta.6 })),
                ));
            }
            if block_expired && meta.5 < today {
                return Err(ApiError::unprocessable(
                    format!("过期硬拦截：批次「{}」已于 {} 过期，禁止调入合格品区！", meta.7, meta.5),
                    Some(json!({ "reason": "EXPIRED_BATCH_TO_QUALIFIED", "batch_no": meta.7, "expiry_date": meta.5 })),
                ));
            }
        }
        let target_status = if to_zone_meta.0 == "UNQUALIFIED" {
            "UNQUALIFIED"
        } else {
            meta.6.as_str()
        };
        let _ = near_days;
        let (_, _, product_id, batch_no, unit_cost, _) =
            stock_out_tx(&mut tx, &actor, bid, qty, "OUT_TRANSFER", &no, Some(id), Some(&reason)).await?;
        let new_bid = stock_in_tx(
            &mut tx, &actor, to_wh, to_zone, product_id, meta.0, &batch_no, &meta.1,
            meta.2.as_deref(), meta.3.as_deref(), meta.4, meta.5, unit_cost, qty,
            target_status, if target_status == "UNQUALIFIED" { Some(&reason) } else { None },
            "IN_TRANSFER", &no, Some(id), Some(&reason),
        )
        .await?;
        if to_bin.is_some() || to_bin_id.is_some() {
            sqlx::query("UPDATE inventory_batches SET bin_id=$1, bin_code=$2 WHERE id=$3")
                .bind(to_bin_id)
                .bind(to_bin.as_deref())
                .bind(new_bid)
                .execute(&mut *tx)
                .await?;
        }
    }

    sqlx::query("UPDATE transfer_applies SET status='EXECUTED', executed_at=NOW(), updated_at=NOW() WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    record_user_audit_tx(
        &mut tx, &actor, "EXECUTE", "transfer_apply", Some(id.to_string()),
        Some(json!({ "status": "APPROVED" })), Some(json!({ "status": "EXECUTED", "apply_no": no })),
    )
    .await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({ "id": id, "apply_no": no, "status": "EXECUTED", "message": "调拨申请已原子执行完成" })))
}

// ===== 2. 库存调价 (KCTJ) =====

#[derive(Debug, Deserialize)]
pub struct CostAdjItemInput {
    pub batch_id: Uuid,
    pub new_cost: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct CreateCostAdjReq {
    pub reason: String,
    pub adj_date: Option<NaiveDate>,
    pub items: Vec<CostAdjItemInput>,
}

pub async fn list_cost_adjustments(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "finance:payable:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, NaiveDate, String, String, Decimal, DateTime<Utc>)> = sqlx::query_as(
        "SELECT id, adj_no, adj_date, reason, operator_name, total_diff, created_at FROM inventory_cost_adjustments ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await?;
    let mut out = Vec::new();
    for (id, no, dt, reason, op, td, ca) in rows {
        let items: Vec<(Uuid, Uuid, String, Decimal, Decimal, Decimal, Decimal)> = sqlx::query_as(
            "SELECT id, batch_id, batch_no, qty, old_cost, new_cost, diff_amount FROM inventory_cost_adjustment_items WHERE adj_id=$1",
        )
        .bind(id)
        .fetch_all(pool)
        .await?;
        out.push(json!({
            "id": id, "adj_no": no, "adj_date": dt, "reason": reason, "operator_name": op, "total_diff": td, "created_at": ca,
            "items": items.into_iter().map(|(iid, bid, bno, q, oc, nc, da)| json!({
                "id": iid, "batch_id": bid, "batch_no": bno, "qty": q, "old_cost": oc, "new_cost": nc, "diff_amount": da
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

pub async fn create_cost_adjustment(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateCostAdjReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "finance:payable:manage"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("库存调价至少需要一条批次明细".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "KCTJ").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let mut total_diff = Decimal::ZERO;
    let mut audit_items = Vec::new();

    sqlx::query(
        "INSERT INTO inventory_cost_adjustments (id, adj_no, adj_date, reason, operator_name, total_diff) VALUES ($1,$2,COALESCE($3, CURRENT_DATE),$4,$5,0)",
    )
    .bind(id)
    .bind(&no)
    .bind(req.adj_date)
    .bind(req.reason.trim())
    .bind(&actor.real_name)
    .execute(&mut *tx)
    .await?;

    for it in &req.items {
        if it.new_cost < Decimal::ZERO {
            return Err(ApiError::BadRequest("调整后单价不能为负数".to_string()));
        }
        let b: Option<(String, Decimal, Decimal)> = sqlx::query_as(
            "SELECT batch_no, qty_on_hand, unit_cost FROM inventory_batches WHERE id=$1 FOR UPDATE",
        )
        .bind(it.batch_id)
        .fetch_optional(&mut *tx)
        .await?;
        let (bno, qty, old_cost) = b.ok_or_else(|| ApiError::NotFound("库存批次不存在".to_string()))?;
        let diff = ((it.new_cost - old_cost) * qty).round_dp(2);
        total_diff += diff;
        sqlx::query("UPDATE inventory_batches SET unit_cost=$1, updated_at=NOW() WHERE id=$2")
            .bind(it.new_cost)
            .bind(it.batch_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO inventory_cost_adjustment_items (id, adj_id, batch_id, batch_no, qty, old_cost, new_cost, diff_amount) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
        )
        .bind(Uuid::new_v4())
        .bind(id)
        .bind(it.batch_id)
        .bind(&bno)
        .bind(qty)
        .bind(old_cost)
        .bind(it.new_cost)
        .bind(diff)
        .execute(&mut *tx)
        .await?;
        audit_items.push(json!({ "batch_no": bno, "old_cost": old_cost, "new_cost": it.new_cost, "diff_amount": diff }));
    }

    sqlx::query("UPDATE inventory_cost_adjustments SET total_diff=$1 WHERE id=$2")
        .bind(total_diff)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    record_user_audit_tx(
        &mut tx, &actor, "COST_ADJUST", "inventory_batch", Some(id.to_string()), None,
        Some(json!({ "adj_no": no, "reason": req.reason.trim(), "total_diff": total_diff, "items": audit_items })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "adj_no": no, "total_diff": total_diff, "message": "库存调价已完成并记录审计日志" })))
}

// ===== 3. 库存组装 (KCZZ) 与拆散 (KCCS) =====

#[derive(Debug, Deserialize)]
pub struct AssemblyChildInput {
    pub child_batch_id: Option<Uuid>,
    pub product_id: Uuid,
    pub batch_no: Option<String>,
    pub expiry_date: Option<NaiveDate>,
    pub qty: Decimal,
    pub unit_cost: Option<Decimal>,
}

#[derive(Debug, Deserialize)]
pub struct CreateAssemblyReq {
    pub doc_type: String, // ASSEMBLE | DISASSEMBLE
    pub parent_product_id: Uuid,
    pub parent_batch_id: Option<Uuid>, // required for DISASSEMBLE
    pub parent_batch_no: String,
    pub parent_expiry: NaiveDate,
    pub parent_qty: Decimal,
    pub parent_unit_cost: Option<Decimal>,
    pub remark: Option<String>,
    pub children: Vec<AssemblyChildInput>,
}

pub async fn list_assemblies(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, String, Uuid, Option<String>, String, NaiveDate, Decimal, Decimal, String, Option<String>, DateTime<Utc>)> =
        sqlx::query_as(
            r#"SELECT a.id, a.doc_no, a.doc_type, a.parent_product_id, p.name, a.parent_batch_no, a.parent_expiry,
                      a.parent_qty, a.parent_unit_cost, a.operator_name, a.remark, a.created_at
               FROM inventory_assemblies a LEFT JOIN products p ON p.id=a.parent_product_id
               ORDER BY a.created_at DESC"#,
        )
        .fetch_all(pool)
        .await?;
    let mut out = Vec::new();
    for (id, no, dt, ppid, ppn, pbno, pexp, pq, puc, op, rem, ca) in rows {
        let items: Vec<(Uuid, Option<Uuid>, Uuid, Option<String>, String, Decimal, Decimal)> = sqlx::query_as(
            "SELECT i.id, i.child_batch_id, i.product_id, p.name, i.batch_no, i.qty, i.unit_cost
             FROM inventory_assembly_items i LEFT JOIN products p ON p.id=i.product_id WHERE i.assembly_id=$1",
        )
        .bind(id)
        .fetch_all(pool)
        .await?;
        out.push(json!({
            "id": id, "doc_no": no, "doc_type": dt, "parent_product_id": ppid, "parent_product_name": ppn,
            "parent_batch_no": pbno, "parent_expiry": pexp, "parent_qty": pq, "parent_unit_cost": puc,
            "operator_name": op, "remark": rem, "created_at": ca,
            "children": items.into_iter().map(|(iid, cbid, pid, pn, bn, q, uc)| json!({
                "id": iid, "child_batch_id": cbid, "product_id": pid, "product_name": pn, "batch_no": bn, "qty": q, "unit_cost": uc
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

pub async fn create_assembly(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateAssemblyReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:transfer:manage")?;
    if !matches!(req.doc_type.as_str(), "ASSEMBLE" | "DISASSEMBLE") {
        return Err(ApiError::BadRequest("doc_type 仅允许 ASSEMBLE 或 DISASSEMBLE".to_string()));
    }
    if req.children.is_empty() || req.parent_qty <= Decimal::ZERO {
        return Err(ApiError::BadRequest("成品数量必须大于0且子件明细不能为空".to_string()));
    }
    let prefix = if req.doc_type == "ASSEMBLE" { "KCZZ" } else { "KCCS" };
    let no = state.redis.next_doc_no(actor.account_set, prefix).await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let (near_days, block_expired) = get_expiry_settings_tx(&mut tx).await?;
    let today = Local::now().date_naive();

    let mut parent_batch_id = None;
    let parent_unit_cost: Decimal;

    if req.doc_type == "ASSEMBLE" {
        let mut total_child_cost = Decimal::ZERO;
        let mut target_wh_zone: Option<(Uuid, Uuid)> = None;
        let mut resolved_children = Vec::new();
        for ch in &req.children {
            let cbid = ch.child_batch_id.ok_or_else(|| ApiError::BadRequest("组装时子件必须选择库存批次".to_string()))?;
            let meta: (String, NaiveDate, String) = sqlx::query_as(
                "SELECT batch_no, expiry_date, status FROM inventory_batches WHERE id=$1",
            )
            .bind(cbid)
            .fetch_one(&mut *tx)
            .await?;
            validate_outbound_batch(today, &meta.0, meta.1, near_days, block_expired, &meta.2)?;
            let (wh, zone, pid, bno, ucost, _) =
                stock_out_tx(&mut tx, &actor, cbid, ch.qty, "OUT_ASSEMBLE", &no, Some(id), req.remark.as_deref()).await?;
            if target_wh_zone.is_none() {
                target_wh_zone = Some((wh, zone));
            }
            total_child_cost += ucost * ch.qty;
            resolved_children.push((cbid, pid, bno, ch.qty, ucost));
        }
        let (wh, zone) = target_wh_zone.ok_or_else(|| ApiError::BadRequest("未确定目标仓库".to_string()))?;
        parent_unit_cost = req
            .parent_unit_cost
            .unwrap_or_else(|| (total_child_cost / req.parent_qty).round_dp(4));
        let pbid = stock_in_tx(
            &mut tx, &actor, wh, zone, req.parent_product_id, None, req.parent_batch_no.trim(), "",
            None, None, None, req.parent_expiry, parent_unit_cost, req.parent_qty,
            "NORMAL", None, "IN_ASSEMBLE", &no, Some(id), req.remark.as_deref(),
        )
        .await?;
        parent_batch_id = Some(pbid);

        sqlx::query(
            r#"INSERT INTO inventory_assemblies (id, doc_no, doc_type, parent_product_id, parent_batch_no, parent_expiry, parent_qty, parent_unit_cost, operator_name, remark)
               VALUES ($1,$2,'ASSEMBLE',$3,$4,$5,$6,$7,$8,$9)"#,
        )
        .bind(id).bind(&no).bind(req.parent_product_id).bind(req.parent_batch_no.trim())
        .bind(req.parent_expiry).bind(req.parent_qty).bind(parent_unit_cost).bind(&actor.real_name).bind(req.remark.as_deref())
        .execute(&mut *tx).await?;
        for (cbid, pid, bno, q, uc) in resolved_children {
            sqlx::query(
                "INSERT INTO inventory_assembly_items (id, assembly_id, child_batch_id, product_id, batch_no, qty, unit_cost) VALUES ($1,$2,$3,$4,$5,$6,$7)",
            )
            .bind(Uuid::new_v4()).bind(id).bind(cbid).bind(pid).bind(&bno).bind(q).bind(uc)
            .execute(&mut *tx).await?;
        }
    } else {
        // DISASSEMBLE
        let pbid = req
            .parent_batch_id
            .ok_or_else(|| ApiError::BadRequest("拆散时必须选择待拆散的成品批次".to_string()))?;
        let pmeta: (String, NaiveDate, String) = sqlx::query_as(
            "SELECT batch_no, expiry_date, status FROM inventory_batches WHERE id=$1",
        )
        .bind(pbid)
        .fetch_one(&mut *tx)
        .await?;
        validate_outbound_batch(today, &pmeta.0, pmeta.1, near_days, block_expired, &pmeta.2)?;
        let (wh, zone, _, pbno, puc, _) =
            stock_out_tx(&mut tx, &actor, pbid, req.parent_qty, "OUT_DISASSEMBLE", &no, Some(id), req.remark.as_deref()).await?;
        parent_unit_cost = req.parent_unit_cost.unwrap_or(puc);
        sqlx::query(
            r#"INSERT INTO inventory_assemblies (id, doc_no, doc_type, parent_product_id, parent_batch_no, parent_expiry, parent_qty, parent_unit_cost, operator_name, remark)
               VALUES ($1,$2,'DISASSEMBLE',$3,$4,$5,$6,$7,$8,$9)"#,
        )
        .bind(id).bind(&no).bind(req.parent_product_id).bind(&pbno)
        .bind(req.parent_expiry).bind(req.parent_qty).bind(parent_unit_cost).bind(&actor.real_name).bind(req.remark.as_deref())
        .execute(&mut *tx).await?;

        for ch in &req.children {
            let bno = ch.batch_no.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&pbno);
            let exp = ch.expiry_date.unwrap_or(req.parent_expiry);
            let uc = ch.unit_cost.unwrap_or(Decimal::ZERO);
            let cbid = stock_in_tx(
                &mut tx, &actor, wh, zone, ch.product_id, None, bno, "",
                None, None, None, exp, uc, ch.qty,
                "NORMAL", None, "IN_DISASSEMBLE", &no, Some(id), req.remark.as_deref(),
            )
            .await?;
            sqlx::query(
                "INSERT INTO inventory_assembly_items (id, assembly_id, child_batch_id, product_id, batch_no, qty, unit_cost) VALUES ($1,$2,$3,$4,$5,$6,$7)",
            )
            .bind(Uuid::new_v4()).bind(id).bind(cbid).bind(ch.product_id).bind(bno).bind(ch.qty).bind(uc)
            .execute(&mut *tx).await?;
        }
    }

    record_user_audit_tx(
        &mut tx, &actor, &req.doc_type, "inventory_assembly", Some(id.to_string()), None,
        Some(json!({ "doc_no": no, "parent_batch_no": req.parent_batch_no, "parent_qty": req.parent_qty })),
    )
    .await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({
        "id": id, "doc_no": no, "doc_type": req.doc_type, "parent_batch_id": parent_batch_id,
        "message": if req.doc_type == "ASSEMBLE" { "库存组装已原子过账" } else { "库存拆散已原子过账" }
    })))
}

// ===== 4. 点仓单 (TKPD / TSPD) 与漏盘统计 (LpTj) =====

#[derive(Debug, Deserialize)]
pub struct SpotCheckItemInput {
    pub batch_id: Uuid,
    pub counted_qty: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct CreateSpotCheckReq {
    pub sheet_type: Option<String>, // WAREHOUSE | PRODUCT
    pub warehouse_id: Uuid,
    pub stocktake_id: Option<Uuid>,
    pub remark: Option<String>,
    pub items: Vec<SpotCheckItemInput>,
}

pub async fn list_spot_checks(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:stocktake:manage", "warehouse:inventory:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, String, Uuid, String, Option<Uuid>, String, NaiveDate, String, Option<String>, DateTime<Utc>)> =
        sqlx::query_as(
            r#"SELECT s.id, s.sheet_no, s.sheet_type, s.warehouse_id, w.name, s.stocktake_id, s.checker_name, s.check_date, s.status, s.remark, s.created_at
               FROM spot_check_sheets s JOIN warehouses w ON w.id=s.warehouse_id ORDER BY s.created_at DESC"#,
        )
        .fetch_all(pool)
        .await?;
    let mut out = Vec::new();
    for (id, no, stype, wid, wn, stid, cn, cd, st, rem, ca) in rows {
        let items: Vec<(Uuid, Uuid, Uuid, Option<String>, String, Decimal, Decimal, Decimal)> = sqlx::query_as(
            "SELECT i.id, i.batch_id, i.product_id, p.name, i.batch_no, i.book_qty, i.counted_qty, i.diff_qty
             FROM spot_check_items i LEFT JOIN products p ON p.id=i.product_id WHERE i.sheet_id=$1",
        )
        .bind(id)
        .fetch_all(pool)
        .await?;
        out.push(json!({
            "id": id, "sheet_no": no, "sheet_type": stype, "warehouse_id": wid, "warehouse_name": wn,
            "stocktake_id": stid, "checker_name": cn, "check_date": cd, "status": st, "remark": rem, "created_at": ca,
            "items": items.into_iter().map(|(iid, bid, pid, pn, bn, bq, cq, dq)| json!({
                "id": iid, "batch_id": bid, "product_id": pid, "product_name": pn, "batch_no": bn,
                "book_qty": bq, "counted_qty": cq, "diff_qty": dq
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

pub async fn create_spot_check(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateSpotCheckReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:stocktake:manage", "warehouse:inventory:view"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("点仓单至少需要一条实盘批次明细".to_string()));
    }
    let stype = req.sheet_type.as_deref().unwrap_or("WAREHOUSE");
    let prefix = if stype == "PRODUCT" { "TSPD" } else { "TKPD" };
    let no = state.redis.next_doc_no(actor.account_set, prefix).await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO spot_check_sheets (id, sheet_no, sheet_type, warehouse_id, stocktake_id, checker_name, status, remark)
           VALUES ($1,$2,$3,$4,$5,$6,'SUBMITTED',$7)"#,
    )
    .bind(id).bind(&no).bind(stype).bind(req.warehouse_id).bind(req.stocktake_id)
    .bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;

    for it in &req.items {
        let meta: Option<(Uuid, String, Decimal)> = sqlx::query_as(
            "SELECT product_id, batch_no, qty_on_hand FROM inventory_batches WHERE id=$1",
        )
        .bind(it.batch_id)
        .fetch_optional(&mut *tx)
        .await?;
        let (pid, bno, book) = meta.ok_or_else(|| ApiError::NotFound("库存批次不存在".to_string()))?;
        let diff = it.counted_qty - book;
        sqlx::query(
            "INSERT INTO spot_check_items (id, sheet_id, batch_id, product_id, batch_no, book_qty, counted_qty, diff_qty) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
        )
        .bind(Uuid::new_v4()).bind(id).bind(it.batch_id).bind(pid).bind(&bno).bind(book).bind(it.counted_qty).bind(diff)
        .execute(&mut *tx).await?;
    }
    record_user_audit_tx(&mut tx, &actor, "CREATE", "spot_check", Some(id.to_string()), None, Some(json!({ "sheet_no": no, "sheet_type": stype }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "sheet_no": no, "message": "点仓单已提交" })))
}

#[derive(Debug, FromRow)]
struct MissedBatchRow {
    batch_id: Uuid,
    product_id: Uuid,
    product_code: String,
    product_name: String,
    zone_name: String,
    bin_code: Option<String>,
    batch_no: String,
    expiry_date: NaiveDate,
    qty_on_hand: Decimal,
}

/// 漏盘统计 (LpTj)：支持传入 stocktake_id 或 spot_check_sheet_id，找出该仓库有库存但未盘点的所有批次
pub async fn missed_stocktake_batches(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:stocktake:manage", "warehouse:inventory:view", "dashboard:view"])?;
    let pool = actor.pool(&state);

    let st_wh: Option<(Uuid, String)> = sqlx::query_as("SELECT warehouse_id, stocktake_no FROM stocktakes WHERE id=$1")
        .bind(id)
        .fetch_optional(pool)
        .await?;

    let (warehouse_id, ref_no, is_spot) = if let Some((wh, no)) = st_wh {
        (wh, no, false)
    } else {
        let sc: Option<(Uuid, String)> = sqlx::query_as("SELECT warehouse_id, sheet_no FROM spot_check_sheets WHERE id=$1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
        let (wh, no) = sc.ok_or_else(|| ApiError::NotFound("盘点单或点仓单不存在".to_string()))?;
        (wh, no, true)
    };

    let missed: Vec<MissedBatchRow> = if is_spot {
        sqlx::query_as(
            r#"SELECT b.id AS batch_id, b.product_id, p.code AS product_code, p.name AS product_name,
                      z.name AS zone_name, b.bin_code, b.batch_no, b.expiry_date, b.qty_on_hand
               FROM inventory_batches b
               JOIN products p ON p.id = b.product_id
               JOIN warehouse_zones z ON z.id = b.zone_id
               WHERE b.warehouse_id = $1 AND b.qty_on_hand > 0
                 AND b.id NOT IN (SELECT batch_id FROM spot_check_items WHERE sheet_id = $2)
               ORDER BY p.code, b.expiry_date"#,
        )
        .bind(warehouse_id)
        .bind(id)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as(
            r#"SELECT b.id AS batch_id, b.product_id, p.code AS product_code, p.name AS product_name,
                      z.name AS zone_name, b.bin_code, b.batch_no, b.expiry_date, b.qty_on_hand
               FROM inventory_batches b
               JOIN products p ON p.id = b.product_id
               JOIN warehouse_zones z ON z.id = b.zone_id
               WHERE b.warehouse_id = $1 AND b.qty_on_hand > 0
                 AND b.id NOT IN (SELECT batch_id FROM stocktake_items WHERE stocktake_id = $2)
                 AND b.id NOT IN (SELECT sci.batch_id FROM spot_check_items sci JOIN spot_check_sheets scs ON scs.id=sci.sheet_id WHERE scs.stocktake_id = $2)
               ORDER BY p.code, b.expiry_date"#,
        )
        .bind(warehouse_id)
        .bind(id)
        .fetch_all(pool)
        .await?
    };

    let total_batches: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM inventory_batches WHERE warehouse_id=$1 AND qty_on_hand>0")
        .bind(warehouse_id)
        .fetch_one(pool)
        .await?;

    Ok(Json(json!({
        "ref_id": id,
        "ref_no": ref_no,
        "source_type": if is_spot { "SPOT_CHECK" } else { "STOCKTAKE" },
        "warehouse_id": warehouse_id,
        "total_active_batches": total_batches.0,
        "missed_count": missed.len(),
        "items": missed.into_iter().map(|m| json!({
            "batch_id": m.batch_id, "product_id": m.product_id, "product_code": m.product_code,
            "product_name": m.product_name, "zone_name": m.zone_name, "bin_code": m.bin_code,
            "batch_no": m.batch_no, "expiry_date": m.expiry_date, "qty_on_hand": m.qty_on_hand
        })).collect::<Vec<_>>()
    })))
}

// ===== 5. 近效期批号停用/启用 (PHTY) =====

#[derive(Debug, Deserialize)]
pub struct BatchDisableReq {
    pub batch_id: Uuid,
    pub action_type: Option<String>, // DISABLE | ENABLE
    pub reason: String,
}

pub async fn list_batch_disables(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "quality:doubt:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Uuid, String, String, String, String, DateTime<Utc>)> = sqlx::query_as(
        "SELECT id, order_no, batch_id, batch_no, action_type, reason, operator_name, created_at FROM batch_disable_orders ORDER BY created_at DESC",
    )
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(id, no, bid, bno, at, r, op, ca)| {
                json!({ "id": id, "order_no": no, "batch_id": bid, "batch_no": bno, "action_type": at, "reason": r, "operator_name": op, "created_at": ca })
            })
            .collect(),
    ))
}

pub async fn create_batch_disable(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<BatchDisableReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "quality:doubt:manage", "warehouse:inventory:view"])?;
    let action = req.action_type.as_deref().unwrap_or("DISABLE");
    if !matches!(action, "DISABLE" | "ENABLE") {
        return Err(ApiError::BadRequest("action_type 仅允许 DISABLE 或 ENABLE".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "PHTY").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let b: Option<(String, String)> = sqlx::query_as("SELECT batch_no, status FROM inventory_batches WHERE id=$1 FOR UPDATE")
        .bind(req.batch_id)
        .fetch_optional(&mut *tx)
        .await?;
    let (bno, old_status) = b.ok_or_else(|| ApiError::NotFound("库存批次不存在".to_string()))?;
    let new_status = if action == "DISABLE" { "LOCKED" } else { "NORMAL" };
    let lock_reason = if action == "DISABLE" { Some(req.reason.trim()) } else { None };
    sqlx::query(
        "UPDATE inventory_batches SET status=$1, lock_reason=$2, updated_at=NOW() WHERE id=$3",
    )
    .bind(new_status)
    .bind(lock_reason)
    .bind(req.batch_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO batch_disable_orders (id, order_no, batch_id, batch_no, action_type, reason, operator_name) VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(id)
    .bind(&no)
    .bind(req.batch_id)
    .bind(&bno)
    .bind(action)
    .bind(req.reason.trim())
    .bind(&actor.real_name)
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(
        &mut tx, &actor, if action == "DISABLE" { "BATCH_DISABLE" } else { "BATCH_ENABLE" },
        "inventory_batch", Some(req.batch_id.to_string()),
        Some(json!({ "status": old_status })),
        Some(json!({ "order_no": no, "batch_no": bno, "status": new_status, "reason": req.reason.trim() })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "id": id, "order_no": no, "batch_status": new_status,
        "message": if action == "DISABLE" { "批号已停用锁定" } else { "批号已恢复启用" }
    })))
}

// ===== 6. 器械批号修改单 (PHXG) =====

#[derive(Debug, Deserialize)]
pub struct BatchModifyReq {
    pub batch_id: Uuid,
    pub batch_no: Option<String>,
    pub production_date: Option<NaiveDate>,
    pub expiry_date: Option<NaiveDate>,
    pub sterilization_batch: Option<String>,
    pub bin_code: Option<String>,
    pub reason: String,
}

pub async fn list_batch_modifies(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "quality:doubt:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Uuid, Value, Value, String, String, DateTime<Utc>)> = sqlx::query_as(
        "SELECT id, order_no, batch_id, before_json, after_json, reason, operator_name, created_at FROM batch_modify_orders ORDER BY created_at DESC",
    )
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(id, no, bid, bf, af, r, op, ca)| {
                json!({ "id": id, "order_no": no, "batch_id": bid, "before_json": bf, "after_json": af, "reason": r, "operator_name": op, "created_at": ca })
            })
            .collect(),
    ))
}

pub async fn create_batch_modify(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<BatchModifyReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "quality:doubt:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "PHXG").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let cur: Option<(Uuid, String, Option<NaiveDate>, NaiveDate, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT warehouse_id, batch_no, production_date, expiry_date, sterilization_batch, bin_code FROM inventory_batches WHERE id=$1 FOR UPDATE",
    )
    .bind(req.batch_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (wh_id, old_bno, old_pd, old_ed, old_st, old_bin) =
        cur.ok_or_else(|| ApiError::NotFound("库存批次不存在".to_string()))?;

    let new_bno = req.batch_no.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&old_bno).to_string();
    let new_pd = req.production_date.or(old_pd);
    let new_ed = req.expiry_date.unwrap_or(old_ed);
    let new_st = req.sterilization_batch.or(old_st.clone());
    let new_bin = req.bin_code.or(old_bin.clone());

    let new_bin_id: Option<Uuid> = match new_bin.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(bc) => sqlx::query_scalar("SELECT id FROM warehouse_bins WHERE warehouse_id=$1 AND bin_code=$2 LIMIT 1")
            .bind(wh_id)
            .bind(bc.trim())
            .fetch_optional(&mut *tx)
            .await?,
        None => None,
    };

    let before_json = json!({
        "batch_no": old_bno, "production_date": old_pd, "expiry_date": old_ed,
        "sterilization_batch": old_st, "bin_code": old_bin
    });
    let after_json = json!({
        "batch_no": new_bno, "production_date": new_pd, "expiry_date": new_ed,
        "sterilization_batch": new_st, "bin_code": new_bin
    });

    sqlx::query(
        r#"UPDATE inventory_batches
           SET batch_no=$1, production_date=$2, expiry_date=$3, sterilization_batch=$4, bin_id=$5, bin_code=$6, updated_at=NOW()
           WHERE id=$7"#,
    )
    .bind(&new_bno)
    .bind(new_pd)
    .bind(new_ed)
    .bind(new_st.as_deref())
    .bind(new_bin_id)
    .bind(new_bin.as_deref())
    .bind(req.batch_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO batch_modify_orders (id, order_no, batch_id, before_json, after_json, reason, operator_name) VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(id)
    .bind(&no)
    .bind(req.batch_id)
    .bind(&before_json)
    .bind(&after_json)
    .bind(req.reason.trim())
    .bind(&actor.real_name)
    .execute(&mut *tx)
    .await?;

    record_user_audit_tx(
        &mut tx, &actor, "BATCH_MODIFY", "inventory_batch", Some(req.batch_id.to_string()),
        Some(before_json.clone()),
        Some(json!({ "order_no": no, "after": after_json, "reason": req.reason.trim() })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "id": id, "order_no": no, "before": before_json, "after": after_json,
        "message": "器械批号信息已修正并记录前后对比审计快照"
    })))
}
