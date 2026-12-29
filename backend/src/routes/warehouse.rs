use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::FromRow;
use std::str::FromStr;
use uuid::Uuid;

use crate::domain::expiry::{classify_batch_expiry, sort_batches_fefo, validate_outbound_batch, ExpiryStatus, FefoCandidate};
use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::services::inventory::{
    find_zone_by_type_tx, get_expiry_settings_tx, get_temp_humidity_settings_tx,
    set_batch_extra_attrs_tx, stock_in_tx, stock_out_tx,
};
use crate::state::AppState;

// ===== 1. 批次库存账本 =====

#[derive(Debug, Deserialize)]
pub struct BatchQuery {
    pub keyword: Option<String>,
    pub warehouse_id: Option<Uuid>,
    pub status: Option<String>,
    pub expiry_filter: Option<String>, // EXPIRED | NEAR_EXPIRY | NORMAL
}

#[derive(Debug, FromRow)]
struct BatchDbRow {
    id: Uuid,
    warehouse_id: Uuid,
    warehouse_name: String,
    zone_id: Uuid,
    zone_name: String,
    zone_color: String,
    is_sellable: bool,
    product_id: Uuid,
    product_code: String,
    product_name: String,
    spec: Option<String>,
    model: Option<String>,
    unit: String,
    is_key_maintenance: bool,
    supplier_name: Option<String>,
    batch_no: String,
    serial_no: String,
    sterilization_batch: Option<String>,
    sterilization_date: Option<NaiveDate>,
    sterilization_expiry: Option<NaiveDate>,
    orig_reg_cert_no: Option<String>,
    udi_code: Option<String>,
    bin_id: Option<Uuid>,
    bin_code: Option<String>,
    production_date: Option<NaiveDate>,
    expiry_date: NaiveDate,
    unit_cost: Decimal,
    tax_rate: Decimal,
    case_qty: Decimal,
    qty_on_hand: Decimal,
    qty_reserved: Decimal,
    status: String,
    lock_reason: Option<String>,
    source_doc_no: Option<String>,
}

pub async fn list_batches(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<BatchQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "sales:outbound:manage", "purchase:return:manage"])?;
    let pool = actor.pool(&state);
    let today = Local::now().date_naive();

    let near_val: Option<(Value,)> = sqlx::query_as("SELECT value FROM system_settings WHERE key = 'expiry_near_days'")
        .fetch_optional(pool)
        .await?;
    let near_days = near_val.and_then(|(v,)| v.as_i64()).unwrap_or(180) as i32;

    let kw = q.keyword.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|s| format!("%{}%", s));

    let rows: Vec<BatchDbRow> = sqlx::query_as(
        r#"SELECT b.id, b.warehouse_id, w.name AS warehouse_name,
                  b.zone_id, z.name AS zone_name, z.color_label AS zone_color, z.is_sellable,
                  b.product_id, p.code AS product_code, p.name AS product_name, p.spec, p.model, p.unit, p.is_key_maintenance,
                  s.name AS supplier_name, b.batch_no, b.serial_no,
                  b.sterilization_batch, b.sterilization_date, b.sterilization_expiry,
                  COALESCE(b.orig_reg_cert_no, p.reg_cert_no) AS orig_reg_cert_no,
                  b.udi_code, b.bin_id, b.bin_code,
                  b.production_date, b.expiry_date, b.unit_cost, b.tax_rate, b.case_qty,
                  b.qty_on_hand, b.qty_reserved, b.status, b.lock_reason, b.source_doc_no
           FROM inventory_batches b
           INNER JOIN warehouses w ON w.id = b.warehouse_id
           INNER JOIN warehouse_zones z ON z.id = b.zone_id
           INNER JOIN products p ON p.id = b.product_id
           LEFT JOIN suppliers s ON s.id = b.supplier_id
           WHERE b.qty_on_hand > 0
             AND ($1::TEXT IS NULL OR b.batch_no ILIKE $1 OR p.code ILIKE $1 OR p.name ILIKE $1 OR COALESCE(b.udi_code, '') ILIKE $1)
             AND ($2::UUID IS NULL OR b.warehouse_id = $2)
             AND ($3::TEXT IS NULL OR b.status = $3)
           ORDER BY b.expiry_date ASC, b.batch_no ASC"#,
    )
    .bind(&kw)
    .bind(q.warehouse_id)
    .bind(q.status.as_deref().filter(|s| !s.is_empty()))
    .fetch_all(pool)
    .await?;

    let out: Vec<Value> = rows
        .into_iter()
        .filter_map(|r| {
            let eval = classify_batch_expiry(today, r.expiry_date, near_days);
            if let Some(ref ef) = q.expiry_filter {
                if !ef.is_empty() && eval.status.as_str() != ef {
                    return None;
                }
            }
            Some(json!({
                "id": r.id,
                "warehouse_id": r.warehouse_id,
                "warehouse_name": r.warehouse_name,
                "zone_id": r.zone_id,
                "zone_name": r.zone_name,
                "zone_color": r.zone_color,
                "is_sellable": r.is_sellable,
                "product_id": r.product_id,
                "product_code": r.product_code,
                "product_name": r.product_name,
                "spec": r.spec,
                "model": r.model,
                "unit": r.unit,
                "is_key_maintenance": r.is_key_maintenance,
                "supplier_name": r.supplier_name,
                "batch_no": r.batch_no,
                "serial_no": r.serial_no,
                "sterilization_batch": r.sterilization_batch,
                "sterilization_date": r.sterilization_date,
                "sterilization_expiry": r.sterilization_expiry,
                "orig_reg_cert_no": r.orig_reg_cert_no,
                "udi_code": r.udi_code,
                "bin_id": r.bin_id,
                "bin_code": r.bin_code,
                "production_date": r.production_date,
                "expiry_date": r.expiry_date,
                "unit_cost": r.unit_cost,
                "tax_rate": r.tax_rate,
                "case_qty": r.case_qty,
                "qty_on_hand": r.qty_on_hand,
                "qty_reserved": r.qty_reserved,
                "qty_available": r.qty_on_hand - r.qty_reserved,
                "status": r.status,
                "lock_reason": r.lock_reason,
                "source_doc_no": r.source_doc_no,
                "expiry_status": eval.status.as_str(),
                "expiry_color": eval.color,
                "expiry_label": eval.label,
                "days_remaining": eval.days_remaining
            }))
        })
        .collect();

    Ok(Json(out))
}

#[derive(Debug, Deserialize)]
pub struct LedgerQuery {
    pub batch_no: Option<String>,
    pub biz_type: Option<String>,
}

pub async fn list_ledger(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<LedgerQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "report:gsp:view"])?;
    let bno = q.batch_no.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|s| format!("%{}%", s));
    let rows: Vec<(Uuid, String, String, String, String, String, String, Decimal, Decimal, Decimal, Option<String>, Option<String>, DateTime<Utc>)> =
        sqlx::query_as(
            r#"SELECT l.id, w.name, z.name, p.code, p.name, l.batch_no, l.biz_type,
                      l.change_qty, l.after_qty, l.unit_cost, l.remark, l.operator_name, l.created_at
               FROM inventory_ledger l
               INNER JOIN warehouses w ON w.id = l.warehouse_id
               INNER JOIN warehouse_zones z ON z.id = l.zone_id
               INNER JOIN products p ON p.id = l.product_id
               WHERE ($1::TEXT IS NULL OR l.batch_no ILIKE $1)
                 AND ($2::TEXT IS NULL OR l.biz_type = $2)
               ORDER BY l.created_at DESC
               LIMIT 200"#,
        )
        .bind(&bno)
        .bind(q.biz_type.as_deref().filter(|s| !s.is_empty()))
        .fetch_all(actor.pool(&state))
        .await?;

    Ok(Json(rows.into_iter().map(|(id, wn, zn, pc, pn, bno, bt, cq, aq, uc, rem, op, ca)| json!({
        "id": id, "warehouse_name": wn, "zone_name": zn, "product_code": pc, "product_name": pn,
        "batch_no": bno, "biz_type": bt, "change_qty": cq, "after_qty": aq, "unit_cost": uc,
        "remark": rem, "operator_name": op, "created_at": ca
    })).collect()))
}

// ===== 2. FEFO 排序推荐 & 效期报告 & 锁定/解锁 =====

pub async fn fefo_candidates(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(product_id): Path<Uuid>,
) -> ApiResult<Json<Vec<FefoCandidate>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "sales:outbound:manage"])?;
    let pool = actor.pool(&state);
    let today = Local::now().date_naive();
    let mut tx = pool.begin().await?;
    let (near_days, _) = get_expiry_settings_tx(&mut tx).await?;
    tx.rollback().await?;

    let rows: Vec<(Uuid, Uuid, String, NaiveDate, Decimal, Decimal, String, bool)> = sqlx::query_as(
        r#"SELECT b.id, b.product_id, b.batch_no, b.expiry_date, b.qty_on_hand, b.qty_reserved, b.status, z.is_sellable
           FROM inventory_batches b
           INNER JOIN warehouse_zones z ON z.id = b.zone_id
           WHERE b.product_id = $1 AND b.qty_on_hand > 0"#,
    )
    .bind(product_id)
    .fetch_all(pool)
    .await?;

    let cands = rows
        .into_iter()
        .map(|(bid, pid, bno, ed, on_hand, reserved, status, sellable)| FefoCandidate {
            batch_id: bid,
            product_id: pid,
            batch_no: bno,
            expiry_date: ed,
            qty_available: on_hand - reserved,
            status,
            is_sellable_zone: sellable,
            expiry_eval: classify_batch_expiry(today, ed, near_days),
        })
        .collect();

    Ok(Json(sort_batches_fefo(today, near_days, cands)))
}

pub async fn expiry_report(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:inventory:view", "warehouse:expiry:manage"])?;
    let pool = actor.pool(&state);
    let today = Local::now().date_naive();
    let near_val: Option<(Value,)> = sqlx::query_as("SELECT value FROM system_settings WHERE key = 'expiry_near_days'")
        .fetch_optional(pool)
        .await?;
    let near_days = near_val.and_then(|(v,)| v.as_i64()).unwrap_or(180) as i32;

    let rows: Vec<(Uuid, String, String, String, String, NaiveDate, Decimal, String)> = sqlx::query_as(
        r#"SELECT b.id, p.code, p.name, b.batch_no, z.name, b.expiry_date, b.qty_on_hand, b.status
           FROM inventory_batches b
           INNER JOIN products p ON p.id = b.product_id
           INNER JOIN warehouse_zones z ON z.id = b.zone_id
           WHERE b.qty_on_hand > 0
           ORDER BY b.expiry_date ASC"#,
    )
    .fetch_all(pool)
    .await?;

    let mut expired = Vec::new();
    let mut near = Vec::new();
    for (id, pcode, pname, bno, zname, ed, qty, status) in rows {
        let eval = classify_batch_expiry(today, ed, near_days);
        let item = json!({
            "id": id, "product_code": pcode, "product_name": pname, "batch_no": bno,
            "zone_name": zname, "expiry_date": ed, "qty_on_hand": qty, "status": status,
            "days_remaining": eval.days_remaining, "label": eval.label
        });
        match eval.status {
            ExpiryStatus::Expired => expired.push(item),
            ExpiryStatus::NearExpiry => near.push(item),
            ExpiryStatus::Normal => {}
        }
    }

    Ok(Json(json!({
        "expiry_near_days": near_days,
        "expired_count": expired.len(),
        "near_expiry_count": near.len(),
        "expired": expired,
        "near_expiry": near
    })))
}

pub async fn lock_expired_batches(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:expiry:manage")?;
    let today = Local::now().date_naive();
    let mut tx = actor.pool(&state).begin().await?;
    let locked: Vec<(Uuid,)> = sqlx::query_as(
        r#"UPDATE inventory_batches
           SET status = 'EXPIRED', lock_reason = '系统效期扫描自动锁定：已过有效期', locked_by = $1, locked_at = NOW(), updated_at = NOW()
           WHERE qty_on_hand > 0 AND status = 'NORMAL' AND expiry_date < $2
           RETURNING id"#,
    )
    .bind(actor.user_id)
    .bind(today)
    .fetch_all(&mut *tx)
    .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "LOCK_EXPIRED",
        "inventory_batch",
        None,
        None,
        Some(json!({ "locked_count": locked.len(), "scan_date": today })),
    )
    .await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;

    Ok(Json(json!({ "locked_count": locked.len(), "message": format!("已自动扫描并锁定 {} 个过期批次", locked.len()) })))
}

#[derive(Debug, Deserialize)]
pub struct LockReq {
    pub reason: Option<String>,
}

pub async fn lock_batch(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<LockReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:expiry:manage")?;
    let reason = req.reason.as_deref().unwrap_or("质量/库管手动锁定");
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("UPDATE inventory_batches SET status='LOCKED', lock_reason=$1, locked_by=$2, locked_at=NOW(), updated_at=NOW() WHERE id=$3")
        .bind(reason).bind(actor.user_id).bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "LOCK_BATCH", "inventory_batch", Some(id.to_string()), None, Some(json!({ "reason": reason }))).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({ "message": "批次已锁定，禁止出库" })))
}

pub async fn unlock_batch(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:expiry:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("UPDATE inventory_batches SET status='NORMAL', lock_reason=NULL, locked_by=NULL, locked_at=NULL, updated_at=NOW() WHERE id=$1")
        .bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "UNLOCK_BATCH", "inventory_batch", Some(id.to_string()), None, None).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({ "message": "批次已解锁恢复正常" })))
}

// ===== 3. 期初库存（单条 & CSV 批量导入） =====

#[derive(Debug, Deserialize)]
pub struct OpeningStockReq {
    pub warehouse_id: Option<Uuid>,
    pub zone_id: Option<Uuid>,
    pub bin_id: Option<Uuid>,
    pub bin_code: Option<String>,
    pub supplier_id: Option<Uuid>,
    pub product_id: Uuid,
    pub batch_no: String,
    pub serial_no: Option<String>,
    pub sterilization_batch: Option<String>,
    pub sterilization_date: Option<NaiveDate>,
    pub sterilization_expiry: Option<NaiveDate>,
    pub orig_reg_cert_no: Option<String>,
    pub udi_code: Option<String>,
    pub production_date: Option<NaiveDate>,
    pub expiry_date: NaiveDate,
    pub qty: Decimal,
    pub case_qty: Option<Decimal>,
    pub unit_cost: Decimal,
    pub tax_rate: Option<Decimal>,
}

pub async fn create_opening_stock(State(state): State<AppState>, actor: AuthUser, Json(req): Json<OpeningStockReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:inventory:view")?;
    let doc_no = state.redis.next_doc_no(actor.account_set, "QC").await?;
    let mut tx = actor.pool(&state).begin().await?;
    let (wh_id, zone_id) = match (req.warehouse_id, req.zone_id) {
        (Some(w), Some(z)) => (w, z),
        _ => find_zone_by_type_tx(&mut tx, "QUALIFIED").await?,
    };
    let bid = stock_in_tx(
        &mut tx,
        &actor,
        wh_id,
        zone_id,
        req.product_id,
        req.supplier_id,
        req.batch_no.trim(),
        req.serial_no.as_deref().unwrap_or(""),
        req.sterilization_batch.as_deref(),
        req.udi_code.as_deref(),
        req.production_date,
        req.expiry_date,
        req.unit_cost,
        req.qty,
        "NORMAL",
        None,
        "IN_OPENING",
        &doc_no,
        None,
        Some("期初库存录入"),
    )
    .await?;
    set_batch_extra_attrs_tx(
        &mut tx,
        bid,
        req.sterilization_date,
        req.sterilization_expiry,
        req.orig_reg_cert_no.as_deref(),
        req.bin_id,
        req.bin_code.as_deref(),
        req.tax_rate,
        req.case_qty,
    )
    .await?;
    record_user_audit_tx(&mut tx, &actor, "OPENING_STOCK", "inventory_batch", Some(bid.to_string()), None, Some(json!({ "doc_no": doc_no, "batch_no": req.batch_no, "qty": req.qty }))).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({ "batch_id": bid, "doc_no": doc_no, "message": "期初库存已入账" })))
}

#[derive(Debug, Deserialize)]
pub struct CsvImportReq {
    pub csv_text: String, // 列：product_code,batch_no,expiry_date,qty,unit_cost
}

pub async fn import_opening_stock_csv(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CsvImportReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:expiry:manage")?;
    let doc_no = state.redis.next_doc_no(actor.account_set, "QC").await?;
    let mut tx = actor.pool(&state).begin().await?;
    let (wh_id, zone_id) = find_zone_by_type_tx(&mut tx, "QUALIFIED").await?;
    let mut count = 0usize;

    for (idx, line) in req.csv_text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || (idx == 0 && trimmed.to_lowercase().contains("product_code")) {
            continue;
        }
        let cols: Vec<&str> = trimmed.split(',').map(str::trim).collect();
        if cols.len() < 5 {
            return Err(ApiError::BadRequest(format!("第 {} 行格式错误（需要 5 列：product_code,batch_no,expiry_date,qty,unit_cost）", idx + 1)));
        }
        let pid: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM products WHERE code = $1").bind(cols[0]).fetch_optional(&mut *tx).await?;
        let pid = pid.ok_or_else(|| ApiError::NotFound(format!("第 {} 行器械编码 [{}] 不存在", idx + 1, cols[0])))?.0;
        let exp = NaiveDate::parse_from_str(cols[2], "%Y-%m-%d").map_err(|_| ApiError::BadRequest(format!("第 {} 行有效期格式需为 YYYY-MM-DD", idx + 1)))?;
        let qty = Decimal::from_str(cols[3]).map_err(|_| ApiError::BadRequest(format!("第 {} 行数量无效", idx + 1)))?;
        let cost = Decimal::from_str(cols[4]).map_err(|_| ApiError::BadRequest(format!("第 {} 行成本无效", idx + 1)))?;

        stock_in_tx(&mut tx, &actor, wh_id, zone_id, pid, None, cols[1], "", None, None, None, exp, cost, qty, "NORMAL", None, "IN_OPENING", &doc_no, None, Some("CSV批量导入期初")).await?;
        count += 1;
    }

    record_user_audit_tx(&mut tx, &actor, "IMPORT_OPENING_CSV", "inventory_batch", None, None, Some(json!({ "doc_no": doc_no, "imported_rows": count }))).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({ "imported_rows": count, "doc_no": doc_no, "message": format!("成功导入 {} 批期初库存", count) })))
}

// ===== 4. 库存调拨 & 其他出入库 =====

#[derive(Debug, Deserialize)]
pub struct TransferItemInput {
    pub batch_id: Uuid,
    pub qty: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct CreateTransferReq {
    pub to_warehouse_id: Uuid,
    pub to_zone_id: Uuid,
    pub reason: Option<String>,
    pub items: Vec<TransferItemInput>,
}

pub async fn create_transfer(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateTransferReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:transfer:manage")?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("调拨明细不能为空".to_string()));
    }
    let transfer_no = state.redis.next_doc_no(actor.account_set, "DB").await?;
    let tid = Uuid::new_v4();

    let mut tx = actor.pool(&state).begin().await?;
    let to_zone: (String, String) = sqlx::query_as("SELECT zone_type, color_label FROM warehouse_zones WHERE id = $1")
        .bind(req.to_zone_id)
        .fetch_one(&mut *tx)
        .await?;
    let to_is_qualified = to_zone.0 == "QUALIFIED" || to_zone.1 == "GREEN";

    // 取首行原仓区作为单头记录
    let first: (Uuid, Uuid) = sqlx::query_as("SELECT warehouse_id, zone_id FROM inventory_batches WHERE id = $1")
        .bind(req.items[0].batch_id)
        .fetch_one(&mut *tx)
        .await?;

    sqlx::query(
        r#"INSERT INTO stock_transfers (id, transfer_no, from_warehouse_id, from_zone_id, to_warehouse_id, to_zone_id, reason, status, operator_id, operator_name, posted_at)
           VALUES ($1,$2,$3,$4,$5,$6,$7,'POSTED',$8,$9,NOW())"#,
    )
    .bind(tid).bind(&transfer_no).bind(first.0).bind(first.1).bind(req.to_warehouse_id).bind(req.to_zone_id)
    .bind(req.reason.as_deref()).bind(actor.user_id).bind(&actor.real_name)
    .execute(&mut *tx).await?;

    let (near_days, block_expired) = get_expiry_settings_tx(&mut tx).await?;
    let today = Local::now().date_naive();

    for it in &req.items {
        let meta: (Option<Uuid>, String, Option<String>, Option<String>, Option<NaiveDate>, NaiveDate, String) = sqlx::query_as(
            "SELECT supplier_id, serial_no, sterilization_batch, udi_code, production_date, expiry_date, status FROM inventory_batches WHERE id = $1",
        )
        .bind(it.batch_id)
        .fetch_one(&mut *tx)
        .await?;

        // GSP 合规硬拦截：禁止将 LOCKED / UNQUALIFIED 或已过期批次直接调入 QUALIFIED 合格品区洗白
        if to_is_qualified {
            if meta.6 != "NORMAL" {
                return Err(ApiError::unprocessable(
                    "禁止将锁定/不合格/已过期批次直接调入合格品区，请先走质量控制解锁或不合格处置流程".to_string(),
                    Some(json!({ "reason": "NON_NORMAL_BATCH_TO_QUALIFIED", "batch_id": it.batch_id, "status": meta.6 })),
                ));
            }
            if block_expired && meta.5 < today {
                return Err(ApiError::unprocessable(
                    format!("过期硬拦截：批次已于 {} 过期，禁止调入合格品区！请移入不合格品区隔离。", meta.5),
                    Some(json!({ "reason": "EXPIRED_BATCH_TO_QUALIFIED", "batch_id": it.batch_id, "expiry_date": meta.5 })),
                ));
            }
        }
        let target_status = if to_zone.0 == "UNQUALIFIED" {
            "UNQUALIFIED"
        } else {
            // 非合格区移库必须保留源批次状态（LOCKED/UNQUALIFIED 绝不可被洗白为 NORMAL）
            meta.6.as_str()
        };
        let _ = near_days;

        let (_, _, product_id, batch_no, unit_cost, _) = stock_out_tx(
            &mut tx, &actor, it.batch_id, it.qty, "OUT_TRANSFER", &transfer_no, Some(tid), req.reason.as_deref(),
        ).await?;

        stock_in_tx(
            &mut tx, &actor, req.to_warehouse_id, req.to_zone_id, product_id, meta.0, &batch_no, &meta.1,
            meta.2.as_deref(), meta.3.as_deref(), meta.4, meta.5, unit_cost, it.qty,
            target_status, if target_status == "UNQUALIFIED" { req.reason.as_deref().or(Some("调入不合格区自动锁定")) } else { None },
            "IN_TRANSFER", &transfer_no, Some(tid), req.reason.as_deref(),
        ).await?;

        sqlx::query("INSERT INTO stock_transfer_items (id, transfer_id, batch_id, product_id, batch_no, qty) VALUES ($1,$2,$3,$4,$5,$6)")
            .bind(Uuid::new_v4()).bind(tid).bind(it.batch_id).bind(product_id).bind(&batch_no).bind(it.qty)
            .execute(&mut *tx).await?;
    }

    record_user_audit_tx(&mut tx, &actor, "TRANSFER", "stock_transfer", Some(tid.to_string()), None, Some(json!({ "transfer_no": transfer_no, "to_zone_type": to_zone.0 }))).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({ "id": tid, "transfer_no": transfer_no, "message": "库存调拨已过账" })))
}

pub async fn list_transfers(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "warehouse:inventory:view"])?;
    let rows: Vec<(Uuid, String, String, String, String, String, Option<String>, String, String, DateTime<Utc>)> = sqlx::query_as(
        r#"SELECT t.id, t.transfer_no, fw.name, fz.name, tw.name, tz.name, t.reason, t.status, t.operator_name, t.created_at
           FROM stock_transfers t
           JOIN warehouses fw ON fw.id = t.from_warehouse_id JOIN warehouse_zones fz ON fz.id = t.from_zone_id
           JOIN warehouses tw ON tw.id = t.to_warehouse_id JOIN warehouse_zones tz ON tz.id = t.to_zone_id
           ORDER BY t.created_at DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, fw, fz, tw, tz, r, st, op, ca)| json!({
        "id": id, "transfer_no": no, "from": format!("{}/{}", fw, fz), "to": format!("{}/{}", tw, tz),
        "reason": r, "status": st, "operator_name": op, "created_at": ca
    })).collect()))
}

// ===== 5. 库存盘点（快照 → 实盘 → 差异过账） =====

#[derive(Debug, Deserialize)]
pub struct CreateStocktakeReq {
    pub warehouse_id: Uuid,
    pub remark: Option<String>,
}

pub async fn create_stocktake(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateStocktakeReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:stocktake:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "PD").await?;
    let sid = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;

    sqlx::query("INSERT INTO stocktakes (id, stocktake_no, warehouse_id, status, creator_id, creator_name, remark) VALUES ($1,$2,$3,'COUNTING',$4,$5,$6)")
        .bind(sid).bind(&no).bind(req.warehouse_id).bind(actor.user_id).bind(&actor.real_name).bind(req.remark.as_deref())
        .execute(&mut *tx).await?;

    let batches: Vec<(Uuid, Uuid, Uuid, String, Decimal, Decimal)> = sqlx::query_as(
        "SELECT id, zone_id, product_id, batch_no, qty_on_hand, unit_cost FROM inventory_batches WHERE warehouse_id = $1 AND qty_on_hand > 0",
    ).bind(req.warehouse_id).fetch_all(&mut *tx).await?;

    for (bid, zid, pid, bno, qty, uc) in &batches {
        let amt = (*qty * *uc).round_dp(2);
        sqlx::query(
            r#"INSERT INTO stocktake_items
                (id, stocktake_id, batch_id, zone_id, product_id, batch_no, book_qty, counted_qty, diff_qty,
                 unit_cost, book_amount, counted_amount, diff_amount)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$7,0,$8,$9,$9,0)"#,
        )
        .bind(Uuid::new_v4()).bind(sid).bind(*bid).bind(*zid).bind(*pid).bind(bno).bind(*qty)
        .bind(*uc).bind(amt)
        .execute(&mut *tx).await?;
    }

    record_user_audit_tx(&mut tx, &actor, "CREATE_STOCKTAKE", "stocktake", Some(sid.to_string()), None, Some(json!({ "stocktake_no": no, "snapshot_batches": batches.len() }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": sid, "stocktake_no": no, "snapshot_batches": batches.len(), "message": "盘点任务已创建并快照账面库存" })))
}

#[derive(Debug, FromRow)]
struct StocktakeItemRow {
    id: Uuid,
    batch_id: Uuid,
    product_code: Option<String>,
    product_name: Option<String>,
    batch_no: String,
    book_qty: Decimal,
    counted_qty: Option<Decimal>,
    diff_qty: Option<Decimal>,
    unit_cost: Decimal,
    book_amount: Decimal,
    counted_amount: Decimal,
    diff_amount: Decimal,
    unqualified_qty: Decimal,
    unqualified_reason: Option<String>,
    disposal_action: Option<String>,
}

pub async fn list_stocktakes(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:stocktake:manage", "warehouse:inventory:view"])?;
    let pool = actor.pool(&state);
    let docs: Vec<(Uuid, String, Uuid, String, String, String, Option<String>, DateTime<Utc>)> = sqlx::query_as(
        "SELECT s.id, s.stocktake_no, s.warehouse_id, w.name, s.status, s.creator_name, s.remark, s.created_at FROM stocktakes s JOIN warehouses w ON w.id = s.warehouse_id ORDER BY s.created_at DESC",
    ).fetch_all(pool).await?;

    let mut out = Vec::new();
    for (id, no, wid, wn, st, cn, rem, ca) in docs {
        let items: Vec<StocktakeItemRow> = sqlx::query_as(
            r#"SELECT i.id, i.batch_id, p.code AS product_code, p.name AS product_name, i.batch_no,
                      i.book_qty, i.counted_qty, i.diff_qty,
                      i.unit_cost, i.book_amount, i.counted_amount, i.diff_amount,
                      i.unqualified_qty, i.unqualified_reason, i.disposal_action
               FROM stocktake_items i
               LEFT JOIN products p ON p.id = i.product_id
               WHERE i.stocktake_id = $1
               ORDER BY i.batch_no"#,
        ).bind(id).fetch_all(pool).await?;
        out.push(json!({
            "id": id, "stocktake_no": no, "warehouse_id": wid, "warehouse_name": wn,
            "status": st, "creator_name": cn, "remark": rem, "created_at": ca,
            "items": items.into_iter().map(|i| json!({
                "id": i.id, "batch_id": i.batch_id, "product_code": i.product_code, "product_name": i.product_name,
                "batch_no": i.batch_no, "book_qty": i.book_qty, "counted_qty": i.counted_qty, "diff_qty": i.diff_qty,
                "unit_cost": i.unit_cost, "book_amount": i.book_amount, "counted_amount": i.counted_amount,
                "diff_amount": i.diff_amount, "unqualified_qty": i.unqualified_qty,
                "unqualified_reason": i.unqualified_reason, "disposal_action": i.disposal_action
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

#[derive(Debug, Deserialize)]
pub struct StocktakeCountInput {
    pub item_id: Uuid,
    pub counted_qty: Decimal,
    pub unqualified_qty: Option<Decimal>,
    pub unqualified_reason: Option<String>,
    pub disposal_action: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateStocktakeCountsReq {
    pub counts: Vec<StocktakeCountInput>,
}

pub async fn update_stocktake_counts(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<UpdateStocktakeCountsReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:stocktake:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    for c in req.counts {
        sqlx::query(
            r#"UPDATE stocktake_items
               SET counted_qty        = $1,
                   diff_qty           = $1 - book_qty,
                   counted_amount     = ROUND(($1 * unit_cost)::numeric, 2),
                   diff_amount        = ROUND((($1 - book_qty) * unit_cost)::numeric, 2),
                   unqualified_qty    = COALESCE($2, unqualified_qty),
                   unqualified_reason = COALESCE($3, unqualified_reason),
                   disposal_action    = COALESCE($4, disposal_action)
               WHERE id = $5 AND stocktake_id = $6"#,
        )
        .bind(c.counted_qty)
        .bind(c.unqualified_qty)
        .bind(c.unqualified_reason.as_deref())
        .bind(c.disposal_action.as_deref())
        .bind(c.item_id)
        .bind(id)
        .execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "message": "实盘数量与金额/质量差异已保存" })))
}

pub async fn post_stocktake(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:stocktake:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let st_row: Option<(String, String)> = sqlx::query_as("SELECT stocktake_no, status FROM stocktakes WHERE id = $1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (no, status) = st_row.ok_or_else(|| ApiError::NotFound("盘点单不存在".to_string()))?;
    if status != "COUNTING" {
        return Err(ApiError::Conflict("该盘点单已过账或已作废".to_string()));
    }

    let items: Vec<(Uuid, Decimal)> = sqlx::query_as(
        "SELECT batch_id, COALESCE(diff_qty, 0) FROM stocktake_items WHERE stocktake_id = $1",
    ).bind(id).fetch_all(&mut *tx).await?;

    let mut adjusted = 0usize;
    for (bid, diff) in items {
        if diff > Decimal::ZERO {
            let b: (Uuid, Uuid, Uuid, Option<Uuid>, String, String, Option<NaiveDate>, NaiveDate, Decimal, String) = sqlx::query_as(
                "SELECT warehouse_id, zone_id, product_id, supplier_id, batch_no, serial_no, production_date, expiry_date, unit_cost, status FROM inventory_batches WHERE id = $1",
            ).bind(bid).fetch_one(&mut *tx).await?;
            stock_in_tx(&mut tx, &actor, b.0, b.1, b.2, b.3, &b.4, &b.5, None, None, b.6, b.7, b.8, diff, &b.9, None, "IN_STOCKTAKE_GAIN", &no, Some(id), Some("盘点盘盈调整")).await?;
            adjusted += 1;
        } else if diff < Decimal::ZERO {
            stock_out_tx(&mut tx, &actor, bid, -diff, "OUT_STOCKTAKE_LOSS", &no, Some(id), Some("盘点盘亏调整")).await?;
            adjusted += 1;
        }
    }

    sqlx::query("UPDATE stocktakes SET status='POSTED', posted_at=NOW() WHERE id=$1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "POST_STOCKTAKE", "stocktake", Some(id.to_string()), None, Some(json!({ "stocktake_no": no, "adjusted_batches": adjusted }))).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;

    Ok(Json(json!({ "adjusted_batches": adjusted, "message": format!("盘点差异已过账，共调整 {} 个批次库存", adjusted) })))
}

// ===== 6. 库房温湿度记录（QR-013 自动越界报警） =====

#[derive(Debug, Deserialize)]
pub struct CreateTempLogReq {
    pub warehouse_id: Uuid,
    pub zone_id: Option<Uuid>,
    pub log_date: Option<NaiveDate>,
    pub period: Option<String>,
    pub device_code: Option<String>,
    pub outdoor_temp_c: Option<Decimal>,
    pub outdoor_humidity_pct: Option<Decimal>,
    pub temp_c: Decimal,
    pub humidity_pct: Decimal,
    pub action_taken: Option<String>,
    pub after_temp_c: Option<Decimal>,
    pub after_humidity_pct: Option<Decimal>,
    pub recheck_time: Option<String>,
}

pub async fn create_temp_log(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateTempLogReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:temp:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let (tmin, tmax, hmin, hmax) = get_temp_humidity_settings_tx(&mut tx).await?;

    let mut notes = Vec::new();
    if req.temp_c < tmin || req.temp_c > tmax {
        notes.push(format!("温度 {}℃ 超出规定范围 ({}~{}℃)", req.temp_c, tmin, tmax));
    }
    if req.humidity_pct < hmin || req.humidity_pct > hmax {
        notes.push(format!("湿度 {}% 超出规定范围 ({}~{}%)", req.humidity_pct, hmin, hmax));
    }
    let is_abnormal = !notes.is_empty();
    let note_str = if is_abnormal { Some(notes.join("；")) } else { None };
    let id = Uuid::new_v4();

    sqlx::query(
        r#"INSERT INTO temp_humidity_logs
            (id, warehouse_id, zone_id, log_date, period, device_code,
             outdoor_temp_c, outdoor_humidity_pct, temp_c, humidity_pct,
             is_abnormal, abnormal_note, action_taken, after_temp_c, after_humidity_pct,
             recheck_time, resolved, recorder_id, recorder_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19)"#,
    )
    .bind(id)
    .bind(req.warehouse_id)
    .bind(req.zone_id)
    .bind(req.log_date.unwrap_or_else(|| Local::now().date_naive()))
    .bind(req.period.as_deref().unwrap_or("AM"))
    .bind(req.device_code.as_deref())
    .bind(req.outdoor_temp_c)
    .bind(req.outdoor_humidity_pct)
    .bind(req.temp_c)
    .bind(req.humidity_pct)
    .bind(is_abnormal)
    .bind(note_str.as_deref())
    .bind(req.action_taken.as_deref())
    .bind(req.after_temp_c)
    .bind(req.after_humidity_pct)
    .bind(req.recheck_time.as_deref())
    .bind(!is_abnormal || req.after_temp_c.is_some())
    .bind(actor.user_id)
    .bind(&actor.real_name)
    .execute(&mut *tx)
    .await?;

    record_user_audit_tx(&mut tx, &actor, "CREATE", "temp_humidity_log", Some(id.to_string()), None, Some(json!({ "temp_c": req.temp_c, "humidity_pct": req.humidity_pct, "is_abnormal": is_abnormal, "note": note_str, "device_code": req.device_code }))).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;

    Ok(Json(json!({
        "id": id,
        "is_abnormal": is_abnormal,
        "abnormal_note": note_str,
        "message": if is_abnormal {
            format!("红灯报警：{}，请及时执行调控并登记纠偏措施！", note_str.as_deref().unwrap_or("温湿度越界"))
        } else {
            "温湿度记录正常已保存".to_string()
        }
    })))
}

#[derive(Debug, FromRow, serde::Serialize)]
struct TempLogDbRow {
    id: Uuid,
    warehouse_id: Uuid,
    warehouse_name: String,
    log_date: NaiveDate,
    period: String,
    device_code: Option<String>,
    outdoor_temp_c: Option<Decimal>,
    outdoor_humidity_pct: Option<Decimal>,
    temp_c: Decimal,
    humidity_pct: Decimal,
    is_abnormal: bool,
    abnormal_note: Option<String>,
    action_taken: Option<String>,
    after_temp_c: Option<Decimal>,
    after_humidity_pct: Option<Decimal>,
    recheck_time: Option<String>,
    resolved: bool,
    recorder_name: String,
    created_at: DateTime<Utc>,
}

pub async fn list_temp_logs(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:temp:manage", "warehouse:inventory:view"])?;
    let rows: Vec<TempLogDbRow> = sqlx::query_as(
        r#"SELECT t.id, t.warehouse_id, w.name AS warehouse_name, t.log_date, t.period,
                  t.device_code, t.outdoor_temp_c, t.outdoor_humidity_pct,
                  t.temp_c, t.humidity_pct, t.is_abnormal, t.abnormal_note,
                  t.action_taken, t.after_temp_c, t.after_humidity_pct, t.recheck_time,
                  t.resolved, t.recorder_name, t.created_at
           FROM temp_humidity_logs t
           INNER JOIN warehouses w ON w.id = t.warehouse_id
           ORDER BY t.log_date DESC, t.created_at DESC
           LIMIT 100"#,
    ).fetch_all(actor.pool(&state)).await?;

    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

// ===== 7. 在库检查与养护记录（QR-014 异常一键锁批） =====

#[derive(Debug, Deserialize)]
pub struct CreateStockInspectionReq {
    pub batch_id: Uuid,
    pub maintain_type: Option<String>, // GENERAL | KEY
    pub check_qty: Option<Decimal>,
    pub appearance_ok: Option<bool>,
    pub packaging_ok: Option<bool>,
    pub label_ok: Option<bool>,
    pub expiry_ok: Option<bool>,
    pub hygiene_ok: Option<bool>,
    pub storage_cond_ok: Option<bool>,
    pub recheck_needed: Option<bool>,
    pub conclusion: String, // QUALIFIED | ABNORMAL
    pub action_taken: Option<String>,
    pub lock_batch: Option<bool>,
}

pub async fn create_stock_inspection(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateStockInspectionReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:maintain:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "YH").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;

    let b: (Uuid, String) = sqlx::query_as("SELECT product_id, batch_no FROM inventory_batches WHERE id = $1")
        .bind(req.batch_id).fetch_one(&mut *tx).await?;
    let should_lock = req.conclusion == "ABNORMAL" && req.lock_batch.unwrap_or(false);

    sqlx::query(
        r#"INSERT INTO stock_inspections
            (id, inspect_no, batch_id, product_id, batch_no, inspect_date, maintain_type, check_qty,
             appearance_ok, packaging_ok, label_ok, expiry_ok, hygiene_ok, storage_cond_ok,
             recheck_needed, conclusion, action_taken, batch_locked, inspector_id, inspector_name)
           VALUES ($1,$2,$3,$4,$5,CURRENT_DATE,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19)"#,
    )
    .bind(id).bind(&no).bind(req.batch_id).bind(b.0).bind(&b.1)
    .bind(req.maintain_type.as_deref().unwrap_or("GENERAL"))
    .bind(req.check_qty.unwrap_or(Decimal::ZERO))
    .bind(req.appearance_ok.unwrap_or(true)).bind(req.packaging_ok.unwrap_or(true))
    .bind(req.label_ok.unwrap_or(true)).bind(req.expiry_ok.unwrap_or(true))
    .bind(req.hygiene_ok.unwrap_or(true)).bind(req.storage_cond_ok.unwrap_or(true))
    .bind(req.recheck_needed.unwrap_or(false)).bind(&req.conclusion)
    .bind(req.action_taken.as_deref()).bind(should_lock)
    .bind(actor.user_id).bind(&actor.real_name)
    .execute(&mut *tx).await?;

    if should_lock {
        let reason = req.action_taken.as_deref().unwrap_or("在库养护发现异常一键锁定");
        sqlx::query("UPDATE inventory_batches SET status='LOCKED', lock_reason=$1, locked_by=$2, locked_at=NOW(), updated_at=NOW() WHERE id=$3")
            .bind(reason).bind(actor.user_id).bind(req.batch_id).execute(&mut *tx).await?;
    }

    record_user_audit_tx(&mut tx, &actor, "STOCK_MAINTAIN", "stock_inspection", Some(id.to_string()), None, Some(json!({ "inspect_no": no, "batch_no": b.1, "conclusion": req.conclusion, "batch_locked": should_lock, "recheck_needed": req.recheck_needed }))).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;

    Ok(Json(json!({ "id": id, "inspect_no": no, "batch_locked": should_lock, "message": if should_lock { "养护记录已保存，异常批次已自动锁定" } else { "在库养护记录已保存" } })))
}

#[derive(Debug, FromRow, serde::Serialize)]
struct StockInspectionDbRow {
    id: Uuid,
    inspect_no: String,
    product_code: Option<String>,
    product_name: Option<String>,
    batch_no: String,
    inspect_date: NaiveDate,
    maintain_type: String,
    check_qty: Decimal,
    appearance_ok: bool,
    packaging_ok: bool,
    label_ok: bool,
    expiry_ok: bool,
    hygiene_ok: bool,
    storage_cond_ok: bool,
    recheck_needed: bool,
    conclusion: String,
    action_taken: Option<String>,
    batch_locked: bool,
    inspector_name: String,
}

pub async fn list_stock_inspections(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:maintain:manage", "warehouse:inventory:view"])?;
    let rows: Vec<StockInspectionDbRow> = sqlx::query_as(
        r#"SELECT s.id, s.inspect_no, p.code AS product_code, p.name AS product_name, s.batch_no,
                  s.inspect_date, s.maintain_type, s.check_qty,
                  s.appearance_ok, s.packaging_ok, s.label_ok, s.expiry_ok, s.hygiene_ok,
                  s.storage_cond_ok, s.recheck_needed, s.conclusion, s.action_taken,
                  s.batch_locked, s.inspector_name
           FROM stock_inspections s LEFT JOIN products p ON p.id = s.product_id
           ORDER BY s.created_at DESC LIMIT 100"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

// ===== 8. 其它入库 (KCYB) 与 其它出库 (KCSB) =====

#[derive(Debug, Deserialize)]
pub struct OtherInReq {
    pub product_id: Uuid,
    pub batch_no: String,
    pub expiry_date: NaiveDate,
    pub production_date: Option<NaiveDate>,
    pub udi_code: Option<String>,
    pub qty: Decimal,
    pub unit_cost: Decimal,
    pub reason: String,
}

pub async fn create_other_in(State(state): State<AppState>, actor: AuthUser, Json(req): Json<OtherInReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:transfer:manage")?;
    let doc_no = state.redis.next_doc_no(actor.account_set, "QTRK").await?;
    let mut tx = actor.pool(&state).begin().await?;
    let (wh_id, zone_id) = find_zone_by_type_tx(&mut tx, "QUALIFIED").await?;
    let batch_id = stock_in_tx(
        &mut tx, &actor, wh_id, zone_id, req.product_id, None,
        req.batch_no.trim(), "", None, req.udi_code.as_deref(),
        req.production_date, req.expiry_date, req.unit_cost, req.qty,
        "NORMAL", None, "IN_OTHER", &doc_no, None, Some(req.reason.trim()),
    ).await?;
    record_user_audit_tx(&mut tx, &actor, "OTHER_IN", "inventory_batch", Some(batch_id.to_string()), None, Some(json!({ "doc_no": doc_no, "batch_no": req.batch_no, "qty": req.qty, "reason": req.reason }))).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({ "batch_id": batch_id, "doc_no": doc_no, "message": format!("其它入库单 {} 已过账入库", doc_no) })))
}

#[derive(Debug, Deserialize)]
pub struct OtherOutReq {
    pub batch_id: Uuid,
    pub qty: Decimal,
    pub reason: String,
}

pub async fn create_other_out(State(state): State<AppState>, actor: AuthUser, Json(req): Json<OtherOutReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("warehouse:transfer:manage")?;
    let doc_no = state.redis.next_doc_no(actor.account_set, "QTCK").await?;
    let mut tx = actor.pool(&state).begin().await?;
    let (near_days, block_expired) = get_expiry_settings_tx(&mut tx).await?;
    let today = Local::now().date_naive();
    let batch_meta: (String, NaiveDate, String) = sqlx::query_as(
        "SELECT batch_no, expiry_date, status FROM inventory_batches WHERE id = $1",
    )
    .bind(req.batch_id)
    .fetch_one(&mut *tx)
    .await?;
    validate_outbound_batch(today, &batch_meta.0, batch_meta.1, near_days, block_expired, &batch_meta.2)?;
    let (_, _, _, bno, _, _) = stock_out_tx(
        &mut tx, &actor, req.batch_id, req.qty, "OUT_OTHER", &doc_no, None, Some(req.reason.trim()),
    ).await?;
    record_user_audit_tx(&mut tx, &actor, "OTHER_OUT", "inventory_batch", Some(req.batch_id.to_string()), None, Some(json!({ "doc_no": doc_no, "batch_no": bno, "qty": req.qty, "reason": req.reason }))).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({ "batch_id": req.batch_id, "doc_no": doc_no, "message": format!("其它出库单 {} 已过账扣库", doc_no) })))
}
