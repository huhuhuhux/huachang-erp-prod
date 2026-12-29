use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::expiry::{classify_batch_expiry, validate_outbound_batch, ExpiryStatus};
use crate::domain::license::check_single_entity_license;
use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::services::inventory::{get_expiry_settings_tx, stock_out_tx};
use crate::services::workflow::submit_workflow_tx;
use crate::state::AppState;

/// 统一价税计算：(含税金额, 折扣额, 不含税单价, 不含税金额, 税额)
fn calc_line_tax(
    qty: Decimal,
    unit_price: Decimal,
    discount_rate: Decimal,
    tax_rate: Decimal,
) -> (Decimal, Decimal, Decimal, Decimal, Decimal) {
    let hundred = Decimal::from(100);
    let gross = (qty * unit_price).round_dp(2);
    let line_amount = (qty * unit_price * discount_rate / hundred).round_dp(2);
    let discount_amount = gross - line_amount;
    let divisor = Decimal::ONE + tax_rate / hundred;
    let amount_excl_tax = if divisor.is_zero() {
        line_amount
    } else {
        (line_amount / divisor).round_dp(2)
    };
    let tax_amount = line_amount - amount_excl_tax;
    let unit_price_excl_tax = if divisor.is_zero() {
        unit_price
    } else {
        (unit_price * discount_rate / hundred / divisor).round_dp(4)
    };
    (line_amount, discount_amount, unit_price_excl_tax, amount_excl_tax, tax_amount)
}

// ===== 1. 销售订单（QR-015 / XSDD 全字段） =====

#[derive(Debug, Deserialize)]
pub struct SoItemInput {
    pub product_id: Uuid,
    pub warehouse_id: Option<Uuid>,
    pub qty: Decimal,
    pub case_qty: Option<Decimal>,
    pub unit_price: Decimal,
    pub discount_rate: Option<Decimal>,
    pub tax_rate: Option<Decimal>,
    pub preferred_batch_no: Option<String>,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSoReq {
    pub customer_id: Uuid,
    pub warehouse_id: Option<Uuid>,
    pub order_date: Option<NaiveDate>,
    pub expected_ship_date: Option<NaiveDate>,
    pub shipping_address: Option<String>,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub pay_method: Option<String>,
    pub tax_type: Option<String>,
    pub currency: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub pre_receive_amount: Option<Decimal>,
    pub has_usage_req: Option<bool>,
    pub usage_requirement: Option<String>,
    pub approver_name: Option<String>,
    pub period_code: Option<String>,
    pub remark: Option<String>,
    pub items: Vec<SoItemInput>,
}

#[derive(Debug, Serialize, FromRow)]
struct SoHeaderRow {
    id: Uuid,
    so_no: String,
    customer_id: Uuid,
    customer_name: Option<String>,
    customer_type: Option<String>,
    warehouse_id: Option<Uuid>,
    warehouse_name: Option<String>,
    order_date: NaiveDate,
    expected_ship_date: Option<NaiveDate>,
    shipping_address: Option<String>,
    contact_name: Option<String>,
    contact_phone: Option<String>,
    pay_method: String,
    tax_type: String,
    currency: String,
    exchange_rate: Decimal,
    pre_receive_amount: Decimal,
    has_usage_req: bool,
    total_cases: Decimal,
    total_qty: Decimal,
    subtotal_excl_tax: Decimal,
    total_tax: Decimal,
    total_discount: Decimal,
    total_amount: Decimal,
    approver_name: Option<String>,
    period_code: Option<String>,
    status: String,
    workflow_instance_id: Option<Uuid>,
    sales_rep_name: String,
    usage_requirement: Option<String>,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
struct SoItemRow {
    id: Uuid,
    so_id: Uuid,
    product_id: Uuid,
    warehouse_id: Option<Uuid>,
    product_code: Option<String>,
    product_name: Option<String>,
    spec: Option<String>,
    model: Option<String>,
    unit: Option<String>,
    manufacturer_name: Option<String>,
    reg_cert_no: Option<String>,
    qty: Decimal,
    case_qty: Decimal,
    shipped_qty: Decimal,
    unit_price: Decimal,
    discount_rate: Decimal,
    discount_amount: Decimal,
    tax_rate: Decimal,
    unit_price_excl_tax: Decimal,
    amount_excl_tax: Decimal,
    tax_amount: Decimal,
    line_amount: Decimal,
    preferred_batch_no: Option<String>,
    remark: Option<String>,
}

struct ComputedSoTotals {
    total_cases: Decimal,
    total_qty: Decimal,
    subtotal_excl_tax: Decimal,
    total_tax: Decimal,
    total_discount: Decimal,
    total_amount: Decimal,
}

fn compute_so_totals(items: &[SoItemInput]) -> ApiResult<ComputedSoTotals> {
    let hundred = Decimal::from(100);
    let default_tax = Decimal::from(13);
    let mut total_cases = Decimal::ZERO;
    let mut total_qty = Decimal::ZERO;
    let mut subtotal_excl_tax = Decimal::ZERO;
    let mut total_tax = Decimal::ZERO;
    let mut total_discount = Decimal::ZERO;
    let mut total_amount = Decimal::ZERO;
    for it in items {
        if it.qty <= Decimal::ZERO {
            return Err(ApiError::unprocessable("销售数量必须大于 0".to_string(), None));
        }
        if it.unit_price < Decimal::ZERO {
            return Err(ApiError::unprocessable("销售单价不能为负数".to_string(), None));
        }
        let disc = it.discount_rate.unwrap_or(hundred);
        if disc < Decimal::ZERO || disc > hundred {
            return Err(ApiError::unprocessable("折扣率必须在 0% ~ 100% 之间".to_string(), None));
        }
        let tax_r = it.tax_rate.unwrap_or(default_tax);
        if tax_r < Decimal::ZERO || tax_r > hundred {
            return Err(ApiError::unprocessable("税率必须在 0% ~ 100% 之间".to_string(), None));
        }
        let (line_amt, disc_amt, _up_ex, amt_ex, tax_amt) =
            calc_line_tax(it.qty, it.unit_price, disc, tax_r);
        total_cases += it.case_qty.unwrap_or(Decimal::ZERO);
        total_qty += it.qty;
        subtotal_excl_tax += amt_ex;
        total_tax += tax_amt;
        total_discount += disc_amt;
        total_amount += line_amt;
    }
    Ok(ComputedSoTotals {
        total_cases,
        total_qty,
        subtotal_excl_tax,
        total_tax,
        total_discount,
        total_amount,
    })
}

pub async fn list_sales_orders(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "sales:outbound:manage"])?;
    let pool = actor.pool(&state);

    let orders: Vec<SoHeaderRow> = sqlx::query_as(
        r#"SELECT o.id, o.so_no, o.customer_id, c.name AS customer_name, c.customer_type,
                  o.warehouse_id, w.name AS warehouse_name, o.order_date, o.expected_ship_date,
                  o.shipping_address, o.contact_name, o.contact_phone, o.pay_method, o.tax_type,
                  o.currency, o.exchange_rate, o.pre_receive_amount, o.has_usage_req,
                  o.total_cases, o.total_qty, o.subtotal_excl_tax, o.total_tax,
                  o.total_discount, o.total_amount, o.approver_name, o.period_code,
                  o.status, o.workflow_instance_id, o.sales_rep_name, o.usage_requirement,
                  o.remark, o.created_at
           FROM sales_orders o
           LEFT JOIN customers c ON c.id = o.customer_id
           LEFT JOIN warehouses w ON w.id = o.warehouse_id
           ORDER BY o.created_at DESC"#,
    )
    .fetch_all(pool)
    .await?;

    let ids: Vec<Uuid> = orders.iter().map(|o| o.id).collect();
    let items: Vec<SoItemRow> = if ids.is_empty() {
        vec![]
    } else {
        sqlx::query_as(
            r#"SELECT i.id, i.so_id, i.product_id, i.warehouse_id,
                      p.code AS product_code, p.name AS product_name,
                      p.spec, p.model, p.unit, m.name AS manufacturer_name, p.reg_cert_no,
                      i.qty, i.case_qty, i.shipped_qty, i.unit_price,
                      i.discount_rate, i.discount_amount, i.tax_rate,
                      i.unit_price_excl_tax, i.amount_excl_tax, i.tax_amount, i.line_amount,
                      i.preferred_batch_no, i.remark
               FROM sales_order_items i
               LEFT JOIN products p ON p.id = i.product_id
               LEFT JOIN manufacturers m ON m.id = p.manufacturer_id
               WHERE i.so_id = ANY($1)"#,
        )
        .bind(&ids)
        .fetch_all(pool)
        .await?
    };

    let out = orders
        .into_iter()
        .map(|o| {
            let line_items: Vec<&SoItemRow> = items.iter().filter(|i| i.so_id == o.id).collect();
            let mut v = serde_json::to_value(&o).unwrap_or_else(|_| json!({}));
            if let Some(obj) = v.as_object_mut() {
                obj.insert("items".to_string(), json!(line_items));
            }
            v
        })
        .collect();
    Ok(Json(out))
}

pub async fn create_sales_order(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateSoReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:order:manage")?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("销售订单至少需要一条器械明细".to_string()));
    }
    let totals = compute_so_totals(&req.items)?;
    let so_no = state.redis.next_doc_no(actor.account_set, "XS").await?;
    let so_id = Uuid::new_v4();
    let order_date = req.order_date.unwrap_or_else(|| Local::now().date_naive());
    let period_code = req
        .period_code
        .clone()
        .unwrap_or_else(|| order_date.format("%Y-%m").to_string());
    let hundred = Decimal::from(100);
    let default_tax = Decimal::from(13);

    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO sales_orders
            (id, so_no, customer_id, warehouse_id, order_date, expected_ship_date,
             shipping_address, contact_name, contact_phone, pay_method, tax_type,
             currency, exchange_rate, pre_receive_amount, has_usage_req,
             total_cases, total_qty, subtotal_excl_tax, total_tax, total_discount, total_amount,
             approver_name, period_code, status, usage_requirement, sales_rep_id, sales_rep_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,'DRAFT',$24,$25,$26,$27)"#,
    )
    .bind(so_id)
    .bind(&so_no)
    .bind(req.customer_id)
    .bind(req.warehouse_id)
    .bind(order_date)
    .bind(req.expected_ship_date)
    .bind(req.shipping_address.as_deref())
    .bind(req.contact_name.as_deref())
    .bind(req.contact_phone.as_deref())
    .bind(req.pay_method.as_deref().unwrap_or("BANK"))
    .bind(req.tax_type.as_deref().unwrap_or("增值税专用发票"))
    .bind(req.currency.as_deref().unwrap_or("CNY"))
    .bind(req.exchange_rate.unwrap_or(Decimal::ONE))
    .bind(req.pre_receive_amount.unwrap_or(Decimal::ZERO))
    .bind(req.has_usage_req.unwrap_or(false))
    .bind(totals.total_cases)
    .bind(totals.total_qty)
    .bind(totals.subtotal_excl_tax)
    .bind(totals.total_tax)
    .bind(totals.total_discount)
    .bind(totals.total_amount)
    .bind(req.approver_name.as_deref())
    .bind(&period_code)
    .bind(req.usage_requirement.as_deref())
    .bind(actor.user_id)
    .bind(&actor.real_name)
    .bind(req.remark.as_deref())
    .execute(&mut *tx)
    .await?;

    for it in &req.items {
        let disc = it.discount_rate.unwrap_or(hundred);
        let tax_r = it.tax_rate.unwrap_or(default_tax);
        let (amt, disc_amt, up_ex, amt_ex, tax_amt) =
            calc_line_tax(it.qty, it.unit_price, disc, tax_r);
        sqlx::query(
            r#"INSERT INTO sales_order_items
                (id, so_id, product_id, warehouse_id, qty, case_qty, unit_price,
                 discount_rate, discount_amount, tax_rate, unit_price_excl_tax,
                 amount_excl_tax, tax_amount, line_amount, preferred_batch_no, remark)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)"#,
        )
        .bind(Uuid::new_v4())
        .bind(so_id)
        .bind(it.product_id)
        .bind(it.warehouse_id.or(req.warehouse_id))
        .bind(it.qty)
        .bind(it.case_qty.unwrap_or(Decimal::ZERO))
        .bind(it.unit_price)
        .bind(disc)
        .bind(disc_amt)
        .bind(tax_r)
        .bind(up_ex)
        .bind(amt_ex)
        .bind(tax_amt)
        .bind(amt)
        .bind(it.preferred_batch_no.as_deref())
        .bind(it.remark.as_deref())
        .execute(&mut *tx)
        .await?;
        let _ = crate::routes::sales_ext::upsert_customer_price_memory_tx(&mut tx, req.customer_id, it.product_id, it.unit_price, Some(&so_no)).await?;
    }

    record_user_audit_tx(
        &mut tx,
        &actor,
        "CREATE",
        "sales_order",
        Some(so_id.to_string()),
        None,
        Some(json!({
            "so_no": so_no,
            "total_amount": totals.total_amount,
            "subtotal_excl_tax": totals.subtotal_excl_tax,
            "total_tax": totals.total_tax
        })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "id": so_id,
        "so_no": so_no,
        "total_amount": totals.total_amount,
        "subtotal_excl_tax": totals.subtotal_excl_tax,
        "total_tax": totals.total_tax,
        "message": "销售订单草稿已创建"
    })))
}

pub async fn update_sales_order(State(state): State<AppState>, actor: AuthUser, Path(so_id): Path<Uuid>, Json(req): Json<CreateSoReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:order:manage")?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("销售订单至少需要一条器械明细".to_string()));
    }
    let totals = compute_so_totals(&req.items)?;
    let hundred = Decimal::from(100);
    let default_tax = Decimal::from(13);

    let mut tx = actor.pool(&state).begin().await?;
    let cur: Option<(String, String)> = sqlx::query_as("SELECT so_no, status FROM sales_orders WHERE id = $1 FOR UPDATE")
        .bind(so_id).fetch_optional(&mut *tx).await?;
    let (so_no, status) = cur.ok_or_else(|| ApiError::NotFound("销售订单不存在".to_string()))?;
    if !matches!(status.as_str(), "DRAFT" | "RETURNED" | "REJECTED") {
        return Err(ApiError::unprocessable(format!("仅草稿/驳回状态的销售订单允许编辑（当前：{}）", status), None));
    }

    sqlx::query(
        r#"UPDATE sales_orders
           SET customer_id=$1, warehouse_id=$2, order_date=COALESCE($3,order_date),
               expected_ship_date=$4, shipping_address=$5, contact_name=$6, contact_phone=$7,
               pay_method=COALESCE($8,pay_method), tax_type=COALESCE($9,tax_type),
               currency=COALESCE($10,currency), exchange_rate=COALESCE($11,exchange_rate),
               pre_receive_amount=COALESCE($12,pre_receive_amount),
               has_usage_req=COALESCE($13,has_usage_req),
               total_cases=$14, total_qty=$15, subtotal_excl_tax=$16, total_tax=$17,
               total_discount=$18, total_amount=$19,
               approver_name=$20, period_code=COALESCE($21,period_code),
               usage_requirement=$22, remark=$23, status='DRAFT', updated_at=NOW()
           WHERE id=$24"#,
    )
    .bind(req.customer_id)
    .bind(req.warehouse_id)
    .bind(req.order_date)
    .bind(req.expected_ship_date)
    .bind(req.shipping_address.as_deref())
    .bind(req.contact_name.as_deref())
    .bind(req.contact_phone.as_deref())
    .bind(req.pay_method.as_deref())
    .bind(req.tax_type.as_deref())
    .bind(req.currency.as_deref())
    .bind(req.exchange_rate)
    .bind(req.pre_receive_amount)
    .bind(req.has_usage_req)
    .bind(totals.total_cases)
    .bind(totals.total_qty)
    .bind(totals.subtotal_excl_tax)
    .bind(totals.total_tax)
    .bind(totals.total_discount)
    .bind(totals.total_amount)
    .bind(req.approver_name.as_deref())
    .bind(req.period_code.as_deref())
    .bind(req.usage_requirement.as_deref())
    .bind(req.remark.as_deref())
    .bind(so_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM sales_order_items WHERE so_id = $1").bind(so_id).execute(&mut *tx).await?;
    for it in &req.items {
        let disc = it.discount_rate.unwrap_or(hundred);
        let tax_r = it.tax_rate.unwrap_or(default_tax);
        let (amt, disc_amt, up_ex, amt_ex, tax_amt) =
            calc_line_tax(it.qty, it.unit_price, disc, tax_r);
        sqlx::query(
            r#"INSERT INTO sales_order_items
                (id, so_id, product_id, warehouse_id, qty, case_qty, unit_price,
                 discount_rate, discount_amount, tax_rate, unit_price_excl_tax,
                 amount_excl_tax, tax_amount, line_amount, preferred_batch_no, remark)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)"#,
        )
        .bind(Uuid::new_v4())
        .bind(so_id)
        .bind(it.product_id)
        .bind(it.warehouse_id.or(req.warehouse_id))
        .bind(it.qty)
        .bind(it.case_qty.unwrap_or(Decimal::ZERO))
        .bind(it.unit_price)
        .bind(disc)
        .bind(disc_amt)
        .bind(tax_r)
        .bind(up_ex)
        .bind(amt_ex)
        .bind(tax_amt)
        .bind(amt)
        .bind(it.preferred_batch_no.as_deref())
        .bind(it.remark.as_deref())
        .execute(&mut *tx)
        .await?;
    }
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "sales_order", Some(so_id.to_string()), None, Some(json!({ "so_no": so_no, "total_amount": totals.total_amount }))).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "id": so_id,
        "so_no": so_no,
        "total_amount": totals.total_amount,
        "message": "销售订单已更新"
    })))
}

#[derive(Debug, Deserialize)]
pub struct VoidSoReq {
    pub reason: Option<String>,
}

pub async fn void_sales_order(State(state): State<AppState>, actor: AuthUser, Path(so_id): Path<Uuid>, Json(req): Json<VoidSoReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:order:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let cur: Option<(String, String)> = sqlx::query_as("SELECT so_no, status FROM sales_orders WHERE id = $1 FOR UPDATE")
        .bind(so_id).fetch_optional(&mut *tx).await?;
    let (so_no, status) = cur.ok_or_else(|| ApiError::NotFound("销售订单不存在".to_string()))?;
    if matches!(status.as_str(), "SHIPPED" | "VOID") {
        return Err(ApiError::unprocessable(format!("销售订单 {} 当前状态 [{}] 禁止作废", so_no, status), None));
    }
    let rem = req.reason.as_deref().unwrap_or("人工取消作废");
    sqlx::query("UPDATE sales_orders SET status='VOID', remark=COALESCE(remark,'') || ' [作废:' || $1 || ']', updated_at=NOW() WHERE id=$2")
        .bind(rem).bind(so_id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "VOID", "sales_order", Some(so_id.to_string()), Some(json!({ "status": status })), Some(json!({ "status": "VOID", "reason": rem }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": so_id, "so_no": so_no, "status": "VOID", "message": format!("销售订单 {} 已作废", so_no) })))
}

#[derive(Debug, FromRow)]
struct SoForPushRow {
    so_no: String,
    customer_id: Uuid,
    status: String,
    warehouse_id: Option<Uuid>,
    shipping_address: Option<String>,
    contact_name: Option<String>,
    contact_phone: Option<String>,
    pay_method: String,
    tax_type: String,
    currency: String,
    exchange_rate: Decimal,
    has_usage_req: bool,
}

#[derive(Debug, FromRow)]
struct SoItemForPushRow {
    id: Uuid,
    product_id: Uuid,
    product_name: Option<String>,
    qty: Decimal,
    shipped_qty: Decimal,
    unit_price: Decimal,
    discount_rate: Decimal,
    tax_rate: Decimal,
}

#[derive(Debug, FromRow)]
struct BatchForOutboundRow {
    id: Uuid,
    product_id: Uuid,
    batch_no: String,
    serial_no: String,
    sterilization_batch: Option<String>,
    sterilization_expiry: Option<NaiveDate>,
    orig_reg_cert_no: Option<String>,
    udi_code: Option<String>,
    production_date: Option<NaiveDate>,
    expiry_date: NaiveDate,
    unit_cost: Decimal,
    qty_on_hand: Decimal,
    qty_reserved: Decimal,
    status: String,
}

/// 销售订单审批通过后一键按 FEFO 多行下推生成销售出库单（穿透灭菌/序列号/原注册证号并实时算税与毛利）
pub async fn push_outbound_from_so(State(state): State<AppState>, actor: AuthUser, Path(so_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:outbound:manage")?;
    let outbound_no = state.redis.next_doc_no(actor.account_set, "CK").await?;
    let outbound_id = Uuid::new_v4();
    let today = Local::now().date_naive();

    let mut tx = actor.pool(&state).begin().await?;
    let so: Option<SoForPushRow> = sqlx::query_as(
        r#"SELECT so_no, customer_id, status, warehouse_id, shipping_address, contact_name, contact_phone,
                  pay_method, tax_type, currency, exchange_rate, has_usage_req
           FROM sales_orders WHERE id = $1 FOR UPDATE"#,
    )
    .bind(so_id)
    .fetch_optional(&mut *tx)
    .await?;
    let so = so.ok_or_else(|| ApiError::NotFound("销售订单不存在".to_string()))?;
    if so.status != "APPROVED" {
        return Err(ApiError::unprocessable(format!("仅已审批通过的销售订单可下推 FEFO 出库（当前：{}）", so.status), None));
    }

    let (near_days, block_expired) = get_expiry_settings_tx(&mut tx).await?;
    let so_items: Vec<SoItemForPushRow> = sqlx::query_as(
        r#"SELECT i.id, i.product_id, p.name AS product_name, i.qty, i.shipped_qty,
                  i.unit_price, i.discount_rate, i.tax_rate
           FROM sales_order_items i
           LEFT JOIN products p ON p.id = i.product_id
           WHERE i.so_id = $1"#,
    )
    .bind(so_id)
    .fetch_all(&mut *tx)
    .await?;

    struct AllocLine {
        so_item_id: Uuid,
        batch_id: Uuid,
        product_id: Uuid,
        batch_no: String,
        serial_no: String,
        sterilization_batch: Option<String>,
        sterilization_expiry: Option<NaiveDate>,
        orig_reg_cert_no: Option<String>,
        udi_code: Option<String>,
        prod_date: Option<NaiveDate>,
        expiry_date: NaiveDate,
        qty: Decimal,
        unit_price: Decimal,
        discount_rate: Decimal,
        tax_rate: Decimal,
        unit_cost: Decimal,
        is_near: bool,
    }
    let mut allocs: Vec<AllocLine> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut total_qty = Decimal::ZERO;
    let mut subtotal_excl_tax = Decimal::ZERO;
    let mut total_tax = Decimal::ZERO;
    let mut total_discount = Decimal::ZERO;
    let mut total_amt = Decimal::ZERO;
    let mut total_cost = Decimal::ZERO;

    for si in so_items {
        let mut need = si.qty - si.shipped_qty;
        if need <= Decimal::ZERO {
            continue;
        }
        let label = si.product_name.unwrap_or_else(|| si.product_id.to_string());

        let batches: Vec<BatchForOutboundRow> = sqlx::query_as(
            r#"SELECT b.id, b.product_id, b.batch_no, b.serial_no,
                      b.sterilization_batch, b.sterilization_expiry,
                      COALESCE(b.orig_reg_cert_no, p.reg_cert_no) AS orig_reg_cert_no,
                      b.udi_code, b.production_date, b.expiry_date, b.unit_cost,
                      b.qty_on_hand, b.qty_reserved, b.status
               FROM inventory_batches b
               INNER JOIN warehouse_zones z ON z.id = b.zone_id
               LEFT JOIN products p ON p.id = b.product_id
               WHERE b.product_id = $1 AND z.is_sellable = TRUE AND b.status = 'NORMAL'
                 AND (b.qty_on_hand - b.qty_reserved) > 0
                 AND ($2 = FALSE OR b.expiry_date >= $3)
               ORDER BY b.expiry_date ASC, b.batch_no ASC
               FOR UPDATE OF b"#,
        )
        .bind(si.product_id)
        .bind(block_expired)
        .bind(today)
        .fetch_all(&mut *tx)
        .await?;

        for b in batches {
            if need <= Decimal::ZERO {
                break;
            }
            let avail = b.qty_on_hand - b.qty_reserved;
            let take = need.min(avail);
            let eval = classify_batch_expiry(today, b.expiry_date, near_days);
            let is_near = eval.status == ExpiryStatus::NearExpiry;
            if is_near {
                warnings.push(format!("近效期提醒：器械「{}」分配批号「{}」剩 {} 天", label, b.batch_no, eval.days_remaining));
            }
            let (line_amt, disc_amt, _up_ex, amt_ex, tax_amt) =
                calc_line_tax(take, si.unit_price, si.discount_rate, si.tax_rate);
            let cost_amt = (take * b.unit_cost).round_dp(2);
            total_qty += take;
            subtotal_excl_tax += amt_ex;
            total_tax += tax_amt;
            total_discount += disc_amt;
            total_amt += line_amt;
            total_cost += cost_amt;

            allocs.push(AllocLine {
                so_item_id: si.id,
                batch_id: b.id,
                product_id: b.product_id,
                batch_no: b.batch_no,
                serial_no: b.serial_no,
                sterilization_batch: b.sterilization_batch,
                sterilization_expiry: b.sterilization_expiry,
                orig_reg_cert_no: b.orig_reg_cert_no,
                udi_code: b.udi_code,
                prod_date: b.production_date,
                expiry_date: b.expiry_date,
                qty: take,
                unit_price: si.unit_price,
                discount_rate: si.discount_rate,
                tax_rate: si.tax_rate,
                unit_cost: b.unit_cost,
                is_near,
            });
            need -= take;
        }

        if need > Decimal::ZERO {
            return Err(ApiError::unprocessable(
                format!("FEFO 自动下推拦截：器械「{}」合格未过期可用库存不足，尚缺 {}！请先采购入库或检查过期锁定库存。", label, need),
                Some(json!({ "reason": "INSUFFICIENT_ELIGIBLE_STOCK", "product_id": si.product_id, "product_name": label, "shortage": need })),
            ));
        }
    }

    if allocs.is_empty() {
        return Err(ApiError::unprocessable("该销售订单已全部发运完成，无可下推数量", None));
    }

    let gross_profit = total_amt - total_cost;
    let has_near = !warnings.is_empty();
    sqlx::query(
        r#"INSERT INTO sales_outbounds
            (id, outbound_no, so_id, so_no, customer_id, warehouse_id, outbound_date,
             shipping_address, contact_name, contact_phone, pay_method, tax_type, currency,
             exchange_rate, has_usage_req, total_qty, subtotal_excl_tax, total_tax,
             total_discount, total_amount, total_cost, gross_profit,
             status, review_status, is_direct_ship, has_near_expiry, warnings_json,
             operator_id, operator_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,'POSTED','PENDING',FALSE,$23,$24,$25,$26,$27)"#,
    )
    .bind(outbound_id).bind(&outbound_no).bind(so_id).bind(&so.so_no).bind(so.customer_id)
    .bind(so.warehouse_id).bind(today)
    .bind(so.shipping_address.as_deref()).bind(so.contact_name.as_deref()).bind(so.contact_phone.as_deref())
    .bind(&so.pay_method).bind(&so.tax_type).bind(&so.currency).bind(so.exchange_rate)
    .bind(so.has_usage_req).bind(total_qty).bind(subtotal_excl_tax).bind(total_tax)
    .bind(total_discount).bind(total_amt).bind(total_cost).bind(gross_profit)
    .bind(has_near).bind(if has_near { Some(json!(warnings)) } else { None })
    .bind(actor.user_id).bind(&actor.real_name)
    .bind(format!("由销售订单 {} 按 FEFO 一键自动下推", so.so_no))
    .execute(&mut *tx)
    .await?;

    for line in &allocs {
        stock_out_tx(&mut tx, &actor, line.batch_id, line.qty, "OUT_SALES", &outbound_no, Some(outbound_id), Some("SO 一键下推 FEFO 出库")).await?;
        let (amt, disc_amt, up_ex, amt_ex, tax_amt) =
            calc_line_tax(line.qty, line.unit_price, line.discount_rate, line.tax_rate);
        let cost_amt = (line.qty * line.unit_cost).round_dp(2);
        let profit_amt = amt - cost_amt;
        sqlx::query(
            r#"INSERT INTO sales_outbound_items
                (id, outbound_id, so_item_id, batch_id, product_id, batch_no, serial_no,
                 sterilization_batch, sterilization_expiry, orig_reg_cert_no, udi_code,
                 production_date, expiry_date, qty, unit_price, discount_rate, discount_amount,
                 tax_rate, unit_price_excl_tax, amount_excl_tax, tax_amount,
                 unit_cost, cost_amount, line_amount, profit_amount, is_near_expiry)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26)"#,
        )
        .bind(Uuid::new_v4()).bind(outbound_id).bind(line.so_item_id).bind(line.batch_id).bind(line.product_id)
        .bind(&line.batch_no).bind(Some(line.serial_no.as_str()).filter(|s| !s.is_empty()))
        .bind(line.sterilization_batch.as_deref()).bind(line.sterilization_expiry)
        .bind(line.orig_reg_cert_no.as_deref()).bind(line.udi_code.as_deref())
        .bind(line.prod_date).bind(line.expiry_date).bind(line.qty)
        .bind(line.unit_price).bind(line.discount_rate).bind(disc_amt)
        .bind(line.tax_rate).bind(up_ex).bind(amt_ex).bind(tax_amt)
        .bind(line.unit_cost).bind(cost_amt).bind(amt).bind(profit_amt).bind(line.is_near)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE sales_order_items SET shipped_qty = shipped_qty + $1 WHERE id = $2")
            .bind(line.qty).bind(line.so_item_id).execute(&mut *tx).await?;
    }

    sqlx::query("UPDATE sales_orders SET status='SHIPPED', updated_at=NOW() WHERE id=$1").bind(so_id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "PUSH_OUTBOUND_FEFO", "sales_outbound", Some(outbound_id.to_string()), None, Some(json!({ "outbound_no": outbound_no, "so_no": so.so_no, "lines": allocs.len(), "total_amount": total_amt, "gross_profit": gross_profit }))).await?;
    tx.commit().await?;
    let _ = state.redis.invalidate_alerts(actor.account_set).await;

    Ok(Json(json!({
        "id": outbound_id,
        "outbound_no": outbound_no,
        "lines": allocs.len(),
        "total_amount": total_amt,
        "gross_profit": gross_profit,
        "warnings": warnings,
        "message": format!("已按 FEFO 自动分配 {} 行未过期批次并生成出库单 {}", allocs.len(), outbound_no)
    })))
}

pub async fn submit_sales_order(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:order:manage")?;
    let pool = actor.pool(&state);

    let so: Option<(String, Uuid, String, Option<String>)> =
        sqlx::query_as("SELECT so_no, customer_id, status, usage_requirement FROM sales_orders WHERE id = $1")
            .bind(id).fetch_optional(pool).await?;
    let (so_no, customer_id, status, order_usage) =
        so.ok_or_else(|| ApiError::NotFound("销售订单不存在".to_string()))?;
    if !matches!(status.as_str(), "DRAFT" | "RETURNED" | "REJECTED") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不允许提交", status)));
    }

    let cust: (String, Option<String>) =
        sqlx::query_as("SELECT customer_type, usage_requirement FROM customers WHERE id = $1")
            .bind(customer_id).fetch_one(pool).await?;
    if matches!(cust.0.as_str(), "RESEARCH" | "OTHER") {
        let has_usage = order_usage.as_deref().map(str::trim).filter(|s| !s.is_empty()).is_some()
            || cust.1.as_deref().map(str::trim).filter(|s| !s.is_empty()).is_some();
        if !has_usage {
            return Err(ApiError::unprocessable("合规拦截：科研机构/其他单位订单必须填写「使用需求说明」", None));
        }
    }

    let mut blockers = Vec::new();
    let mut warnings = Vec::new();
    let c_chk = check_single_entity_license(pool, "customer", customer_id).await?;
    blockers.extend(c_chk.blockers);
    warnings.extend(c_chk.warnings);

    let prod_rows: Vec<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT i.product_id, p.manufacturer_id FROM sales_order_items i JOIN products p ON p.id = i.product_id WHERE i.so_id = $1",
    ).bind(id).fetch_all(pool).await?;

    for (pid, mfg_id) in prod_rows {
        let p_chk = check_single_entity_license(pool, "product", pid).await?;
        blockers.extend(p_chk.blockers);
        warnings.extend(p_chk.warnings);
        if let Some(mid) = mfg_id {
            let m_chk = check_single_entity_license(pool, "manufacturer", mid).await?;
            blockers.extend(m_chk.blockers);
            warnings.extend(m_chk.warnings);
        }
    }

    if !blockers.is_empty() {
        return Err(ApiError::unprocessable(
            format!("证照合规硬拦截：销售单 {} 存在 {} 项已过期资质，禁止提交！", so_no, blockers.len()),
            Some(json!({ "blockers": blockers, "warnings": warnings })),
        ));
    }

    let mut tx = pool.begin().await?;
    let wf_res = submit_workflow_tx(&mut tx, &actor, "SALES_ORDER", id, &so_no, &format!("销售订单 {}", so_no)).await?;
    sqlx::query("UPDATE sales_orders SET status=$1, workflow_instance_id=$2, updated_at=NOW() WHERE id=$3")
        .bind(&wf_res.status).bind(wf_res.instance_id).bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "SUBMIT", "sales_order", Some(id.to_string()), None, Some(json!({ "status": wf_res.status, "auto_passed": wf_res.auto_passed }))).await?;
    tx.commit().await?;

    Ok(Json(json!({ "id": id, "so_no": so_no, "status": wf_res.status, "auto_passed": wf_res.auto_passed, "warnings": warnings, "message": wf_res.message })))
}

// ===== 2. 销售出库单（QR-009 / XSCK 全字段）：FEFO + 过期硬拦截 + 算税算毛利 =====

#[derive(Debug, Deserialize)]
pub struct OutboundItemInput {
    pub so_item_id: Option<Uuid>,
    pub batch_id: Uuid,
    pub qty: Decimal,
    pub case_qty: Option<Decimal>,
    pub unit_price: Decimal,
    pub discount_rate: Option<Decimal>,
    pub tax_rate: Option<Decimal>,
    pub pack_status: Option<String>,
    pub quality_status: Option<String>,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateOutboundReq {
    pub so_id: Option<Uuid>,
    pub customer_id: Uuid,
    pub warehouse_id: Option<Uuid>,
    pub outbound_date: Option<NaiveDate>,
    pub shipping_address: Option<String>,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub pay_method: Option<String>,
    pub due_settle_date: Option<NaiveDate>,
    pub tax_type: Option<String>,
    pub currency: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub cash_received: Option<Decimal>,
    pub invoice_no: Option<String>,
    pub transport_mode: Option<String>,
    pub temp_control_mode: Option<String>,
    pub transport_equipment: Option<String>,
    pub temp_record: Option<String>,
    pub has_usage_req: Option<bool>,
    pub is_direct_ship: Option<bool>,
    pub direct_supplier_id: Option<Uuid>,
    pub remark: Option<String>,
    pub items: Vec<OutboundItemInput>,
}

pub async fn create_sales_outbound(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateOutboundReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:outbound:manage")?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("销售出库单至少需要一条出库批次明细".to_string()));
    }

    let outbound_no = state.redis.next_doc_no(actor.account_set, "CK").await?;
    let outbound_id = Uuid::new_v4();
    let out_date = req.outbound_date.unwrap_or_else(|| Local::now().date_naive());
    let today = Local::now().date_naive();
    let hundred = Decimal::from(100);
    let default_tax = Decimal::from(13);

    let mut tx = actor.pool(&state).begin().await?;
    let (near_days, block_expired) = get_expiry_settings_tx(&mut tx).await?;

    let so_no: Option<String> = if let Some(sid) = req.so_id {
        sqlx::query_scalar("SELECT so_no FROM sales_orders WHERE id = $1").bind(sid).fetch_optional(&mut *tx).await?
    } else {
        None
    };

    let mut warnings: Vec<String> = Vec::new();
    let mut total_cases = Decimal::ZERO;
    let mut total_qty = Decimal::ZERO;
    let mut subtotal_excl_tax = Decimal::ZERO;
    let mut total_tax = Decimal::ZERO;
    let mut total_discount = Decimal::ZERO;
    let mut total_amt = Decimal::ZERO;
    let mut total_cost = Decimal::ZERO;

    struct CheckedLine {
        so_item_id: Option<Uuid>,
        batch_id: Uuid,
        product_id: Uuid,
        batch_no: String,
        serial_no: String,
        sterilization_batch: Option<String>,
        sterilization_expiry: Option<NaiveDate>,
        orig_reg_cert_no: Option<String>,
        udi_code: Option<String>,
        prod_date: Option<NaiveDate>,
        expiry_date: NaiveDate,
        qty: Decimal,
        case_qty: Decimal,
        unit_price: Decimal,
        discount_rate: Decimal,
        tax_rate: Decimal,
        unit_cost: Decimal,
        pack_status: String,
        quality_status: String,
        remark: Option<String>,
        is_near: bool,
    }
    let mut checked: Vec<CheckedLine> = Vec::new();

    for it in &req.items {
        if it.qty <= Decimal::ZERO {
            return Err(ApiError::BadRequest("出库数量必须大于 0".to_string()));
        }
        let b_row: Option<BatchForOutboundRow> = sqlx::query_as(
            r#"SELECT b.id, b.product_id, b.batch_no, b.serial_no,
                      b.sterilization_batch, b.sterilization_expiry,
                      COALESCE(b.orig_reg_cert_no, p.reg_cert_no) AS orig_reg_cert_no,
                      b.udi_code, b.production_date, b.expiry_date, b.unit_cost,
                      b.qty_on_hand, b.qty_reserved, b.status
               FROM inventory_batches b
               LEFT JOIN products p ON p.id = b.product_id
               WHERE b.id = $1 FOR UPDATE OF b"#,
        )
        .bind(it.batch_id)
        .fetch_optional(&mut *tx)
        .await?;

        let b = b_row.ok_or_else(|| ApiError::NotFound("指定的库存批次不存在".to_string()))?;

        if let Some(warn) = validate_outbound_batch(
            today,
            &b.batch_no,
            b.expiry_date,
            near_days,
            block_expired,
            &b.status,
        )? {
            warnings.push(warn);
        }

        let disc = it.discount_rate.unwrap_or(hundred);
        let tax_r = it.tax_rate.unwrap_or(default_tax);
        let (line_amt, disc_amt, _up_ex, amt_ex, tax_amt) =
            calc_line_tax(it.qty, it.unit_price, disc, tax_r);
        let cost_amt = (it.qty * b.unit_cost).round_dp(2);

        let is_near = classify_batch_expiry(today, b.expiry_date, near_days).status == ExpiryStatus::NearExpiry;
        total_cases += it.case_qty.unwrap_or(Decimal::ZERO);
        total_qty += it.qty;
        subtotal_excl_tax += amt_ex;
        total_tax += tax_amt;
        total_discount += disc_amt;
        total_amt += line_amt;
        total_cost += cost_amt;

        checked.push(CheckedLine {
            so_item_id: it.so_item_id,
            batch_id: it.batch_id,
            product_id: b.product_id,
            batch_no: b.batch_no,
            serial_no: b.serial_no,
            sterilization_batch: b.sterilization_batch,
            sterilization_expiry: b.sterilization_expiry,
            orig_reg_cert_no: b.orig_reg_cert_no,
            udi_code: b.udi_code,
            prod_date: b.production_date,
            expiry_date: b.expiry_date,
            qty: it.qty,
            case_qty: it.case_qty.unwrap_or(Decimal::ZERO),
            unit_price: it.unit_price,
            discount_rate: disc,
            tax_rate: tax_r,
            unit_cost: b.unit_cost,
            pack_status: it.pack_status.clone().unwrap_or_else(|| "完好".to_string()),
            quality_status: it.quality_status.clone().unwrap_or_else(|| "合格".to_string()),
            remark: it.remark.clone(),
            is_near,
        });
    }

    let gross_profit = total_amt - total_cost;
    let has_near = !warnings.is_empty();
    sqlx::query(
        r#"INSERT INTO sales_outbounds
            (id, outbound_no, so_id, so_no, customer_id, warehouse_id, outbound_date,
             shipping_address, contact_name, contact_phone, pay_method, due_settle_date,
             tax_type, currency, exchange_rate, cash_received, invoice_no,
             transport_mode, temp_control_mode, transport_equipment, temp_record, has_usage_req,
             total_cases, total_qty, subtotal_excl_tax, total_tax, total_discount,
             total_amount, total_cost, gross_profit,
             status, review_status, is_direct_ship, direct_supplier_id,
             has_near_expiry, warnings_json, operator_id, operator_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26,$27,$28,$29,$30,'POSTED','PENDING',$31,$32,$33,$34,$35,$36,$37)"#,
    )
    .bind(outbound_id).bind(&outbound_no).bind(req.so_id).bind(so_no.as_deref())
    .bind(req.customer_id).bind(req.warehouse_id).bind(out_date)
    .bind(req.shipping_address.as_deref()).bind(req.contact_name.as_deref()).bind(req.contact_phone.as_deref())
    .bind(req.pay_method.as_deref().unwrap_or("BANK")).bind(req.due_settle_date)
    .bind(req.tax_type.as_deref().unwrap_or("增值税专用发票"))
    .bind(req.currency.as_deref().unwrap_or("CNY"))
    .bind(req.exchange_rate.unwrap_or(Decimal::ONE))
    .bind(req.cash_received.unwrap_or(Decimal::ZERO))
    .bind(req.invoice_no.as_deref())
    .bind(req.transport_mode.as_deref())
    .bind(req.temp_control_mode.as_deref())
    .bind(req.transport_equipment.as_deref())
    .bind(req.temp_record.as_deref())
    .bind(req.has_usage_req.unwrap_or(false))
    .bind(total_cases).bind(total_qty).bind(subtotal_excl_tax).bind(total_tax)
    .bind(total_discount).bind(total_amt).bind(total_cost).bind(gross_profit)
    .bind(req.is_direct_ship.unwrap_or(false)).bind(req.direct_supplier_id)
    .bind(has_near).bind(if has_near { Some(json!(warnings)) } else { None })
    .bind(actor.user_id).bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx)
    .await?;

    for line in &checked {
        stock_out_tx(
            &mut tx, &actor, line.batch_id, line.qty, "OUT_SALES",
            &outbound_no, Some(outbound_id), Some("销售出库扣减（QR-009）"),
        ).await?;

        let (line_amt, disc_amt, up_ex, amt_ex, tax_amt) =
            calc_line_tax(line.qty, line.unit_price, line.discount_rate, line.tax_rate);
        let cost_amt = (line.qty * line.unit_cost).round_dp(2);
        let profit_amt = line_amt - cost_amt;
        sqlx::query(
            r#"INSERT INTO sales_outbound_items
                (id, outbound_id, so_item_id, batch_id, product_id, batch_no, serial_no,
                 sterilization_batch, sterilization_expiry, orig_reg_cert_no, udi_code,
                 production_date, expiry_date, qty, case_qty, unit_price,
                 discount_rate, discount_amount, tax_rate, unit_price_excl_tax,
                 amount_excl_tax, tax_amount, unit_cost, cost_amount, line_amount,
                 profit_amount, pack_status, quality_status, remark, is_near_expiry)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26,$27,$28,$29,$30)"#,
        )
        .bind(Uuid::new_v4()).bind(outbound_id).bind(line.so_item_id).bind(line.batch_id)
        .bind(line.product_id).bind(&line.batch_no)
        .bind(Some(line.serial_no.as_str()).filter(|s| !s.is_empty()))
        .bind(line.sterilization_batch.as_deref()).bind(line.sterilization_expiry)
        .bind(line.orig_reg_cert_no.as_deref()).bind(line.udi_code.as_deref())
        .bind(line.prod_date).bind(line.expiry_date).bind(line.qty).bind(line.case_qty)
        .bind(line.unit_price).bind(line.discount_rate).bind(disc_amt)
        .bind(line.tax_rate).bind(up_ex).bind(amt_ex).bind(tax_amt)
        .bind(line.unit_cost).bind(cost_amt).bind(line_amt).bind(profit_amt)
        .bind(&line.pack_status).bind(&line.quality_status).bind(line.remark.as_deref())
        .bind(line.is_near)
        .execute(&mut *tx)
        .await?;

        if let Some(so_item_id) = line.so_item_id {
            sqlx::query("UPDATE sales_order_items SET shipped_qty = shipped_qty + $1 WHERE id = $2")
                .bind(line.qty).bind(so_item_id).execute(&mut *tx).await?;
        }
    }

    if let Some(sid) = req.so_id {
        sqlx::query("UPDATE sales_orders SET status = 'SHIPPED', updated_at = NOW() WHERE id = $1")
            .bind(sid).execute(&mut *tx).await?;
    }

    record_user_audit_tx(
        &mut tx, &actor, "SALES_OUTBOUND_POST", "sales_outbound", Some(outbound_id.to_string()), None,
        Some(json!({ "outbound_no": outbound_no, "total_amount": total_amt, "total_cost": total_cost, "gross_profit": gross_profit, "has_near_expiry": has_near, "warnings": warnings })),
    ).await?;
    tx.commit().await?;

    let _ = state.redis.invalidate_alerts(actor.account_set).await;

    Ok(Json(json!({
        "id": outbound_id,
        "outbound_no": outbound_no,
        "total_amount": total_amt,
        "total_cost": total_cost,
        "gross_profit": gross_profit,
        "has_near_expiry": has_near,
        "warnings": warnings,
        "message": if has_near {
            "销售出库已过账（含近效期提醒，请优先发运并告知客户）"
        } else {
            "销售出库已过账，批次库存已扣减"
        }
    })))
}

#[derive(Debug, Serialize, FromRow)]
struct OutboundHeaderRow {
    id: Uuid,
    outbound_no: String,
    so_no: Option<String>,
    customer_id: Uuid,
    customer_name: Option<String>,
    warehouse_id: Option<Uuid>,
    warehouse_name: Option<String>,
    outbound_date: NaiveDate,
    shipping_address: Option<String>,
    contact_name: Option<String>,
    contact_phone: Option<String>,
    pay_method: String,
    due_settle_date: Option<NaiveDate>,
    tax_type: String,
    currency: String,
    exchange_rate: Decimal,
    cash_received: Decimal,
    invoice_no: Option<String>,
    transport_mode: Option<String>,
    temp_control_mode: Option<String>,
    transport_equipment: Option<String>,
    temp_record: Option<String>,
    has_usage_req: bool,
    total_cases: Decimal,
    total_qty: Decimal,
    subtotal_excl_tax: Decimal,
    total_tax: Decimal,
    total_discount: Decimal,
    total_amount: Decimal,
    total_cost: Decimal,
    gross_profit: Decimal,
    reviewer_name: Option<String>,
    status: String,
    review_status: String,
    has_near_expiry: bool,
    warnings: Option<Value>,
    operator_name: String,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
struct OutboundItemRow {
    id: Uuid,
    outbound_id: Uuid,
    batch_id: Uuid,
    product_id: Uuid,
    product_code: Option<String>,
    product_name: Option<String>,
    spec: Option<String>,
    model: Option<String>,
    unit: Option<String>,
    reg_cert_no: Option<String>,
    orig_reg_cert_no: Option<String>,
    manufacturer_name: Option<String>,
    batch_no: String,
    serial_no: Option<String>,
    sterilization_batch: Option<String>,
    sterilization_expiry: Option<NaiveDate>,
    udi_code: Option<String>,
    production_date: Option<NaiveDate>,
    expiry_date: NaiveDate,
    qty: Decimal,
    case_qty: Decimal,
    returned_qty: Decimal,
    unit_price: Decimal,
    discount_rate: Decimal,
    discount_amount: Decimal,
    tax_rate: Decimal,
    unit_price_excl_tax: Decimal,
    amount_excl_tax: Decimal,
    tax_amount: Decimal,
    unit_cost: Decimal,
    cost_amount: Decimal,
    line_amount: Decimal,
    profit_amount: Decimal,
    pack_status: String,
    quality_status: String,
    remark: Option<String>,
    is_near_expiry: bool,
}

pub async fn list_sales_outbounds(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:outbound:manage", "sales:review:manage", "sales:order:view", "report:gsp:view"])?;
    let pool = actor.pool(&state);

    let docs: Vec<OutboundHeaderRow> = sqlx::query_as(
        r#"SELECT o.id, o.outbound_no, o.so_no, o.customer_id, c.name AS customer_name,
                  o.warehouse_id, w.name AS warehouse_name, o.outbound_date,
                  o.shipping_address, o.contact_name, o.contact_phone, o.pay_method,
                  o.due_settle_date, o.tax_type, o.currency, o.exchange_rate,
                  o.cash_received, o.invoice_no, o.transport_mode, o.temp_control_mode,
                  o.transport_equipment, o.temp_record, o.has_usage_req,
                  o.total_cases, o.total_qty, o.subtotal_excl_tax, o.total_tax,
                  o.total_discount, o.total_amount, o.total_cost, o.gross_profit,
                  o.reviewer_name, o.status, o.review_status, o.has_near_expiry,
                  o.warnings_json AS warnings, o.operator_name, o.remark, o.created_at
           FROM sales_outbounds o
           LEFT JOIN customers c ON c.id = o.customer_id
           LEFT JOIN warehouses w ON w.id = o.warehouse_id
           ORDER BY o.created_at DESC"#,
    )
    .fetch_all(pool)
    .await?;

    let ids: Vec<Uuid> = docs.iter().map(|d| d.id).collect();
    let items: Vec<OutboundItemRow> = if ids.is_empty() {
        vec![]
    } else {
        sqlx::query_as(
            r#"SELECT i.id, i.outbound_id, i.batch_id, i.product_id,
                      p.code AS product_code, p.name AS product_name,
                      p.spec, p.model, p.unit, p.reg_cert_no,
                      COALESCE(i.orig_reg_cert_no, p.reg_cert_no) AS orig_reg_cert_no,
                      m.name AS manufacturer_name, i.batch_no, i.serial_no,
                      i.sterilization_batch, i.sterilization_expiry, i.udi_code,
                      i.production_date, i.expiry_date, i.qty, i.case_qty, i.returned_qty,
                      i.unit_price, i.discount_rate, i.discount_amount, i.tax_rate,
                      i.unit_price_excl_tax, i.amount_excl_tax, i.tax_amount,
                      i.unit_cost, i.cost_amount, i.line_amount, i.profit_amount,
                      i.pack_status, i.quality_status, i.remark, i.is_near_expiry
               FROM sales_outbound_items i
               LEFT JOIN products p ON p.id = i.product_id
               LEFT JOIN manufacturers m ON m.id = p.manufacturer_id
               WHERE i.outbound_id = ANY($1)"#,
        )
        .bind(&ids)
        .fetch_all(pool)
        .await?
    };

    let out = docs
        .into_iter()
        .map(|d| {
            let line_items: Vec<&OutboundItemRow> = items.iter().filter(|i| i.outbound_id == d.id).collect();
            let mut v = serde_json::to_value(&d).unwrap_or_else(|_| json!({}));
            if let Some(obj) = v.as_object_mut() {
                obj.insert("items".to_string(), json!(line_items));
            }
            v
        })
        .collect();
    Ok(Json(out))
}

#[derive(Debug, Deserialize)]
pub struct ExportQuery {
    pub format: Option<String>,
}

#[derive(Debug, FromRow)]
struct GspSalesRecordRow {
    outbound_no: String,
    outbound_date: NaiveDate,
    customer_name: Option<String>,
    product_code: Option<String>,
    product_name: Option<String>,
    batch_no: String,
    sterilization_batch: Option<String>,
    reg_cert_no: Option<String>,
    expiry_date: NaiveDate,
    qty: Decimal,
    unit_price: Decimal,
    review_status: String,
    operator_name: String,
}

pub async fn gsp_sales_records(State(state): State<AppState>, actor: AuthUser, Query(q): Query<ExportQuery>) -> ApiResult<Response> {
    actor.require_any_perm(&["report:gsp:view", "sales:order:view", "sales:outbound:manage"])?;
    let rows: Vec<GspSalesRecordRow> = sqlx::query_as(
        r#"SELECT o.outbound_no, o.outbound_date, c.name AS customer_name,
                  p.code AS product_code, p.name AS product_name, i.batch_no,
                  i.sterilization_batch, COALESCE(i.orig_reg_cert_no, p.reg_cert_no) AS reg_cert_no,
                  i.expiry_date, i.qty, i.unit_price, o.review_status, o.operator_name
           FROM sales_outbound_items i
           INNER JOIN sales_outbounds o ON o.id = i.outbound_id
           LEFT JOIN customers c ON c.id = o.customer_id
           LEFT JOIN products p ON p.id = i.product_id
           ORDER BY o.outbound_date DESC, o.created_at DESC"#,
    )
    .fetch_all(actor.pool(&state))
    .await?;

    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("\u{FEFF}出库单号,出库日期,客户,器械编码,器械名称,批号,灭菌批号,注册证号,有效期至,数量,单价,复核状态,制单人\n");
        for r in rows {
            csv.push_str(&format!(
                "\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",{},{},\"{}\",\"{}\"\n",
                r.outbound_no, r.outbound_date,
                r.customer_name.unwrap_or_default(),
                r.product_code.unwrap_or_default(),
                r.product_name.unwrap_or_default(),
                r.batch_no,
                r.sterilization_batch.unwrap_or_default(),
                r.reg_cert_no.unwrap_or_default(),
                r.expiry_date, r.qty, r.unit_price, r.review_status, r.operator_name
            ));
        }
        return Ok((
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/csv; charset=utf-8"), (header::CONTENT_DISPOSITION, "attachment; filename=\"GSP_sales_outbound_records.csv\"")],
            csv,
        ).into_response());
    }
    let out: Vec<Value> = rows.into_iter().map(|r| json!({
        "outbound_no": r.outbound_no, "outbound_date": r.outbound_date, "customer_name": r.customer_name,
        "product_code": r.product_code, "product_name": r.product_name, "batch_no": r.batch_no,
        "sterilization_batch": r.sterilization_batch, "reg_cert_no": r.reg_cert_no,
        "expiry_date": r.expiry_date, "qty": r.qty, "unit_price": r.unit_price,
        "review_status": r.review_status, "operator_name": r.operator_name
    })).collect();
    Ok(Json(out).into_response())
}

// ===== 3. 出库复核（QR-012 / 5项GSP复核开关）→ PASS 自动生成随货同行单（QR-006） =====

#[derive(Debug, Deserialize)]
pub struct CreateReviewReq {
    pub result: String, // PASS | FAIL
    pub check_qty_ok: Option<bool>,
    pub check_batch_ok: Option<bool>,
    pub check_cert_ok: Option<bool>,
    pub check_pack_ok: Option<bool>,
    pub check_temp_ok: Option<bool>,
    pub comment: Option<String>,
    pub lock_on_fail: Option<bool>,
}

pub async fn review_outbound(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(outbound_id): Path<Uuid>,
    Json(req): Json<CreateReviewReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:review:manage")?;
    if !matches!(req.result.as_str(), "PASS" | "FAIL") {
        return Err(ApiError::BadRequest("复核结论仅允许 PASS 或 FAIL".to_string()));
    }

    let review_no = state.redis.next_doc_no(actor.account_set, "FH").await?;
    let note_no = state.redis.next_doc_no(actor.account_set, "TX").await?;
    let review_id = Uuid::new_v4();

    let mut tx = actor.pool(&state).begin().await?;
    let ob: Option<(String, Uuid, Uuid, String, String)> = sqlx::query_as(
        "SELECT outbound_no, customer_id, operator_id, operator_name, review_status FROM sales_outbounds WHERE id = $1 FOR UPDATE",
    )
    .bind(outbound_id).fetch_optional(&mut *tx).await?;
    let (outbound_no, customer_id, maker_id, maker_name, cur_rev) =
        ob.ok_or_else(|| ApiError::NotFound("销售出库单不存在".to_string()))?;
    if cur_rev == "PASS" {
        return Err(ApiError::Conflict("该出库单已复核通过并生成随货同行单".to_string()));
    }

    let same_as_maker = maker_id == actor.user_id;
    sqlx::query(
        r#"INSERT INTO outbound_reviews
            (id, review_no, outbound_id, outbound_no, review_date, result,
             check_qty_ok, check_batch_ok, check_cert_ok, check_pack_ok, check_temp_ok,
             reviewer_id, reviewer_name, same_as_maker, comment)
           VALUES ($1,$2,$3,$4,CURRENT_DATE,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)"#,
    )
    .bind(review_id).bind(&review_no).bind(outbound_id).bind(&outbound_no).bind(&req.result)
    .bind(req.check_qty_ok.unwrap_or(true)).bind(req.check_batch_ok.unwrap_or(true))
    .bind(req.check_cert_ok.unwrap_or(true)).bind(req.check_pack_ok.unwrap_or(true))
    .bind(req.check_temp_ok.unwrap_or(true))
    .bind(actor.user_id).bind(&actor.real_name).bind(same_as_maker).bind(req.comment.as_deref())
    .execute(&mut *tx).await?;

    let mut delivery_note_id: Option<Uuid> = None;
    let mut delivery_note_no: Option<String> = None;

    if req.result == "PASS" {
        sqlx::query("UPDATE sales_outbounds SET status='REVIEWED', review_status='PASS', reviewer_name=$1, updated_at=NOW() WHERE id=$2")
            .bind(&actor.real_name).bind(outbound_id).execute(&mut *tx).await?;

        let comp_val: Option<(Value,)> = sqlx::query_as("SELECT value FROM system_settings WHERE key = 'company_name'").fetch_optional(&mut *tx).await?;
        let comp_name = comp_val.and_then(|(v,)| v.as_str().map(String::from)).unwrap_or_else(|| "深圳市华畅医疗创新有限公司".to_string());
        let cust_meta: (Option<String>, Option<String>, Option<String>) = sqlx::query_as("SELECT shipping_address, contact_name, contact_phone FROM customers WHERE id = $1").bind(customer_id).fetch_one(&mut *tx).await?;

        let dn_id = Uuid::new_v4();
        sqlx::query(
            r#"INSERT INTO delivery_notes (id, note_no, outbound_id, outbound_no, review_id, customer_id, ship_date, shipping_address, contact_name, contact_phone, company_name, maker_name, reviewer_name, remark)
               VALUES ($1,$2,$3,$4,$5,$6,CURRENT_DATE,$7,$8,$9,$10,$11,$12,$13)"#,
        )
        .bind(dn_id).bind(&note_no).bind(outbound_id).bind(&outbound_no).bind(review_id).bind(customer_id)
        .bind(cust_meta.0.as_deref()).bind(cust_meta.1.as_deref()).bind(cust_meta.2.as_deref())
        .bind(&comp_name).bind(&maker_name).bind(&actor.real_name).bind(req.comment.as_deref())
        .execute(&mut *tx).await?;
        delivery_note_id = Some(dn_id);
        delivery_note_no = Some(note_no.clone());
    } else {
        sqlx::query("UPDATE sales_outbounds SET status='REVIEW_FAILED', review_status='FAIL', reviewer_name=$1, updated_at=NOW() WHERE id=$2")
            .bind(&actor.real_name).bind(outbound_id).execute(&mut *tx).await?;
        if req.lock_on_fail.unwrap_or(false) {
            sqlx::query("UPDATE inventory_batches SET status='LOCKED', lock_reason='出库复核异常锁定', locked_by=$1, locked_at=NOW() WHERE id IN (SELECT batch_id FROM sales_outbound_items WHERE outbound_id = $2)")
                .bind(actor.user_id).bind(outbound_id).execute(&mut *tx).await?;
        }
    }

    record_user_audit_tx(
        &mut tx, &actor, "OUTBOUND_REVIEW", "outbound_review", Some(review_id.to_string()), None,
        Some(json!({ "review_no": review_no, "outbound_no": outbound_no, "result": req.result, "delivery_note_no": delivery_note_no, "same_as_maker": same_as_maker })),
    ).await?;
    tx.commit().await?;

    Ok(Json(json!({
        "review_id": review_id,
        "review_no": review_no,
        "result": req.result,
        "delivery_note_id": delivery_note_id,
        "delivery_note_no": delivery_note_no,
        "same_as_maker_warning": if same_as_maker { Some("提醒：复核人与制单人为同一人，GSP 建议双人分离复核") } else { None },
        "message": if req.result == "PASS" { format!("出库复核通过！已自动生成随货同行单 {}", note_no) } else { "复核不通过已记录异常".to_string() }
    })))
}

#[derive(Debug, Serialize, FromRow)]
struct ReviewDbRow {
    id: Uuid,
    review_no: String,
    outbound_id: Uuid,
    outbound_no: String,
    review_date: NaiveDate,
    result: String,
    check_qty_ok: bool,
    check_batch_ok: bool,
    check_cert_ok: bool,
    check_pack_ok: bool,
    check_temp_ok: bool,
    reviewer_name: String,
    same_as_maker: bool,
    comment: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_reviews(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:review:manage", "sales:outbound:manage"])?;
    let rows: Vec<ReviewDbRow> = sqlx::query_as(
        r#"SELECT id, review_no, outbound_id, outbound_no, review_date, result,
                  check_qty_ok, check_batch_ok, check_cert_ok, check_pack_ok, check_temp_ok,
                  reviewer_name, same_as_maker, comment, created_at
           FROM outbound_reviews ORDER BY created_at DESC"#,
    )
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

// ===== 4. 随货同行单（QR-006） =====

pub async fn list_delivery_notes(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:delivery:manage", "sales:outbound:manage", "sales:review:manage", "print:execute"])?;
    let rows: Vec<(Uuid, String, Uuid, String, Option<String>, NaiveDate, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> =
        sqlx::query_as(
            r#"SELECT d.id, d.note_no, d.outbound_id, d.outbound_no, c.name, d.ship_date, d.company_name,
                      d.shipping_address, d.contact_name, d.contact_phone, d.maker_name, d.reviewer_name
               FROM delivery_notes d LEFT JOIN customers c ON c.id = d.customer_id ORDER BY d.created_at DESC"#,
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, oid, ono, cn, sd, comp, addr, ct, cp, mk, rv)| json!({
        "id": id, "note_no": no, "outbound_id": oid, "outbound_no": ono, "customer_name": cn,
        "ship_date": sd, "company_name": comp, "shipping_address": addr,
        "contact_name": ct, "contact_phone": cp, "maker_name": mk, "reviewer_name": rv
    })).collect()))
}

// ===== 5. 运输承运与冷链签收 =====

#[derive(Debug, Deserialize)]
pub struct CreateShipmentReq {
    pub delivery_note_id: Uuid,
    pub carrier_id: Uuid,
    pub tracking_no: Option<String>,
    pub entrust_no: Option<String>,
    pub vehicle_plate: Option<String>,
    pub cold_box_code: Option<String>,
    pub transport_mode: Option<String>,
    pub ship_address: Option<String>,
    pub receive_address: Option<String>,
    pub receiver_contact: Option<String>,
    pub receiver_phone: Option<String>,
    pub required_arrive_at: Option<DateTime<Utc>>,
    pub transit_hours: Option<Decimal>,
    pub distance_km: Option<Decimal>,
    pub depart_temp_c: Option<Decimal>,
    pub max_temp_c: Option<Decimal>,
    pub min_temp_c: Option<Decimal>,
    pub avg_temp_c: Option<Decimal>,
    pub ambient_temp_c: Option<Decimal>,
    pub remark: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
struct ShipmentDbRow {
    id: Uuid,
    shipment_no: String,
    delivery_note_id: Uuid,
    delivery_note_no: String,
    carrier_name: Option<String>,
    tracking_no: Option<String>,
    entrust_no: Option<String>,
    vehicle_plate: Option<String>,
    cold_box_code: Option<String>,
    transport_mode: String,
    ship_address: Option<String>,
    receive_address: Option<String>,
    receiver_contact: Option<String>,
    receiver_phone: Option<String>,
    required_arrive_at: Option<DateTime<Utc>>,
    transit_hours: Option<Decimal>,
    distance_km: Option<Decimal>,
    depart_temp_c: Option<Decimal>,
    arrival_temp_c: Option<Decimal>,
    max_temp_c: Option<Decimal>,
    min_temp_c: Option<Decimal>,
    avg_temp_c: Option<Decimal>,
    ambient_temp_c: Option<Decimal>,
    temp_abnormal: bool,
    signer_name: Option<String>,
    signed_at: Option<DateTime<Utc>>,
    status: String,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_shipments(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:transport:manage", "sales:delivery:manage", "sales:outbound:manage"])?;
    let rows: Vec<ShipmentDbRow> = sqlx::query_as(
        r#"SELECT s.id, s.shipment_no, s.delivery_note_id, s.delivery_note_no, c.name AS carrier_name,
                  s.tracking_no, s.entrust_no, s.vehicle_plate, s.cold_box_code, s.transport_mode,
                  s.ship_address, s.receive_address, s.receiver_contact, s.receiver_phone,
                  s.required_arrive_at, s.transit_hours, s.distance_km,
                  s.depart_temp_c, s.arrival_temp_c, s.max_temp_c, s.min_temp_c, s.avg_temp_c, s.ambient_temp_c,
                  s.temp_abnormal, s.signer_name, s.signed_at, s.status, s.remark, s.created_at
           FROM shipments s LEFT JOIN carriers c ON c.id = s.carrier_id ORDER BY s.created_at DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

pub async fn create_shipment(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateShipmentReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:transport:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "YS").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let dn_no: String = sqlx::query_scalar("SELECT note_no FROM delivery_notes WHERE id = $1").bind(req.delivery_note_id).fetch_one(&mut *tx).await?;
    sqlx::query(
        r#"INSERT INTO shipments
            (id, shipment_no, delivery_note_id, delivery_note_no, carrier_id, tracking_no,
             entrust_no, vehicle_plate, cold_box_code, transport_mode,
             ship_address, receive_address, receiver_contact, receiver_phone,
             required_arrive_at, transit_hours, distance_km, shipped_at,
             depart_temp_c, max_temp_c, min_temp_c, avg_temp_c, ambient_temp_c, status, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,NOW(),$18,$19,$20,$21,$22,'IN_TRANSIT',$23)"#,
    )
    .bind(id).bind(&no).bind(req.delivery_note_id).bind(&dn_no).bind(req.carrier_id)
    .bind(req.tracking_no.as_deref()).bind(req.entrust_no.as_deref())
    .bind(req.vehicle_plate.as_deref()).bind(req.cold_box_code.as_deref())
    .bind(req.transport_mode.as_deref().unwrap_or("NORMAL"))
    .bind(req.ship_address.as_deref()).bind(req.receive_address.as_deref())
    .bind(req.receiver_contact.as_deref()).bind(req.receiver_phone.as_deref())
    .bind(req.required_arrive_at).bind(req.transit_hours).bind(req.distance_km)
    .bind(req.depart_temp_c).bind(req.max_temp_c).bind(req.min_temp_c)
    .bind(req.avg_temp_c).bind(req.ambient_temp_c).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "shipment", Some(id.to_string()), None, Some(json!({ "shipment_no": no, "delivery_note_no": dn_no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "shipment_no": no, "message": "运输承运单已登记" })))
}

#[derive(Debug, Deserialize)]
pub struct SignShipmentReq {
    pub signer_name: String,
    pub arrival_temp_c: Option<Decimal>,
}

pub async fn sign_shipment(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<SignShipmentReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:transport:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let mode: String = sqlx::query_scalar("SELECT transport_mode FROM shipments WHERE id = $1").bind(id).fetch_one(&mut *tx).await?;
    let abn = if mode == "COLD" || mode == "COLD_CHAIN" {
        req.arrival_temp_c.map(|t| t < Decimal::from(2) || t > Decimal::from(8)).unwrap_or(false)
    } else {
        false
    };
    let status = if abn { "ABNORMAL" } else { "SIGNED" };
    sqlx::query("UPDATE shipments SET signer_name=$1, arrival_temp_c=$2, arrived_at=NOW(), signed_at=NOW(), temp_abnormal=$3, status=$4, updated_at=NOW() WHERE id=$5")
        .bind(req.signer_name.trim()).bind(req.arrival_temp_c).bind(abn).bind(status).bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "SIGN_SHIPMENT", "shipment", Some(id.to_string()), None, Some(json!({ "signer": req.signer_name, "temp_abnormal": abn }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "status": status, "temp_abnormal": abn, "message": if abn { "签收完成，注意：冷链到货温度越界（2~8℃）已标记异常！" } else { "客户已签收" } })))
}

// ===== 6. 售后服务（QR-018） & 客户投诉（QR-016） =====

#[derive(Debug, Deserialize)]
pub struct CreateAfterSaleReq {
    pub customer_id: Uuid,
    pub product_id: Option<Uuid>,
    pub batch_no: Option<String>,
    pub service_type: Option<String>,
    pub description: String,
    pub action_taken: Option<String>,
    pub result: Option<String>,
}

pub async fn list_after_sales(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:aftersale:manage", "sales:order:view"])?;
    let rows: Vec<(Uuid, String, Option<String>, Option<String>, Option<String>, String, NaiveDate, String, Option<String>, Option<String>, String, String)> =
        sqlx::query_as(
            r#"SELECT a.id, a.service_no, c.name, p.name, a.batch_no, a.service_type, a.service_date,
                      a.description, a.action_taken, a.result, a.status, a.handler_name
               FROM after_sales_records a
               LEFT JOIN customers c ON c.id = a.customer_id
               LEFT JOIN products p ON p.id = a.product_id
               ORDER BY a.created_at DESC"#,
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, cn, pn, bn, st, dt, desc, act, res, status, h)| json!({
        "id": id, "service_no": no, "customer_name": cn, "product_name": pn, "batch_no": bn,
        "service_type": st, "service_date": dt, "description": desc, "action_taken": act,
        "result": res, "status": status, "handler_name": h
    })).collect()))
}

pub async fn create_after_sale(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateAfterSaleReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:aftersale:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "SHFW").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO after_sales_records (id, service_no, customer_id, product_id, batch_no, service_type, description, action_taken, result, status, handler_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,'CLOSED',$10)"#,
    )
    .bind(id).bind(&no).bind(req.customer_id).bind(req.product_id).bind(req.batch_no.as_deref())
    .bind(req.service_type.as_deref().unwrap_or("FOLLOW_UP")).bind(req.description.trim())
    .bind(req.action_taken.as_deref()).bind(req.result.as_deref()).bind(&actor.real_name)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "after_sale", Some(id.to_string()), None, Some(json!({ "service_no": no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "service_no": no, "message": "售后服务档案已登记" })))
}

#[derive(Debug, Deserialize)]
pub struct UpdateAfterSaleReq {
    pub description: Option<String>,
    pub action_taken: Option<String>,
    pub result: Option<String>,
    pub qa_conclusion: Option<String>,
    pub status: Option<String>,
}

pub async fn update_after_sale(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<UpdateAfterSaleReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:aftersale:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let closed = req.status.as_deref() == Some("CLOSED");
    sqlx::query(
        "UPDATE after_sales_records SET description=COALESCE($1,description), action_taken=COALESCE($2,action_taken),
         result=COALESCE($3,result), qa_conclusion=COALESCE($4,qa_conclusion), status=COALESCE($5,status),
         closed_at=CASE WHEN $6 THEN NOW() ELSE closed_at END WHERE id=$7",
    )
    .bind(req.description.as_deref()).bind(req.action_taken.as_deref()).bind(req.result.as_deref())
    .bind(req.qa_conclusion.as_deref()).bind(req.status.as_deref()).bind(closed).bind(id)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "after_sale", Some(id.to_string()), None, Some(json!({ "status": req.status }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "售后服务档案已更新" })))
}

#[derive(Debug, Deserialize)]
pub struct CreateComplaintReq {
    pub customer_id: Uuid,
    pub product_id: Option<Uuid>,
    pub batch_no: Option<String>,
    pub severity: Option<String>,
    pub content: String,
    pub investigation: Option<String>,
    pub corrective_plan: Option<String>,
}

pub async fn list_complaints(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:aftersale:manage", "sales:order:view", "quality:adverse:manage"])?;
    let rows: Vec<(Uuid, String, Option<String>, Option<String>, Option<String>, NaiveDate, String, String, Option<String>, bool, String, String)> =
        sqlx::query_as(
            r#"SELECT cc.id, cc.complaint_no, c.name, p.name, cc.batch_no, cc.complaint_date, cc.severity,
                      cc.content, cc.corrective_plan, cc.need_qa, cc.status, cc.handler_name
               FROM customer_complaints cc
               LEFT JOIN customers c ON c.id = cc.customer_id
               LEFT JOIN products p ON p.id = cc.product_id
               ORDER BY cc.created_at DESC"#,
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, cn, pn, bn, dt, sev, content, cp, nq, st, h)| json!({
        "id": id, "complaint_no": no, "customer_name": cn, "product_name": pn, "batch_no": bn,
        "complaint_date": dt, "severity": sev, "content": content, "corrective_plan": cp,
        "need_qa": nq, "status": st, "handler_name": h
    })).collect()))
}

pub async fn create_complaint(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateComplaintReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:aftersale:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "TS").await?;
    let id = Uuid::new_v4();
    let sev = req.severity.as_deref().unwrap_or("MEDIUM");
    let need_qa = matches!(sev, "HIGH" | "CRITICAL");
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO customer_complaints (id, complaint_no, customer_id, product_id, batch_no, severity, content, investigation, corrective_plan, need_qa, status, handler_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,'OPEN',$11)"#,
    )
    .bind(id).bind(&no).bind(req.customer_id).bind(req.product_id).bind(req.batch_no.as_deref())
    .bind(sev).bind(req.content.trim()).bind(req.investigation.as_deref())
    .bind(req.corrective_plan.as_deref()).bind(need_qa).bind(&actor.real_name)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "customer_complaint", Some(id.to_string()), None, Some(json!({ "complaint_no": no, "severity": sev, "need_qa": need_qa }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "complaint_no": no, "need_qa": need_qa, "message": "客户投诉已登记" })))
}

#[derive(Debug, Deserialize)]
pub struct UpdateComplaintReq {
    pub investigation: Option<String>,
    pub corrective_plan: Option<String>,
    pub qa_conclusion: Option<String>,
    pub status: Option<String>, // OPEN | INVESTIGATING | CLOSED
}

pub async fn update_complaint(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<UpdateComplaintReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:aftersale:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let closed = req.status.as_deref() == Some("CLOSED");
    sqlx::query(
        "UPDATE customer_complaints SET investigation=COALESCE($1,investigation), corrective_plan=COALESCE($2,corrective_plan),
         qa_conclusion=COALESCE($3,qa_conclusion), status=COALESCE($4,status),
         closed_at=CASE WHEN $5 THEN NOW() ELSE closed_at END WHERE id=$6",
    )
    .bind(req.investigation.as_deref()).bind(req.corrective_plan.as_deref()).bind(req.qa_conclusion.as_deref())
    .bind(req.status.as_deref()).bind(closed).bind(id)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "customer_complaint", Some(id.to_string()), None, Some(json!({ "status": req.status }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "客户投诉处理状态已更新" })))
}
