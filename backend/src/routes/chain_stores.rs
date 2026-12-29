use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::expiry::validate_outbound_batch;
use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;
use crate::services::inventory::{find_zone_by_type_tx, get_expiry_settings_tx, stock_in_tx, stock_out_tx};
use crate::state::AppState;

// =============================================================================
// 1. 门店档案 (INFO_TPOS) & 门店实时库存
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct StoreReq {
    pub store_code: String,
    pub store_name: String,
    pub store_type: Option<String>,
    pub region_name: Option<String>,
    pub address: Option<String>,
    pub manager_name: Option<String>,
    pub phone: Option<String>,
    pub warehouse_id: Option<Uuid>,
    pub price_tier: Option<String>,
    pub credit_limit: Option<Decimal>,
    pub is_active: Option<bool>,
    pub remark: Option<String>,
}

#[derive(Debug, FromRow, Serialize)]
struct StoreRow {
    id: Uuid,
    store_code: String,
    store_name: String,
    store_type: String,
    region_name: Option<String>,
    address: Option<String>,
    manager_name: Option<String>,
    phone: Option<String>,
    warehouse_id: Option<Uuid>,
    warehouse_name: Option<String>,
    price_tier: String,
    credit_limit: Decimal,
    is_active: bool,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_stores(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "warehouse:inventory:view", "dashboard:view"])?;
    let rows: Vec<StoreRow> = sqlx::query_as(
        r#"SELECT s.id, s.store_code, s.store_name, s.store_type, s.region_name, s.address,
                  s.manager_name, s.phone, s.warehouse_id, w.name AS warehouse_name,
                  s.price_tier, s.credit_limit, s.is_active, s.remark, s.created_at
           FROM retail_stores s
           LEFT JOIN warehouses w ON w.id = s.warehouse_id
           ORDER BY s.store_code"#,
    )
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

pub async fn create_store(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<StoreReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "mdm:customer:manage", "system:setting:manage"])?;
    let id = Uuid::new_v4();
    let stype = req.store_type.as_deref().unwrap_or("DIRECT");
    sqlx::query(
        r#"INSERT INTO retail_stores
            (id, store_code, store_name, store_type, region_name, address, manager_name, phone,
             warehouse_id, price_tier, credit_limit, is_active, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)"#,
    )
    .bind(id)
    .bind(req.store_code.trim())
    .bind(req.store_name.trim())
    .bind(stype)
    .bind(req.region_name.as_deref())
    .bind(req.address.as_deref())
    .bind(req.manager_name.as_deref())
    .bind(req.phone.as_deref())
    .bind(req.warehouse_id)
    .bind(req.price_tier.as_deref().unwrap_or("RETAIL"))
    .bind(req.credit_limit.unwrap_or(Decimal::from(50000)))
    .bind(req.is_active.unwrap_or(true))
    .bind(req.remark.as_deref())
    .execute(actor.pool(&state))
    .await?;
    Ok(Json(json!({ "id": id, "store_code": req.store_code, "message": format!("门店 {} 已创建", req.store_name) })))
}

pub async fn update_store(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<StoreReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "mdm:customer:manage", "system:setting:manage"])?;
    sqlx::query(
        r#"UPDATE retail_stores
           SET store_name=$1, store_type=$2, region_name=$3, address=$4, manager_name=$5,
               phone=$6, warehouse_id=$7, price_tier=$8, credit_limit=$9, is_active=$10,
               remark=$11, updated_at=NOW()
           WHERE id=$12"#,
    )
    .bind(req.store_name.trim())
    .bind(req.store_type.as_deref().unwrap_or("DIRECT"))
    .bind(req.region_name.as_deref())
    .bind(req.address.as_deref())
    .bind(req.manager_name.as_deref())
    .bind(req.phone.as_deref())
    .bind(req.warehouse_id)
    .bind(req.price_tier.as_deref().unwrap_or("RETAIL"))
    .bind(req.credit_limit.unwrap_or(Decimal::from(50000)))
    .bind(req.is_active.unwrap_or(true))
    .bind(req.remark.as_deref())
    .bind(id)
    .execute(actor.pool(&state))
    .await?;
    Ok(Json(json!({ "id": id, "message": "门店信息已更新" })))
}

#[derive(Debug, Deserialize)]
pub struct StoreFilterQuery {
    pub store_id: Option<Uuid>,
}

#[derive(Debug, FromRow, Serialize)]
struct StoreInvRow {
    id: Uuid,
    store_id: Uuid,
    store_code: String,
    store_name: String,
    product_id: Uuid,
    product_code: String,
    product_name: String,
    batch_no: String,
    expiry_date: Option<NaiveDate>,
    sterilization_batch: Option<String>,
    qty_on_hand: Decimal,
    unit_cost: Decimal,
    updated_at: DateTime<Utc>,
}

pub async fn list_store_inventory(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<StoreFilterQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "warehouse:inventory:view", "dashboard:view"])?;
    let rows: Vec<StoreInvRow> = sqlx::query_as(
        r#"SELECT si.id, si.store_id, s.store_code, s.store_name,
                  si.product_id, p.code AS product_code, p.name AS product_name,
                  si.batch_no, si.expiry_date, si.sterilization_batch,
                  si.qty_on_hand, si.unit_cost, si.updated_at
           FROM store_inventory si
           JOIN retail_stores s ON s.id = si.store_id
           JOIN products p ON p.id = si.product_id
           WHERE ($1::UUID IS NULL OR si.store_id = $1)
           ORDER BY s.store_code, p.code, si.expiry_date NULLS LAST"#,
    )
    .bind(q.store_id)
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

// =============================================================================
// 2. 门店请货单 (LSQH) & 一键下推配货单 (LSPH)
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct ReqItemInput {
    pub product_id: Uuid,
    pub req_qty: Decimal,
    pub unit_price: Option<Decimal>,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateRequisitionReq {
    pub store_id: Uuid,
    pub req_date: Option<NaiveDate>,
    pub expected_date: Option<NaiveDate>,
    pub remark: Option<String>,
    pub items: Vec<ReqItemInput>,
}

#[derive(Debug, FromRow, Serialize)]
struct RequisitionRow {
    id: Uuid,
    req_no: String,
    store_id: Uuid,
    store_name: String,
    req_date: NaiveDate,
    expected_date: Option<NaiveDate>,
    status: String,
    total_qty: Decimal,
    total_amount: Decimal,
    applicant_name: String,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow, Serialize)]
struct RequisitionItemRow {
    id: Uuid,
    product_id: Uuid,
    product_code: String,
    product_name: String,
    req_qty: Decimal,
    approved_qty: Decimal,
    unit_price: Decimal,
    line_amount: Decimal,
    remark: Option<String>,
}

pub async fn list_requisitions(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "warehouse:inventory:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let headers: Vec<RequisitionRow> = sqlx::query_as(
        r#"SELECT r.id, r.req_no, r.store_id, s.store_name, r.req_date, r.expected_date,
                  r.status, r.total_qty, r.total_amount, r.applicant_name, r.remark, r.created_at
           FROM store_requisitions r
           JOIN retail_stores s ON s.id = r.store_id
           ORDER BY r.created_at DESC"#,
    )
    .fetch_all(pool)
    .await?;
    let mut out = Vec::with_capacity(headers.len());
    for h in headers {
        let items: Vec<RequisitionItemRow> = sqlx::query_as(
            r#"SELECT i.id, i.product_id, p.code AS product_code, p.name AS product_name,
                      i.req_qty, i.approved_qty, i.unit_price, i.line_amount, i.remark
               FROM store_requisition_items i
               JOIN products p ON p.id = i.product_id
               WHERE i.req_id = $1"#,
        )
        .bind(h.id)
        .fetch_all(pool)
        .await?;
        let mut v = serde_json::to_value(&h).unwrap_or(json!({}));
        if let Some(obj) = v.as_object_mut() {
            obj.insert("items".into(), json!(items));
        }
        out.push(v);
    }
    Ok(Json(out))
}

pub async fn create_requisition(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateRequisitionReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "warehouse:transfer:manage", "dashboard:view"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("请货明细不能为空".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "LSQH").await?;
    let id = Uuid::new_v4();
    let rdate = req.req_date.unwrap_or_else(|| Local::now().date_naive());
    let mut tot_q = Decimal::ZERO;
    let mut tot_a = Decimal::ZERO;

    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO store_requisitions (id, req_no, store_id, req_date, expected_date, status, applicant_name, remark)
           VALUES ($1,$2,$3,$4,$5,'DRAFT',$6,$7)"#,
    )
    .bind(id).bind(&no).bind(req.store_id).bind(rdate).bind(req.expected_date)
    .bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;

    for it in &req.items {
        if it.req_qty <= Decimal::ZERO {
            return Err(ApiError::BadRequest("请货数量必须大于 0".to_string()));
        }
        let price = it.unit_price.unwrap_or(Decimal::ZERO);
        let amt = (it.req_qty * price).round_dp(2);
        tot_q += it.req_qty;
        tot_a += amt;
        sqlx::query(
            r#"INSERT INTO store_requisition_items (id, req_id, product_id, req_qty, approved_qty, unit_price, line_amount, remark)
               VALUES ($1,$2,$3,$4,$4,$5,$6,$7)"#,
        )
        .bind(Uuid::new_v4()).bind(id).bind(it.product_id).bind(it.req_qty)
        .bind(price).bind(amt).bind(it.remark.as_deref())
        .execute(&mut *tx).await?;
    }
    sqlx::query("UPDATE store_requisitions SET total_qty=$1, total_amount=$2 WHERE id=$3")
        .bind(tot_q).bind(tot_a).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "req_no": no, "message": format!("门店请货单 {} 已创建", no) })))
}

pub async fn push_allocation_from_req(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(req_id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "sales:outbound:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let r: Option<(String, Uuid, String, Decimal, Decimal)> = sqlx::query_as(
        "SELECT req_no, store_id, status, total_qty, total_amount FROM store_requisitions WHERE id=$1 FOR UPDATE",
    )
    .bind(req_id).fetch_optional(&mut *tx).await?;
    let (req_no, store_id, status, tot_q, tot_a) =
        r.ok_or_else(|| ApiError::NotFound("门店请货单不存在".to_string()))?;
    if status == "ALLOCATED" || status == "CLOSED" || status == "VOIDED" {
        return Err(ApiError::Conflict(format!("请货单 {} 当前状态为 {}，不能重复下推", req_no, status)));
    }
    let items: Vec<(Uuid, Decimal, Decimal, Decimal)> = sqlx::query_as(
        "SELECT product_id, approved_qty, unit_price, line_amount FROM store_requisition_items WHERE req_id=$1",
    )
    .bind(req_id).fetch_all(&mut *tx).await?;

    let alloc_no = state.redis.next_doc_no(actor.account_set, "LSPH").await?;
    let alloc_id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO store_allocations (id, alloc_no, req_id, store_id, status, total_qty, total_amount, operator_name, remark)
           VALUES ($1,$2,$3,$4,'PENDING',$5,$6,$7,$8)"#,
    )
    .bind(alloc_id).bind(&alloc_no).bind(req_id).bind(store_id)
    .bind(tot_q).bind(tot_a).bind(&actor.real_name)
    .bind(format!("由请货单 {} 下推", req_no))
    .execute(&mut *tx).await?;

    for (pid, qty, price, amt) in items {
        sqlx::query(
            r#"INSERT INTO store_allocation_items (id, alloc_id, product_id, qty, unit_price, line_amount)
               VALUES ($1,$2,$3,$4,$5,$6)"#,
        )
        .bind(Uuid::new_v4()).bind(alloc_id).bind(pid).bind(qty).bind(price).bind(amt)
        .execute(&mut *tx).await?;
    }
    sqlx::query("UPDATE store_requisitions SET status='ALLOCATED' WHERE id=$1")
        .bind(req_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": alloc_id, "alloc_no": alloc_no, "message": format!("已由请货单 {} 下推配货单 {}", req_no, alloc_no) })))
}

// =============================================================================
// 3. 总部配货单 (LSPH) & 门店发货单 (LSFH — 原子扣减总部库存 + 过期 422 硬拦截)
// =============================================================================

#[derive(Debug, FromRow, Serialize)]
struct AllocRow {
    id: Uuid,
    alloc_no: String,
    req_id: Option<Uuid>,
    store_id: Uuid,
    store_name: String,
    alloc_date: NaiveDate,
    status: String,
    total_qty: Decimal,
    total_amount: Decimal,
    operator_name: String,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow, Serialize)]
struct AllocItemRow {
    id: Uuid,
    product_id: Uuid,
    product_name: String,
    batch_id: Option<Uuid>,
    batch_no: Option<String>,
    qty: Decimal,
    unit_price: Decimal,
    line_amount: Decimal,
}

pub async fn list_allocations(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "warehouse:inventory:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let headers: Vec<AllocRow> = sqlx::query_as(
        r#"SELECT a.id, a.alloc_no, a.req_id, a.store_id, s.store_name, a.alloc_date,
                  a.status, a.total_qty, a.total_amount, a.operator_name, a.remark, a.created_at
           FROM store_allocations a JOIN retail_stores s ON s.id = a.store_id
           ORDER BY a.created_at DESC"#,
    )
    .fetch_all(pool).await?;
    let mut out = Vec::with_capacity(headers.len());
    for h in headers {
        let items: Vec<AllocItemRow> = sqlx::query_as(
            r#"SELECT i.id, i.product_id, p.name AS product_name, i.batch_id, i.batch_no,
                      i.qty, i.unit_price, i.line_amount
               FROM store_allocation_items i JOIN products p ON p.id = i.product_id
               WHERE i.alloc_id = $1"#,
        )
        .bind(h.id).fetch_all(pool).await?;
        let mut v = serde_json::to_value(&h).unwrap_or(json!({}));
        if let Some(obj) = v.as_object_mut() { obj.insert("items".into(), json!(items)); }
        out.push(v);
    }
    Ok(Json(out))
}

#[derive(Debug, Deserialize)]
pub struct DispatchItemInput {
    pub batch_id: Uuid,
    pub qty: Decimal,
    pub unit_price: Option<Decimal>,
}

#[derive(Debug, Deserialize)]
pub struct CreateDispatchReq {
    pub alloc_id: Option<Uuid>,
    pub store_id: Uuid,
    pub warehouse_id: Option<Uuid>,
    pub carrier_name: Option<String>,
    pub waybill_no: Option<String>,
    pub depart_temp_c: Option<Decimal>,
    pub remark: Option<String>,
    pub items: Vec<DispatchItemInput>,
}

#[derive(Debug, FromRow, Serialize)]
struct DispatchRow {
    id: Uuid,
    dispatch_no: String,
    alloc_id: Option<Uuid>,
    store_id: Uuid,
    store_name: String,
    dispatch_date: NaiveDate,
    carrier_name: Option<String>,
    waybill_no: Option<String>,
    depart_temp_c: Option<Decimal>,
    status: String,
    total_qty: Decimal,
    total_amount: Decimal,
    dispatcher_name: String,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow, Serialize)]
struct DispatchItemRow {
    id: Uuid,
    product_id: Uuid,
    product_name: String,
    batch_id: Uuid,
    batch_no: String,
    expiry_date: NaiveDate,
    sterilization_batch: Option<String>,
    qty: Decimal,
    unit_cost: Decimal,
    unit_price: Decimal,
    line_amount: Decimal,
}

pub async fn list_dispatches(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "warehouse:inventory:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let headers: Vec<DispatchRow> = sqlx::query_as(
        r#"SELECT d.id, d.dispatch_no, d.alloc_id, d.store_id, s.store_name, d.dispatch_date,
                  d.carrier_name, d.waybill_no, d.depart_temp_c, d.status,
                  d.total_qty, d.total_amount, d.dispatcher_name, d.remark, d.created_at
           FROM store_dispatches d JOIN retail_stores s ON s.id = d.store_id
           ORDER BY d.created_at DESC"#,
    )
    .fetch_all(pool).await?;
    let mut out = Vec::with_capacity(headers.len());
    for h in headers {
        let items: Vec<DispatchItemRow> = sqlx::query_as(
            r#"SELECT i.id, i.product_id, p.name AS product_name, i.batch_id, i.batch_no,
                      i.expiry_date, i.sterilization_batch, i.qty, i.unit_cost, i.unit_price, i.line_amount
               FROM store_dispatch_items i JOIN products p ON p.id = i.product_id
               WHERE i.dispatch_id = $1"#,
        )
        .bind(h.id).fetch_all(pool).await?;
        let mut v = serde_json::to_value(&h).unwrap_or(json!({}));
        if let Some(obj) = v.as_object_mut() { obj.insert("items".into(), json!(items)); }
        out.push(v);
    }
    Ok(Json(out))
}

pub async fn create_dispatch(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateDispatchReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:outbound:manage", "warehouse:transfer:manage"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("发货明细不能为空".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "LSFH").await?;
    let id = Uuid::new_v4();
    let today = Local::now().date_naive();

    let mut tx = actor.pool(&state).begin().await?;
    let (near_days, block_expired) = get_expiry_settings_tx(&mut tx).await?;
    let mut tot_q = Decimal::ZERO;
    let mut tot_a = Decimal::ZERO;

    sqlx::query(
        r#"INSERT INTO store_dispatches
            (id, dispatch_no, alloc_id, store_id, warehouse_id, dispatch_date, carrier_name, waybill_no, depart_temp_c, status, dispatcher_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,'IN_TRANSIT',$10,$11)"#,
    )
    .bind(id).bind(&no).bind(req.alloc_id).bind(req.store_id).bind(req.warehouse_id)
    .bind(today).bind(req.carrier_name.as_deref()).bind(req.waybill_no.as_deref())
    .bind(req.depart_temp_c).bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;

    for it in &req.items {
        let meta: Option<(String, NaiveDate, String, Option<String>)> = sqlx::query_as(
            "SELECT batch_no, expiry_date, status, sterilization_batch FROM inventory_batches WHERE id=$1",
        )
        .bind(it.batch_id).fetch_optional(&mut *tx).await?;
        let (bno, exp, bstatus, steril) =
            meta.ok_or_else(|| ApiError::NotFound("发货批次不存在".to_string()))?;

        // 严格执行过期批次 HTTP 422 硬拦截
        let _warn = validate_outbound_batch(today, &bno, exp, near_days, block_expired, &bstatus)?;

        let (_, _, pid, bno2, ucost, _) = stock_out_tx(
            &mut tx, &actor, it.batch_id, it.qty, "STORE_DISPATCH", &no, Some(id), Some("门店配送发货"),
        ).await?;
        let uprice = it.unit_price.unwrap_or(ucost);
        let amt = (it.qty * uprice).round_dp(2);
        tot_q += it.qty;
        tot_a += amt;

        sqlx::query(
            r#"INSERT INTO store_dispatch_items
                (id, dispatch_id, product_id, batch_id, batch_no, expiry_date, sterilization_batch, qty, unit_cost, unit_price, line_amount)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)"#,
        )
        .bind(Uuid::new_v4()).bind(id).bind(pid).bind(it.batch_id).bind(&bno2).bind(exp)
        .bind(steril.as_deref()).bind(it.qty).bind(ucost).bind(uprice).bind(amt)
        .execute(&mut *tx).await?;
    }

    sqlx::query("UPDATE store_dispatches SET total_qty=$1, total_amount=$2 WHERE id=$3")
        .bind(tot_q).bind(tot_a).bind(id).execute(&mut *tx).await?;
    if let Some(aid) = req.alloc_id {
        sqlx::query("UPDATE store_allocations SET status='DISPATCHED' WHERE id=$1").bind(aid).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "dispatch_no": no, "message": format!("门店发货单 {} 已过账扣减总部库存", no) })))
}

// =============================================================================
// 4. 门店收货单 (LSSH — 签收发货单并累加门店库存 store_inventory)
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct ReceiptLineInput {
    pub dispatch_item_id: Option<Uuid>,
    pub product_id: Uuid,
    pub batch_no: String,
    pub expiry_date: Option<NaiveDate>,
    pub shipped_qty: Decimal,
    pub received_qty: Decimal,
    pub unit_cost: Option<Decimal>,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateStoreReceiptReq {
    pub dispatch_id: Uuid,
    pub arrival_temp_c: Option<Decimal>,
    pub temp_ok: Option<bool>,
    pub package_ok: Option<bool>,
    pub remark: Option<String>,
    pub items: Option<Vec<ReceiptLineInput>>,
}

#[derive(Debug, FromRow, Serialize)]
struct StoreReceiptRow {
    id: Uuid,
    receipt_no: String,
    dispatch_id: Uuid,
    dispatch_no: String,
    store_id: Uuid,
    store_name: String,
    receipt_date: NaiveDate,
    arrival_temp_c: Option<Decimal>,
    temp_ok: bool,
    package_ok: bool,
    total_received: Decimal,
    total_diff: Decimal,
    receiver_name: String,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_store_receipts(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "warehouse:inventory:view", "dashboard:view"])?;
    let rows: Vec<StoreReceiptRow> = sqlx::query_as(
        r#"SELECT r.id, r.receipt_no, r.dispatch_id, d.dispatch_no, r.store_id, s.store_name,
                  r.receipt_date, r.arrival_temp_c, r.temp_ok, r.package_ok,
                  r.total_received, r.total_diff, r.receiver_name, r.remark, r.created_at
           FROM store_receipts r
           JOIN store_dispatches d ON d.id = r.dispatch_id
           JOIN retail_stores s ON s.id = r.store_id
           ORDER BY r.created_at DESC"#,
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

pub async fn create_store_receipt(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateStoreReceiptReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:outbound:manage", "warehouse:transfer:manage", "sales:order:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "LSSH").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;

    let disp: Option<(String, Uuid, String)> = sqlx::query_as(
        "SELECT dispatch_no, store_id, status FROM store_dispatches WHERE id=$1 FOR UPDATE",
    )
    .bind(req.dispatch_id).fetch_optional(&mut *tx).await?;
    let (dno, store_id, dstatus) =
        disp.ok_or_else(|| ApiError::NotFound("关联发货单不存在".to_string()))?;
    if dstatus == "RECEIVED" {
        return Err(ApiError::Conflict(format!("发货单 {} 已签收，请勿重复收货", dno)));
    }

    sqlx::query(
        r#"INSERT INTO store_receipts
            (id, receipt_no, dispatch_id, store_id, arrival_temp_c, temp_ok, package_ok, receiver_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)"#,
    )
    .bind(id).bind(&no).bind(req.dispatch_id).bind(store_id)
    .bind(req.arrival_temp_c).bind(req.temp_ok.unwrap_or(true)).bind(req.package_ok.unwrap_or(true))
    .bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;

    let lines: Vec<ReceiptLineInput> = match req.items {
        Some(list) if !list.is_empty() => list,
        _ => {
            let ditems: Vec<(Uuid, Uuid, String, NaiveDate, Decimal, Decimal)> = sqlx::query_as(
                "SELECT id, product_id, batch_no, expiry_date, qty, unit_cost FROM store_dispatch_items WHERE dispatch_id=$1",
            )
            .bind(req.dispatch_id).fetch_all(&mut *tx).await?;
            ditems.into_iter().map(|(di_id, pid, bno, exp, qty, ucost)| ReceiptLineInput {
                dispatch_item_id: Some(di_id),
                product_id: pid,
                batch_no: bno,
                expiry_date: Some(exp),
                shipped_qty: qty,
                received_qty: qty,
                unit_cost: Some(ucost),
                remark: None,
            }).collect()
        }
    };

    let mut tot_rec = Decimal::ZERO;
    let mut tot_diff = Decimal::ZERO;
    for ln in &lines {
        let diff = ln.received_qty - ln.shipped_qty;
        tot_rec += ln.received_qty;
        tot_diff += diff;
        let ucost = ln.unit_cost.unwrap_or(Decimal::ZERO);
        sqlx::query(
            r#"INSERT INTO store_receipt_items
                (id, receipt_id, dispatch_item_id, product_id, batch_no, expiry_date, shipped_qty, received_qty, diff_qty, unit_cost, remark)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)"#,
        )
        .bind(Uuid::new_v4()).bind(id).bind(ln.dispatch_item_id).bind(ln.product_id)
        .bind(&ln.batch_no).bind(ln.expiry_date).bind(ln.shipped_qty).bind(ln.received_qty)
        .bind(diff).bind(ucost).bind(ln.remark.as_deref())
        .execute(&mut *tx).await?;

        if ln.received_qty > Decimal::ZERO {
            sqlx::query(
                r#"INSERT INTO store_inventory (id, store_id, product_id, batch_no, expiry_date, qty_on_hand, unit_cost, updated_at)
                   VALUES ($1,$2,$3,$4,$5,$6,$7,NOW())
                   ON CONFLICT (store_id, product_id, batch_no)
                   DO UPDATE SET qty_on_hand = store_inventory.qty_on_hand + EXCLUDED.qty_on_hand,
                                 expiry_date = COALESCE(EXCLUDED.expiry_date, store_inventory.expiry_date),
                                 updated_at = NOW()"#,
            )
            .bind(Uuid::new_v4()).bind(store_id).bind(ln.product_id).bind(&ln.batch_no)
            .bind(ln.expiry_date).bind(ln.received_qty).bind(ucost)
            .execute(&mut *tx).await?;
        }
    }

    sqlx::query("UPDATE store_receipts SET total_received=$1, total_diff=$2 WHERE id=$3")
        .bind(tot_rec).bind(tot_diff).bind(id).execute(&mut *tx).await?;
    sqlx::query("UPDATE store_dispatches SET status='RECEIVED' WHERE id=$1")
        .bind(req.dispatch_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "receipt_no": no, "total_received": tot_rec, "total_diff": tot_diff, "message": format!("门店收货单 {} 签收成功，门店库存已入账", no) })))
}

// =============================================================================
// 5. 门店退货申请 (LSTH — 确认后扣门店库存并回入总部库存)
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct StoreReturnItemInput {
    pub product_id: Uuid,
    pub batch_no: String,
    pub expiry_date: NaiveDate,
    pub qty: Decimal,
    pub unit_cost: Option<Decimal>,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateStoreReturnReq {
    pub store_id: Uuid,
    pub warehouse_id: Option<Uuid>,
    pub reason: String,
    pub remark: Option<String>,
    pub items: Vec<StoreReturnItemInput>,
}

#[derive(Debug, FromRow, Serialize)]
struct StoreReturnRow {
    id: Uuid,
    return_no: String,
    store_id: Uuid,
    store_name: String,
    return_date: NaiveDate,
    reason: String,
    status: String,
    total_qty: Decimal,
    total_amount: Decimal,
    applicant_name: String,
    approver_name: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_store_returns(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "warehouse:inventory:view", "dashboard:view"])?;
    let rows: Vec<StoreReturnRow> = sqlx::query_as(
        r#"SELECT r.id, r.return_no, r.store_id, s.store_name, r.return_date, r.reason,
                  r.status, r.total_qty, r.total_amount, r.applicant_name, r.approver_name, r.created_at
           FROM store_return_applies r JOIN retail_stores s ON s.id = r.store_id
           ORDER BY r.created_at DESC"#,
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

pub async fn create_store_return(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateStoreReturnReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "quality:return:manage", "warehouse:transfer:manage"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("退货明细不能为空".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "LSTH").await?;
    let id = Uuid::new_v4();
    let mut tot_q = Decimal::ZERO;
    let mut tot_a = Decimal::ZERO;
    let mut tx = actor.pool(&state).begin().await?;

    sqlx::query(
        r#"INSERT INTO store_return_applies (id, return_no, store_id, warehouse_id, reason, status, applicant_name, remark)
           VALUES ($1,$2,$3,$4,$5,'PENDING',$6,$7)"#,
    )
    .bind(id).bind(&no).bind(req.store_id).bind(req.warehouse_id)
    .bind(&req.reason).bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;

    for it in &req.items {
        let ucost = it.unit_cost.unwrap_or(Decimal::ZERO);
        tot_q += it.qty;
        tot_a += (it.qty * ucost).round_dp(2);
        sqlx::query(
            r#"INSERT INTO store_return_apply_items (id, return_id, product_id, batch_no, expiry_date, qty, unit_cost, reason)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8)"#,
        )
        .bind(Uuid::new_v4()).bind(id).bind(it.product_id).bind(&it.batch_no)
        .bind(it.expiry_date).bind(it.qty).bind(ucost).bind(it.reason.as_deref())
        .execute(&mut *tx).await?;
    }
    sqlx::query("UPDATE store_return_applies SET total_qty=$1, total_amount=$2 WHERE id=$3")
        .bind(tot_q).bind(tot_a).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "return_no": no, "message": format!("门店退货申请 {} 已提交", no) })))
}

pub async fn confirm_store_return(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:return:manage", "warehouse:transfer:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let r: Option<(String, Uuid, String)> = sqlx::query_as(
        "SELECT return_no, store_id, status FROM store_return_applies WHERE id=$1 FOR UPDATE",
    )
    .bind(id).fetch_optional(&mut *tx).await?;
    let (rno, store_id, status) =
        r.ok_or_else(|| ApiError::NotFound("门店退货申请不存在".to_string()))?;
    if status == "POSTED" {
        return Err(ApiError::Conflict("该退货单已入库，请勿重复确认".to_string()));
    }

    let (wh_id, zone_id) = find_zone_by_type_tx(&mut tx, "QUALIFIED").await?;
    let items: Vec<(Uuid, String, NaiveDate, Decimal, Decimal)> = sqlx::query_as(
        "SELECT product_id, batch_no, expiry_date, qty, unit_cost FROM store_return_apply_items WHERE return_id=$1",
    )
    .bind(id).fetch_all(&mut *tx).await?;

    for (pid, bno, exp, qty, ucost) in items {
        let sinv: Option<(Uuid, Decimal)> = sqlx::query_as(
            "SELECT id, qty_on_hand FROM store_inventory WHERE store_id=$1 AND product_id=$2 AND batch_no=$3 FOR UPDATE",
        )
        .bind(store_id).bind(pid).bind(&bno).fetch_optional(&mut *tx).await?;
        let (sid, sqty) = sinv.ok_or_else(|| {
            ApiError::unprocessable(format!("门店库存不足：未找到批次 {}", bno), None)
        })?;
        if qty > sqty {
            return Err(ApiError::unprocessable(
                format!("门店批次 {} 当前库存 {}，退货 {}", bno, sqty, qty), None,
            ));
        }
        sqlx::query("UPDATE store_inventory SET qty_on_hand = qty_on_hand - $1, updated_at=NOW() WHERE id=$2")
            .bind(qty).bind(sid).execute(&mut *tx).await?;

        stock_in_tx(
            &mut tx, &actor, wh_id, zone_id, pid, None, &bno, "", None, None,
            None, exp, ucost, qty, "NORMAL", None, "STORE_RETURN", &rno, Some(id), Some("门店退货回入总部"),
        ).await?;
    }

    sqlx::query("UPDATE store_return_applies SET status='POSTED', approver_name=$1, approved_at=NOW() WHERE id=$2")
        .bind(&actor.real_name).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "return_no": rno, "status": "POSTED", "message": format!("门店退货 {} 已扣减门店库存并回入总部合格品区", rno) })))
}

// =============================================================================
// 6. 门店铺货单 (MDPH)
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct DistItemInput {
    pub store_id: Uuid,
    pub product_id: Uuid,
    pub batch_id: Option<Uuid>,
    pub batch_no: Option<String>,
    pub qty: Decimal,
    pub unit_price: Option<Decimal>,
}

#[derive(Debug, Deserialize)]
pub struct CreateDistributionReq {
    pub title: String,
    pub remark: Option<String>,
    pub items: Vec<DistItemInput>,
}

#[derive(Debug, FromRow, Serialize)]
struct DistRow {
    id: Uuid,
    dist_no: String,
    dist_date: NaiveDate,
    title: String,
    status: String,
    store_count: i32,
    total_qty: Decimal,
    operator_name: String,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_distributions(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "warehouse:inventory:view", "dashboard:view"])?;
    let rows: Vec<DistRow> = sqlx::query_as(
        "SELECT id, dist_no, dist_date, title, status, store_count, total_qty, operator_name, remark, created_at FROM store_initial_distributions ORDER BY created_at DESC",
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

pub async fn create_distribution(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateDistributionReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "sales:outbound:manage"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("铺货明细不能为空".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "MDPH").await?;
    let id = Uuid::new_v4();
    let mut stores = std::collections::HashSet::new();
    let mut tot_q = Decimal::ZERO;
    let mut tx = actor.pool(&state).begin().await?;

    sqlx::query(
        "INSERT INTO store_initial_distributions (id, dist_no, title, status, operator_name, remark) VALUES ($1,$2,$3,'POSTED',$4,$5)",
    )
    .bind(id).bind(&no).bind(&req.title).bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;

    for it in &req.items {
        stores.insert(it.store_id);
        tot_q += it.qty;
        let bno = it.batch_no.clone().unwrap_or_else(|| format!("PH-{}", no));
        let uprice = it.unit_price.unwrap_or(Decimal::ZERO);
        let amt = (it.qty * uprice).round_dp(2);

        if let Some(bid) = it.batch_id {
            let meta: Option<(String, NaiveDate, String)> = sqlx::query_as(
                "SELECT batch_no, expiry_date, status FROM inventory_batches WHERE id=$1",
            ).bind(bid).fetch_optional(&mut *tx).await?;
            let (real_bno, exp, bstatus) = meta.ok_or_else(|| ApiError::NotFound("铺货批次不存在".to_string()))?;
            let (near_days, block_exp) = get_expiry_settings_tx(&mut tx).await?;
            let _w = validate_outbound_batch(Local::now().date_naive(), &real_bno, exp, near_days, block_exp, &bstatus)?;
            let (_, _, _, _, ucost, _) = stock_out_tx(&mut tx, &actor, bid, it.qty, "STORE_DIST", &no, Some(id), Some("门店铺货")).await?;
            sqlx::query(
                r#"INSERT INTO store_inventory (id, store_id, product_id, batch_no, expiry_date, qty_on_hand, unit_cost, updated_at)
                   VALUES ($1,$2,$3,$4,$5,$6,$7,NOW())
                   ON CONFLICT (store_id, product_id, batch_no)
                   DO UPDATE SET qty_on_hand = store_inventory.qty_on_hand + EXCLUDED.qty_on_hand, updated_at=NOW()"#,
            )
            .bind(Uuid::new_v4()).bind(it.store_id).bind(it.product_id).bind(&real_bno).bind(exp).bind(it.qty).bind(ucost)
            .execute(&mut *tx).await?;
            sqlx::query(
                "INSERT INTO store_initial_distribution_items (id, dist_id, store_id, product_id, batch_id, batch_no, qty, unit_price, line_amount) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
            )
            .bind(Uuid::new_v4()).bind(id).bind(it.store_id).bind(it.product_id).bind(bid).bind(&real_bno).bind(it.qty).bind(uprice).bind(amt)
            .execute(&mut *tx).await?;
        } else {
            sqlx::query(
                r#"INSERT INTO store_inventory (id, store_id, product_id, batch_no, qty_on_hand, unit_cost, updated_at)
                   VALUES ($1,$2,$3,$4,$5,$6,NOW())
                   ON CONFLICT (store_id, product_id, batch_no)
                   DO UPDATE SET qty_on_hand = store_inventory.qty_on_hand + EXCLUDED.qty_on_hand, updated_at=NOW()"#,
            )
            .bind(Uuid::new_v4()).bind(it.store_id).bind(it.product_id).bind(&bno).bind(it.qty).bind(uprice)
            .execute(&mut *tx).await?;
            sqlx::query(
                "INSERT INTO store_initial_distribution_items (id, dist_id, store_id, product_id, batch_no, qty, unit_price, line_amount) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
            )
            .bind(Uuid::new_v4()).bind(id).bind(it.store_id).bind(it.product_id).bind(&bno).bind(it.qty).bind(uprice).bind(amt)
            .execute(&mut *tx).await?;
        }
    }

    sqlx::query("UPDATE store_initial_distributions SET store_count=$1, total_qty=$2 WHERE id=$3")
        .bind(stores.len() as i32).bind(tot_q).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "dist_no": no, "store_count": stores.len(), "message": format!("门店铺货单 {} 已完成 {} 家门店铺货", no, stores.len()) })))
}

// =============================================================================
// 7. 门店价格 (MDJG) & 门店调价单 (MDTJ — 自动刷新门店执行价)
// =============================================================================

#[derive(Debug, FromRow, Serialize)]
struct StorePriceRow {
    id: Uuid,
    store_id: Uuid,
    store_name: String,
    product_id: Uuid,
    product_code: String,
    product_name: String,
    retail_price: Decimal,
    member_price: Decimal,
    min_price: Decimal,
    updated_at: DateTime<Utc>,
}

pub async fn list_store_prices(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<StoreFilterQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:price:view", "sales:order:view", "dashboard:view"])?;
    let rows: Vec<StorePriceRow> = sqlx::query_as(
        r#"SELECT sp.id, sp.store_id, s.store_name, sp.product_id, p.code AS product_code, p.name AS product_name,
                  sp.retail_price, sp.member_price, sp.min_price, sp.updated_at
           FROM store_prices sp
           JOIN retail_stores s ON s.id = sp.store_id
           JOIN products p ON p.id = sp.product_id
           WHERE ($1::UUID IS NULL OR sp.store_id = $1)
           ORDER BY s.store_code, p.code"#,
    )
    .bind(q.store_id).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, Deserialize)]
pub struct StorePriceAdjReq {
    pub store_id: Uuid,
    pub product_id: Uuid,
    pub new_retail_price: Decimal,
    pub new_member_price: Option<Decimal>,
    pub new_min_price: Option<Decimal>,
    pub effective_date: Option<NaiveDate>,
    pub reason: String,
}

#[derive(Debug, FromRow, Serialize)]
struct StorePriceAdjRow {
    id: Uuid,
    adj_no: String,
    store_id: Uuid,
    store_name: String,
    product_id: Uuid,
    product_name: String,
    old_retail_price: Decimal,
    new_retail_price: Decimal,
    old_member_price: Decimal,
    new_member_price: Decimal,
    new_min_price: Decimal,
    effective_date: NaiveDate,
    reason: String,
    operator_name: String,
    created_at: DateTime<Utc>,
}

pub async fn list_store_price_adjs(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:price:view", "sales:order:view", "dashboard:view"])?;
    let rows: Vec<StorePriceAdjRow> = sqlx::query_as(
        r#"SELECT a.id, a.adj_no, a.store_id, s.store_name, a.product_id, p.name AS product_name,
                  a.old_retail_price, a.new_retail_price, a.old_member_price, a.new_member_price,
                  a.new_min_price, a.effective_date, a.reason, a.operator_name, a.created_at
           FROM store_price_adjustments a
           JOIN retail_stores s ON s.id = a.store_id
           JOIN products p ON p.id = a.product_id
           ORDER BY a.created_at DESC"#,
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

pub async fn create_store_price_adj(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<StorePriceAdjReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "sales:price:view", "system:setting:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "MDTJ").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;

    let old: Option<(Decimal, Decimal)> = sqlx::query_as(
        "SELECT retail_price, member_price FROM store_prices WHERE store_id=$1 AND product_id=$2",
    )
    .bind(req.store_id).bind(req.product_id).fetch_optional(&mut *tx).await?;
    let (old_r, old_m) = old.unwrap_or((Decimal::ZERO, Decimal::ZERO));
    let new_m = req.new_member_price.unwrap_or(req.new_retail_price);
    let new_min = req.new_min_price.unwrap_or(Decimal::ZERO);

    sqlx::query(
        r#"INSERT INTO store_price_adjustments
            (id, adj_no, store_id, product_id, old_retail_price, new_retail_price, old_member_price, new_member_price, new_min_price, effective_date, reason, operator_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)"#,
    )
    .bind(id).bind(&no).bind(req.store_id).bind(req.product_id)
    .bind(old_r).bind(req.new_retail_price).bind(old_m).bind(new_m).bind(new_min)
    .bind(req.effective_date.unwrap_or_else(|| Local::now().date_naive()))
    .bind(&req.reason).bind(&actor.real_name)
    .execute(&mut *tx).await?;

    sqlx::query(
        r#"INSERT INTO store_prices (id, store_id, product_id, retail_price, member_price, min_price, updated_at)
           VALUES ($1,$2,$3,$4,$5,$6,NOW())
           ON CONFLICT (store_id, product_id)
           DO UPDATE SET retail_price=EXCLUDED.retail_price, member_price=EXCLUDED.member_price,
                         min_price=EXCLUDED.min_price, updated_at=NOW()"#,
    )
    .bind(Uuid::new_v4()).bind(req.store_id).bind(req.product_id)
    .bind(req.new_retail_price).bind(new_m).bind(new_min)
    .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "adj_no": no, "message": format!("门店调价单 {} 已生效，执行价已刷新", no) })))
}

// =============================================================================
// 8. 门店缴款单 (MDJK) & 缴款调整 (JKHD)
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct CreateRemittanceReq {
    pub store_id: Uuid,
    pub remit_date: Option<NaiveDate>,
    pub pay_method: Option<String>,
    pub amount: Decimal,
    pub fee_amount: Option<Decimal>,
    pub bank_ref_no: Option<String>,
    pub remark: Option<String>,
}

#[derive(Debug, FromRow, Serialize)]
struct RemitRow {
    id: Uuid,
    remit_no: String,
    store_id: Uuid,
    store_name: String,
    remit_date: NaiveDate,
    pay_method: String,
    amount: Decimal,
    fee_amount: Decimal,
    net_amount: Decimal,
    adjusted_amount: Decimal,
    final_amount: Decimal,
    bank_ref_no: Option<String>,
    reconcile_status: String,
    operator_name: String,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_remittances(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["finance:receivable:view", "sales:order:view", "dashboard:view"])?;
    let rows: Vec<RemitRow> = sqlx::query_as(
        r#"SELECT m.id, m.remit_no, m.store_id, s.store_name, m.remit_date, m.pay_method,
                  m.amount, m.fee_amount, m.net_amount, m.adjusted_amount, m.final_amount,
                  m.bank_ref_no, m.reconcile_status, m.operator_name, m.remark, m.created_at
           FROM store_remittances m JOIN retail_stores s ON s.id = m.store_id
           ORDER BY m.created_at DESC"#,
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

pub async fn create_remittance(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateRemittanceReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:receivable:manage", "sales:order:manage"])?;
    let fee = req.fee_amount.unwrap_or(Decimal::ZERO);
    let net = req.amount - fee;
    let no = state.redis.next_doc_no(actor.account_set, "MDJK").await?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO store_remittances
            (id, remit_no, store_id, remit_date, pay_method, amount, fee_amount, net_amount, adjusted_amount, final_amount, bank_ref_no, reconcile_status, operator_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,0,$8,$9,'PENDING',$10,$11)"#,
    )
    .bind(id).bind(&no).bind(req.store_id)
    .bind(req.remit_date.unwrap_or_else(|| Local::now().date_naive()))
    .bind(req.pay_method.as_deref().unwrap_or("BANK"))
    .bind(req.amount).bind(fee).bind(net)
    .bind(req.bank_ref_no.as_deref()).bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "remit_no": no, "net_amount": net, "message": format!("门店缴款单 {} 已登记", no) })))
}

#[derive(Debug, Deserialize)]
pub struct RemitAdjReq {
    pub remit_id: Uuid,
    pub diff_amount: Decimal,
    pub reason: String,
    pub adj_date: Option<NaiveDate>,
}

pub async fn create_remittance_adj(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<RemitAdjReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:receivable:manage", "sales:order:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "JKHD").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let r: Option<(Uuid, Decimal, Decimal)> = sqlx::query_as(
        "SELECT store_id, net_amount, adjusted_amount FROM store_remittances WHERE id=$1 FOR UPDATE",
    )
    .bind(req.remit_id).fetch_optional(&mut *tx).await?;
    let (store_id, net, old_adj) = r.ok_or_else(|| ApiError::NotFound("原缴款单不存在".to_string()))?;
    let new_adj = old_adj + req.diff_amount;
    let final_amt = net + new_adj;

    sqlx::query(
        r#"INSERT INTO store_remittance_adjustments (id, adj_no, remit_id, store_id, diff_amount, reason, adj_date, operator_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8)"#,
    )
    .bind(id).bind(&no).bind(req.remit_id).bind(store_id).bind(req.diff_amount)
    .bind(&req.reason).bind(req.adj_date.unwrap_or_else(|| Local::now().date_naive()))
    .bind(&actor.real_name).execute(&mut *tx).await?;

    sqlx::query(
        "UPDATE store_remittances SET adjusted_amount=$1, final_amount=$2, reconcile_status='ADJUSTED' WHERE id=$3",
    )
    .bind(new_adj).bind(final_amt).bind(req.remit_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "adj_no": no, "final_amount": final_amt, "message": format!("缴款调整 {} 已生效，实到账 ￥{}", no, final_amt) })))
}
