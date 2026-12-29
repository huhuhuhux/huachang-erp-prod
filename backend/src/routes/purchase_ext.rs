use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::services::inventory::stock_out_tx;
use crate::services::workflow::submit_workflow_tx;
use crate::state::AppState;

/// 内部工具：自动刷新供商价格记忆 (iiukws)
pub async fn upsert_price_memory_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    supplier_id: Uuid,
    product_id: Uuid,
    price: Decimal,
    po_no: Option<&str>,
) -> ApiResult<()> {
    if price <= Decimal::ZERO {
        return Ok(());
    }
    sqlx::query(
        r#"INSERT INTO supplier_price_memories (id, supplier_id, product_id, last_price, lowest_price, highest_price, avg_price, last_po_no, last_date, updated_at)
           VALUES ($1,$2,$3,$4,$4,$4,$4,$5,CURRENT_DATE,NOW())
           ON CONFLICT (supplier_id, product_id) DO UPDATE SET
               last_price = EXCLUDED.last_price,
               lowest_price = LEAST(supplier_price_memories.lowest_price, EXCLUDED.last_price),
               highest_price = GREATEST(supplier_price_memories.highest_price, EXCLUDED.last_price),
               avg_price = ROUND((supplier_price_memories.avg_price + EXCLUDED.last_price) / 2.0, 4),
               last_po_no = COALESCE(EXCLUDED.last_po_no, supplier_price_memories.last_po_no),
               last_date = CURRENT_DATE,
               updated_at = NOW()"#,
    )
    .bind(Uuid::new_v4())
    .bind(supplier_id)
    .bind(product_id)
    .bind(price)
    .bind(po_no)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

// ===== 1. 采购计划 (JHJH / PHJH) =====

#[derive(Debug, Deserialize)]
pub struct PlanItemInput {
    pub product_id: Uuid,
    pub suggested_supplier_id: Option<Uuid>,
    pub plan_qty: Decimal,
    pub ref_sales_qty: Option<Decimal>,
    pub min_stock_qty: Option<Decimal>,
    pub cur_stock_qty: Option<Decimal>,
    pub shortage_qty: Option<Decimal>,
    pub agreed_price: Option<Decimal>,
    pub est_unit_price: Option<Decimal>,
    pub required_date: Option<NaiveDate>,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePlanReq {
    pub plan_type: Option<String>,
    pub warehouse_id: Option<Uuid>,
    pub dept_name: Option<String>,
    pub approver_name: Option<String>,
    pub remark: Option<String>,
    pub items: Vec<PlanItemInput>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct PlanHeaderRow {
    id: Uuid,
    plan_no: String,
    plan_type: String,
    warehouse_id: Option<Uuid>,
    warehouse_name: Option<String>,
    plan_date: NaiveDate,
    dept_name: Option<String>,
    planner_name: String,
    approver_name: Option<String>,
    total_qty: Decimal,
    total_amount: Decimal,
    status: String,
    workflow_instance_id: Option<Uuid>,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct PlanItemDbRow {
    id: Uuid,
    product_id: Uuid,
    product_name: Option<String>,
    suggested_supplier_id: Option<Uuid>,
    supplier_name: Option<String>,
    plan_qty: Decimal,
    ref_sales_qty: Decimal,
    min_stock_qty: Decimal,
    cur_stock_qty: Decimal,
    shortage_qty: Decimal,
    agreed_price: Decimal,
    est_unit_price: Decimal,
    required_date: Option<NaiveDate>,
    converted_qty: Decimal,
    remark: Option<String>,
}

pub async fn list_plans(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["purchase:order:view", "purchase:order:manage", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<PlanHeaderRow> = sqlx::query_as(
        r#"SELECT pp.id, pp.plan_no, pp.plan_type, pp.warehouse_id, w.name AS warehouse_name,
                  pp.plan_date, pp.dept_name, pp.planner_name, pp.approver_name,
                  pp.total_qty, pp.total_amount, pp.status, pp.workflow_instance_id,
                  pp.remark, pp.created_at
           FROM purchase_plans pp
           LEFT JOIN warehouses w ON w.id = pp.warehouse_id
           ORDER BY pp.created_at DESC"#,
    ).fetch_all(pool).await?;

    let mut out = Vec::new();
    for h in rows {
        let items: Vec<PlanItemDbRow> = sqlx::query_as(
            r#"SELECT i.id, i.product_id, p.name AS product_name, i.suggested_supplier_id,
                      s.name AS supplier_name, i.plan_qty, i.ref_sales_qty, i.min_stock_qty,
                      i.cur_stock_qty, i.shortage_qty, i.agreed_price, i.est_unit_price,
                      i.required_date, i.converted_qty, i.remark
               FROM purchase_plan_items i
               LEFT JOIN products p ON p.id=i.product_id
               LEFT JOIN suppliers s ON s.id=i.suggested_supplier_id
               WHERE i.plan_id=$1"#,
        ).bind(h.id).fetch_all(pool).await?;
        let mut v = serde_json::to_value(&h).unwrap_or_else(|_| json!({}));
        if let Some(obj) = v.as_object_mut() {
            obj.insert("items".to_string(), json!(items));
        }
        out.push(v);
    }
    Ok(Json(out))
}

pub async fn create_plan(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreatePlanReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("采购计划至少需要一条明细".to_string()));
    }
    let pt = req.plan_type.as_deref().unwrap_or("REGULAR");
    let prefix = if pt == "TEMP" { "PHJH" } else { "JHJH" };
    let no = state.redis.next_doc_no(actor.account_set, prefix).await?;
    let id = Uuid::new_v4();
    let mut total_qty = Decimal::ZERO;
    let mut total_amount = Decimal::ZERO;
    for it in &req.items {
        total_qty += it.plan_qty;
        total_amount += (it.plan_qty * it.est_unit_price.or(it.agreed_price).unwrap_or(Decimal::ZERO)).round_dp(2);
    }
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO purchase_plans
            (id, plan_no, plan_type, warehouse_id, dept_name, planner_name, approver_name,
             total_qty, total_amount, status, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,'DRAFT',$10)"#,
    )
    .bind(id).bind(&no).bind(pt).bind(req.warehouse_id).bind(req.dept_name.as_deref())
    .bind(&actor.real_name).bind(req.approver_name.as_deref())
    .bind(total_qty).bind(total_amount).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    for it in &req.items {
        let min_q = it.min_stock_qty.unwrap_or(Decimal::ZERO);
        let cur_q = it.cur_stock_qty.unwrap_or(Decimal::ZERO);
        let short_q = it.shortage_qty.unwrap_or((min_q - cur_q).max(Decimal::ZERO));
        sqlx::query(
            r#"INSERT INTO purchase_plan_items
                (id, plan_id, product_id, suggested_supplier_id, plan_qty,
                 ref_sales_qty, min_stock_qty, cur_stock_qty, shortage_qty,
                 agreed_price, est_unit_price, required_date, remark)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)"#,
        )
        .bind(Uuid::new_v4()).bind(id).bind(it.product_id).bind(it.suggested_supplier_id)
        .bind(it.plan_qty).bind(it.ref_sales_qty.unwrap_or(Decimal::ZERO))
        .bind(min_q).bind(cur_q).bind(short_q)
        .bind(it.agreed_price.unwrap_or(Decimal::ZERO))
        .bind(it.est_unit_price.unwrap_or(Decimal::ZERO))
        .bind(it.required_date).bind(it.remark.as_deref())
        .execute(&mut *tx).await?;
    }
    record_user_audit_tx(&mut tx, &actor, "CREATE", "purchase_plan", Some(id.to_string()), None, Some(json!({ "plan_no": no, "total_qty": total_qty, "total_amount": total_amount }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "plan_no": no, "status": "DRAFT", "message": "采购计划草稿已创建" })))
}

pub async fn submit_plan(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String)> = sqlx::query_as("SELECT plan_no, status FROM purchase_plans WHERE id=$1 FOR UPDATE").bind(id).fetch_optional(&mut *tx).await?;
    let (no, st) = row.ok_or_else(|| ApiError::NotFound("采购计划不存在".to_string()))?;
    if !matches!(st.as_str(), "DRAFT" | "RETURNED" | "REJECTED") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不允许提交审批", st)));
    }
    let wf = submit_workflow_tx(&mut tx, &actor, "PURCHASE_PLAN", id, &no, &format!("采购计划 {}", no)).await?;
    sqlx::query("UPDATE purchase_plans SET status=$1, workflow_instance_id=$2, updated_at=NOW() WHERE id=$3")
        .bind(&wf.status).bind(wf.instance_id).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "plan_no": no, "status": wf.status, "auto_passed": wf.auto_passed, "message": wf.message })))
}

#[derive(Debug, Deserialize)]
pub struct PlanPushInquiryReq {
    pub supplier_id: Uuid,
    pub valid_until: Option<NaiveDate>,
}

pub async fn push_inquiry_from_plan(State(state): State<AppState>, actor: AuthUser, Path(plan_id): Path<Uuid>, Json(req): Json<PlanPushInquiryReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    let inq_no = state.redis.next_doc_no(actor.account_set, "JHXJ").await?;
    let inq_id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let (plan_no, st): (String, String) = sqlx::query_as("SELECT plan_no, status FROM purchase_plans WHERE id=$1 FOR UPDATE").bind(plan_id).fetch_one(&mut *tx).await?;
    if st != "APPROVED" {
        return Err(ApiError::unprocessable(format!("仅已批准的采购计划可下推询价（当前：{}）", st), None));
    }
    let items: Vec<(Uuid, Decimal, Decimal)> = sqlx::query_as("SELECT product_id, plan_qty, est_unit_price FROM purchase_plan_items WHERE plan_id=$1").bind(plan_id).fetch_all(&mut *tx).await?;
    sqlx::query("INSERT INTO purchase_inquiries (id, inquiry_no, plan_id, supplier_id, valid_until, status, buyer_name, remark) VALUES ($1,$2,$3,$4,$5,'DRAFT',$6,$7)")
        .bind(inq_id).bind(&inq_no).bind(plan_id).bind(req.supplier_id).bind(req.valid_until).bind(&actor.real_name)
        .bind(format!("由采购计划 {} 下推生成", plan_no)).execute(&mut *tx).await?;
    for (pid, qty, up) in items {
        sqlx::query("INSERT INTO purchase_inquiry_items (id, inquiry_id, product_id, qty, quoted_price) VALUES ($1,$2,$3,$4,$5)")
            .bind(Uuid::new_v4()).bind(inq_id).bind(pid).bind(qty).bind(up).execute(&mut *tx).await?;
    }
    record_user_audit_tx(&mut tx, &actor, "PLAN_PUSH_INQUIRY", "purchase_inquiry", Some(inq_id.to_string()), None, Some(json!({ "plan_no": plan_no, "inquiry_no": inq_no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": inq_id, "inquiry_no": inq_no, "message": format!("已由采购计划 {} 下推生成询价单 {}", plan_no, inq_no) })))
}

pub async fn push_po_from_plan(State(state): State<AppState>, actor: AuthUser, Path(plan_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let (plan_no, st): (String, String) = sqlx::query_as("SELECT plan_no, status FROM purchase_plans WHERE id=$1 FOR UPDATE").bind(plan_id).fetch_one(&mut *tx).await?;
    if st != "APPROVED" {
        return Err(ApiError::unprocessable(format!("仅已批准的采购计划可下推采购订单（当前：{}）", st), None));
    }
    let fallback_sup: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM suppliers WHERE is_active=TRUE ORDER BY code LIMIT 1").fetch_optional(&mut *tx).await?;
    let items: Vec<(Uuid, Uuid, Option<Uuid>, Decimal, Decimal)> = sqlx::query_as(
        "SELECT id, product_id, suggested_supplier_id, plan_qty, est_unit_price FROM purchase_plan_items WHERE plan_id=$1",
    ).bind(plan_id).fetch_all(&mut *tx).await?;

    let mut by_sup: HashMap<Uuid, Vec<(Uuid, Uuid, Decimal, Decimal)>> = HashMap::new();
    for (iid, pid, sid_opt, qty, up) in items {
        let sid = sid_opt.or(fallback_sup.map(|x| x.0)).ok_or_else(|| ApiError::unprocessable("无可用供应商，请先指定建议供应商", None))?;
        by_sup.entry(sid).or_default().push((iid, pid, qty, up));
    }

    let mut created = Vec::new();
    for (sid, lines) in by_sup {
        let po_no = state.redis.next_doc_no(actor.account_set, "PO").await?;
        let po_id = Uuid::new_v4();
        let mut total = Decimal::ZERO;
        for (_, _, q, up) in &lines { total += (*q * *up).round_dp(2); }
        sqlx::query("INSERT INTO purchase_orders (id, po_no, supplier_id, order_date, total_amount, status, buyer_id, buyer_name, remark) VALUES ($1,$2,$3,CURRENT_DATE,$4,'DRAFT',$5,$6,$7)")
            .bind(po_id).bind(&po_no).bind(sid).bind(total).bind(actor.user_id).bind(&actor.real_name)
            .bind(format!("由采购计划 {} 按供方拆单下推", plan_no)).execute(&mut *tx).await?;
        for (iid, pid, q, up) in lines {
            let amt = (q * up).round_dp(2);
            sqlx::query("INSERT INTO purchase_order_items (id, po_id, product_id, qty, unit_price, line_amount) VALUES ($1,$2,$3,$4,$5,$6)")
                .bind(Uuid::new_v4()).bind(po_id).bind(pid).bind(q).bind(up).bind(amt).execute(&mut *tx).await?;
            sqlx::query("UPDATE purchase_plan_items SET converted_qty = converted_qty + $1 WHERE id=$2").bind(q).bind(iid).execute(&mut *tx).await?;
            upsert_price_memory_tx(&mut tx, sid, pid, up, Some(&po_no)).await?;
        }
        created.push(json!({ "id": po_id, "po_no": po_no, "supplier_id": sid, "total_amount": total }));
    }
    sqlx::query("UPDATE purchase_plans SET status='CONVERTED', updated_at=NOW() WHERE id=$1").bind(plan_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "orders": created, "message": format!("已按供应商拆单生成 {} 张采购订单草稿", created.len()) })))
}

// ===== 2. 采购询价 (JHXJ) =====

#[derive(Debug, Deserialize)]
pub struct InquiryItemInput {
    pub product_id: Uuid,
    pub qty: Decimal,
    pub quoted_price: Decimal,
    pub tax_rate: Option<Decimal>,
    pub delivery_days: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct CreateInquiryReq {
    pub plan_id: Option<Uuid>,
    pub supplier_id: Uuid,
    pub valid_until: Option<NaiveDate>,
    pub remark: Option<String>,
    pub items: Vec<InquiryItemInput>,
}

pub async fn list_inquiries(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["purchase:order:view", "purchase:order:manage"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, Option<Uuid>, Uuid, Option<String>, NaiveDate, Option<NaiveDate>, String, Option<String>, Option<String>)> =
        sqlx::query_as(
            "SELECT i.id, i.inquiry_no, i.plan_id, i.supplier_id, s.name, i.inquiry_date, i.valid_until, i.status, i.buyer_name, i.remark
             FROM purchase_inquiries i LEFT JOIN suppliers s ON s.id=i.supplier_id ORDER BY i.created_at DESC",
        ).fetch_all(pool).await?;
    let mut out = Vec::new();
    for (id, no, pid, sid, sn, dt, vu, st, bn, rem) in rows {
        let items: Vec<(Uuid, Uuid, Option<String>, Decimal, Decimal, Decimal, i32)> = sqlx::query_as(
            "SELECT ii.id, ii.product_id, p.name, ii.qty, ii.quoted_price, ii.tax_rate, ii.delivery_days
             FROM purchase_inquiry_items ii LEFT JOIN products p ON p.id=ii.product_id WHERE ii.inquiry_id=$1",
        ).bind(id).fetch_all(pool).await?;
        out.push(json!({
            "id": id, "inquiry_no": no, "plan_id": pid, "supplier_id": sid, "supplier_name": sn,
            "inquiry_date": dt, "valid_until": vu, "status": st, "buyer_name": bn, "remark": rem,
            "items": items.into_iter().map(|(iid, prod_id, pn, q, qp, tr, dd)| json!({
                "id": iid, "product_id": prod_id, "product_name": pn, "qty": q, "quoted_price": qp, "tax_rate": tr, "delivery_days": dd
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

pub async fn create_inquiry(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateInquiryReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "JHXJ").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("INSERT INTO purchase_inquiries (id, inquiry_no, plan_id, supplier_id, valid_until, status, buyer_name, remark) VALUES ($1,$2,$3,$4,$5,'QUOTED',$6,$7)")
        .bind(id).bind(&no).bind(req.plan_id).bind(req.supplier_id).bind(req.valid_until).bind(&actor.real_name).bind(req.remark.as_deref())
        .execute(&mut *tx).await?;
    for it in &req.items {
        sqlx::query("INSERT INTO purchase_inquiry_items (id, inquiry_id, product_id, qty, quoted_price, tax_rate, delivery_days) VALUES ($1,$2,$3,$4,$5,$6,$7)")
            .bind(Uuid::new_v4()).bind(id).bind(it.product_id).bind(it.qty).bind(it.quoted_price)
            .bind(it.tax_rate.unwrap_or(Decimal::from(13))).bind(it.delivery_days.unwrap_or(7)).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "inquiry_no": no, "message": "采购询价单已登记" })))
}

pub async fn select_inquiry_to_po(State(state): State<AppState>, actor: AuthUser, Path(inq_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    let po_no = state.redis.next_doc_no(actor.account_set, "PO").await?;
    let po_id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let (inq_no, sid): (String, Uuid) = sqlx::query_as("SELECT inquiry_no, supplier_id FROM purchase_inquiries WHERE id=$1 FOR UPDATE").bind(inq_id).fetch_one(&mut *tx).await?;
    let items: Vec<(Uuid, Decimal, Decimal)> = sqlx::query_as("SELECT product_id, qty, quoted_price FROM purchase_inquiry_items WHERE inquiry_id=$1").bind(inq_id).fetch_all(&mut *tx).await?;
    let mut total = Decimal::ZERO;
    for (_, q, p) in &items { total += (*q * *p).round_dp(2); }
    sqlx::query("INSERT INTO purchase_orders (id, po_no, supplier_id, order_date, total_amount, status, buyer_id, buyer_name, remark) VALUES ($1,$2,$3,CURRENT_DATE,$4,'DRAFT',$5,$6,$7)")
        .bind(po_id).bind(&po_no).bind(sid).bind(total).bind(actor.user_id).bind(&actor.real_name)
        .bind(format!("由询价单 {} 定标下推", inq_no)).execute(&mut *tx).await?;
    for (pid, q, p) in items {
        let amt = (q * p).round_dp(2);
        sqlx::query("INSERT INTO purchase_order_items (id, po_id, product_id, qty, unit_price, line_amount) VALUES ($1,$2,$3,$4,$5,$6)")
            .bind(Uuid::new_v4()).bind(po_id).bind(pid).bind(q).bind(p).bind(amt).execute(&mut *tx).await?;
        upsert_price_memory_tx(&mut tx, sid, pid, p, Some(&po_no)).await?;
    }
    sqlx::query("UPDATE purchase_inquiries SET status='CONVERTED', updated_at=NOW() WHERE id=$1").bind(inq_id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "INQUIRY_TO_PO", "purchase_order", Some(po_id.to_string()), None, Some(json!({ "inquiry_no": inq_no, "po_no": po_no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": po_id, "po_no": po_no, "message": format!("询价单 {} 已定标下推采购订单 {} 并刷新供商价格记忆", inq_no, po_no) })))
}

// ===== 3. 采购合同 (JHHT) =====

#[derive(Debug, Deserialize)]
pub struct ContractItemInput {
    pub product_id: Uuid,
    pub contract_qty: Decimal,
    pub unit_price: Decimal,
    pub discount_rate: Option<Decimal>,
    pub tax_rate: Option<Decimal>,
}

#[derive(Debug, Deserialize)]
pub struct CreateContractReq {
    pub title: String,
    pub supplier_id: Uuid,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub pay_method: Option<String>,
    pub currency: Option<String>,
    pub delivery_address: Option<String>,
    pub quality_clause: Option<String>,
    pub payment_terms: Option<String>,
    pub remark: Option<String>,
    pub items: Vec<ContractItemInput>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct PurContractHeaderRow {
    id: Uuid,
    contract_no: String,
    title: String,
    supplier_id: Uuid,
    supplier_name: Option<String>,
    start_date: NaiveDate,
    end_date: NaiveDate,
    pay_method: String,
    currency: String,
    delivery_address: Option<String>,
    quality_clause: Option<String>,
    subtotal_excl_tax: Decimal,
    total_tax: Decimal,
    total_amount: Decimal,
    payment_terms: Option<String>,
    status: String,
    owner_name: Option<String>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct PurContractItemRow {
    id: Uuid,
    product_id: Uuid,
    product_name: Option<String>,
    contract_qty: Decimal,
    ordered_qty: Decimal,
    remaining_qty: Decimal,
    unit_price: Decimal,
    discount_rate: Decimal,
    tax_rate: Decimal,
    amount_excl_tax: Decimal,
    tax_amount: Decimal,
    line_amount: Decimal,
}

pub async fn list_contracts(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["purchase:order:view", "purchase:order:manage"])?;
    let pool = actor.pool(&state);
    let rows: Vec<PurContractHeaderRow> = sqlx::query_as(
        r#"SELECT c.id, c.contract_no, c.title, c.supplier_id, s.name AS supplier_name,
                  c.start_date, c.end_date, c.pay_method, c.currency,
                  c.delivery_address, c.quality_clause, c.subtotal_excl_tax, c.total_tax,
                  c.total_amount, c.payment_terms, c.status, c.owner_name
           FROM purchase_contracts c LEFT JOIN suppliers s ON s.id=c.supplier_id
           ORDER BY c.created_at DESC"#,
    ).fetch_all(pool).await?;
    let mut out = Vec::new();
    for h in rows {
        let items: Vec<PurContractItemRow> = sqlx::query_as(
            r#"SELECT i.id, i.product_id, p.name AS product_name, i.contract_qty, i.ordered_qty,
                      (i.contract_qty - i.ordered_qty) AS remaining_qty, i.unit_price,
                      i.discount_rate, i.tax_rate, i.amount_excl_tax, i.tax_amount, i.line_amount
               FROM purchase_contract_items i LEFT JOIN products p ON p.id=i.product_id
               WHERE i.contract_id=$1"#,
        ).bind(h.id).fetch_all(pool).await?;
        let mut v = serde_json::to_value(&h).unwrap_or_else(|_| json!({}));
        if let Some(obj) = v.as_object_mut() {
            obj.insert("items".to_string(), json!(items));
        }
        out.push(v);
    }
    Ok(Json(out))
}

pub async fn create_contract(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateContractReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "JHHT").await?;
    let id = Uuid::new_v4();
    let hundred = Decimal::from(100);
    let mut total = Decimal::ZERO;
    let mut sub_excl = Decimal::ZERO;
    let mut total_tax = Decimal::ZERO;
    for it in &req.items {
        let disc = it.discount_rate.unwrap_or(hundred);
        let tr = it.tax_rate.unwrap_or(Decimal::from(13));
        let amt = (it.contract_qty * it.unit_price * disc / hundred).round_dp(2);
        let excl = (amt / (Decimal::ONE + tr / hundred)).round_dp(2);
        total += amt;
        sub_excl += excl;
        total_tax += amt - excl;
    }
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO purchase_contracts
            (id, contract_no, title, supplier_id, start_date, end_date,
             pay_method, currency, delivery_address, quality_clause,
             subtotal_excl_tax, total_tax, total_amount, payment_terms, status, owner_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,'DRAFT',$15,$16)"#,
    )
    .bind(id).bind(&no).bind(req.title.trim()).bind(req.supplier_id).bind(req.start_date).bind(req.end_date)
    .bind(req.pay_method.as_deref().unwrap_or("BANK"))
    .bind(req.currency.as_deref().unwrap_or("CNY"))
    .bind(req.delivery_address.as_deref()).bind(req.quality_clause.as_deref())
    .bind(sub_excl).bind(total_tax).bind(total).bind(req.payment_terms.as_deref())
    .bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    for it in &req.items {
        let disc = it.discount_rate.unwrap_or(hundred);
        let tr = it.tax_rate.unwrap_or(Decimal::from(13));
        let amt = (it.contract_qty * it.unit_price * disc / hundred).round_dp(2);
        let excl = (amt / (Decimal::ONE + tr / hundred)).round_dp(2);
        let tax_amt = amt - excl;
        sqlx::query(
            r#"INSERT INTO purchase_contract_items
                (id, contract_id, product_id, contract_qty, unit_price, discount_rate,
                 tax_rate, amount_excl_tax, tax_amount, line_amount)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)"#,
        )
        .bind(Uuid::new_v4()).bind(id).bind(it.product_id).bind(it.contract_qty)
        .bind(it.unit_price).bind(disc).bind(tr).bind(excl).bind(tax_amt).bind(amt)
        .execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "contract_no": no, "status": "DRAFT", "message": "采购合同草稿已创建" })))
}

pub async fn submit_contract(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let (no, st): (String, String) = sqlx::query_as("SELECT contract_no, status FROM purchase_contracts WHERE id=$1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    if !matches!(st.as_str(), "DRAFT" | "RETURNED" | "REJECTED") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不允许提交", st)));
    }
    let wf = submit_workflow_tx(&mut tx, &actor, "PURCHASE_CONTRACT", id, &no, &format!("采购合同 {}", no)).await?;
    let new_st = if wf.status == "APPROVED" { "ACTIVE" } else { "IN_APPROVAL" };
    sqlx::query("UPDATE purchase_contracts SET status=$1, workflow_instance_id=$2, updated_at=NOW() WHERE id=$3")
        .bind(new_st).bind(wf.instance_id).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "contract_no": no, "status": new_st, "auto_passed": wf.auto_passed, "message": wf.message })))
}

#[derive(Debug, Deserialize)]
pub struct ContractPushPoItem {
    pub contract_item_id: Uuid,
    pub qty: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct ContractPushPoReq {
    pub items: Vec<ContractPushPoItem>,
}

pub async fn push_po_from_contract(State(state): State<AppState>, actor: AuthUser, Path(ct_id): Path<Uuid>, Json(req): Json<ContractPushPoReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    let po_no = state.redis.next_doc_no(actor.account_set, "PO").await?;
    let po_id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let (cno, sid, st): (String, Uuid, String) = sqlx::query_as("SELECT contract_no, supplier_id, status FROM purchase_contracts WHERE id=$1 FOR UPDATE").bind(ct_id).fetch_one(&mut *tx).await?;
    if st != "ACTIVE" {
        return Err(ApiError::unprocessable(format!("仅生效中（ACTIVE）合同可下推采购订单（当前：{}）", st), None));
    }

    let mut total = Decimal::ZERO;
    let mut lines = Vec::new();
    for it in &req.items {
        let row: (Uuid, Decimal, Decimal, Decimal) = sqlx::query_as(
            "SELECT product_id, contract_qty, ordered_qty, unit_price FROM purchase_contract_items WHERE id=$1 AND contract_id=$2 FOR UPDATE",
        ).bind(it.contract_item_id).bind(ct_id).fetch_one(&mut *tx).await?;
        let rem = row.1 - row.2;
        if it.qty <= Decimal::ZERO || it.qty > rem {
            return Err(ApiError::unprocessable(
                format!("超合同余量拦截：本次下推 {}，超过合同 {} 剩余可执行数量 {}", it.qty, cno, rem),
                Some(json!({ "requested": it.qty, "remaining": rem })),
            ));
        }
        let amt = (it.qty * row.3).round_dp(2);
        total += amt;
        lines.push((it.contract_item_id, row.0, it.qty, row.3, amt));
    }

    sqlx::query("INSERT INTO purchase_orders (id, po_no, supplier_id, order_date, total_amount, status, buyer_id, buyer_name, remark) VALUES ($1,$2,$3,CURRENT_DATE,$4,'DRAFT',$5,$6,$7)")
        .bind(po_id).bind(&po_no).bind(sid).bind(total).bind(actor.user_id).bind(&actor.real_name)
        .bind(format!("由采购合同 {} 下推执行", cno)).execute(&mut *tx).await?;
    for (ciid, pid, q, up, amt) in lines {
        sqlx::query("INSERT INTO purchase_order_items (id, po_id, product_id, qty, unit_price, line_amount) VALUES ($1,$2,$3,$4,$5,$6)")
            .bind(Uuid::new_v4()).bind(po_id).bind(pid).bind(q).bind(up).bind(amt).execute(&mut *tx).await?;
        sqlx::query("UPDATE purchase_contract_items SET ordered_qty = ordered_qty + $1 WHERE id=$2").bind(q).bind(ciid).execute(&mut *tx).await?;
        upsert_price_memory_tx(&mut tx, sid, pid, up, Some(&po_no)).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "id": po_id, "po_no": po_no, "message": format!("已由合同 {} 下推生成采购订单 {}", cno, po_no) })))
}

// ===== 4. 采购拒收 (JSLJ) / 退回申请 (JTSQ) / 退补单 (JHBT) / 直调采购查验 (GSPJL209/210) =====

#[derive(Debug, Deserialize)]
pub struct RejectionReq {
    pub supplier_id: Uuid,
    pub product_id: Uuid,
    pub po_no: Option<String>,
    pub inspector_name: Option<String>,
    pub disposal_suggestion: Option<String>,
    pub batch_no: Option<String>,
    pub production_date: Option<NaiveDate>,
    pub sterilization_batch: Option<String>,
    pub reg_cert_no: Option<String>,
    pub expiry_date: Option<NaiveDate>,
    pub reject_qty: Decimal,
    pub unit_price: Option<Decimal>,
    pub reason: String,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct RejectionRow {
    id: Uuid,
    reject_no: String,
    po_no: Option<String>,
    supplier_name: Option<String>,
    reject_date: NaiveDate,
    inspector_name: Option<String>,
    disposal_suggestion: Option<String>,
    reason: String,
    handler_name: String,
    product_name: Option<String>,
    batch_no: Option<String>,
    production_date: Option<NaiveDate>,
    sterilization_batch: Option<String>,
    reg_cert_no: Option<String>,
    reject_qty: Decimal,
}

pub async fn list_rejections(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["purchase:receive:manage", "purchase:order:view"])?;
    let rows: Vec<RejectionRow> = sqlx::query_as(
        r#"SELECT r.id, r.reject_no, r.po_no, s.name AS supplier_name, r.reject_date,
                  r.inspector_name, r.disposal_suggestion, r.reason, r.handler_name,
                  p.name AS product_name, i.batch_no, i.production_date,
                  i.sterilization_batch, i.reg_cert_no, COALESCE(i.reject_qty, 0) AS reject_qty
           FROM purchase_rejections r
           LEFT JOIN suppliers s ON s.id=r.supplier_id
           LEFT JOIN purchase_rejection_items i ON i.rejection_id=r.id
           LEFT JOIN products p ON p.id=i.product_id
           ORDER BY r.created_at DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

pub async fn create_rejection(State(state): State<AppState>, actor: AuthUser, Json(req): Json<RejectionReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:receive:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "JSLJ").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO purchase_rejections
            (id, reject_no, po_no, supplier_id, inspector_name, disposal_suggestion, reason, handler_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8)"#,
    )
    .bind(id).bind(&no).bind(req.po_no.as_deref()).bind(req.supplier_id)
    .bind(req.inspector_name.as_deref()).bind(req.disposal_suggestion.as_deref())
    .bind(req.reason.trim()).bind(&actor.real_name).execute(&mut *tx).await?;
    sqlx::query(
        r#"INSERT INTO purchase_rejection_items
            (id, rejection_id, product_id, batch_no, production_date, sterilization_batch,
             reg_cert_no, expiry_date, reject_qty, unit_price, reject_reason)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)"#,
    )
    .bind(Uuid::new_v4()).bind(id).bind(req.product_id).bind(req.batch_no.as_deref())
    .bind(req.production_date).bind(req.sterilization_batch.as_deref()).bind(req.reg_cert_no.as_deref())
    .bind(req.expiry_date).bind(req.reject_qty).bind(req.unit_price.unwrap_or(Decimal::ZERO)).bind(req.reason.trim())
    .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "reject_no": no, "message": "采购拒收报告单已登记（JSLJ）" })))
}

#[derive(Debug, Deserialize)]
pub struct PurRetApplyReq {
    pub supplier_id: Uuid,
    pub batch_id: Uuid,
    pub return_qty: Decimal,
    pub reason: String,
}

pub async fn list_pur_return_applies(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["purchase:return:manage", "purchase:order:view"])?;
    let rows: Vec<(Uuid, String, Option<String>, NaiveDate, String, String, String, Option<String>, Decimal)> = sqlx::query_as(
        "SELECT a.id, a.apply_no, s.name, a.apply_date, a.reason, a.status, a.applicant_name, i.batch_no, i.return_qty
         FROM purchase_return_applies a LEFT JOIN suppliers s ON s.id=a.supplier_id
         LEFT JOIN purchase_return_apply_items i ON i.apply_id=a.id ORDER BY a.created_at DESC",
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, sn, dt, r, st, app, bn, q)| json!({
        "id": id, "apply_no": no, "supplier_name": sn, "apply_date": dt, "reason": r,
        "status": st, "applicant_name": app, "batch_no": bn, "return_qty": q
    })).collect()))
}

pub async fn create_pur_return_apply(State(state): State<AppState>, actor: AuthUser, Json(req): Json<PurRetApplyReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:return:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "JTSQ").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let (pid, bno): (Uuid, String) = sqlx::query_as("SELECT product_id, batch_no FROM inventory_batches WHERE id=$1").bind(req.batch_id).fetch_one(&mut *tx).await?;
    sqlx::query("INSERT INTO purchase_return_applies (id, apply_no, supplier_id, reason, status, applicant_name) VALUES ($1,$2,$3,$4,'DRAFT',$5)")
        .bind(id).bind(&no).bind(req.supplier_id).bind(req.reason.trim()).bind(&actor.real_name).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO purchase_return_apply_items (id, apply_id, batch_id, product_id, batch_no, return_qty, reason) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(Uuid::new_v4()).bind(id).bind(req.batch_id).bind(pid).bind(&bno).bind(req.return_qty).bind(req.reason.trim()).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "apply_no": no, "status": "DRAFT", "message": "采购退回申请已创建（JTSQ）" })))
}

pub async fn submit_pur_return_apply(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:return:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let (no, st): (String, String) = sqlx::query_as("SELECT apply_no, status FROM purchase_return_applies WHERE id=$1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    if !matches!(st.as_str(), "DRAFT" | "RETURNED" | "REJECTED") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不允许提交", st)));
    }
    let wf = submit_workflow_tx(&mut tx, &actor, "PURCHASE_RETURN_APPLY", id, &no, &format!("采购退回申请 {}", no)).await?;
    sqlx::query("UPDATE purchase_return_applies SET status=$1, workflow_instance_id=$2, updated_at=NOW() WHERE id=$3")
        .bind(&wf.status).bind(wf.instance_id).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "apply_no": no, "status": wf.status, "message": wf.message })))
}

pub async fn push_return_from_apply(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:return:manage")?;
    let rno = state.redis.next_doc_no(actor.account_set, "CT").await?;
    let rid = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let (ano, sid, reason, st): (String, Uuid, String, String) = sqlx::query_as("SELECT apply_no, supplier_id, reason, status FROM purchase_return_applies WHERE id=$1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    if st != "APPROVED" {
        return Err(ApiError::unprocessable(format!("仅已批准（APPROVED）的退回申请可下推采购退货单（当前：{}）", st), None));
    }
    let items: Vec<(Uuid, Uuid, String, Decimal)> = sqlx::query_as("SELECT batch_id, product_id, batch_no, return_qty FROM purchase_return_apply_items WHERE apply_id=$1").bind(id).fetch_all(&mut *tx).await?;
    sqlx::query("INSERT INTO purchase_returns (id, return_no, supplier_id, return_date, reason, status, total_amount, operator_id, operator_name) VALUES ($1,$2,$3,CURRENT_DATE,$4,'POSTED',0,$5,$6)")
        .bind(rid).bind(&rno).bind(sid).bind(&reason).bind(actor.user_id).bind(&actor.real_name).execute(&mut *tx).await?;
    let mut total = Decimal::ZERO;
    for (bid, pid, bno, qty) in items {
        let (_, _, _, _, ucost, _) = stock_out_tx(&mut tx, &actor, bid, qty, "OUT_PURCHASE_RETURN", &rno, Some(rid), Some(&reason)).await?;
        let amt = (qty * ucost).round_dp(2);
        total += amt;
        sqlx::query("INSERT INTO purchase_return_items (id, return_id, batch_id, product_id, batch_no, return_qty, unit_cost, line_amount, reason) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)")
            .bind(Uuid::new_v4()).bind(rid).bind(bid).bind(pid).bind(&bno).bind(qty).bind(ucost).bind(amt).bind(&reason).execute(&mut *tx).await?;
    }
    sqlx::query("UPDATE purchase_returns SET total_amount=$1 WHERE id=$2").bind(total).bind(rid).execute(&mut *tx).await?;
    sqlx::query("UPDATE purchase_return_applies SET status='CONVERTED', linked_return_id=$1, updated_at=NOW() WHERE id=$2").bind(rid).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({ "id": rid, "return_no": rno, "total_amount": total, "message": format!("已由退回申请 {} 生成采购退货单 {} 并扣库", ano, rno) })))
}

#[derive(Debug, Deserialize)]
pub struct PriceAdjReq {
    pub supplier_id: Uuid,
    pub adj_type: String, // SUPPLEMENT | REBATE
    pub product_id: Uuid,
    pub ref_po_no: Option<String>,
    pub qty: Decimal,
    pub diff_price: Decimal,
    pub remark: Option<String>,
}

pub async fn list_price_adjustments(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["purchase:order:view", "finance:payable:view"])?;
    let rows: Vec<(Uuid, String, Option<String>, String, NaiveDate, Decimal, String, Option<String>)> = sqlx::query_as(
        "SELECT a.id, a.adj_no, s.name, a.adj_type, a.adj_date, a.total_diff_amount, a.operator_name, a.remark
         FROM purchase_price_adjustments a LEFT JOIN suppliers s ON s.id=a.supplier_id ORDER BY a.created_at DESC",
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, sn, t, dt, amt, op, rem)| json!({
        "id": id, "adj_no": no, "supplier_name": sn, "adj_type": t, "adj_date": dt, "total_diff_amount": amt, "operator_name": op, "remark": rem
    })).collect()))
}

pub async fn create_price_adjustment(State(state): State<AppState>, actor: AuthUser, Json(req): Json<PriceAdjReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["purchase:order:manage", "finance:payable:manage"])?;
    if !matches!(req.adj_type.as_str(), "SUPPLEMENT" | "REBATE") {
        return Err(ApiError::BadRequest("adj_type 仅允许 SUPPLEMENT 或 REBATE".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "JHBT").await?;
    let id = Uuid::new_v4();
    let diff_amt = (req.qty * req.diff_price).round_dp(2);
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("INSERT INTO purchase_price_adjustments (id, adj_no, supplier_id, adj_type, total_diff_amount, operator_name, remark) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(id).bind(&no).bind(req.supplier_id).bind(&req.adj_type).bind(diff_amt).bind(&actor.real_name).bind(req.remark.as_deref()).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO purchase_price_adjustment_items (id, adj_id, product_id, ref_po_no, qty, diff_price, diff_amount, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(Uuid::new_v4()).bind(id).bind(req.product_id).bind(req.ref_po_no.as_deref()).bind(req.qty).bind(req.diff_price).bind(diff_amt).bind(req.remark.as_deref()).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "purchase_price_adj", Some(id.to_string()), None, Some(json!({ "adj_no": no, "adj_type": req.adj_type, "amount": diff_amt }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "adj_no": no, "total_diff_amount": diff_amt, "message": "采购退补单已过账并实时调整应付账本（JHBT）" })))
}

#[derive(Debug, Deserialize)]
pub struct DirectShipReq {
    pub supplier_id: Uuid,
    pub customer_id: Uuid,
    pub product_id: Uuid,
    pub batch_no: String,
    pub sterilization_batch: Option<String>,
    pub reg_cert_no: Option<String>,
    pub manufacturer_name: Option<String>,
    pub prod_date: Option<NaiveDate>,
    pub expiry_date: NaiveDate,
    pub udi_code: Option<String>,
    pub qty: Decimal,
    pub purchase_price: Decimal,
    pub sales_price: Decimal,
    pub inspect_result: Option<String>,
    pub carrier_name: Option<String>,
    pub temp_control_mode: Option<String>,
    pub ship_depart_time: Option<DateTime<Utc>>,
    pub ship_temp_c: Option<Decimal>,
    pub arrival_temp_c: Option<Decimal>,
    pub shipping_address: Option<String>,
    pub signer_name: Option<String>,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct FormatQuery { pub format: Option<String> }

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct DirectShipDbRow {
    id: Uuid,
    direct_no: String,
    supplier_name: Option<String>,
    customer_name: Option<String>,
    product_name: Option<String>,
    batch_no: String,
    sterilization_batch: Option<String>,
    reg_cert_no: Option<String>,
    manufacturer_name: Option<String>,
    expiry_date: NaiveDate,
    qty: Decimal,
    purchase_price: Decimal,
    sales_price: Decimal,
    inspector_name: String,
    inspect_result: String,
    inspect_date: NaiveDate,
    carrier_name: Option<String>,
    temp_control_mode: Option<String>,
    ship_temp_c: Option<Decimal>,
    arrival_temp_c: Option<Decimal>,
    shipping_address: Option<String>,
    signer_name: Option<String>,
}

pub async fn list_direct_ships(State(state): State<AppState>, actor: AuthUser, Query(q): Query<FormatQuery>) -> ApiResult<Response> {
    actor.require_any_perm(&["purchase:order:view", "report:gsp:view"])?;
    let rows: Vec<DirectShipDbRow> = sqlx::query_as(
        r#"SELECT d.id, d.direct_no, s.name AS supplier_name, c.name AS customer_name, p.name AS product_name,
                  d.batch_no, d.sterilization_batch, COALESCE(d.reg_cert_no, p.reg_cert_no) AS reg_cert_no,
                  d.manufacturer_name, d.expiry_date, d.qty, d.purchase_price, d.sales_price,
                  d.inspector_name, d.inspect_result, d.inspect_date, d.carrier_name,
                  d.temp_control_mode, d.ship_temp_c, d.arrival_temp_c, d.shipping_address, d.signer_name
           FROM direct_ship_purchases d
           LEFT JOIN suppliers s ON s.id=d.supplier_id
           LEFT JOIN customers c ON c.id=d.customer_id
           LEFT JOIN products p ON p.id=d.product_id
           ORDER BY d.created_at DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("\u{FEFF}直调单号,供货商,购货客户,器械名称,批号,灭菌批号,注册证号,有效期至,数量,采购价,销售价,查验员,查验结论,查验日期\n");
        for r in rows {
            csv.push_str(&format!("\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",{},{},{},\"{}\",\"{}\",\"{}\"\n",
                r.direct_no, r.supplier_name.unwrap_or_default(), r.customer_name.unwrap_or_default(),
                r.product_name.unwrap_or_default(), r.batch_no, r.sterilization_batch.unwrap_or_default(),
                r.reg_cert_no.unwrap_or_default(), r.expiry_date, r.qty, r.purchase_price, r.sales_price,
                r.inspector_name, r.inspect_result, r.inspect_date));
        }
        return Ok((StatusCode::OK, [(header::CONTENT_TYPE, "text/csv; charset=utf-8"), (header::CONTENT_DISPOSITION, "attachment; filename=\"GSP_direct_ship_records.csv\"")], csv).into_response());
    }
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect::<Vec<_>>()).into_response())
}

pub async fn create_direct_ship(State(state): State<AppState>, actor: AuthUser, Json(req): Json<DirectShipReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["purchase:order:manage", "purchase:inspect:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "ZD").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO direct_ship_purchases
            (id, direct_no, supplier_id, customer_id, product_id, batch_no,
             sterilization_batch, reg_cert_no, manufacturer_name, prod_date, expiry_date,
             udi_code, qty, purchase_price, sales_price, inspector_name, inspect_result,
             carrier_name, temp_control_mode, ship_depart_time, ship_temp_c,
             arrival_temp_c, shipping_address, signer_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25)"#,
    )
    .bind(id).bind(&no).bind(req.supplier_id).bind(req.customer_id).bind(req.product_id)
    .bind(req.batch_no.trim()).bind(req.sterilization_batch.as_deref())
    .bind(req.reg_cert_no.as_deref()).bind(req.manufacturer_name.as_deref())
    .bind(req.prod_date).bind(req.expiry_date).bind(req.udi_code.as_deref())
    .bind(req.qty).bind(req.purchase_price).bind(req.sales_price).bind(&actor.real_name)
    .bind(req.inspect_result.as_deref().unwrap_or("QUALIFIED"))
    .bind(req.carrier_name.as_deref()).bind(req.temp_control_mode.as_deref())
    .bind(req.ship_depart_time).bind(req.ship_temp_c).bind(req.arrival_temp_c)
    .bind(req.shipping_address.as_deref()).bind(req.signer_name.as_deref()).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "direct_no": no, "message": "直调采购与进货查验记录已保存（GSPJL209/210）" })))
}

// ===== 5. 供商业务员授权 (GXRY)、委托品种 (SUWT)、价格记忆 (iiukws)、库存上下限量 (ASDFASDF) =====

#[derive(Debug, Deserialize)]
pub struct SalespersonReq {
    pub supplier_id: Uuid,
    pub code: String,
    pub name: String,
    pub id_card_no: Option<String>,
    pub phone: Option<String>,
    pub auth_region: Option<String>,
    pub auth_scope: Option<String>,
    pub auth_start_date: Option<NaiveDate>,
    pub auth_expiry_date: Option<NaiveDate>,
    pub work_cert_no: Option<String>,
    pub is_active: Option<bool>,
}

pub async fn list_salespersons(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["mdm:supplier:view", "purchase:order:view"])?;
    let today = Local::now().date_naive();
    let rows: Vec<(Uuid, Uuid, Option<String>, String, String, Option<String>, Option<String>, Option<String>, Option<NaiveDate>, Option<NaiveDate>, bool)> =
        sqlx::query_as(
            "SELECT sp.id, sp.supplier_id, s.name, sp.code, sp.name, sp.id_card_no, sp.phone, sp.auth_region, sp.auth_start_date, sp.auth_expiry_date, sp.is_active
             FROM supplier_salespersons sp LEFT JOIN suppliers s ON s.id=sp.supplier_id ORDER BY sp.created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, sid, sn, code, nm, ic, ph, reg, sd, ed, act)| {
        let days = ed.map(|d| (d - today).num_days());
        json!({
            "id": id, "supplier_id": sid, "supplier_name": sn, "code": code, "name": nm, "id_card_no": ic,
            "phone": ph, "auth_region": reg, "auth_start_date": sd, "auth_expiry_date": ed, "is_active": act,
            "days_remaining": days,
            "expiry_status": match days { Some(d) if d < 0 => "EXPIRED", Some(d) if d <= 60 => "WARNING", _ => "OK" }
        })
    }).collect()))
}

pub async fn create_salesperson(State(state): State<AppState>, actor: AuthUser, Json(req): Json<SalespersonReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:supplier:manage", "purchase:order:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO supplier_salespersons (id, supplier_id, code, name, id_card_no, phone, auth_region, auth_scope, auth_start_date, auth_expiry_date, work_cert_no, is_active)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
    )
    .bind(id).bind(req.supplier_id).bind(req.code.trim()).bind(req.name.trim()).bind(req.id_card_no.as_deref())
    .bind(req.phone.as_deref()).bind(req.auth_region.as_deref()).bind(req.auth_scope.as_deref())
    .bind(req.auth_start_date).bind(req.auth_expiry_date).bind(req.work_cert_no.as_deref()).bind(req.is_active.unwrap_or(true))
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "供商业务员授权信息已登记（GXRY）" })))
}

pub async fn delete_salesperson(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:supplier:manage", "purchase:order:manage"])?;
    sqlx::query("DELETE FROM supplier_salespersons WHERE id=$1").bind(id).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "message": "已删除" })))
}

#[derive(Debug, Deserialize)]
pub struct AuthProdReq {
    pub supplier_id: Uuid,
    pub salesperson_id: Option<Uuid>,
    pub product_id: Uuid,
    pub auth_no: Option<String>,
    pub valid_until: Option<NaiveDate>,
}

pub async fn list_auth_products(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["mdm:supplier:view", "purchase:order:view"])?;
    let rows: Vec<(Uuid, Option<String>, Option<String>, Option<String>, Option<String>, Option<NaiveDate>)> = sqlx::query_as(
        "SELECT a.id, s.name, sp.name, p.name, a.auth_no, a.valid_until
         FROM supplier_authorized_products a LEFT JOIN suppliers s ON s.id=a.supplier_id
         LEFT JOIN supplier_salespersons sp ON sp.id=a.salesperson_id LEFT JOIN products p ON p.id=a.product_id ORDER BY a.created_at DESC",
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, sn, spn, pn, an, vu)| json!({
        "id": id, "supplier_name": sn, "salesperson_name": spn, "product_name": pn, "auth_no": an, "valid_until": vu
    })).collect()))
}

pub async fn create_auth_product(State(state): State<AppState>, actor: AuthUser, Json(req): Json<AuthProdReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:supplier:manage", "purchase:order:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO supplier_authorized_products (id, supplier_id, salesperson_id, product_id, auth_no, valid_until) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(id).bind(req.supplier_id).bind(req.salesperson_id).bind(req.product_id).bind(req.auth_no.as_deref()).bind(req.valid_until)
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "供商委托品种已绑定（SUWT）" })))
}

#[derive(Debug, Deserialize)]
pub struct PriceMemoryQuery {
    pub supplier_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
}

pub async fn list_price_memories(State(state): State<AppState>, actor: AuthUser, Query(q): Query<PriceMemoryQuery>) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["purchase:order:view", "purchase:cost:view", "mdm:supplier:view"])?;
    let rows: Vec<(Uuid, Uuid, Option<String>, Uuid, Option<String>, Decimal, Decimal, Decimal, Decimal, Option<String>, NaiveDate)> =
        sqlx::query_as(
            "SELECT m.id, m.supplier_id, s.name, m.product_id, p.name, m.last_price, m.lowest_price, m.highest_price, m.avg_price, m.last_po_no, m.last_date
             FROM supplier_price_memories m LEFT JOIN suppliers s ON s.id=m.supplier_id LEFT JOIN products p ON p.id=m.product_id
             WHERE ($1::UUID IS NULL OR m.supplier_id=$1) AND ($2::UUID IS NULL OR m.product_id=$2)
             ORDER BY m.updated_at DESC",
        ).bind(q.supplier_id).bind(q.product_id).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, sid, sn, pid, pn, lp, lo, hi, avg, po, dt)| json!({
        "id": id, "supplier_id": sid, "supplier_name": sn, "product_id": pid, "product_name": pn,
        "last_price": lp, "lowest_price": lo, "highest_price": hi, "avg_price": avg, "last_po_no": po, "last_date": dt
    })).collect()))
}

#[derive(Debug, Deserialize)]
pub struct PriceMemoryUpsertReq {
    pub supplier_id: Uuid,
    pub product_id: Uuid,
    pub price: Decimal,
}

pub async fn upsert_price_memory(State(state): State<AppState>, actor: AuthUser, Json(req): Json<PriceMemoryUpsertReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    upsert_price_memory_tx(&mut tx, req.supplier_id, req.product_id, req.price, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "供商协议/记忆参考价已保存" })))
}

#[derive(Debug, Deserialize)]
pub struct StockLimitReq {
    pub warehouse_id: Uuid,
    pub product_id: Uuid,
    pub min_qty: Decimal,
    pub max_qty: Decimal,
    pub reorder_qty: Decimal,
    pub remark: Option<String>,
}

pub async fn list_stock_limits(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "purchase:order:view"])?;
    let rows: Vec<(Uuid, Uuid, Option<String>, Uuid, Option<String>, Decimal, Decimal, Decimal, Decimal)> = sqlx::query_as(
        r#"SELECT l.id, l.warehouse_id, w.name, l.product_id, p.name, l.min_qty, l.max_qty, l.reorder_qty,
                  COALESCE((SELECT SUM(b.qty_on_hand) FROM inventory_batches b WHERE b.warehouse_id=l.warehouse_id AND b.product_id=l.product_id AND b.status='NORMAL'), 0) AS cur_qty
           FROM inventory_stock_limits l LEFT JOIN warehouses w ON w.id=l.warehouse_id LEFT JOIN products p ON p.id=l.product_id
           ORDER BY cur_qty ASC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, wid, wn, pid, pn, minq, maxq, reqty, cur)| {
        let alert = if cur < minq { "LOW_STOCK" } else if maxq > Decimal::ZERO && cur > maxq { "OVER_STOCK" } else { "NORMAL" };
        json!({
            "id": id, "warehouse_id": wid, "warehouse_name": wn, "product_id": pid, "product_name": pn,
            "min_qty": minq, "max_qty": maxq, "reorder_qty": reqty, "current_qty": cur, "alert_status": alert
        })
    }).collect()))
}

pub async fn upsert_stock_limit(State(state): State<AppState>, actor: AuthUser, Json(req): Json<StockLimitReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:inventory:view", "purchase:order:manage"])?;
    sqlx::query(
        "INSERT INTO inventory_stock_limits (id, warehouse_id, product_id, min_qty, max_qty, reorder_qty, remark, updated_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,NOW())
         ON CONFLICT (warehouse_id, product_id) DO UPDATE SET min_qty=EXCLUDED.min_qty, max_qty=EXCLUDED.max_qty, reorder_qty=EXCLUDED.reorder_qty, remark=EXCLUDED.remark, updated_at=NOW()",
    )
    .bind(Uuid::new_v4()).bind(req.warehouse_id).bind(req.product_id).bind(req.min_qty).bind(req.max_qty).bind(req.reorder_qty).bind(req.remark.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "message": "库存上下限量规则已保存（ASDFASDF）" })))
}

pub async fn generate_replenish_plan(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let lows: Vec<(Uuid, Decimal, Decimal)> = sqlx::query_as(
        r#"SELECT l.product_id, l.min_qty, l.reorder_qty
           FROM inventory_stock_limits l
           WHERE COALESCE((SELECT SUM(b.qty_on_hand) FROM inventory_batches b WHERE b.warehouse_id=l.warehouse_id AND b.product_id=l.product_id AND b.status='NORMAL'), 0) < l.min_qty"#,
    ).fetch_all(&mut *tx).await?;
    if lows.is_empty() {
        return Err(ApiError::unprocessable("当前所有已监控器械库存均高于安全下限，无需补货", None));
    }
    let no = state.redis.next_doc_no(actor.account_set, "JHJH").await?;
    let plan_id = Uuid::new_v4();
    sqlx::query("INSERT INTO purchase_plans (id, plan_no, plan_type, dept_name, planner_name, status, remark) VALUES ($1,$2,'TEMP','仓储部',$3,'DRAFT','由库存安全下限一键生成补货计划')")
        .bind(plan_id).bind(&no).bind(&actor.real_name).execute(&mut *tx).await?;
    for (pid, minq, reqty) in &lows {
        let q = if *reqty > Decimal::ZERO { *reqty } else { (*minq).max(Decimal::from(10)) };
        sqlx::query("INSERT INTO purchase_plan_items (id, plan_id, product_id, plan_qty, remark) VALUES ($1,$2,$3,$4,'安全库存下限补货')")
            .bind(Uuid::new_v4()).bind(plan_id).bind(pid).bind(q).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "id": plan_id, "plan_no": no, "item_count": lows.len(), "message": format!("已针对 {} 项缺货器械生成补货采购计划 {}", lows.len(), no) })))
}
