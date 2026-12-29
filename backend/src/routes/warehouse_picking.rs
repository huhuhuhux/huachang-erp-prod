use axum::{
    extract::{Path, Query, State},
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
use crate::state::AppState;

// ===== 1. 货位档案 (YYYYY) & 货位库存报表 (RptBrowse:20) =====

#[derive(Debug, Deserialize)]
pub struct BinReq {
    pub warehouse_id: Uuid,
    pub zone_id: Uuid,
    pub bin_code: String,
    pub bin_name: String,
    pub aisle: Option<String>,
    pub shelf: Option<String>,
    pub level_no: Option<String>,
    pub max_capacity: Option<Decimal>,
    pub is_active: Option<bool>,
    pub remark: Option<String>,
}

#[derive(Debug, FromRow)]
struct BinRow {
    id: Uuid,
    warehouse_id: Uuid,
    warehouse_name: String,
    zone_id: Uuid,
    zone_name: String,
    zone_type: String,
    bin_code: String,
    bin_name: String,
    aisle: Option<String>,
    shelf: Option<String>,
    level_no: Option<String>,
    max_capacity: Decimal,
    is_active: bool,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_bins(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "mdm:warehouse:view", "dashboard:view"])?;
    let rows: Vec<BinRow> = sqlx::query_as(
        r#"SELECT b.id, b.warehouse_id, w.name AS warehouse_name, b.zone_id, z.name AS zone_name, z.zone_type,
                  b.bin_code, b.bin_name, b.aisle, b.shelf, b.level_no, b.max_capacity, b.is_active, b.remark, b.created_at
           FROM warehouse_bins b
           JOIN warehouses w ON w.id = b.warehouse_id
           JOIN warehouse_zones z ON z.id = b.zone_id
           ORDER BY w.name, z.sort_order, b.bin_code"#,
    )
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| {
                json!({
                    "id": r.id, "warehouse_id": r.warehouse_id, "warehouse_name": r.warehouse_name,
                    "zone_id": r.zone_id, "zone_name": r.zone_name, "zone_type": r.zone_type,
                    "bin_code": r.bin_code, "bin_name": r.bin_name, "aisle": r.aisle, "shelf": r.shelf,
                    "level_no": r.level_no, "max_capacity": r.max_capacity, "is_active": r.is_active,
                    "remark": r.remark, "created_at": r.created_at
                })
            })
            .collect(),
    ))
}

pub async fn create_bin(State(state): State<AppState>, actor: AuthUser, Json(req): Json<BinReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "mdm:warehouse:view", "system:setting:manage"])?;
    let code = req.bin_code.trim();
    let name = req.bin_name.trim();
    if code.is_empty() || name.is_empty() {
        return Err(ApiError::BadRequest("货位编码与货位名称不能为空".to_string()));
    }
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO warehouse_bins (id, warehouse_id, zone_id, bin_code, bin_name, aisle, shelf, level_no, max_capacity, is_active, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)"#,
    )
    .bind(id)
    .bind(req.warehouse_id)
    .bind(req.zone_id)
    .bind(code)
    .bind(name)
    .bind(req.aisle.as_deref())
    .bind(req.shelf.as_deref())
    .bind(req.level_no.as_deref())
    .bind(req.max_capacity.unwrap_or(Decimal::from(9999)))
    .bind(req.is_active.unwrap_or(true))
    .bind(req.remark.as_deref())
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(
        &mut tx, &actor, "CREATE", "warehouse_bin", Some(id.to_string()), None,
        Some(json!({ "bin_code": code, "bin_name": name })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "bin_code": code, "message": "货位档案已创建" })))
}

pub async fn update_bin(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<BinReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "mdm:warehouse:view", "system:setting:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let res = sqlx::query(
        r#"UPDATE warehouse_bins
           SET warehouse_id=$1, zone_id=$2, bin_code=$3, bin_name=$4, aisle=$5, shelf=$6,
               level_no=$7, max_capacity=$8, is_active=$9, remark=$10
           WHERE id=$11"#,
    )
    .bind(req.warehouse_id)
    .bind(req.zone_id)
    .bind(req.bin_code.trim())
    .bind(req.bin_name.trim())
    .bind(req.aisle.as_deref())
    .bind(req.shelf.as_deref())
    .bind(req.level_no.as_deref())
    .bind(req.max_capacity.unwrap_or(Decimal::from(9999)))
    .bind(req.is_active.unwrap_or(true))
    .bind(req.remark.as_deref())
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() == 0 {
        return Err(ApiError::NotFound("货位不存在".to_string()));
    }
    record_user_audit_tx(
        &mut tx, &actor, "UPDATE", "warehouse_bin", Some(id.to_string()), None,
        Some(json!({ "bin_code": req.bin_code.trim(), "bin_name": req.bin_name.trim() })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "货位档案已更新" })))
}

pub async fn delete_bin(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "mdm:warehouse:view", "system:setting:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let has_stock: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM inventory_batches WHERE bin_id=$1 AND qty_on_hand > 0")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if has_stock.0 > 0 {
        return Err(ApiError::unprocessable("该货位仍存在在库批次，无法删除，请先移库或停用", None));
    }
    sqlx::query("DELETE FROM warehouse_bins WHERE id=$1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DELETE", "warehouse_bin", Some(id.to_string()), None, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "货位已删除" })))
}

#[derive(Debug, Deserialize)]
pub struct BinInventoryQuery {
    pub warehouse_id: Option<Uuid>,
    pub bin_code: Option<String>,
}

#[derive(Debug, FromRow)]
struct BinInvRow {
    warehouse_name: String,
    zone_name: String,
    bin_id: Option<Uuid>,
    bin_code: String,
    bin_name: Option<String>,
    product_id: Uuid,
    product_code: String,
    product_name: String,
    batch_id: Uuid,
    batch_no: String,
    expiry_date: NaiveDate,
    qty_on_hand: Decimal,
    qty_reserved: Decimal,
    status: String,
}

pub async fn bin_inventory(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<BinInventoryQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "dashboard:view"])?;
    let bc = q.bin_code.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|s| format!("%{}%", s));
    let rows: Vec<BinInvRow> = sqlx::query_as(
        r#"SELECT w.name AS warehouse_name, z.name AS zone_name,
                  b.bin_id, COALESCE(b.bin_code, wb.bin_code, '未分配货位') AS bin_code, wb.bin_name,
                  b.product_id, p.code AS product_code, p.name AS product_name,
                  b.id AS batch_id, b.batch_no, b.expiry_date, b.qty_on_hand, b.qty_reserved, b.status
           FROM inventory_batches b
           JOIN warehouses w ON w.id = b.warehouse_id
           JOIN warehouse_zones z ON z.id = b.zone_id
           JOIN products p ON p.id = b.product_id
           LEFT JOIN warehouse_bins wb ON wb.id = b.bin_id
           WHERE b.qty_on_hand > 0
             AND ($1::uuid IS NULL OR b.warehouse_id = $1)
             AND ($2::text IS NULL OR COALESCE(b.bin_code, wb.bin_code, '') ILIKE $2)
           ORDER BY COALESCE(b.bin_code, wb.bin_code, 'ZZZ'), b.expiry_date ASC"#,
    )
    .bind(q.warehouse_id)
    .bind(bc)
    .fetch_all(actor.pool(&state))
    .await?;

    Ok(Json(
        rows.into_iter()
            .map(|r| {
                json!({
                    "warehouse_name": r.warehouse_name, "zone_name": r.zone_name,
                    "bin_id": r.bin_id, "bin_code": r.bin_code, "bin_name": r.bin_name,
                    "product_id": r.product_id, "product_code": r.product_code, "product_name": r.product_name,
                    "batch_id": r.batch_id, "batch_no": r.batch_no, "expiry_date": r.expiry_date,
                    "qty_on_hand": r.qty_on_hand, "qty_available": r.qty_on_hand - r.qty_reserved, "status": r.status
                })
            })
            .collect(),
    ))
}

// ===== 2. 拣货参数、禁拣时段、仓库员工签到与物流统计 =====

#[derive(Debug, Deserialize)]
pub struct PickingConfigReq {
    pub enforce_fefo_bin: bool,
    pub max_wave_orders: i32,
    pub allow_over_review: bool,
}

pub async fn get_picking_config(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:inventory:view", "dashboard:view"])?;
    let row: Option<(Uuid, bool, i32, bool, DateTime<Utc>)> = sqlx::query_as(
        "SELECT id, enforce_fefo_bin, max_wave_orders, allow_over_review, updated_at FROM picking_config LIMIT 1",
    )
    .fetch_optional(actor.pool(&state))
    .await?;
    let (id, fefo, max_w, allow_o, ua) = row.unwrap_or((Uuid::nil(), true, 10, false, Utc::now()));
    Ok(Json(json!({
        "id": id, "enforce_fefo_bin": fefo, "max_wave_orders": max_w, "allow_over_review": allow_o, "updated_at": ua
    })))
}

pub async fn update_picking_config(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<PickingConfigReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "system:setting:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO picking_config (id, enforce_fefo_bin, max_wave_orders, allow_over_review, updated_at)
           VALUES ('00000000-0000-4000-8200-000000000001',$1,$2,$3,NOW())
           ON CONFLICT (id) DO UPDATE SET
               enforce_fefo_bin=EXCLUDED.enforce_fefo_bin,
               max_wave_orders=EXCLUDED.max_wave_orders,
               allow_over_review=EXCLUDED.allow_over_review,
               updated_at=NOW()"#,
    )
    .bind(req.enforce_fefo_bin)
    .bind(req.max_wave_orders.max(1))
    .bind(req.allow_over_review)
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(
        &mut tx, &actor, "UPDATE", "picking_config", None, None,
        Some(json!({ "enforce_fefo_bin": req.enforce_fefo_bin, "max_wave_orders": req.max_wave_orders, "allow_over_review": req.allow_over_review })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "拣货参数已保存" })))
}

#[derive(Debug, Deserialize)]
pub struct UnallowedTimeReq {
    pub rule_name: String,
    pub start_time: String,
    pub end_time: String,
    pub weekdays: Option<String>,
    pub reason: Option<String>,
}

pub async fn list_unallowed_times(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, String, String, Option<String>, bool, DateTime<Utc>)> = sqlx::query_as(
        "SELECT id, rule_name, start_time, end_time, weekdays, reason, is_active, created_at FROM picking_unallowed_times ORDER BY created_at DESC",
    )
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(id, rn, st, et, wd, r, act, ca)| {
                json!({ "id": id, "rule_name": rn, "start_time": st, "end_time": et, "weekdays": wd, "reason": r, "is_active": act, "created_at": ca })
            })
            .collect(),
    ))
}

pub async fn create_unallowed_time(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<UnallowedTimeReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "system:setting:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO picking_unallowed_times (id, rule_name, start_time, end_time, weekdays, reason) VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(id)
    .bind(req.rule_name.trim())
    .bind(req.start_time.trim())
    .bind(req.end_time.trim())
    .bind(req.weekdays.as_deref().unwrap_or("1,2,3,4,5,6,7"))
    .bind(req.reason.as_deref())
    .execute(actor.pool(&state))
    .await?;
    Ok(Json(json!({ "id": id, "message": "禁拣时段规则已新增" })))
}

pub async fn delete_unallowed_time(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "system:setting:manage"])?;
    sqlx::query("DELETE FROM picking_unallowed_times WHERE id=$1")
        .bind(id)
        .execute(actor.pool(&state))
        .await?;
    Ok(Json(json!({ "message": "禁拣时段规则已删除" })))
}

#[derive(Debug, Deserialize)]
pub struct CheckinReq {
    pub worker_name: Option<String>,
    pub shift_type: Option<String>,
    pub remark: Option<String>,
}

pub async fn list_checkins(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, Option<Uuid>, String, NaiveDate, String, DateTime<Utc>, Option<DateTime<Utc>>, Option<String>)> =
        sqlx::query_as(
            "SELECT id, worker_id, worker_name, checkin_date, shift_type, clock_in_at, clock_out_at, remark
             FROM warehouse_worker_checkins ORDER BY clock_in_at DESC LIMIT 200",
        )
        .fetch_all(actor.pool(&state))
        .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(id, wid, wn, dt, st, ci, co, rem)| {
                json!({ "id": id, "worker_id": wid, "worker_name": wn, "checkin_date": dt, "shift_type": st, "clock_in_at": ci, "clock_out_at": co, "remark": rem })
            })
            .collect(),
    ))
}

pub async fn create_checkin(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CheckinReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:inventory:view", "warehouse:transfer:manage", "sales:outbound:manage"])?;
    let shift = req.shift_type.as_deref().unwrap_or("DAY");
    if !matches!(shift, "DAY" | "NIGHT" | "OVERTIME") {
        return Err(ApiError::BadRequest("shift_type 仅允许 DAY / NIGHT / OVERTIME".to_string()));
    }
    let id = Uuid::new_v4();
    let wname = req.worker_name.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&actor.real_name);
    sqlx::query(
        "INSERT INTO warehouse_worker_checkins (id, worker_id, worker_name, shift_type, remark) VALUES ($1,$2,$3,$4,$5)",
    )
    .bind(id)
    .bind(actor.user_id)
    .bind(wname)
    .bind(shift)
    .bind(req.remark.as_deref())
    .execute(actor.pool(&state))
    .await?;
    Ok(Json(json!({ "id": id, "worker_name": wname, "message": "仓库员工已签到" })))
}

pub async fn picking_stats(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:inventory:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let pick_total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM picking_orders").fetch_one(pool).await?;
    let pick_pending: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM picking_orders WHERE status IN ('PENDING','PICKING')").fetch_one(pool).await?;
    let pick_picked: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM picking_orders WHERE status='PICKED'").fetch_one(pool).await?;
    let pick_reviewed: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM picking_orders WHERE status IN ('REVIEWED','PACKED')").fetch_one(pool).await?;
    let exc_open: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM review_exceptions WHERE status='OPEN'").fetch_one(pool).await?;
    let exc_resolved: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM review_exceptions WHERE status='RESOLVED'").fetch_one(pool).await?;
    let pack_boxes: (i64,) = sqlx::query_as("SELECT COALESCE(SUM(box_count),0)::bigint FROM shipping_packings").fetch_one(pool).await?;
    let dispatch_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM shipping_dispatches").fetch_one(pool).await?;
    let settled_amt: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(collected_amount),0) FROM shipping_settlements").fetch_one(pool).await?;
    let today_checkins: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM warehouse_worker_checkins WHERE checkin_date = CURRENT_DATE").fetch_one(pool).await?;
    let bin_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM warehouse_bins WHERE is_active=TRUE").fetch_one(pool).await?;

    Ok(Json(json!({
        "picking_total": pick_total.0,
        "picking_pending": pick_pending.0,
        "picking_picked": pick_picked.0,
        "picking_reviewed": pick_reviewed.0,
        "exceptions_open": exc_open.0,
        "exceptions_resolved": exc_resolved.0,
        "packed_boxes": pack_boxes.0,
        "dispatch_count": dispatch_cnt.0,
        "settled_amount": settled_amt.0,
        "today_checkins": today_checkins.0,
        "active_bins": bin_cnt.0
    })))
}

// ===== 3. 拣货单 (JHCK / JHFirstBill / JHFinish / JHFuHe) =====

#[derive(Debug, Deserialize)]
pub struct PickingItemInput {
    pub product_id: Uuid,
    pub batch_id: Option<Uuid>,
    pub batch_no: String,
    pub bin_code: Option<String>,
    pub plan_qty: Decimal,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePickingReq {
    pub sales_order_id: Option<Uuid>,
    pub outbound_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub priority: Option<i32>,
    pub picker_name: Option<String>,
    pub remark: Option<String>,
    pub items: Option<Vec<PickingItemInput>>,
}

#[derive(Debug, FromRow)]
struct PickHeaderRow {
    id: Uuid,
    pick_no: String,
    sales_order_id: Option<Uuid>,
    outbound_id: Option<Uuid>,
    customer_id: Option<Uuid>,
    customer_name: Option<String>,
    priority: i32,
    picker_name: Option<String>,
    reviewer_name: Option<String>,
    status: String,
    started_at: Option<DateTime<Utc>>,
    finished_at: Option<DateTime<Utc>>,
    reviewed_at: Option<DateTime<Utc>>,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct PickItemRow {
    id: Uuid,
    product_id: Uuid,
    product_code: Option<String>,
    product_name: Option<String>,
    batch_id: Option<Uuid>,
    batch_no: String,
    bin_code: Option<String>,
    plan_qty: Decimal,
    picked_qty: Decimal,
    reviewed_qty: Decimal,
    diff_qty: Decimal,
    remark: Option<String>,
}

pub async fn list_picking_orders(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "sales:outbound:manage", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let headers: Vec<PickHeaderRow> = sqlx::query_as(
        r#"SELECT po.id, po.pick_no, po.sales_order_id, po.outbound_id, po.customer_id, c.name AS customer_name,
                  po.priority, po.picker_name, po.reviewer_name, po.status, po.started_at, po.finished_at,
                  po.reviewed_at, po.remark, po.created_at
           FROM picking_orders po
           LEFT JOIN customers c ON c.id = po.customer_id
           ORDER BY po.priority DESC, po.created_at DESC"#,
    )
    .fetch_all(pool)
    .await?;

    let mut out = Vec::new();
    for h in headers {
        let items: Vec<PickItemRow> = sqlx::query_as(
            r#"SELECT i.id, i.product_id, p.code AS product_code, p.name AS product_name, i.batch_id, i.batch_no,
                      i.bin_code, i.plan_qty, i.picked_qty, i.reviewed_qty, i.diff_qty, i.remark
               FROM picking_order_items i
               LEFT JOIN products p ON p.id = i.product_id
               WHERE i.pick_id = $1"#,
        )
        .bind(h.id)
        .fetch_all(pool)
        .await?;
        out.push(json!({
            "id": h.id, "pick_no": h.pick_no, "sales_order_id": h.sales_order_id, "outbound_id": h.outbound_id,
            "customer_id": h.customer_id, "customer_name": h.customer_name, "priority": h.priority,
            "picker_name": h.picker_name, "reviewer_name": h.reviewer_name, "status": h.status,
            "started_at": h.started_at, "finished_at": h.finished_at, "reviewed_at": h.reviewed_at,
            "remark": h.remark, "created_at": h.created_at,
            "items": items.into_iter().map(|i| json!({
                "id": i.id, "product_id": i.product_id, "product_code": i.product_code, "product_name": i.product_name,
                "batch_id": i.batch_id, "batch_no": i.batch_no, "bin_code": i.bin_code, "plan_qty": i.plan_qty,
                "picked_qty": i.picked_qty, "reviewed_qty": i.reviewed_qty, "diff_qty": i.diff_qty, "remark": i.remark
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

pub async fn create_picking_order(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreatePickingReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:outbound:manage", "warehouse:transfer:manage", "warehouse:inventory:view"])?;
    let no = state.redis.next_doc_no(actor.account_set, "JHCK").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;

    let mut customer_id = req.customer_id;
    let mut line_rows: Vec<(Uuid, Option<Uuid>, String, Option<String>, Decimal, Option<String>)> = Vec::new();

    if let Some(oid) = req.outbound_id {
        let ob: Option<(Uuid,)> = sqlx::query_as("SELECT customer_id FROM sales_outbounds WHERE id=$1")
            .bind(oid)
            .fetch_optional(&mut *tx)
            .await?;
        if let Some((cid,)) = ob {
            customer_id = customer_id.or(Some(cid));
        }
        let rows: Vec<(Uuid, Uuid, String, Decimal, Option<String>)> = sqlx::query_as(
            r#"SELECT i.product_id, i.batch_id, i.batch_no, i.qty, b.bin_code
               FROM sales_outbound_items i
               LEFT JOIN inventory_batches b ON b.id = i.batch_id
               WHERE i.outbound_id = $1"#,
        )
        .bind(oid)
        .fetch_all(&mut *tx)
        .await?;
        for (pid, bid, bno, qty, bin) in rows {
            line_rows.push((pid, Some(bid), bno, bin, qty, Some("由出库单下推".to_string())));
        }
    } else if let Some(soid) = req.sales_order_id {
        let so: Option<(Uuid,)> = sqlx::query_as("SELECT customer_id FROM sales_orders WHERE id=$1")
            .bind(soid)
            .fetch_optional(&mut *tx)
            .await?;
        if let Some((cid,)) = so {
            customer_id = customer_id.or(Some(cid));
        }
        let rows: Vec<(Uuid, Decimal)> = sqlx::query_as("SELECT product_id, qty FROM sales_order_items WHERE so_id=$1")
            .bind(soid)
            .fetch_all(&mut *tx)
            .await?;
        for (pid, qty) in rows {
            let fefo: Option<(Uuid, String, Option<String>)> = sqlx::query_as(
                r#"SELECT b.id, b.batch_no, b.bin_code
                   FROM inventory_batches b
                   JOIN warehouse_zones z ON z.id = b.zone_id
                   WHERE b.product_id=$1 AND z.is_sellable=TRUE AND b.status='NORMAL' AND (b.qty_on_hand-b.qty_reserved)>0
                   ORDER BY b.expiry_date ASC LIMIT 1"#,
            )
            .bind(pid)
            .fetch_optional(&mut *tx)
            .await?;
            let (bid, bno, bin) = match fefo {
                Some((id, bn, bc)) => (Some(id), bn, bc),
                None => (None, "待分配".to_string(), None),
            };
            line_rows.push((pid, bid, bno, bin, qty, Some("由销售订单按FEFO建议".to_string())));
        }
    }

    if let Some(items) = req.items {
        for it in items {
            line_rows.push((it.product_id, it.batch_id, it.batch_no, it.bin_code, it.plan_qty, it.remark));
        }
    }

    if line_rows.is_empty() {
        return Err(ApiError::BadRequest("拣货单至少需要一条明细（可手工录入或选择来源销售订单/出库单）".to_string()));
    }

    sqlx::query(
        r#"INSERT INTO picking_orders (id, pick_no, sales_order_id, outbound_id, customer_id, priority, picker_name, status, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,'PENDING',$8)"#,
    )
    .bind(id)
    .bind(&no)
    .bind(req.sales_order_id)
    .bind(req.outbound_id)
    .bind(customer_id)
    .bind(req.priority.unwrap_or(0))
    .bind(req.picker_name.as_deref().unwrap_or(&actor.real_name))
    .bind(req.remark.as_deref())
    .execute(&mut *tx)
    .await?;

    for (pid, bid, bno, bin, qty, rem) in line_rows {
        let resolved_bin = match (bin, bid) {
            (Some(b), _) => Some(b),
            (None, Some(b_id)) => sqlx::query_scalar::<_, Option<String>>("SELECT bin_code FROM inventory_batches WHERE id=$1")
                .bind(b_id)
                .fetch_optional(&mut *tx)
                .await?
                .flatten(),
            (None, None) => None,
        };
        sqlx::query(
            "INSERT INTO picking_order_items (id, pick_id, product_id, batch_id, batch_no, bin_code, plan_qty, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
        )
        .bind(Uuid::new_v4())
        .bind(id)
        .bind(pid)
        .bind(bid)
        .bind(&bno)
        .bind(resolved_bin.as_deref())
        .bind(qty)
        .bind(rem.as_deref())
        .execute(&mut *tx)
        .await?;
    }

    record_user_audit_tx(
        &mut tx, &actor, "CREATE", "picking_order", Some(id.to_string()), None,
        Some(json!({ "pick_no": no })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "pick_no": no, "message": "拣货单已生成" })))
}

#[derive(Debug, Deserialize)]
pub struct PrioritizeReq {
    pub priority: Option<i32>,
}

pub async fn prioritize_picking_order(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    body: Option<Json<PrioritizeReq>>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:outbound:manage", "warehouse:transfer:manage", "warehouse:inventory:view"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let new_prio = match body.and_then(|b| b.priority) {
        Some(p) => p,
        None => {
            let max_p: (i32,) = sqlx::query_as("SELECT COALESCE(MAX(priority), 0) FROM picking_orders")
                .fetch_one(&mut *tx)
                .await?;
            max_p.0 + 10
        }
    };
    let res = sqlx::query("UPDATE picking_orders SET priority=$1 WHERE id=$2")
        .bind(new_prio)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if res.rows_affected() == 0 {
        return Err(ApiError::NotFound("拣货单不存在".to_string()));
    }
    record_user_audit_tx(
        &mut tx, &actor, "PRIORITIZE", "picking_order", Some(id.to_string()), None,
        Some(json!({ "priority": new_prio })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "priority": new_prio, "message": format!("已置顶为优先拣货（优先级 {}）", new_prio) })))
}

#[derive(Debug, Deserialize)]
pub struct FinishPickItem {
    pub item_id: Uuid,
    pub picked_qty: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct FinishPickReq {
    pub picker_name: Option<String>,
    pub items: Option<Vec<FinishPickItem>>,
}

pub async fn finish_picking_order(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    body: Option<Json<FinishPickReq>>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:outbound:manage", "warehouse:transfer:manage", "warehouse:inventory:view"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let cur: Option<(String,)> = sqlx::query_as("SELECT status FROM picking_orders WHERE id=$1 FOR UPDATE")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let (st,) = cur.ok_or_else(|| ApiError::NotFound("拣货单不存在".to_string()))?;
    if !matches!(st.as_str(), "PENDING" | "PICKING" | "EXCEPTION") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不可重复执行拣货完成", st)));
    }
    let req = body.map(|b| b.0).unwrap_or(FinishPickReq { picker_name: None, items: None });
    if let Some(items) = req.items {
        for it in items {
            sqlx::query("UPDATE picking_order_items SET picked_qty=$1 WHERE id=$2 AND pick_id=$3")
                .bind(it.picked_qty)
                .bind(it.item_id)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
    } else {
        sqlx::query("UPDATE picking_order_items SET picked_qty=plan_qty WHERE pick_id=$1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    let picker = req.picker_name.as_deref().unwrap_or(&actor.real_name);
    sqlx::query(
        "UPDATE picking_orders SET status='PICKED', picker_name=$1, started_at=COALESCE(started_at, NOW()), finished_at=NOW() WHERE id=$2",
    )
    .bind(picker)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(
        &mut tx, &actor, "FINISH_PICK", "picking_order", Some(id.to_string()),
        Some(json!({ "status": st })), Some(json!({ "status": "PICKED", "picker_name": picker })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "status": "PICKED", "message": "拣货完成，待复核" })))
}

#[derive(Debug, Deserialize)]
pub struct ReviewPickItem {
    pub item_id: Uuid,
    pub reviewed_qty: Decimal,
    pub exc_type: Option<String>,
    pub action_note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ReviewPickReq {
    pub reviewer_name: Option<String>,
    pub items: Vec<ReviewPickItem>,
}

pub async fn review_picking_order(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<ReviewPickReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:review:manage", "sales:outbound:manage", "warehouse:inventory:view"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let hdr: Option<(String, String)> = sqlx::query_as("SELECT pick_no, status FROM picking_orders WHERE id=$1 FOR UPDATE")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let (pick_no, st) = hdr.ok_or_else(|| ApiError::NotFound("拣货单不存在".to_string()))?;
    if !matches!(st.as_str(), "PICKED" | "PENDING" | "EXCEPTION") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不允许复核", st)));
    }

    let mut diffs: Vec<(Uuid, String, Decimal, Decimal, Decimal, String, Option<String>)> = Vec::new();
    for it in &req.items {
        let orig: Option<(Uuid, String, Decimal)> = sqlx::query_as(
            "SELECT product_id, batch_no, plan_qty FROM picking_order_items WHERE id=$1 AND pick_id=$2",
        )
        .bind(it.item_id)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        let (pid, bno, plan_qty) = orig.ok_or_else(|| ApiError::BadRequest("拣货明细不存在".to_string()))?;
        let diff = it.reviewed_qty - plan_qty;
        sqlx::query("UPDATE picking_order_items SET reviewed_qty=$1, diff_qty=$2 WHERE id=$3")
            .bind(it.reviewed_qty)
            .bind(diff)
            .bind(it.item_id)
            .execute(&mut *tx)
            .await?;
        if diff != Decimal::ZERO {
            let et = it.exc_type.clone().unwrap_or_else(|| {
                if diff < Decimal::ZERO { "SHORTAGE".to_string() } else { "OVERAGE".to_string() }
            });
            diffs.push((pid, bno, plan_qty, it.reviewed_qty, diff, et, it.action_note.clone()));
        }
    }

    let reviewer = req.reviewer_name.as_deref().unwrap_or(&actor.real_name);
    if !diffs.is_empty() {
        let exc_no = state.redis.next_doc_no(actor.account_set, "FHYC").await?;
        let exc_id = Uuid::new_v4();
        let main_type = diffs[0].5.clone();
        sqlx::query(
            "INSERT INTO review_exceptions (id, exc_no, pick_id, pick_no, exc_type, status, handler_name) VALUES ($1,$2,$3,$4,$5,'OPEN',$6)",
        )
        .bind(exc_id)
        .bind(&exc_no)
        .bind(id)
        .bind(&pick_no)
        .bind(&main_type)
        .bind(reviewer)
        .execute(&mut *tx)
        .await?;
        for (pid, bno, exp_q, act_q, diff_q, _, note) in &diffs {
            sqlx::query(
                "INSERT INTO review_exception_items (id, exc_id, product_id, batch_no, expected_qty, actual_qty, diff_qty, action_note) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
            )
            .bind(Uuid::new_v4())
            .bind(exc_id)
            .bind(pid)
            .bind(bno)
            .bind(exp_q)
            .bind(act_q)
            .bind(diff_q)
            .bind(note.as_deref())
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("UPDATE picking_orders SET status='EXCEPTION', reviewer_name=$1, reviewed_at=NOW() WHERE id=$2")
            .bind(reviewer)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        record_user_audit_tx(
            &mut tx, &actor, "REVIEW_EXCEPTION", "picking_order", Some(id.to_string()),
            Some(json!({ "status": st })), Some(json!({ "status": "EXCEPTION", "exc_no": exc_no, "diff_lines": diffs.len() })),
        )
        .await?;
        tx.commit().await?;
        return Ok(Json(json!({
            "id": id, "status": "EXCEPTION", "exception_id": exc_id, "exc_no": exc_no,
            "message": format!("复核发现 {} 行差异，已自动生成复核异常单 {}", diffs.len(), exc_no)
        })));
    }

    sqlx::query("UPDATE picking_orders SET status='REVIEWED', reviewer_name=$1, reviewed_at=NOW() WHERE id=$2")
        .bind(reviewer)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    record_user_audit_tx(
        &mut tx, &actor, "REVIEW_PASS", "picking_order", Some(id.to_string()),
        Some(json!({ "status": st })), Some(json!({ "status": "REVIEWED", "reviewer_name": reviewer })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "status": "REVIEWED", "message": "拣货复核通过，可下推出货装箱" })))
}

// ===== 4. 复核异常单 (FHYC) =====

pub async fn list_review_exceptions(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "sales:review:manage", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<String>, String, String, Option<String>, Option<String>, DateTime<Utc>, Option<DateTime<Utc>>)> =
        sqlx::query_as(
            "SELECT id, exc_no, pick_id, pick_no, exc_type, status, handler_name, resolution, created_at, resolved_at
             FROM review_exceptions ORDER BY created_at DESC",
        )
        .fetch_all(pool)
        .await?;
    let mut out = Vec::new();
    for (id, no, pid, pno, et, st, hn, res, ca, ra) in rows {
        let items: Vec<(Uuid, Uuid, Option<String>, Option<String>, Decimal, Decimal, Decimal, Option<String>)> =
            sqlx::query_as(
                "SELECT i.id, i.product_id, p.name, i.batch_no, i.expected_qty, i.actual_qty, i.diff_qty, i.action_note
                 FROM review_exception_items i LEFT JOIN products p ON p.id=i.product_id WHERE i.exc_id=$1",
            )
            .bind(id)
            .fetch_all(pool)
            .await?;
        out.push(json!({
            "id": id, "exc_no": no, "pick_id": pid, "pick_no": pno, "exc_type": et, "status": st,
            "handler_name": hn, "resolution": res, "created_at": ca, "resolved_at": ra,
            "items": items.into_iter().map(|(iid, prod, pn, bn, eq, aq, dq, note)| json!({
                "id": iid, "product_id": prod, "product_name": pn, "batch_no": bn,
                "expected_qty": eq, "actual_qty": aq, "diff_qty": dq, "action_note": note
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

#[derive(Debug, Deserialize)]
pub struct ResolveExcReq {
    pub resolution: String,
}

pub async fn resolve_review_exception(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<ResolveExcReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:review:manage", "warehouse:transfer:manage", "warehouse:inventory:view"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(Option<Uuid>,)> = sqlx::query_as("SELECT pick_id FROM review_exceptions WHERE id=$1 FOR UPDATE")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let (pick_id,) = row.ok_or_else(|| ApiError::NotFound("复核异常单不存在".to_string()))?;
    sqlx::query(
        "UPDATE review_exceptions SET status='RESOLVED', handler_name=$1, resolution=$2, resolved_at=NOW() WHERE id=$3",
    )
    .bind(&actor.real_name)
    .bind(req.resolution.trim())
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if let Some(pid) = pick_id {
        sqlx::query("UPDATE picking_orders SET status='REVIEWED', reviewed_at=NOW() WHERE id=$1 AND status='EXCEPTION'")
            .bind(pid)
            .execute(&mut *tx)
            .await?;
    }
    record_user_audit_tx(
        &mut tx, &actor, "RESOLVE", "review_exception", Some(id.to_string()), None,
        Some(json!({ "resolution": req.resolution.trim() })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "status": "RESOLVED", "message": "复核异常已闭环处理" })))
}

// ===== 5. 出货装箱 (CHZX)、出货送货 (CHSH)、出货结算 (CHJS) =====

#[derive(Debug, Deserialize)]
pub struct PackingItemInput {
    pub box_no: String,
    pub product_id: Uuid,
    pub batch_no: String,
    pub qty: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct CreatePackingReq {
    pub pick_id: Option<Uuid>,
    pub outbound_id: Option<Uuid>,
    pub customer_id: Uuid,
    pub box_count: Option<i32>,
    pub loose_count: Option<i32>,
    pub packer_name: Option<String>,
    pub pack_date: Option<NaiveDate>,
    pub remark: Option<String>,
    pub items: Vec<PackingItemInput>,
}

pub async fn list_packings(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:transport:manage", "sales:outbound:manage", "warehouse:inventory:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<Uuid>, Uuid, Option<String>, i32, i32, String, NaiveDate, String, Option<String>, DateTime<Utc>)> =
        sqlx::query_as(
            r#"SELECT sp.id, sp.pack_no, sp.pick_id, sp.outbound_id, sp.customer_id, c.name, sp.box_count, sp.loose_count,
                      sp.packer_name, sp.pack_date, sp.status, sp.remark, sp.created_at
               FROM shipping_packings sp
               LEFT JOIN customers c ON c.id = sp.customer_id
               ORDER BY sp.created_at DESC"#,
        )
        .fetch_all(pool)
        .await?;
    let mut out = Vec::new();
    for (id, no, pid, oid, cid, cname, bc, lc, pn, pd, st, rem, ca) in rows {
        let items: Vec<(Uuid, String, Uuid, Option<String>, String, Decimal)> = sqlx::query_as(
            "SELECT i.id, i.box_no, i.product_id, p.name, i.batch_no, i.qty
             FROM shipping_packing_items i LEFT JOIN products p ON p.id=i.product_id WHERE i.pack_id=$1 ORDER BY i.box_no",
        )
        .bind(id)
        .fetch_all(pool)
        .await?;
        out.push(json!({
            "id": id, "pack_no": no, "pick_id": pid, "outbound_id": oid, "customer_id": cid, "customer_name": cname,
            "box_count": bc, "loose_count": lc, "packer_name": pn, "pack_date": pd, "status": st,
            "remark": rem, "created_at": ca,
            "items": items.into_iter().map(|(iid, bno, prod, pn, batch, q)| json!({
                "id": iid, "box_no": bno, "product_id": prod, "product_name": pn, "batch_no": batch, "qty": q
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

pub async fn create_packing(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreatePackingReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:transport:manage", "sales:outbound:manage", "warehouse:inventory:view"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("出货装箱至少需要一条箱明细".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "CHZX").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let mut distinct_boxes = std::collections::HashSet::new();
    for it in &req.items {
        distinct_boxes.insert(it.box_no.trim().to_string());
    }
    let box_cnt = req.box_count.unwrap_or(distinct_boxes.len() as i32).max(1);
    sqlx::query(
        r#"INSERT INTO shipping_packings (id, pack_no, pick_id, outbound_id, customer_id, box_count, loose_count, packer_name, pack_date, status, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,COALESCE($9, CURRENT_DATE),'PACKED',$10)"#,
    )
    .bind(id)
    .bind(&no)
    .bind(req.pick_id)
    .bind(req.outbound_id)
    .bind(req.customer_id)
    .bind(box_cnt)
    .bind(req.loose_count.unwrap_or(0))
    .bind(req.packer_name.as_deref().unwrap_or(&actor.real_name))
    .bind(req.pack_date)
    .bind(req.remark.as_deref())
    .execute(&mut *tx)
    .await?;

    for it in &req.items {
        sqlx::query(
            "INSERT INTO shipping_packing_items (id, pack_id, box_no, product_id, batch_no, qty) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(id)
        .bind(it.box_no.trim())
        .bind(it.product_id)
        .bind(it.batch_no.trim())
        .bind(it.qty)
        .execute(&mut *tx)
        .await?;
    }
    if let Some(pid) = req.pick_id {
        sqlx::query("UPDATE picking_orders SET status='PACKED' WHERE id=$1")
            .bind(pid)
            .execute(&mut *tx)
            .await?;
    }
    record_user_audit_tx(
        &mut tx, &actor, "CREATE", "shipping_packing", Some(id.to_string()), None,
        Some(json!({ "pack_no": no, "box_count": box_cnt })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "pack_no": no, "box_count": box_cnt, "message": "出货装箱单已生成" })))
}

#[derive(Debug, Deserialize)]
pub struct DispatchItemInput {
    pub pack_id: Option<Uuid>,
    pub outbound_id: Option<Uuid>,
    pub customer_id: Uuid,
    pub receivable_amount: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct CreateDispatchReq {
    pub route_name: Option<String>,
    pub vehicle_no: Option<String>,
    pub driver_name: Option<String>,
    pub dispatch_date: Option<NaiveDate>,
    pub total_boxes: Option<i32>,
    pub remark: Option<String>,
    pub items: Vec<DispatchItemInput>,
}

pub async fn list_dispatches(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:transport:manage", "sales:outbound:manage", "warehouse:inventory:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, Option<String>, Option<String>, Option<String>, NaiveDate, i32, String, Option<String>, DateTime<Utc>)> =
        sqlx::query_as(
            "SELECT id, dispatch_no, route_name, vehicle_no, driver_name, dispatch_date, total_boxes, status, remark, created_at
             FROM shipping_dispatches ORDER BY created_at DESC",
        )
        .fetch_all(pool)
        .await?;
    let mut out = Vec::new();
    for (id, no, route, veh, drv, dt, tb, st, rem, ca) in rows {
        let items: Vec<(Uuid, Option<Uuid>, Option<Uuid>, Uuid, Option<String>, Decimal)> = sqlx::query_as(
            "SELECT i.id, i.pack_id, i.outbound_id, i.customer_id, c.name, i.receivable_amount
             FROM shipping_dispatch_items i LEFT JOIN customers c ON c.id=i.customer_id WHERE i.dispatch_id=$1",
        )
        .bind(id)
        .fetch_all(pool)
        .await?;
        out.push(json!({
            "id": id, "dispatch_no": no, "route_name": route, "vehicle_no": veh, "driver_name": drv,
            "dispatch_date": dt, "total_boxes": tb, "status": st, "remark": rem, "created_at": ca,
            "items": items.into_iter().map(|(iid, pid, oid, cid, cname, amt)| json!({
                "id": iid, "pack_id": pid, "outbound_id": oid, "customer_id": cid, "customer_name": cname, "receivable_amount": amt
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

pub async fn create_dispatch(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateDispatchReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:transport:manage", "sales:outbound:manage", "warehouse:inventory:view"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("出货送货单至少需要一条明细".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "CHSH").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let mut total_boxes = req.total_boxes.unwrap_or(0);
    if total_boxes == 0 {
        for it in &req.items {
            if let Some(pid) = it.pack_id {
                let b: Option<(i32,)> = sqlx::query_as("SELECT box_count FROM shipping_packings WHERE id=$1")
                    .bind(pid)
                    .fetch_optional(&mut *tx)
                    .await?;
                total_boxes += b.map(|x| x.0).unwrap_or(0);
            }
        }
    }
    sqlx::query(
        r#"INSERT INTO shipping_dispatches (id, dispatch_no, route_name, vehicle_no, driver_name, dispatch_date, total_boxes, status, remark)
           VALUES ($1,$2,$3,$4,$5,COALESCE($6, CURRENT_DATE),$7,'DISPATCHED',$8)"#,
    )
    .bind(id)
    .bind(&no)
    .bind(req.route_name.as_deref())
    .bind(req.vehicle_no.as_deref())
    .bind(req.driver_name.as_deref())
    .bind(req.dispatch_date)
    .bind(total_boxes)
    .bind(req.remark.as_deref())
    .execute(&mut *tx)
    .await?;

    for it in &req.items {
        sqlx::query(
            "INSERT INTO shipping_dispatch_items (id, dispatch_id, pack_id, outbound_id, customer_id, receivable_amount) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(id)
        .bind(it.pack_id)
        .bind(it.outbound_id)
        .bind(it.customer_id)
        .bind(it.receivable_amount)
        .execute(&mut *tx)
        .await?;
        if let Some(pid) = it.pack_id {
            sqlx::query("UPDATE shipping_packings SET status='DISPATCHED' WHERE id=$1")
                .bind(pid)
                .execute(&mut *tx)
                .await?;
        }
    }
    record_user_audit_tx(
        &mut tx, &actor, "CREATE", "shipping_dispatch", Some(id.to_string()), None,
        Some(json!({ "dispatch_no": no, "total_boxes": total_boxes })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "dispatch_no": no, "total_boxes": total_boxes, "message": "出货送货单已排车发运" })))
}

#[derive(Debug, Deserialize)]
pub struct SettlementItemInput {
    pub customer_id: Uuid,
    pub customer_name: Option<String>,
    pub amount: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct CreateSettlementReq {
    pub dispatch_id: Option<Uuid>,
    pub settle_date: Option<NaiveDate>,
    pub pay_method: Option<String>,
    pub remark: Option<String>,
    pub items: Vec<SettlementItemInput>,
}

pub async fn list_settlements(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["finance:receivable:view", "sales:transport:manage", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, Option<Uuid>, NaiveDate, String, Decimal, Decimal, String, Option<String>, DateTime<Utc>)> =
        sqlx::query_as(
            "SELECT id, settle_no, dispatch_id, settle_date, operator_name, total_amount, collected_amount, status, remark, created_at
             FROM shipping_settlements ORDER BY created_at DESC",
        )
        .fetch_all(pool)
        .await?;
    let mut out = Vec::new();
    for (id, no, did, dt, op, tot, col, st, rem, ca) in rows {
        let items: Vec<(Uuid, Uuid, String, Decimal, Option<Uuid>)> = sqlx::query_as(
            "SELECT id, customer_id, customer_name, amount, payment_id FROM shipping_settlement_items WHERE settle_id=$1",
        )
        .bind(id)
        .fetch_all(pool)
        .await?;
        out.push(json!({
            "id": id, "settle_no": no, "dispatch_id": did, "settle_date": dt, "operator_name": op,
            "total_amount": tot, "collected_amount": col, "status": st, "remark": rem, "created_at": ca,
            "items": items.into_iter().map(|(iid, cid, cname, amt, pid)| json!({
                "id": iid, "customer_id": cid, "customer_name": cname, "amount": amt, "payment_id": pid
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

pub async fn create_settlement(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateSettlementReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:receivable:manage", "sales:transport:manage", "sales:outbound:manage"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("出货结算至少需要一条客户核销明细".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "CHJS").await?;
    let id = Uuid::new_v4();
    let total: Decimal = req.items.iter().map(|i| i.amount).sum();
    let settle_date = req.settle_date.unwrap_or_else(|| Local::now().date_naive());
    let pay_method = req.pay_method.as_deref().unwrap_or("BANK");

    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO shipping_settlements (id, settle_no, dispatch_id, settle_date, operator_name, total_amount, collected_amount, status, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$6,'POSTED',$7)"#,
    )
    .bind(id)
    .bind(&no)
    .bind(req.dispatch_id)
    .bind(settle_date)
    .bind(&actor.real_name)
    .bind(total)
    .bind(req.remark.as_deref())
    .execute(&mut *tx)
    .await?;

    let mut created_payment_ids = Vec::new();
    for it in &req.items {
        if it.amount <= Decimal::ZERO {
            return Err(ApiError::BadRequest("结算金额必须大于 0".to_string()));
        }
        let cname = match it.customer_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(n) => n.to_string(),
            None => sqlx::query_scalar::<_, String>("SELECT name FROM customers WHERE id=$1")
                .bind(it.customer_id)
                .fetch_optional(&mut *tx)
                .await?
                .unwrap_or_else(|| "未知客户".to_string()),
        };

        // 原子写入 finance_payments (RECEIVABLE / SETTLE)
        let pay_no = state.redis.next_doc_no(actor.account_set, "SK").await?;
        let pay_id = Uuid::new_v4();
        sqlx::query(
            r#"INSERT INTO finance_payments
                (id, pay_no, direction, pay_kind, partner_id, partner_name, ref_doc_no, amount, pay_method, pay_date, remark, operator_name)
               VALUES ($1,$2,'RECEIVABLE','SETTLE',$3,$4,$5,$6,$7,$8,$9,$10)"#,
        )
        .bind(pay_id)
        .bind(&pay_no)
        .bind(it.customer_id)
        .bind(&cname)
        .bind(&no)
        .bind(it.amount)
        .bind(pay_method)
        .bind(settle_date)
        .bind(format!("出货结算单 {} 自动生成收款核销", no))
        .bind(&actor.real_name)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO shipping_settlement_items (id, settle_id, customer_id, customer_name, amount, payment_id) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(id)
        .bind(it.customer_id)
        .bind(&cname)
        .bind(it.amount)
        .bind(pay_id)
        .execute(&mut *tx)
        .await?;
        created_payment_ids.push(pay_id);
    }

    if let Some(did) = req.dispatch_id {
        sqlx::query("UPDATE shipping_dispatches SET status='SETTLED' WHERE id=$1")
            .bind(did)
            .execute(&mut *tx)
            .await?;
    }

    record_user_audit_tx(
        &mut tx, &actor, "CREATE_POST", "shipping_settlement", Some(id.to_string()), None,
        Some(json!({ "settle_no": no, "total_amount": total, "payment_ids": created_payment_ids })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "id": id, "settle_no": no, "total_amount": total, "payment_ids": created_payment_ids,
        "message": format!("出货结算过账成功，已自动生成 {} 笔应收核销收款单", created_payment_ids.len())
    })))
}
