use axum::{
    extract::{Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::domain::expiry::validate_outbound_batch;
use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::services::inventory::{find_zone_by_type_tx, get_expiry_settings_tx, stock_in_tx, stock_out_tx};
use crate::state::AppState;

// ===== 1. 客户借出 (KHJC) 与公司借入 (GSJR) =====

#[derive(Debug, Deserialize)]
pub struct BorrowOrderItemInput {
    pub batch_id: Option<Uuid>,     // required for CUSTOMER_OUT
    pub product_id: Option<Uuid>,   // required for COMPANY_IN
    pub batch_no: Option<String>,   // required for COMPANY_IN
    pub production_date: Option<NaiveDate>,
    pub sterilization_batch: Option<String>,
    pub reg_cert_no: Option<String>,
    pub bin_code: Option<String>,
    pub tax_rate: Option<Decimal>,
    pub expiry_date: Option<NaiveDate>, // required for COMPANY_IN
    pub qty: Decimal,
    pub unit_cost: Option<Decimal>,
}

#[derive(Debug, Deserialize)]
pub struct CreateBorrowOrderReq {
    pub direction: String, // CUSTOMER_OUT | COMPANY_IN
    pub partner_id: Uuid,
    pub partner_name: Option<String>,
    pub warehouse_id: Option<Uuid>,
    pub dept_name: Option<String>,
    pub deposit_amount: Option<Decimal>,
    pub borrow_date: Option<NaiveDate>,
    pub due_return_date: Option<NaiveDate>,
    pub is_cold_chain: Option<bool>,
    pub shipper_name: Option<String>,
    pub ship_origin: Option<String>,
    pub ship_depart_time: Option<DateTime<Utc>>,
    pub transport_mode: Option<String>,
    pub temp_control_mode: Option<String>,
    pub temp_control_status: Option<String>,
    pub carrier_name: Option<String>,
    pub transit_temp_note: Option<String>,
    pub transit_temp_ok: Option<bool>,
    pub arrival_temp_c: Option<Decimal>,
    pub remark: Option<String>,
    pub items: Vec<BorrowOrderItemInput>,
}

#[derive(Debug, Deserialize)]
pub struct BorrowListQuery {
    pub direction: Option<String>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct BorrowHeaderDbRow {
    id: Uuid,
    borrow_no: String,
    direction: String,
    partner_id: Uuid,
    partner_name: String,
    warehouse_id: Option<Uuid>,
    warehouse_name: Option<String>,
    dept_name: Option<String>,
    deposit_amount: Decimal,
    total_qty: Decimal,
    total_amount: Decimal,
    borrow_date: NaiveDate,
    due_return_date: Option<NaiveDate>,
    status: String,
    is_cold_chain: bool,
    shipper_name: Option<String>,
    ship_origin: Option<String>,
    ship_depart_time: Option<DateTime<Utc>>,
    transport_mode: Option<String>,
    temp_control_mode: Option<String>,
    temp_control_status: Option<String>,
    carrier_name: Option<String>,
    transit_temp_note: Option<String>,
    transit_temp_ok: bool,
    arrival_temp_c: Option<Decimal>,
    operator_name: String,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct BorrowItemDbRow {
    id: Uuid,
    batch_id: Uuid,
    product_id: Uuid,
    product_name: Option<String>,
    batch_no: String,
    production_date: Option<NaiveDate>,
    sterilization_batch: Option<String>,
    reg_cert_no: Option<String>,
    bin_code: Option<String>,
    tax_rate: Decimal,
    expiry_date: NaiveDate,
    qty: Decimal,
    returned_qty: Decimal,
    unreturned_qty: Decimal,
    unit_cost: Decimal,
    line_amount: Decimal,
}

pub async fn list_borrowing_orders(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<BorrowListQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "sales:outbound:manage", "purchase:receive:manage", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let today = Local::now().date_naive();
    let rows: Vec<BorrowHeaderDbRow> = sqlx::query_as(
        r#"SELECT b.id, b.borrow_no, b.direction, b.partner_id, b.partner_name,
                  b.warehouse_id, w.name AS warehouse_name, b.dept_name,
                  b.deposit_amount, b.total_qty, b.total_amount,
                  b.borrow_date, b.due_return_date, b.status, b.is_cold_chain,
                  b.shipper_name, b.ship_origin, b.ship_depart_time, b.transport_mode,
                  b.temp_control_mode, b.temp_control_status, b.carrier_name,
                  b.transit_temp_note, b.transit_temp_ok, b.arrival_temp_c,
                  b.operator_name, b.remark, b.created_at
           FROM borrowing_orders b
           LEFT JOIN warehouses w ON w.id = b.warehouse_id
           WHERE ($1::text IS NULL OR b.direction = $1)
           ORDER BY b.created_at DESC"#,
    )
    .bind(q.direction.as_deref().filter(|s| !s.is_empty()))
    .fetch_all(pool)
    .await?;

    let mut out = Vec::new();
    for h in rows {
        let items: Vec<BorrowItemDbRow> = sqlx::query_as(
            r#"SELECT i.id, i.batch_id, i.product_id, p.name AS product_name, i.batch_no,
                      i.production_date, i.sterilization_batch, i.reg_cert_no, i.bin_code,
                      i.tax_rate, i.expiry_date, i.qty, i.returned_qty,
                      (i.qty - i.returned_qty) AS unreturned_qty, i.unit_cost, i.line_amount
               FROM borrowing_order_items i
               LEFT JOIN products p ON p.id=i.product_id
               WHERE i.borrow_id=$1"#,
        )
        .bind(h.id)
        .fetch_all(pool)
        .await?;
        let overdue_days = if h.status != "CLOSED" {
            h.due_return_date.map(|d| (today - d).num_days().max(0)).unwrap_or(0)
        } else {
            0
        };
        let mut v = serde_json::to_value(&h).unwrap_or_else(|_| json!({}));
        if let Some(obj) = v.as_object_mut() {
            obj.insert("overdue_days".to_string(), json!(overdue_days));
            obj.insert("items".to_string(), json!(items));
        }
        out.push(v);
    }
    Ok(Json(out))
}

pub async fn create_borrowing_order(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateBorrowOrderReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "sales:outbound:manage", "purchase:receive:manage"])?;
    if !matches!(req.direction.as_str(), "CUSTOMER_OUT" | "COMPANY_IN") {
        return Err(ApiError::BadRequest("direction 仅允许 CUSTOMER_OUT 或 COMPANY_IN".to_string()));
    }
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("借货单至少需要一条明细".to_string()));
    }
    let today = Local::now().date_naive();
    let prefix = if req.direction == "CUSTOMER_OUT" { "KHJC" } else { "GSJR" };
    let no = state.redis.next_doc_no(actor.account_set, prefix).await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let (near_days, block_expired) = get_expiry_settings_tx(&mut tx).await?;

    let partner_name = match req.partner_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(n) => n.to_string(),
        None => {
            if req.direction == "CUSTOMER_OUT" {
                sqlx::query_scalar::<_, String>("SELECT name FROM customers WHERE id=$1")
                    .bind(req.partner_id)
                    .fetch_optional(&mut *tx)
                    .await?
                    .unwrap_or_else(|| "未知客户".to_string())
            } else {
                sqlx::query_scalar::<_, String>("SELECT name FROM suppliers WHERE id=$1")
                    .bind(req.partner_id)
                    .fetch_optional(&mut *tx)
                    .await?
                    .unwrap_or_else(|| "未知供应商".to_string())
            }
        }
    };

    sqlx::query(
        r#"INSERT INTO borrowing_orders
            (id, borrow_no, direction, partner_id, partner_name, warehouse_id, dept_name,
             deposit_amount, borrow_date, due_return_date, status, is_cold_chain,
             shipper_name, ship_origin, ship_depart_time, transport_mode,
             temp_control_mode, temp_control_status, carrier_name, transit_temp_note,
             transit_temp_ok, arrival_temp_c, operator_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,COALESCE($9, CURRENT_DATE),$10,'OPEN',$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23)"#,
    )
    .bind(id).bind(&no).bind(&req.direction).bind(req.partner_id).bind(&partner_name)
    .bind(req.warehouse_id).bind(req.dept_name.as_deref()).bind(req.deposit_amount.unwrap_or(Decimal::ZERO))
    .bind(req.borrow_date).bind(req.due_return_date).bind(req.is_cold_chain.unwrap_or(false))
    .bind(req.shipper_name.as_deref()).bind(req.ship_origin.as_deref()).bind(req.ship_depart_time)
    .bind(req.transport_mode.as_deref()).bind(req.temp_control_mode.as_deref())
    .bind(req.temp_control_status.as_deref()).bind(req.carrier_name.as_deref())
    .bind(req.transit_temp_note.as_deref()).bind(req.transit_temp_ok.unwrap_or(true))
    .bind(req.arrival_temp_c).bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx)
    .await?;

    let mut warnings = Vec::new();
    let mut total_qty = Decimal::ZERO;
    let mut total_amount = Decimal::ZERO;

    if req.direction == "CUSTOMER_OUT" {
        for it in &req.items {
            let bid = it.batch_id.ok_or_else(|| ApiError::BadRequest("客户借出(KHJC)必须选择库存批次".to_string()))?;
            let meta: Option<(String, NaiveDate, String, Option<NaiveDate>, Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
                "SELECT batch_no, expiry_date, status, production_date, sterilization_batch, orig_reg_cert_no, bin_code FROM inventory_batches WHERE id=$1 FOR UPDATE",
            )
            .bind(bid)
            .fetch_optional(&mut *tx)
            .await?;
            let (bno, ed, b_status, pd, sb, rc, bc) = meta.ok_or_else(|| ApiError::NotFound("库存批次不存在".to_string()))?;

            if let Some(w) = validate_outbound_batch(today, &bno, ed, near_days, block_expired, &b_status)? {
                warnings.push(w);
            }

            let (_, _, prod_id, _, ucost, _) = stock_out_tx(
                &mut tx, &actor, bid, it.qty, "OUT_BORROW", &no, Some(id), Some(&format!("客户借出 {}", partner_name)),
            )
            .await?;
            let line_amt = (it.qty * ucost).round_dp(2);
            total_qty += it.qty;
            total_amount += line_amt;

            sqlx::query(
                r#"INSERT INTO borrowing_order_items
                    (id, borrow_id, batch_id, product_id, batch_no, production_date, sterilization_batch,
                     reg_cert_no, bin_code, tax_rate, expiry_date, qty, returned_qty, unit_cost, line_amount)
                   VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,0,$13,$14)"#,
            )
            .bind(Uuid::new_v4()).bind(id).bind(bid).bind(prod_id).bind(&bno)
            .bind(it.production_date.or(pd))
            .bind(it.sterilization_batch.as_deref().or(sb.as_deref()))
            .bind(it.reg_cert_no.as_deref().or(rc.as_deref()))
            .bind(it.bin_code.as_deref().or(bc.as_deref()))
            .bind(it.tax_rate.unwrap_or(Decimal::from(13)))
            .bind(ed).bind(it.qty).bind(ucost).bind(line_amt)
            .execute(&mut *tx)
            .await?;
        }
    } else {
        let (wh_id, z_id) = find_zone_by_type_tx(&mut tx, "QUALIFIED").await?;
        for it in &req.items {
            let pid = it.product_id.ok_or_else(|| ApiError::BadRequest("公司借入(GSJR)必须选择器械品种".to_string()))?;
            let bno = it.batch_no.as_deref().map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| ApiError::BadRequest("公司借入必须填写批号".to_string()))?;
            let ed = it.expiry_date.ok_or_else(|| ApiError::BadRequest("公司借入必须填写有效期".to_string()))?;
            if let Some(w) = validate_outbound_batch(today, bno, ed, near_days, true, "NORMAL")? {
                warnings.push(w);
            }
            let uc = it.unit_cost.unwrap_or(Decimal::ZERO);
            let bid = stock_in_tx(
                &mut tx, &actor, wh_id, z_id, pid, Some(req.partner_id), bno, "",
                it.sterilization_batch.as_deref(), None, it.production_date, ed, uc, it.qty, "NORMAL", None,
                "IN_BORROW", &no, Some(id), Some(&format!("公司借入 {}", partner_name)),
            )
            .await?;
            let line_amt = (it.qty * uc).round_dp(2);
            total_qty += it.qty;
            total_amount += line_amt;
            sqlx::query(
                r#"INSERT INTO borrowing_order_items
                    (id, borrow_id, batch_id, product_id, batch_no, production_date, sterilization_batch,
                     reg_cert_no, bin_code, tax_rate, expiry_date, qty, returned_qty, unit_cost, line_amount)
                   VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,0,$13,$14)"#,
            )
            .bind(Uuid::new_v4()).bind(id).bind(bid).bind(pid).bind(bno)
            .bind(it.production_date).bind(it.sterilization_batch.as_deref())
            .bind(it.reg_cert_no.as_deref()).bind(it.bin_code.as_deref())
            .bind(it.tax_rate.unwrap_or(Decimal::from(13)))
            .bind(ed).bind(it.qty).bind(uc).bind(line_amt)
            .execute(&mut *tx)
            .await?;
        }
    }

    sqlx::query("UPDATE borrowing_orders SET total_qty=$1, total_amount=$2 WHERE id=$3")
        .bind(total_qty).bind(total_amount).bind(id).execute(&mut *tx).await?;

    record_user_audit_tx(
        &mut tx, &actor, &format!("BORROW_{}", req.direction), "borrowing_order", Some(id.to_string()), None,
        Some(json!({ "borrow_no": no, "partner_name": partner_name, "warnings": warnings })),
    )
    .await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({
        "id": id, "borrow_no": no, "direction": req.direction, "warnings": warnings,
        "message": if req.direction == "CUSTOMER_OUT" { "客户借出单已过账扣减库存" } else { "公司借入单已过账入库" }
    })))
}

// ===== 2. 借出归还 (KHGH) 与借入归还 (GSGH) =====

#[derive(Debug, Deserialize)]
pub struct BorrowReturnItemInput {
    pub borrow_item_id: Uuid,
    pub qty: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct CreateBorrowReturnReq {
    pub borrow_id: Uuid,
    pub return_date: Option<NaiveDate>,
    pub remark: Option<String>,
    pub items: Vec<BorrowReturnItemInput>,
}

pub async fn list_borrowing_returns(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<BorrowListQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "sales:outbound:manage", "purchase:receive:manage", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, Uuid, String, String, String, NaiveDate, String, Option<String>, DateTime<Utc>)> =
        sqlx::query_as(
            r#"SELECT id, return_no, borrow_id, borrow_no, direction, partner_name, return_date, operator_name, remark, created_at
               FROM borrowing_returns
               WHERE ($1::text IS NULL OR direction = $1)
               ORDER BY created_at DESC"#,
        )
        .bind(q.direction.as_deref().filter(|s| !s.is_empty()))
        .fetch_all(pool)
        .await?;

    let mut out = Vec::new();
    for (id, no, bid, bno, dir, pn, rd, op, rem, ca) in rows {
        let items: Vec<(Uuid, Uuid, Uuid, Uuid, Option<String>, String, Decimal)> = sqlx::query_as(
            "SELECT i.id, i.borrow_item_id, i.batch_id, i.product_id, p.name, i.batch_no, i.qty
             FROM borrowing_return_items i LEFT JOIN products p ON p.id=i.product_id WHERE i.return_id=$1",
        )
        .bind(id)
        .fetch_all(pool)
        .await?;
        out.push(json!({
            "id": id, "return_no": no, "borrow_id": bid, "borrow_no": bno, "direction": dir,
            "partner_name": pn, "return_date": rd, "operator_name": op, "remark": rem, "created_at": ca,
            "items": items.into_iter().map(|(iid, biid, batch, pid, prod, bn, q)| json!({
                "id": iid, "borrow_item_id": biid, "batch_id": batch, "product_id": pid, "product_name": prod, "batch_no": bn, "qty": q
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

pub async fn create_borrowing_return(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateBorrowReturnReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "sales:outbound:manage", "purchase:receive:manage"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("归还单至少需要一条明细".to_string()));
    }
    let mut tx = actor.pool(&state).begin().await?;
    let hdr: Option<(String, String, String)> = sqlx::query_as(
        "SELECT borrow_no, direction, partner_name FROM borrowing_orders WHERE id=$1 FOR UPDATE",
    )
    .bind(req.borrow_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (borrow_no, borrow_dir, partner_name) = hdr.ok_or_else(|| ApiError::NotFound("原借货单不存在".to_string()))?;

    let ret_dir = if borrow_dir == "CUSTOMER_OUT" { "CUSTOMER_RETURN" } else { "COMPANY_RETURN" };
    let prefix = if ret_dir == "CUSTOMER_RETURN" { "KHGH" } else { "GSGH" };
    let ret_no = state.redis.next_doc_no(actor.account_set, prefix).await?;
    let ret_id = Uuid::new_v4();

    sqlx::query(
        r#"INSERT INTO borrowing_returns (id, return_no, borrow_id, borrow_no, direction, partner_name, return_date, operator_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,COALESCE($7, CURRENT_DATE),$8,$9)"#,
    )
    .bind(ret_id)
    .bind(&ret_no)
    .bind(req.borrow_id)
    .bind(&borrow_no)
    .bind(ret_dir)
    .bind(&partner_name)
    .bind(req.return_date)
    .bind(&actor.real_name)
    .bind(req.remark.as_deref())
    .execute(&mut *tx)
    .await?;

    for it in &req.items {
        if it.qty <= Decimal::ZERO {
            return Err(ApiError::BadRequest("归还数量必须大于 0".to_string()));
        }
        let line: Option<(Uuid, Uuid, String, NaiveDate, Decimal, Decimal, Decimal)> = sqlx::query_as(
            "SELECT batch_id, product_id, batch_no, expiry_date, qty, returned_qty, unit_cost
             FROM borrowing_order_items WHERE id=$1 AND borrow_id=$2 FOR UPDATE",
        )
        .bind(it.borrow_item_id)
        .bind(req.borrow_id)
        .fetch_optional(&mut *tx)
        .await?;
        let (batch_id, prod_id, bno, ed, total_q, ret_q, ucost) =
            line.ok_or_else(|| ApiError::BadRequest("原借货单行不存在".to_string()))?;
        let remain = total_q - ret_q;
        if it.qty > remain {
            return Err(ApiError::unprocessable(
                format!("防超还拦截：批次「{}」待归还数量仅剩 {}，尝试归还 {}", bno, remain, it.qty),
                Some(json!({ "batch_no": bno, "remaining": remain, "requested": it.qty })),
            ));
        }

        if ret_dir == "CUSTOMER_RETURN" {
            let meta: (Uuid, Uuid, Option<Uuid>, String, Option<String>, Option<String>, Option<NaiveDate>) =
                sqlx::query_as(
                    "SELECT warehouse_id, zone_id, supplier_id, serial_no, sterilization_batch, udi_code, production_date
                     FROM inventory_batches WHERE id=$1",
                )
                .bind(batch_id)
                .fetch_one(&mut *tx)
                .await?;
            stock_in_tx(
                &mut tx, &actor, meta.0, meta.1, prod_id, meta.2, &bno, &meta.3,
                meta.4.as_deref(), meta.5.as_deref(), meta.6, ed, ucost, it.qty,
                "NORMAL", None, "IN_BORROW_RET", &ret_no, Some(ret_id), Some(&format!("客户归还 {}", borrow_no)),
            )
            .await?;
        } else {
            stock_out_tx(
                &mut tx, &actor, batch_id, it.qty, "OUT_BORROW_RET", &ret_no, Some(ret_id),
                Some(&format!("公司借入归还 {}", borrow_no)),
            )
            .await?;
        }

        sqlx::query("UPDATE borrowing_order_items SET returned_qty = returned_qty + $1 WHERE id=$2")
            .bind(it.qty)
            .bind(it.borrow_item_id)
            .execute(&mut *tx)
            .await?;

        sqlx::query(
            "INSERT INTO borrowing_return_items (id, return_id, borrow_item_id, batch_id, product_id, batch_no, qty) VALUES ($1,$2,$3,$4,$5,$6,$7)",
        )
        .bind(Uuid::new_v4())
        .bind(ret_id)
        .bind(it.borrow_item_id)
        .bind(batch_id)
        .bind(prod_id)
        .bind(&bno)
        .bind(it.qty)
        .execute(&mut *tx)
        .await?;
    }

    // 刷新原借货单状态
    let rem_sum: (Decimal,) = sqlx::query_as(
        "SELECT COALESCE(SUM(qty - returned_qty), 0) FROM borrowing_order_items WHERE borrow_id=$1",
    )
    .bind(req.borrow_id)
    .fetch_one(&mut *tx)
    .await?;
    let new_status = if rem_sum.0 <= Decimal::ZERO { "CLOSED" } else { "PARTIAL_RETURNED" };
    sqlx::query("UPDATE borrowing_orders SET status=$1 WHERE id=$2")
        .bind(new_status)
        .bind(req.borrow_id)
        .execute(&mut *tx)
        .await?;

    record_user_audit_tx(
        &mut tx, &actor, ret_dir, "borrowing_return", Some(ret_id.to_string()), None,
        Some(json!({ "return_no": ret_no, "borrow_no": borrow_no, "new_order_status": new_status })),
    )
    .await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;
    Ok(Json(json!({
        "id": ret_id, "return_no": ret_no, "order_status": new_status,
        "message": format!("归还单已过账，原借货单状态更新为 {}", new_status)
    })))
}

// ===== 3. 4 张借货报表与 CSV 导出 =====

#[derive(Debug, Deserialize)]
pub struct BorrowReportQuery {
    pub report_type: Option<String>, // CUSTOMER_OUT | CUSTOMER_RETURN | COMPANY_IN | COMPANY_RETURN
    pub format: Option<String>,
}

pub async fn borrowing_reports(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<BorrowReportQuery>,
) -> ApiResult<Response> {
    actor.require_any_perm(&["warehouse:inventory:view", "report:trace:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rtype = q.report_type.as_deref().unwrap_or("CUSTOMER_OUT");
    let today = Local::now().date_naive();

    let (csv_header, data_rows): (&str, Vec<Value>) = match rtype {
        "CUSTOMER_OUT" | "COMPANY_IN" => {
            let rows: Vec<(String, String, NaiveDate, Option<NaiveDate>, String, Option<String>, String, Decimal, Decimal)> =
                sqlx::query_as(
                    r#"SELECT o.borrow_no, o.partner_name, o.borrow_date, o.due_return_date, o.status,
                              p.name, i.batch_no, i.qty, i.returned_qty
                       FROM borrowing_orders o
                       JOIN borrowing_order_items i ON i.borrow_id = o.id
                       LEFT JOIN products p ON p.id = i.product_id
                       WHERE o.direction = $1
                       ORDER BY o.borrow_date DESC, o.borrow_no DESC"#,
                )
                .bind(rtype)
                .fetch_all(pool)
                .await?;
            let list = rows
                .into_iter()
                .map(|(no, pn, bd, dd, st, prod, bno, qty, rq)| {
                    let unret = qty - rq;
                    let overdue = if unret > Decimal::ZERO {
                        dd.map(|d| (today - d).num_days().max(0)).unwrap_or(0)
                    } else {
                        0
                    };
                    json!({
                        "doc_no": no, "partner_name": pn, "biz_date": bd, "due_return_date": dd,
                        "status": st, "product_name": prod, "batch_no": bno,
                        "qty": qty, "returned_qty": rq, "unreturned_qty": unret, "overdue_days": overdue
                    })
                })
                .collect();
            ("单据号,往来单位,借货日期,应归还日期,状态,器械名称,批号,借货数量,已还数量,未还数量,逾期天数\n", list)
        }
        "CUSTOMER_RETURN" | "COMPANY_RETURN" => {
            let rows: Vec<(String, String, String, NaiveDate, Option<String>, String, Decimal)> =
                sqlx::query_as(
                    r#"SELECT r.return_no, r.borrow_no, r.partner_name, r.return_date,
                              p.name, i.batch_no, i.qty
                       FROM borrowing_returns r
                       JOIN borrowing_return_items i ON i.return_id = r.id
                       LEFT JOIN products p ON p.id = i.product_id
                       WHERE r.direction = $1
                       ORDER BY r.return_date DESC, r.return_no DESC"#,
                )
                .bind(rtype)
                .fetch_all(pool)
                .await?;
            let list = rows
                .into_iter()
                .map(|(rno, bno, pn, rd, prod, batch, q)| {
                    json!({
                        "doc_no": rno, "ref_borrow_no": bno, "partner_name": pn, "biz_date": rd,
                        "product_name": prod, "batch_no": batch, "qty": q
                    })
                })
                .collect();
            ("归还单号,关联借货单号,往来单位,归还日期,器械名称,批号,归还数量\n", list)
        }
        _ => return Err(ApiError::BadRequest("report_type 仅允许 CUSTOMER_OUT / CUSTOMER_RETURN / COMPANY_IN / COMPANY_RETURN".to_string())),
    };

    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("\u{feff}");
        csv.push_str(csv_header);
        for row in &data_rows {
            if matches!(rtype, "CUSTOMER_OUT" | "COMPANY_IN") {
                csv.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{},{},{}\n",
                    row["doc_no"].as_str().unwrap_or(""),
                    row["partner_name"].as_str().unwrap_or(""),
                    row["biz_date"].as_str().unwrap_or(""),
                    row["due_return_date"].as_str().unwrap_or(""),
                    row["status"].as_str().unwrap_or(""),
                    row["product_name"].as_str().unwrap_or(""),
                    row["batch_no"].as_str().unwrap_or(""),
                    row["qty"],
                    row["returned_qty"],
                    row["unreturned_qty"],
                    row["overdue_days"]
                ));
            } else {
                csv.push_str(&format!(
                    "{},{},{},{},{},{},{}\n",
                    row["doc_no"].as_str().unwrap_or(""),
                    row["ref_borrow_no"].as_str().unwrap_or(""),
                    row["partner_name"].as_str().unwrap_or(""),
                    row["biz_date"].as_str().unwrap_or(""),
                    row["product_name"].as_str().unwrap_or(""),
                    row["batch_no"].as_str().unwrap_or(""),
                    row["qty"]
                ));
            }
        }
        return Ok((
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                (header::CONTENT_DISPOSITION, "attachment; filename=\"borrowing_report.csv\""),
            ],
            csv,
        )
            .into_response());
    }

    Ok(Json(json!({ "report_type": rtype, "rows": data_rows })).into_response())
}
