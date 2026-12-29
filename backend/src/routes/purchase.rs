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

use crate::domain::expiry::{classify_batch_expiry, ExpiryStatus};
use crate::domain::license::check_single_entity_license;
use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::services::inventory::{
    find_zone_by_type_tx, get_expiry_settings_tx, set_batch_extra_attrs_tx, stock_in_tx,
    stock_out_tx,
};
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

// ===== 1. 采购订单（QR-036） =====

#[derive(Debug, Deserialize)]
pub struct PoItemInput {
    pub product_id: Uuid,
    pub warehouse_id: Option<Uuid>,
    pub qty: Decimal,
    pub case_qty: Option<Decimal>,
    pub pack_qty: Option<Decimal>,
    pub unit_price: Decimal,
    pub discount_rate: Option<Decimal>,
    pub tax_rate: Option<Decimal>,
    pub expected_batch_no: Option<String>,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePoReq {
    pub supplier_id: Uuid,
    pub warehouse_id: Option<Uuid>,
    pub order_date: Option<NaiveDate>,
    pub expected_date: Option<NaiveDate>,
    pub delivery_address: Option<String>,
    pub supplier_contact: Option<String>,
    pub supplier_phone: Option<String>,
    pub pay_method: Option<String>,
    pub tax_type: Option<String>,
    pub currency: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub prepay_amount: Option<Decimal>,
    pub linked_so_no: Option<String>,
    pub approver_name: Option<String>,
    pub period_code: Option<String>,
    pub remark: Option<String>,
    pub items: Vec<PoItemInput>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PoRow {
    pub id: Uuid,
    pub po_no: String,
    pub supplier_id: Uuid,
    pub supplier_name: Option<String>,
    pub warehouse_id: Option<Uuid>,
    pub warehouse_name: Option<String>,
    pub order_date: NaiveDate,
    pub expected_date: Option<NaiveDate>,
    pub delivery_address: Option<String>,
    pub supplier_contact: Option<String>,
    pub supplier_phone: Option<String>,
    pub pay_method: String,
    pub tax_type: String,
    pub currency: String,
    pub exchange_rate: Decimal,
    pub prepay_amount: Decimal,
    pub total_cases: Decimal,
    pub total_qty: Decimal,
    pub subtotal_excl_tax: Decimal,
    pub total_tax: Decimal,
    pub total_discount: Decimal,
    pub total_amount: Decimal,
    pub received_amount: Decimal,
    pub linked_so_no: Option<String>,
    pub approver_name: Option<String>,
    pub period_code: Option<String>,
    pub status: String,
    pub workflow_instance_id: Option<Uuid>,
    pub buyer_name: String,
    pub remark: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PoItemRow {
    pub id: Uuid,
    pub po_id: Uuid,
    pub product_id: Uuid,
    pub warehouse_id: Option<Uuid>,
    pub product_code: Option<String>,
    pub product_name: Option<String>,
    pub spec: Option<String>,
    pub model: Option<String>,
    pub pack_spec: Option<String>,
    pub unit: Option<String>,
    pub manufacturer_name: Option<String>,
    pub reg_cert_no: Option<String>,
    pub qty: Decimal,
    pub case_qty: Decimal,
    pub pack_qty: Decimal,
    pub received_qty: Decimal,
    pub unit_price: Decimal,
    pub discount_rate: Decimal,
    pub discount_amount: Decimal,
    pub tax_rate: Decimal,
    pub unit_price_excl_tax: Decimal,
    pub amount_excl_tax: Decimal,
    pub tax_amount: Decimal,
    pub line_amount: Decimal,
    pub received_amount: Decimal,
    pub expected_batch_no: Option<String>,
    pub remark: Option<String>,
}

pub async fn list_purchase_orders(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["purchase:order:view", "purchase:receive:manage", "purchase:inspect:manage"])?;
    let pool = actor.pool(&state);

    let orders: Vec<PoRow> = sqlx::query_as(
        r#"SELECT po.id, po.po_no, po.supplier_id, s.name AS supplier_name,
                  po.warehouse_id, w.name AS warehouse_name,
                  po.order_date, po.expected_date, po.delivery_address,
                  po.supplier_contact, po.supplier_phone, po.pay_method, po.tax_type,
                  po.currency, po.exchange_rate, po.prepay_amount,
                  po.total_cases, po.total_qty, po.subtotal_excl_tax, po.total_tax,
                  po.total_discount, po.total_amount, po.received_amount,
                  po.linked_so_no, po.approver_name, po.period_code,
                  po.status, po.workflow_instance_id, po.buyer_name, po.remark, po.created_at
           FROM purchase_orders po
           LEFT JOIN suppliers s ON s.id = po.supplier_id
           LEFT JOIN warehouses w ON w.id = po.warehouse_id
           ORDER BY po.created_at DESC"#,
    )
    .fetch_all(pool)
    .await?;

    let ids: Vec<Uuid> = orders.iter().map(|o| o.id).collect();
    let items: Vec<PoItemRow> = if ids.is_empty() {
        vec![]
    } else {
        sqlx::query_as(
            r#"SELECT i.id, i.po_id, i.product_id, i.warehouse_id,
                      p.code AS product_code, p.name AS product_name,
                      p.spec, p.model, p.pack_spec, p.unit,
                      m.name AS manufacturer_name, p.reg_cert_no,
                      i.qty, i.case_qty, i.pack_qty, i.received_qty,
                      i.unit_price, i.discount_rate, i.discount_amount, i.tax_rate,
                      i.unit_price_excl_tax, i.amount_excl_tax, i.tax_amount, i.line_amount,
                      i.received_amount, i.expected_batch_no, i.remark
               FROM purchase_order_items i
               LEFT JOIN products p ON p.id = i.product_id
               LEFT JOIN manufacturers m ON m.id = p.manufacturer_id
               WHERE i.po_id = ANY($1)"#,
        )
        .bind(&ids)
        .fetch_all(pool)
        .await?
    };

    let out = orders
        .into_iter()
        .map(|o| {
            let line_items: Vec<&PoItemRow> = items.iter().filter(|i| i.po_id == o.id).collect();
            json!({
                "id": o.id,
                "po_no": o.po_no,
                "supplier_id": o.supplier_id,
                "supplier_name": o.supplier_name,
                "warehouse_id": o.warehouse_id,
                "warehouse_name": o.warehouse_name,
                "order_date": o.order_date,
                "expected_date": o.expected_date,
                "delivery_address": o.delivery_address,
                "supplier_contact": o.supplier_contact,
                "supplier_phone": o.supplier_phone,
                "pay_method": o.pay_method,
                "tax_type": o.tax_type,
                "currency": o.currency,
                "exchange_rate": o.exchange_rate,
                "prepay_amount": o.prepay_amount,
                "total_cases": o.total_cases,
                "total_qty": o.total_qty,
                "subtotal_excl_tax": o.subtotal_excl_tax,
                "total_tax": o.total_tax,
                "total_discount": o.total_discount,
                "total_amount": o.total_amount,
                "received_amount": o.received_amount,
                "linked_so_no": o.linked_so_no,
                "approver_name": o.approver_name,
                "period_code": o.period_code,
                "status": o.status,
                "workflow_instance_id": o.workflow_instance_id,
                "buyer_name": o.buyer_name,
                "remark": o.remark,
                "created_at": o.created_at,
                "items": line_items
            })
        })
        .collect();
    Ok(Json(out))
}

struct ComputedPoTotals {
    total_cases: Decimal,
    total_qty: Decimal,
    subtotal_excl_tax: Decimal,
    total_tax: Decimal,
    total_discount: Decimal,
    total_amount: Decimal,
}

fn compute_po_totals(items: &[PoItemInput]) -> ApiResult<ComputedPoTotals> {
    let mut total_cases = Decimal::ZERO;
    let mut total_qty = Decimal::ZERO;
    let mut subtotal_excl_tax = Decimal::ZERO;
    let mut total_tax = Decimal::ZERO;
    let mut total_discount = Decimal::ZERO;
    let mut total_amount = Decimal::ZERO;
    let hundred = Decimal::from(100);
    let default_tax = Decimal::from(13);

    for it in items {
        if it.qty <= Decimal::ZERO {
            return Err(ApiError::unprocessable("采购数量必须大于 0".to_string(), None));
        }
        if it.unit_price < Decimal::ZERO {
            return Err(ApiError::unprocessable("采购单价不能为负数".to_string(), None));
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

    Ok(ComputedPoTotals {
        total_cases,
        total_qty,
        subtotal_excl_tax,
        total_tax,
        total_discount,
        total_amount,
    })
}

pub async fn create_purchase_order(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreatePoReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("采购订单至少需要一条器械明细".to_string()));
    }

    let totals = compute_po_totals(&req.items)?;
    let po_no = state.redis.next_doc_no(actor.account_set, "PO").await?;
    let po_id = Uuid::new_v4();
    let order_date = req.order_date.unwrap_or_else(|| Local::now().date_naive());
    let period_code = req
        .period_code
        .clone()
        .unwrap_or_else(|| order_date.format("%Y-%m").to_string());
    let hundred = Decimal::from(100);
    let default_tax = Decimal::from(13);

    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO purchase_orders
            (id, po_no, supplier_id, warehouse_id, order_date, expected_date, delivery_address,
             supplier_contact, supplier_phone, pay_method, tax_type, currency, exchange_rate,
             prepay_amount, total_cases, total_qty, subtotal_excl_tax, total_tax, total_discount,
             total_amount, received_amount, linked_so_no, approver_name, period_code,
             status, buyer_id, buyer_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,0,$21,$22,$23,'DRAFT',$24,$25,$26)"#,
    )
    .bind(po_id)
    .bind(&po_no)
    .bind(req.supplier_id)
    .bind(req.warehouse_id)
    .bind(order_date)
    .bind(req.expected_date)
    .bind(req.delivery_address.as_deref())
    .bind(req.supplier_contact.as_deref())
    .bind(req.supplier_phone.as_deref())
    .bind(req.pay_method.as_deref().unwrap_or("BANK"))
    .bind(req.tax_type.as_deref().unwrap_or("增值税专用发票"))
    .bind(req.currency.as_deref().unwrap_or("CNY"))
    .bind(req.exchange_rate.unwrap_or(Decimal::ONE))
    .bind(req.prepay_amount.unwrap_or(Decimal::ZERO))
    .bind(totals.total_cases)
    .bind(totals.total_qty)
    .bind(totals.subtotal_excl_tax)
    .bind(totals.total_tax)
    .bind(totals.total_discount)
    .bind(totals.total_amount)
    .bind(req.linked_so_no.as_deref())
    .bind(req.approver_name.as_deref())
    .bind(&period_code)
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
            r#"INSERT INTO purchase_order_items
                (id, po_id, product_id, warehouse_id, qty, case_qty, pack_qty, unit_price,
                 discount_rate, discount_amount, tax_rate, unit_price_excl_tax, amount_excl_tax,
                 tax_amount, line_amount, expected_batch_no, remark)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)"#,
        )
        .bind(Uuid::new_v4())
        .bind(po_id)
        .bind(it.product_id)
        .bind(it.warehouse_id.or(req.warehouse_id))
        .bind(it.qty)
        .bind(it.case_qty.unwrap_or(Decimal::ZERO))
        .bind(it.pack_qty.unwrap_or(Decimal::ZERO))
        .bind(it.unit_price)
        .bind(disc)
        .bind(disc_amt)
        .bind(tax_r)
        .bind(up_ex)
        .bind(amt_ex)
        .bind(tax_amt)
        .bind(amt)
        .bind(it.expected_batch_no.as_deref())
        .bind(it.remark.as_deref())
        .execute(&mut *tx)
        .await?;
        let _ = crate::routes::purchase_ext::upsert_price_memory_tx(
            &mut tx,
            req.supplier_id,
            it.product_id,
            it.unit_price,
            Some(&po_no),
        )
        .await;
    }

    record_user_audit_tx(
        &mut tx,
        &actor,
        "CREATE",
        "purchase_order",
        Some(po_id.to_string()),
        None,
        Some(json!({
            "po_no": po_no,
            "supplier_id": req.supplier_id,
            "total_amount": totals.total_amount,
            "subtotal_excl_tax": totals.subtotal_excl_tax,
            "total_tax": totals.total_tax,
            "item_count": req.items.len()
        })),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({
        "id": po_id,
        "po_no": po_no,
        "total_amount": totals.total_amount,
        "subtotal_excl_tax": totals.subtotal_excl_tax,
        "total_tax": totals.total_tax,
        "message": "采购订单草稿已创建"
    })))
}

pub async fn update_purchase_order(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(po_id): Path<Uuid>,
    Json(req): Json<CreatePoReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("采购订单至少需要一条器械明细".to_string()));
    }
    let totals = compute_po_totals(&req.items)?;
    let hundred = Decimal::from(100);
    let default_tax = Decimal::from(13);

    let mut tx = actor.pool(&state).begin().await?;
    let cur: Option<(String, String)> =
        sqlx::query_as("SELECT po_no, status FROM purchase_orders WHERE id = $1 FOR UPDATE")
            .bind(po_id)
            .fetch_optional(&mut *tx)
            .await?;
    let (po_no, status) = cur.ok_or_else(|| ApiError::NotFound("采购订单不存在".to_string()))?;
    if !matches!(status.as_str(), "DRAFT" | "RETURNED" | "REJECTED") {
        return Err(ApiError::unprocessable(
            format!("仅草稿/驳回状态的采购订单允许编辑（当前：{}）", status),
            None,
        ));
    }

    sqlx::query(
        r#"UPDATE purchase_orders
           SET supplier_id=$1, warehouse_id=$2, order_date=COALESCE($3,order_date), expected_date=$4,
               delivery_address=$5, supplier_contact=$6, supplier_phone=$7,
               pay_method=COALESCE($8,pay_method), tax_type=COALESCE($9,tax_type),
               currency=COALESCE($10,currency), exchange_rate=COALESCE($11,exchange_rate),
               prepay_amount=COALESCE($12,prepay_amount),
               total_cases=$13, total_qty=$14, subtotal_excl_tax=$15, total_tax=$16,
               total_discount=$17, total_amount=$18,
               linked_so_no=$19, approver_name=$20, period_code=COALESCE($21,period_code),
               remark=$22, status='DRAFT', updated_at=NOW()
           WHERE id=$23"#,
    )
    .bind(req.supplier_id)
    .bind(req.warehouse_id)
    .bind(req.order_date)
    .bind(req.expected_date)
    .bind(req.delivery_address.as_deref())
    .bind(req.supplier_contact.as_deref())
    .bind(req.supplier_phone.as_deref())
    .bind(req.pay_method.as_deref())
    .bind(req.tax_type.as_deref())
    .bind(req.currency.as_deref())
    .bind(req.exchange_rate)
    .bind(req.prepay_amount)
    .bind(totals.total_cases)
    .bind(totals.total_qty)
    .bind(totals.subtotal_excl_tax)
    .bind(totals.total_tax)
    .bind(totals.total_discount)
    .bind(totals.total_amount)
    .bind(req.linked_so_no.as_deref())
    .bind(req.approver_name.as_deref())
    .bind(req.period_code.as_deref())
    .bind(req.remark.as_deref())
    .bind(po_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM purchase_order_items WHERE po_id = $1")
        .bind(po_id)
        .execute(&mut *tx)
        .await?;
    for it in &req.items {
        let disc = it.discount_rate.unwrap_or(hundred);
        let tax_r = it.tax_rate.unwrap_or(default_tax);
        let (amt, disc_amt, up_ex, amt_ex, tax_amt) =
            calc_line_tax(it.qty, it.unit_price, disc, tax_r);
        sqlx::query(
            r#"INSERT INTO purchase_order_items
                (id, po_id, product_id, warehouse_id, qty, case_qty, pack_qty, unit_price,
                 discount_rate, discount_amount, tax_rate, unit_price_excl_tax, amount_excl_tax,
                 tax_amount, line_amount, expected_batch_no, remark)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)"#,
        )
        .bind(Uuid::new_v4())
        .bind(po_id)
        .bind(it.product_id)
        .bind(it.warehouse_id.or(req.warehouse_id))
        .bind(it.qty)
        .bind(it.case_qty.unwrap_or(Decimal::ZERO))
        .bind(it.pack_qty.unwrap_or(Decimal::ZERO))
        .bind(it.unit_price)
        .bind(disc)
        .bind(disc_amt)
        .bind(tax_r)
        .bind(up_ex)
        .bind(amt_ex)
        .bind(tax_amt)
        .bind(amt)
        .bind(it.expected_batch_no.as_deref())
        .bind(it.remark.as_deref())
        .execute(&mut *tx)
        .await?;
    }

    record_user_audit_tx(
        &mut tx,
        &actor,
        "UPDATE",
        "purchase_order",
        Some(po_id.to_string()),
        None,
        Some(json!({ "po_no": po_no, "total_amount": totals.total_amount, "item_count": req.items.len() })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "id": po_id,
        "po_no": po_no,
        "total_amount": totals.total_amount,
        "subtotal_excl_tax": totals.subtotal_excl_tax,
        "total_tax": totals.total_tax,
        "message": "采购订单已更新"
    })))
}

#[derive(Debug, Deserialize)]
pub struct VoidOrderReq {
    pub reason: Option<String>,
}

pub async fn void_purchase_order(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(po_id): Path<Uuid>,
    Json(req): Json<VoidOrderReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let cur: Option<(String, String)> =
        sqlx::query_as("SELECT po_no, status FROM purchase_orders WHERE id = $1 FOR UPDATE")
            .bind(po_id)
            .fetch_optional(&mut *tx)
            .await?;
    let (po_no, status) = cur.ok_or_else(|| ApiError::NotFound("采购订单不存在".to_string()))?;
    if matches!(status.as_str(), "RECEIVED" | "VOID") {
        return Err(ApiError::unprocessable(
            format!("采购订单 {} 当前状态 [{}] 禁止作废", po_no, status),
            None,
        ));
    }
    let rem = req.reason.as_deref().unwrap_or("人工取消作废");
    sqlx::query(
        "UPDATE purchase_orders SET status='VOID', remark=COALESCE(remark,'') || ' [作废:' || $1 || ']', updated_at=NOW() WHERE id=$2",
    )
    .bind(rem)
    .bind(po_id)
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(
        &mut tx,
        &actor,
        "VOID",
        "purchase_order",
        Some(po_id.to_string()),
        Some(json!({ "status": status })),
        Some(json!({ "status": "VOID", "reason": rem })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "id": po_id,
        "po_no": po_no,
        "status": "VOID",
        "message": format!("采购订单 {} 已作废", po_no)
    })))
}

pub async fn submit_purchase_order(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:order:manage")?;
    let pool = actor.pool(&state);

    let po_info: Option<(String, Uuid, String)> = sqlx::query_as(
        "SELECT po_no, supplier_id, status FROM purchase_orders WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    let (po_no, supplier_id, status) =
        po_info.ok_or_else(|| ApiError::NotFound("采购订单不存在".to_string()))?;

    if status != "DRAFT" && status != "REJECTED" && status != "RETURNED" {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不允许提交", status)));
    }

    let mut blockers = Vec::new();
    let mut warnings = Vec::new();

    let sup_chk = check_single_entity_license(pool, "supplier", supplier_id).await?;
    blockers.extend(sup_chk.blockers);
    warnings.extend(sup_chk.warnings);

    let prod_rows: Vec<(Uuid, Option<Uuid>)> = sqlx::query_as(
        r#"SELECT i.product_id, p.manufacturer_id
           FROM purchase_order_items i
           INNER JOIN products p ON p.id = i.product_id
           WHERE i.po_id = $1"#,
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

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
            format!(
                "证照合规硬拦截：采购单 {} 涉及 {} 项已过期资质，禁止提交采购！请先更新相关证照。",
                po_no,
                blockers.len()
            ),
            Some(json!({ "blockers": blockers, "warnings": warnings })),
        ));
    }

    let mut tx = pool.begin().await?;
    let wf_res = submit_workflow_tx(
        &mut tx,
        &actor,
        "PURCHASE_ORDER",
        id,
        &po_no,
        &format!("采购订单 {}", po_no),
    )
    .await?;

    sqlx::query(
        "UPDATE purchase_orders SET status=$1, workflow_instance_id=$2, updated_at=NOW() WHERE id=$3",
    )
    .bind(&wf_res.status)
    .bind(wf_res.instance_id)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "SUBMIT",
        "purchase_order",
        Some(id.to_string()),
        Some(json!({ "status": status })),
        Some(json!({ "status": wf_res.status, "auto_passed": wf_res.auto_passed, "warnings": warnings.len() })),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({
        "id": id,
        "po_no": po_no,
        "status": wf_res.status,
        "auto_passed": wf_res.auto_passed,
        "warnings": warnings,
        "message": wf_res.message
    })))
}

// ===== 2. 采购收货单（从 PO 下推，支持完整冷链/运输/批号/灭菌/UDI） =====

#[derive(Debug, Deserialize)]
pub struct PushReceiptReq {
    pub warehouse_id: Option<Uuid>,
    pub receipt_date: Option<NaiveDate>,
    pub delivery_note_no: Option<String>,
    pub supplier_contact: Option<String>,
    pub shipper_name: Option<String>,
    pub ship_origin: Option<String>,
    pub carrier_name: Option<String>,
    pub transport_mode: Option<String>,
    pub transport_equipment: Option<String>,
    pub temp_control_mode: Option<String>,
    pub ship_depart_time: Option<DateTime<Utc>>,
    pub arrive_time: Option<DateTime<Utc>>,
    pub ship_temp_c: Option<Decimal>,
    pub arrival_temp_c: Option<Decimal>,
    pub transit_temp_note: Option<String>,
    pub transit_temp_ok: Option<bool>,
    pub remark: Option<String>,
    pub items: Option<Vec<ReceiptItemOverride>>,
}

#[derive(Debug, Deserialize)]
pub struct ReceiptItemOverride {
    pub po_item_id: Uuid,
    pub arrived_qty: Decimal,
    pub rejected_qty: Option<Decimal>,
    pub reject_reason: Option<String>,
    pub batch_no: Option<String>,
    pub serial_no: Option<String>,
    pub sterilization_batch: Option<String>,
    pub sterilization_date: Option<NaiveDate>,
    pub sterilization_expiry: Option<NaiveDate>,
    pub orig_reg_cert_no: Option<String>,
    pub production_date: Option<NaiveDate>,
    pub expiry_date: Option<NaiveDate>,
    pub udi_code: Option<String>,
    pub case_qty: Option<Decimal>,
    pub tax_rate: Option<Decimal>,
    pub remark: Option<String>,
}

#[derive(Debug, FromRow)]
struct PoItemForReceiptRow {
    id: Uuid,
    product_id: Uuid,
    qty: Decimal,
    unit_price: Decimal,
    tax_rate: Decimal,
    discount_rate: Decimal,
    expected_batch_no: Option<String>,
    reg_cert_no: Option<String>,
}

pub async fn push_receipt_from_po(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(po_id): Path<Uuid>,
    Json(req): Json<PushReceiptReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:receive:manage")?;
    let receipt_no = state.redis.next_doc_no(actor.account_set, "SH").await?;
    let receipt_id = Uuid::new_v4();

    let mut tx = actor.pool(&state).begin().await?;
    let po: Option<(String, Uuid, String, Option<Uuid>, Option<String>)> = sqlx::query_as(
        "SELECT po_no, supplier_id, status, warehouse_id, supplier_contact FROM purchase_orders WHERE id = $1 FOR UPDATE",
    )
    .bind(po_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (po_no, supplier_id, status, po_wh_id, po_sup_contact) =
        po.ok_or_else(|| ApiError::NotFound("采购订单不存在".to_string()))?;
    if status != "APPROVED" {
        return Err(ApiError::unprocessable(
            format!("仅已批准的采购订单可下推收货（当前状态：{}）", status),
            None,
        ));
    }

    let receipt_date = req.receipt_date.unwrap_or_else(|| Local::now().date_naive());
    let wh_id = req.warehouse_id.or(po_wh_id);
    let sup_contact = req.supplier_contact.as_deref().or(po_sup_contact.as_deref());

    sqlx::query(
        r#"INSERT INTO purchase_receipts
            (id, receipt_no, po_id, po_no, supplier_id, warehouse_id, receipt_date,
             delivery_note_no, supplier_contact, shipper_name, ship_origin, carrier_name,
             transport_mode, transport_equipment, temp_control_mode, ship_depart_time, arrive_time,
             ship_temp_c, arrival_temp_c, transit_temp_note, transit_temp_ok,
             status, receiver_id, receiver_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,'PENDING_INSPECT',$22,$23,$24)"#,
    )
    .bind(receipt_id)
    .bind(&receipt_no)
    .bind(po_id)
    .bind(&po_no)
    .bind(supplier_id)
    .bind(wh_id)
    .bind(receipt_date)
    .bind(req.delivery_note_no.as_deref())
    .bind(sup_contact)
    .bind(req.shipper_name.as_deref())
    .bind(req.ship_origin.as_deref())
    .bind(req.carrier_name.as_deref())
    .bind(req.transport_mode.as_deref().unwrap_or("NORMAL"))
    .bind(req.transport_equipment.as_deref())
    .bind(req.temp_control_mode.as_deref())
    .bind(req.ship_depart_time)
    .bind(req.arrive_time)
    .bind(req.ship_temp_c)
    .bind(req.arrival_temp_c)
    .bind(req.transit_temp_note.as_deref())
    .bind(req.transit_temp_ok.unwrap_or(true))
    .bind(actor.user_id)
    .bind(&actor.real_name)
    .bind(req.remark.as_deref())
    .execute(&mut *tx)
    .await?;

    let po_items: Vec<PoItemForReceiptRow> = sqlx::query_as(
        r#"SELECT i.id, i.product_id, i.qty, i.unit_price, i.tax_rate, i.discount_rate,
                  i.expected_batch_no, p.reg_cert_no
           FROM purchase_order_items i
           LEFT JOIN products p ON p.id = i.product_id
           WHERE i.po_id = $1"#,
    )
    .bind(po_id)
    .fetch_all(&mut *tx)
    .await?;

    let hundred = Decimal::from(100);
    let mut total_received_amt = Decimal::ZERO;

    for poi in po_items {
        let ov = req
            .items
            .as_ref()
            .and_then(|list| list.iter().find(|x| x.po_item_id == poi.id));
        let arrived = ov.map(|x| x.arrived_qty).unwrap_or(poi.qty);
        let rejected = ov.and_then(|x| x.rejected_qty).unwrap_or(Decimal::ZERO);
        let reject_reason = ov.and_then(|x| x.reject_reason.as_deref());
        let batch_no = ov
            .and_then(|x| x.batch_no.as_deref())
            .or(poi.expected_batch_no.as_deref());
        let prod_date = ov.and_then(|x| x.production_date);
        let exp_date = ov.and_then(|x| x.expiry_date);
        let udi = ov.and_then(|x| x.udi_code.as_deref());
        let ster_batch = ov.and_then(|x| x.sterilization_batch.as_deref());
        let ster_date = ov.and_then(|x| x.sterilization_date);
        let ster_exp = ov.and_then(|x| x.sterilization_expiry);
        let orig_cert = ov
            .and_then(|x| x.orig_reg_cert_no.as_deref())
            .or(poi.reg_cert_no.as_deref());
        let serial_no = ov.and_then(|x| x.serial_no.as_deref());
        let case_qty = ov.and_then(|x| x.case_qty).unwrap_or(Decimal::ZERO);
        let tax_rate = ov.and_then(|x| x.tax_rate).unwrap_or(poi.tax_rate);
        let item_remark = ov.and_then(|x| x.remark.as_deref());

        sqlx::query(
            r#"INSERT INTO purchase_receipt_items
                (id, receipt_id, po_item_id, product_id, arrived_qty, rejected_qty, reject_reason,
                 unit_price, batch_no, serial_no, sterilization_batch, sterilization_date,
                 sterilization_expiry, orig_reg_cert_no, production_date, expiry_date,
                 udi_code, case_qty, tax_rate, remark)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20)"#,
        )
        .bind(Uuid::new_v4())
        .bind(receipt_id)
        .bind(poi.id)
        .bind(poi.product_id)
        .bind(arrived)
        .bind(rejected)
        .bind(reject_reason)
        .bind(poi.unit_price)
        .bind(batch_no)
        .bind(serial_no)
        .bind(ster_batch)
        .bind(ster_date)
        .bind(ster_exp)
        .bind(orig_cert)
        .bind(prod_date)
        .bind(exp_date)
        .bind(udi)
        .bind(case_qty)
        .bind(tax_rate)
        .bind(item_remark)
        .execute(&mut *tx)
        .await?;

        let rec_amt = (arrived * poi.unit_price * poi.discount_rate / hundred).round_dp(2);
        total_received_amt += rec_amt;

        sqlx::query(
            "UPDATE purchase_order_items SET received_qty = received_qty + $1, received_amount = received_amount + $2 WHERE id = $3",
        )
        .bind(arrived)
        .bind(rec_amt)
        .bind(poi.id)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        "UPDATE purchase_orders SET status = 'RECEIVED', received_amount = received_amount + $1, updated_at = NOW() WHERE id = $2",
    )
    .bind(total_received_amt)
    .bind(po_id)
    .execute(&mut *tx)
    .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "PUSH_RECEIPT",
        "purchase_receipt",
        Some(receipt_id.to_string()),
        None,
        Some(json!({ "receipt_no": receipt_no, "po_no": po_no, "delivery_note_no": req.delivery_note_no })),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({ "id": receipt_id, "receipt_no": receipt_no, "message": "已从采购订单下推生成收货单" })))
}

#[derive(Debug, Serialize, FromRow)]
struct ReceiptHeaderRow {
    id: Uuid,
    receipt_no: String,
    po_id: Option<Uuid>,
    po_no: Option<String>,
    supplier_id: Uuid,
    supplier_name: Option<String>,
    warehouse_id: Option<Uuid>,
    warehouse_name: Option<String>,
    receipt_date: NaiveDate,
    delivery_note_no: Option<String>,
    supplier_contact: Option<String>,
    shipper_name: Option<String>,
    ship_origin: Option<String>,
    carrier_name: Option<String>,
    transport_mode: Option<String>,
    transport_equipment: Option<String>,
    temp_control_mode: Option<String>,
    ship_depart_time: Option<DateTime<Utc>>,
    arrive_time: Option<DateTime<Utc>>,
    ship_temp_c: Option<Decimal>,
    arrival_temp_c: Option<Decimal>,
    transit_temp_note: Option<String>,
    transit_temp_ok: bool,
    status: String,
    receiver_name: String,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
struct ReceiptItemRow {
    id: Uuid,
    receipt_id: Uuid,
    po_item_id: Option<Uuid>,
    product_id: Uuid,
    product_code: Option<String>,
    product_name: Option<String>,
    spec: Option<String>,
    model: Option<String>,
    unit: Option<String>,
    manufacturer_name: Option<String>,
    reg_cert_no: Option<String>,
    arrived_qty: Decimal,
    rejected_qty: Decimal,
    reject_reason: Option<String>,
    unit_price: Decimal,
    batch_no: Option<String>,
    serial_no: Option<String>,
    sterilization_batch: Option<String>,
    sterilization_date: Option<NaiveDate>,
    sterilization_expiry: Option<NaiveDate>,
    orig_reg_cert_no: Option<String>,
    production_date: Option<NaiveDate>,
    expiry_date: Option<NaiveDate>,
    udi_code: Option<String>,
    case_qty: Decimal,
    tax_rate: Decimal,
    remark: Option<String>,
}

pub async fn list_receipts(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["purchase:receive:manage", "purchase:inspect:manage", "purchase:order:view"])?;
    let pool = actor.pool(&state);

    let recs: Vec<ReceiptHeaderRow> = sqlx::query_as(
        r#"SELECT r.id, r.receipt_no, r.po_id, r.po_no, r.supplier_id, s.name AS supplier_name,
                  r.warehouse_id, w.name AS warehouse_name, r.receipt_date, r.delivery_note_no,
                  r.supplier_contact, r.shipper_name, r.ship_origin, r.carrier_name,
                  r.transport_mode, r.transport_equipment, r.temp_control_mode,
                  r.ship_depart_time, r.arrive_time, r.ship_temp_c, r.arrival_temp_c,
                  r.transit_temp_note, r.transit_temp_ok,
                  r.status, r.receiver_name, r.remark, r.created_at
           FROM purchase_receipts r
           LEFT JOIN suppliers s ON s.id = r.supplier_id
           LEFT JOIN warehouses w ON w.id = r.warehouse_id
           ORDER BY r.created_at DESC"#,
    )
    .fetch_all(pool)
    .await?;

    let ids: Vec<Uuid> = recs.iter().map(|r| r.id).collect();
    let items: Vec<ReceiptItemRow> = if ids.is_empty() {
        vec![]
    } else {
        sqlx::query_as(
            r#"SELECT i.id, i.receipt_id, i.po_item_id, i.product_id,
                      p.code AS product_code, p.name AS product_name,
                      p.spec, p.model, p.unit, m.name AS manufacturer_name, p.reg_cert_no,
                      i.arrived_qty, i.rejected_qty, i.reject_reason, i.unit_price,
                      i.batch_no, i.serial_no, i.sterilization_batch, i.sterilization_date,
                      i.sterilization_expiry, i.orig_reg_cert_no, i.production_date,
                      i.expiry_date, i.udi_code, i.case_qty, i.tax_rate, i.remark
               FROM purchase_receipt_items i
               LEFT JOIN products p ON p.id = i.product_id
               LEFT JOIN manufacturers m ON m.id = p.manufacturer_id
               WHERE i.receipt_id = ANY($1)"#,
        )
        .bind(&ids)
        .fetch_all(pool)
        .await?
    };

    let out = recs
        .into_iter()
        .map(|r| {
            let line_items: Vec<&ReceiptItemRow> = items.iter().filter(|i| i.receipt_id == r.id).collect();
            json!({
                "id": r.id, "receipt_no": r.receipt_no, "po_id": r.po_id, "po_no": r.po_no,
                "supplier_id": r.supplier_id, "supplier_name": r.supplier_name,
                "warehouse_id": r.warehouse_id, "warehouse_name": r.warehouse_name,
                "receipt_date": r.receipt_date, "delivery_note_no": r.delivery_note_no,
                "supplier_contact": r.supplier_contact, "shipper_name": r.shipper_name,
                "ship_origin": r.ship_origin, "carrier_name": r.carrier_name,
                "transport_mode": r.transport_mode, "transport_equipment": r.transport_equipment,
                "temp_control_mode": r.temp_control_mode, "ship_depart_time": r.ship_depart_time,
                "arrive_time": r.arrive_time, "ship_temp_c": r.ship_temp_c,
                "arrival_temp_c": r.arrival_temp_c, "transit_temp_note": r.transit_temp_note,
                "transit_temp_ok": r.transit_temp_ok, "status": r.status,
                "receiver_name": r.receiver_name, "remark": r.remark, "created_at": r.created_at,
                "items": line_items
            })
        })
        .collect();
    Ok(Json(out))
}

// ===== 3. 进货查验 / 验收单（QR-007 / JHRK 128字段） =====

#[derive(Debug, Deserialize)]
pub struct InspectItemInput {
    pub receipt_item_id: Option<Uuid>,
    pub product_id: Uuid,
    pub batch_no: String,
    pub serial_no: Option<String>,
    pub sterilization_batch: Option<String>,
    pub sterilization_date: Option<NaiveDate>,
    pub sterilization_expiry: Option<NaiveDate>,
    pub orig_reg_cert_no: Option<String>,
    pub udi_code: Option<String>,
    pub bin_id: Option<Uuid>,
    pub bin_code: Option<String>,
    pub production_date: Option<NaiveDate>,
    pub expiry_date: NaiveDate,
    pub unit_cost: Decimal,
    pub discount_rate: Option<Decimal>,
    pub tax_rate: Option<Decimal>,
    pub suggested_sale_price: Option<Decimal>,
    pub case_qty: Option<Decimal>,
    pub sample_qty: Option<Decimal>,
    pub rejected_qty: Option<Decimal>,
    pub arrived_qty: Decimal,
    pub qualified_qty: Decimal,
    pub unqualified_qty: Decimal,
    pub appearance_ok: Option<bool>,
    pub label_ok: Option<bool>,
    pub manual_ok: Option<bool>,
    pub cert_ok: Option<bool>,
    pub delivery_note_ok: Option<bool>,
    pub unqualified_reason: Option<String>,
    pub disposition: Option<String>,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateInspectionReq {
    pub warehouse_id: Option<Uuid>,
    pub inspect_date: Option<NaiveDate>,
    pub delivery_note_no: Option<String>,
    pub supplier_contact: Option<String>,
    pub pay_method: Option<String>,
    pub due_settle_date: Option<NaiveDate>,
    pub tax_type: Option<String>,
    pub currency: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub cash_paid: Option<Decimal>,
    pub invoice_no: Option<String>,
    pub reviewer_name: Option<String>,
    pub remark: Option<String>,
    // 冷链查验字段（GSPLLJL / QR-007）
    pub is_cold_chain: Option<bool>,
    pub shipper_name: Option<String>,
    pub ship_origin: Option<String>,
    pub transport_mode: Option<String>,
    pub transport_equipment: Option<String>,
    pub temp_control_mode: Option<String>,
    pub temp_control_status: Option<String>,
    pub ship_depart_time: Option<DateTime<Utc>>,
    pub arrive_time: Option<DateTime<Utc>>,
    pub ship_temp_c: Option<Decimal>,
    pub arrival_temp_c: Option<Decimal>,
    pub transit_temp_note: Option<String>,
    pub transit_temp_ok: Option<bool>,
    pub carrier_name: Option<String>,
    pub items: Vec<InspectItemInput>,
}

pub async fn create_and_post_inspection(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(receipt_id): Path<Uuid>,
    Json(req): Json<CreateInspectionReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:inspect:manage")?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("验收单至少需要一条明细".to_string()));
    }

    let inspect_no = state.redis.next_doc_no(actor.account_set, "YS").await?;
    let inspect_id = Uuid::new_v4();
    let inspect_date = req.inspect_date.unwrap_or_else(|| Local::now().date_naive());
    let today = Local::now().date_naive();

    let mut tx = actor.pool(&state).begin().await?;
    let rec: Option<(String, Option<String>, Uuid, String, Option<Uuid>, Option<String>, Option<String>)> =
        sqlx::query_as(
            "SELECT receipt_no, po_no, supplier_id, status, warehouse_id, delivery_note_no, supplier_contact FROM purchase_receipts WHERE id = $1 FOR UPDATE",
        )
        .bind(receipt_id)
        .fetch_optional(&mut *tx)
        .await?;
    let (receipt_no, po_no, supplier_id, rec_status, rec_wh_id, rec_dn, rec_contact) =
        rec.ok_or_else(|| ApiError::NotFound("采购收货单不存在".to_string()))?;
    if rec_status == "INSPECTED" {
        return Err(ApiError::Conflict("该收货单已完成进货查验并入库，禁止重复过账".to_string()));
    }

    let (near_days, _) = get_expiry_settings_tx(&mut tx).await?;
    let (qual_wh_id, qual_zone_id) = find_zone_by_type_tx(&mut tx, "QUALIFIED").await?;
    let (unqual_wh_id, unqual_zone_id) = find_zone_by_type_tx(&mut tx, "UNQUALIFIED").await?;
    let header_wh_id = req.warehouse_id.or(rec_wh_id).unwrap_or(qual_wh_id);

    let mut has_qual = false;
    let mut has_unqual = false;
    let mut near_warnings = Vec::new();
    let mut total_cases = Decimal::ZERO;
    let mut total_qty = Decimal::ZERO;
    let mut subtotal_excl_tax = Decimal::ZERO;
    let mut total_tax = Decimal::ZERO;
    let mut total_amount = Decimal::ZERO;
    let hundred = Decimal::from(100);
    let default_tax = Decimal::from(13);

    for it in &req.items {
        if it.qualified_qty < Decimal::ZERO || it.unqualified_qty < Decimal::ZERO {
            return Err(ApiError::BadRequest("合格/不合格数量不能为负数".to_string()));
        }
        if it.qualified_qty + it.unqualified_qty != it.arrived_qty {
            return Err(ApiError::unprocessable(
                format!(
                    "数量不平：批号「{}」合格数量({}) + 不合格数量({}) 必须等于到货数量({})",
                    it.batch_no, it.qualified_qty, it.unqualified_qty, it.arrived_qty
                ),
                None,
            ));
        }
        let eval = classify_batch_expiry(today, it.expiry_date, near_days);
        if eval.status == ExpiryStatus::Expired && it.qualified_qty > Decimal::ZERO {
            return Err(ApiError::unprocessable(
                format!(
                    "过期拦截：批号「{}」已于 {} 过期（超期 {} 天），严禁作为合格品入库！请将其计入「不合格数量」转入不合格品区或拒收。",
                    it.batch_no, it.expiry_date, -eval.days_remaining
                ),
                None,
            ));
        }
        if eval.status == ExpiryStatus::NearExpiry && it.qualified_qty > Decimal::ZERO {
            near_warnings.push(format!(
                "批号「{}」剩余 {} 天，属于近效期入库（<= {} 天）",
                it.batch_no, eval.days_remaining, near_days
            ));
        }
        if it.qualified_qty > Decimal::ZERO {
            has_qual = true;
        }
        if it.unqualified_qty > Decimal::ZERO {
            has_unqual = true;
        }

        let disc = it.discount_rate.unwrap_or(hundred);
        let tax_r = it.tax_rate.unwrap_or(default_tax);
        let (line_amt, _disc_amt, _up_ex, amt_ex, tax_amt) =
            calc_line_tax(it.arrived_qty, it.unit_cost, disc, tax_r);
        total_cases += it.case_qty.unwrap_or(Decimal::ZERO);
        total_qty += it.arrived_qty;
        subtotal_excl_tax += amt_ex;
        total_tax += tax_amt;
        total_amount += line_amt;
    }

    let overall_result = match (has_qual, has_unqual) {
        (true, false) => "QUALIFIED",
        (true, true) => "PARTIAL",
        (false, true) => "REJECTED",
        _ => "QUALIFIED",
    };

    sqlx::query(
        r#"INSERT INTO incoming_inspections
            (id, inspect_no, receipt_id, receipt_no, po_no, supplier_id, warehouse_id,
             inspect_date, delivery_note_no, supplier_contact, pay_method, due_settle_date,
             tax_type, currency, exchange_rate, cash_paid, invoice_no,
             status, overall_result, inspector_id, inspector_name, reviewer_name, posted_at, remark,
             is_cold_chain, shipper_name, ship_origin, transport_mode, transport_equipment,
             temp_control_mode, temp_control_status, ship_depart_time, arrive_time,
             ship_temp_c, arrival_temp_c, transit_temp_note, transit_temp_ok, carrier_name,
             total_cases, total_qty, subtotal_excl_tax, total_tax, total_amount)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,'POSTED',$18,$19,$20,$21,NOW(),$22,$23,$24,$25,$26,$27,$28,$29,$30,$31,$32,$33,$34,$35,$36,$37,$38,$39,$40,$41)"#,
    )
    .bind(inspect_id)
    .bind(&inspect_no)
    .bind(receipt_id)
    .bind(&receipt_no)
    .bind(po_no.as_deref())
    .bind(supplier_id)
    .bind(header_wh_id)
    .bind(inspect_date)
    .bind(req.delivery_note_no.as_deref().or(rec_dn.as_deref()))
    .bind(req.supplier_contact.as_deref().or(rec_contact.as_deref()))
    .bind(req.pay_method.as_deref().unwrap_or("BANK"))
    .bind(req.due_settle_date)
    .bind(req.tax_type.as_deref().unwrap_or("增值税专用发票"))
    .bind(req.currency.as_deref().unwrap_or("CNY"))
    .bind(req.exchange_rate.unwrap_or(Decimal::ONE))
    .bind(req.cash_paid.unwrap_or(Decimal::ZERO))
    .bind(req.invoice_no.as_deref())
    .bind(overall_result)
    .bind(actor.user_id)
    .bind(&actor.real_name)
    .bind(req.reviewer_name.as_deref())
    .bind(req.remark.as_deref())
    .bind(req.is_cold_chain.unwrap_or(false))
    .bind(req.shipper_name.as_deref())
    .bind(req.ship_origin.as_deref())
    .bind(req.transport_mode.as_deref())
    .bind(req.transport_equipment.as_deref())
    .bind(req.temp_control_mode.as_deref())
    .bind(req.temp_control_status.as_deref())
    .bind(req.ship_depart_time)
    .bind(req.arrive_time)
    .bind(req.ship_temp_c)
    .bind(req.arrival_temp_c)
    .bind(req.transit_temp_note.as_deref())
    .bind(req.transit_temp_ok.unwrap_or(true))
    .bind(req.carrier_name.as_deref())
    .bind(total_cases)
    .bind(total_qty)
    .bind(subtotal_excl_tax)
    .bind(total_tax)
    .bind(total_amount)
    .execute(&mut *tx)
    .await?;

    for it in &req.items {
        let eval = classify_batch_expiry(today, it.expiry_date, near_days);
        let is_near = eval.status == ExpiryStatus::NearExpiry;
        let serial = it.serial_no.as_deref().unwrap_or("");
        let batch_no = it.batch_no.trim();
        let disc = it.discount_rate.unwrap_or(hundred);
        let tax_r = it.tax_rate.unwrap_or(default_tax);
        let (line_amt, _disc_amt, up_ex, amt_ex, tax_amt) =
            calc_line_tax(it.arrived_qty, it.unit_cost, disc, tax_r);

        let mut qual_bid: Option<Uuid> = None;
        let mut unqual_bid: Option<Uuid> = None;

        if it.qualified_qty > Decimal::ZERO {
            let bid = stock_in_tx(
                &mut tx,
                &actor,
                qual_wh_id,
                qual_zone_id,
                it.product_id,
                Some(supplier_id),
                batch_no,
                serial,
                it.sterilization_batch.as_deref(),
                it.udi_code.as_deref(),
                it.production_date,
                it.expiry_date,
                it.unit_cost,
                it.qualified_qty,
                "NORMAL",
                None,
                "IN_PURCHASE",
                &inspect_no,
                Some(inspect_id),
                Some("进货查验合格入库（QR-007）"),
            )
            .await?;
            set_batch_extra_attrs_tx(
                &mut tx,
                bid,
                it.sterilization_date,
                it.sterilization_expiry,
                it.orig_reg_cert_no.as_deref(),
                it.bin_id,
                it.bin_code.as_deref(),
                Some(tax_r),
                it.case_qty,
            )
            .await?;
            qual_bid = Some(bid);
        }

        if it.unqualified_qty > Decimal::ZERO {
            let reason = it
                .unqualified_reason
                .as_deref()
                .unwrap_or("进货查验不合格自动隔离锁定");
            let bid = stock_in_tx(
                &mut tx,
                &actor,
                unqual_wh_id,
                unqual_zone_id,
                it.product_id,
                Some(supplier_id),
                batch_no,
                serial,
                it.sterilization_batch.as_deref(),
                it.udi_code.as_deref(),
                it.production_date,
                it.expiry_date,
                it.unit_cost,
                it.unqualified_qty,
                "UNQUALIFIED",
                Some(reason),
                "IN_UNQUALIFIED",
                &inspect_no,
                Some(inspect_id),
                Some(reason),
            )
            .await?;
            set_batch_extra_attrs_tx(
                &mut tx,
                bid,
                it.sterilization_date,
                it.sterilization_expiry,
                it.orig_reg_cert_no.as_deref(),
                None,
                None,
                Some(tax_r),
                it.case_qty,
            )
            .await?;
            unqual_bid = Some(bid);
        }

        let conclusion = if it.unqualified_qty == Decimal::ZERO {
            "QUALIFIED"
        } else if it.qualified_qty == Decimal::ZERO {
            "REJECTED"
        } else {
            "PARTIAL"
        };

        sqlx::query(
            r#"INSERT INTO incoming_inspection_items
                (id, inspect_id, receipt_item_id, product_id, batch_no, serial_no,
                 sterilization_batch, sterilization_date, sterilization_expiry, orig_reg_cert_no,
                 udi_code, bin_id, bin_code, production_date, expiry_date,
                 unit_cost, discount_rate, tax_rate, unit_price_excl_tax, amount_excl_tax,
                 tax_amount, line_amount, suggested_sale_price,
                 case_qty, sample_qty, rejected_qty, arrived_qty, qualified_qty, unqualified_qty,
                 appearance_ok, label_ok, manual_ok, cert_ok, delivery_note_ok,
                 conclusion, is_near_expiry, unqualified_reason, disposition, remark,
                 qualified_batch_id, unqualified_batch_id)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26,$27,$28,$29,$30,$31,$32,$33,$34,$35,$36,$37,$38,$39,$40,$41)"#,
        )
        .bind(Uuid::new_v4())
        .bind(inspect_id)
        .bind(it.receipt_item_id)
        .bind(it.product_id)
        .bind(batch_no)
        .bind(serial)
        .bind(it.sterilization_batch.as_deref())
        .bind(it.sterilization_date)
        .bind(it.sterilization_expiry)
        .bind(it.orig_reg_cert_no.as_deref())
        .bind(it.udi_code.as_deref())
        .bind(it.bin_id)
        .bind(it.bin_code.as_deref())
        .bind(it.production_date)
        .bind(it.expiry_date)
        .bind(it.unit_cost)
        .bind(disc)
        .bind(tax_r)
        .bind(up_ex)
        .bind(amt_ex)
        .bind(tax_amt)
        .bind(line_amt)
        .bind(it.suggested_sale_price.unwrap_or(Decimal::ZERO))
        .bind(it.case_qty.unwrap_or(Decimal::ZERO))
        .bind(it.sample_qty.unwrap_or(Decimal::ZERO))
        .bind(it.rejected_qty.unwrap_or(Decimal::ZERO))
        .bind(it.arrived_qty)
        .bind(it.qualified_qty)
        .bind(it.unqualified_qty)
        .bind(it.appearance_ok.unwrap_or(true))
        .bind(it.label_ok.unwrap_or(true))
        .bind(it.manual_ok.unwrap_or(true))
        .bind(it.cert_ok.unwrap_or(true))
        .bind(it.delivery_note_ok.unwrap_or(true))
        .bind(conclusion)
        .bind(is_near)
        .bind(it.unqualified_reason.as_deref())
        .bind(it.disposition.as_deref())
        .bind(it.remark.as_deref())
        .bind(qual_bid)
        .bind(unqual_bid)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query("UPDATE purchase_receipts SET status='INSPECTED', updated_at=NOW() WHERE id=$1")
        .bind(receipt_id)
        .execute(&mut *tx)
        .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "INSPECT_POST",
        "incoming_inspection",
        Some(inspect_id.to_string()),
        None,
        Some(json!({
            "inspect_no": inspect_no,
            "receipt_no": receipt_no,
            "overall_result": overall_result,
            "total_amount": total_amount,
            "near_warnings": near_warnings
        })),
    )
    .await?;
    tx.commit().await?;

    let _ = state.redis.invalidate_alerts(actor.account_set).await;

    Ok(Json(json!({
        "id": inspect_id,
        "inspect_no": inspect_no,
        "overall_result": overall_result,
        "total_amount": total_amount,
        "near_expiry_warnings": near_warnings,
        "message": "进货查验验收完成，合格品与不合格品已按分区自动入账"
    })))
}

#[derive(Debug, Serialize, FromRow)]
struct InspectionHeaderRow {
    id: Uuid,
    inspect_no: String,
    receipt_id: Uuid,
    receipt_no: String,
    po_no: Option<String>,
    supplier_id: Uuid,
    supplier_name: Option<String>,
    warehouse_id: Option<Uuid>,
    warehouse_name: Option<String>,
    inspect_date: NaiveDate,
    delivery_note_no: Option<String>,
    supplier_contact: Option<String>,
    pay_method: String,
    due_settle_date: Option<NaiveDate>,
    tax_type: String,
    currency: String,
    exchange_rate: Decimal,
    cash_paid: Decimal,
    invoice_no: Option<String>,
    status: String,
    overall_result: String,
    inspector_name: String,
    reviewer_name: Option<String>,
    remark: Option<String>,
    created_at: DateTime<Utc>,
    is_cold_chain: bool,
    shipper_name: Option<String>,
    ship_origin: Option<String>,
    transport_mode: Option<String>,
    transport_equipment: Option<String>,
    temp_control_mode: Option<String>,
    temp_control_status: Option<String>,
    ship_depart_time: Option<DateTime<Utc>>,
    arrive_time: Option<DateTime<Utc>>,
    ship_temp_c: Option<Decimal>,
    arrival_temp_c: Option<Decimal>,
    transit_temp_note: Option<String>,
    transit_temp_ok: bool,
    carrier_name: Option<String>,
    total_cases: Decimal,
    total_qty: Decimal,
    subtotal_excl_tax: Decimal,
    total_tax: Decimal,
    total_amount: Decimal,
}

#[derive(Debug, Serialize, FromRow)]
struct InspectionItemRow {
    id: Uuid,
    inspect_id: Uuid,
    product_id: Uuid,
    product_code: Option<String>,
    product_name: Option<String>,
    spec: Option<String>,
    model: Option<String>,
    pack_spec: Option<String>,
    unit: Option<String>,
    manufacturer_name: Option<String>,
    reg_cert_no: Option<String>,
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
    discount_rate: Decimal,
    tax_rate: Decimal,
    unit_price_excl_tax: Decimal,
    amount_excl_tax: Decimal,
    tax_amount: Decimal,
    line_amount: Decimal,
    suggested_sale_price: Decimal,
    case_qty: Decimal,
    sample_qty: Decimal,
    rejected_qty: Decimal,
    arrived_qty: Decimal,
    qualified_qty: Decimal,
    unqualified_qty: Decimal,
    returned_qty: Decimal,
    appearance_ok: bool,
    label_ok: bool,
    manual_ok: bool,
    cert_ok: bool,
    delivery_note_ok: bool,
    conclusion: String,
    is_near_expiry: bool,
    unqualified_reason: Option<String>,
    disposition: Option<String>,
    remark: Option<String>,
    qualified_batch_id: Option<Uuid>,
}

pub async fn list_inspections(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["purchase:inspect:manage", "purchase:order:view", "report:gsp:view"])?;
    let pool = actor.pool(&state);

    let docs: Vec<InspectionHeaderRow> = sqlx::query_as(
        r#"SELECT i.id, i.inspect_no, i.receipt_id, i.receipt_no, i.po_no, i.supplier_id,
                  s.name AS supplier_name, i.warehouse_id, w.name AS warehouse_name,
                  i.inspect_date, i.delivery_note_no, i.supplier_contact, i.pay_method,
                  i.due_settle_date, i.tax_type, i.currency, i.exchange_rate, i.cash_paid,
                  i.invoice_no, i.status, i.overall_result, i.inspector_name, i.reviewer_name,
                  i.remark, i.created_at,
                  i.is_cold_chain, i.shipper_name, i.ship_origin, i.transport_mode,
                  i.transport_equipment, i.temp_control_mode, i.temp_control_status,
                  i.ship_depart_time, i.arrive_time, i.ship_temp_c, i.arrival_temp_c,
                  i.transit_temp_note, i.transit_temp_ok, i.carrier_name,
                  i.total_cases, i.total_qty, i.subtotal_excl_tax, i.total_tax, i.total_amount
           FROM incoming_inspections i
           LEFT JOIN suppliers s ON s.id = i.supplier_id
           LEFT JOIN warehouses w ON w.id = i.warehouse_id
           ORDER BY i.created_at DESC"#,
    )
    .fetch_all(pool)
    .await?;

    let ids: Vec<Uuid> = docs.iter().map(|d| d.id).collect();
    let items: Vec<InspectionItemRow> = if ids.is_empty() {
        vec![]
    } else {
        sqlx::query_as(
            r#"SELECT ii.id, ii.inspect_id, ii.product_id, p.code AS product_code, p.name AS product_name,
                      p.spec, p.model, p.pack_spec, p.unit, m.name AS manufacturer_name, p.reg_cert_no,
                      ii.batch_no, ii.serial_no, ii.sterilization_batch, ii.sterilization_date,
                      ii.sterilization_expiry, ii.orig_reg_cert_no, ii.udi_code,
                      ii.bin_id, ii.bin_code, ii.production_date, ii.expiry_date,
                      ii.unit_cost, ii.discount_rate, ii.tax_rate, ii.unit_price_excl_tax,
                      ii.amount_excl_tax, ii.tax_amount, ii.line_amount, ii.suggested_sale_price,
                      ii.case_qty, ii.sample_qty, ii.rejected_qty, ii.arrived_qty,
                      ii.qualified_qty, ii.unqualified_qty, ii.returned_qty,
                      ii.appearance_ok, ii.label_ok, ii.manual_ok, ii.cert_ok, ii.delivery_note_ok,
                      ii.conclusion, ii.is_near_expiry, ii.unqualified_reason, ii.disposition,
                      ii.remark, ii.qualified_batch_id
               FROM incoming_inspection_items ii
               LEFT JOIN products p ON p.id = ii.product_id
               LEFT JOIN manufacturers m ON m.id = p.manufacturer_id
               WHERE ii.inspect_id = ANY($1)"#,
        )
        .bind(&ids)
        .fetch_all(pool)
        .await?
    };

    let out = docs
        .into_iter()
        .map(|h| {
            let line_items: Vec<&InspectionItemRow> =
                items.iter().filter(|i| i.inspect_id == h.id).collect();
            let mut v = serde_json::to_value(&h).unwrap_or_else(|_| json!({}));
            if let Some(obj) = v.as_object_mut() {
                obj.insert("items".to_string(), json!(line_items));
            }
            v
        })
        .collect();
    Ok(Json(out))
}

// ===== 4. 采购退货单（QR-046 防超退 + 多行扩展字段） =====

#[derive(Debug, Deserialize)]
pub struct PurchaseReturnItemInput {
    pub inspect_item_id: Option<Uuid>,
    pub batch_id: Uuid,
    pub return_qty: Decimal,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePurchaseReturnReq {
    pub supplier_id: Uuid,
    pub inspect_id: Option<Uuid>,
    pub warehouse_id: Option<Uuid>,
    pub pay_method: Option<String>,
    pub freight_amount: Option<Decimal>,
    pub refund_now: Option<Decimal>,
    pub reviewer_name: Option<String>,
    pub transport_equipment: Option<String>,
    pub temp_record: Option<String>,
    pub reason: Option<String>,
    pub items: Vec<PurchaseReturnItemInput>,
}

pub async fn create_purchase_return(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreatePurchaseReturnReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("purchase:return:manage")?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("采购退货单至少需要一条明细".to_string()));
    }

    let return_no = state.redis.next_doc_no(actor.account_set, "CT").await?;
    let return_id = Uuid::new_v4();
    let mut total_amt = Decimal::ZERO;

    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO purchase_returns
            (id, return_no, supplier_id, inspect_id, warehouse_id, return_date, pay_method,
             freight_amount, refund_now, reviewer_name, transport_equipment, temp_record,
             reason, status, total_amount, operator_id, operator_name)
           VALUES ($1,$2,$3,$4,$5,CURRENT_DATE,$6,$7,$8,$9,$10,$11,$12,'POSTED',0,$13,$14)"#,
    )
    .bind(return_id)
    .bind(&return_no)
    .bind(req.supplier_id)
    .bind(req.inspect_id)
    .bind(req.warehouse_id)
    .bind(req.pay_method.as_deref())
    .bind(req.freight_amount.unwrap_or(Decimal::ZERO))
    .bind(req.refund_now.unwrap_or(Decimal::ZERO))
    .bind(req.reviewer_name.as_deref())
    .bind(req.transport_equipment.as_deref())
    .bind(req.temp_record.as_deref())
    .bind(req.reason.as_deref())
    .bind(actor.user_id)
    .bind(&actor.real_name)
    .execute(&mut *tx)
    .await?;

    for it in &req.items {
        if let Some(ii_id) = it.inspect_item_id {
            let row: Option<(Decimal, Decimal, Decimal)> = sqlx::query_as(
                "SELECT qualified_qty, unqualified_qty, returned_qty FROM incoming_inspection_items WHERE id = $1 FOR UPDATE",
            )
            .bind(ii_id)
            .fetch_optional(&mut *tx)
            .await?;
            let (qq, uq, returned) = row.ok_or_else(|| ApiError::NotFound("关联验收明细不存在".to_string()))?;
            let returnable = (qq + uq) - returned;
            if it.return_qty > returnable {
                return Err(ApiError::unprocessable(
                    format!("防超退拦截：尝试退货 {}，超过原验收单剩余可退数量 {}", it.return_qty, returnable),
                    Some(json!({ "requested": it.return_qty, "returnable": returnable })),
                ));
            }
            sqlx::query("UPDATE incoming_inspection_items SET returned_qty = returned_qty + $1 WHERE id = $2")
                .bind(it.return_qty)
                .bind(ii_id)
                .execute(&mut *tx)
                .await?;
        }

        let (_, _, product_id, batch_no, unit_cost, _) = stock_out_tx(
            &mut tx,
            &actor,
            it.batch_id,
            it.return_qty,
            "OUT_PURCHASE_RETURN",
            &return_no,
            Some(return_id),
            it.reason.as_deref().or(req.reason.as_deref()),
        )
        .await?;

        let line_amt = (it.return_qty * unit_cost).round_dp(2);
        total_amt += line_amt;

        sqlx::query(
            r#"INSERT INTO purchase_return_items (id, return_id, inspect_item_id, batch_id, product_id, batch_no, return_qty, unit_cost, line_amount, reason)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)"#,
        )
        .bind(Uuid::new_v4())
        .bind(return_id)
        .bind(it.inspect_item_id)
        .bind(it.batch_id)
        .bind(product_id)
        .bind(&batch_no)
        .bind(it.return_qty)
        .bind(unit_cost)
        .bind(line_amt)
        .bind(it.reason.as_deref())
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query("UPDATE purchase_returns SET total_amount = $1 WHERE id = $2")
        .bind(total_amt)
        .bind(return_id)
        .execute(&mut *tx)
        .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "CREATE",
        "purchase_return",
        Some(return_id.to_string()),
        None,
        Some(json!({ "return_no": return_no, "total_amount": total_amt })),
    )
    .await?;
    tx.commit().await?;

    let _ = state.redis.invalidate_alerts(actor.account_set).await;

    Ok(Json(json!({ "id": return_id, "return_no": return_no, "total_amount": total_amt, "message": "采购退货单已过账并扣减批次库存" })))
}

#[derive(Debug, Serialize, FromRow)]
struct PurchaseReturnRow {
    id: Uuid,
    return_no: String,
    supplier_id: Uuid,
    supplier_name: Option<String>,
    warehouse_id: Option<Uuid>,
    warehouse_name: Option<String>,
    return_date: NaiveDate,
    pay_method: Option<String>,
    freight_amount: Decimal,
    refund_now: Decimal,
    reviewer_name: Option<String>,
    transport_equipment: Option<String>,
    temp_record: Option<String>,
    reason: Option<String>,
    total_amount: Decimal,
    operator_name: String,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
struct PurchaseReturnItemRow {
    id: Uuid,
    return_id: Uuid,
    product_id: Uuid,
    product_code: Option<String>,
    product_name: Option<String>,
    batch_no: String,
    return_qty: Decimal,
    unit_cost: Decimal,
    line_amount: Decimal,
    reason: Option<String>,
}

pub async fn list_purchase_returns(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["purchase:return:manage", "purchase:order:view"])?;
    let pool = actor.pool(&state);

    let rows: Vec<PurchaseReturnRow> = sqlx::query_as(
        r#"SELECT r.id, r.return_no, r.supplier_id, s.name AS supplier_name,
                  r.warehouse_id, w.name AS warehouse_name, r.return_date,
                  r.pay_method, r.freight_amount, r.refund_now, r.reviewer_name,
                  r.transport_equipment, r.temp_record, r.reason, r.total_amount,
                  r.operator_name, r.created_at
           FROM purchase_returns r
           LEFT JOIN suppliers s ON s.id = r.supplier_id
           LEFT JOIN warehouses w ON w.id = r.warehouse_id
           ORDER BY r.created_at DESC"#,
    )
    .fetch_all(pool)
    .await?;

    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let items: Vec<PurchaseReturnItemRow> = if ids.is_empty() {
        vec![]
    } else {
        sqlx::query_as(
            r#"SELECT i.id, i.return_id, i.product_id, p.code AS product_code, p.name AS product_name,
                      i.batch_no, i.return_qty, i.unit_cost, i.line_amount, i.reason
               FROM purchase_return_items i
               LEFT JOIN products p ON p.id = i.product_id
               WHERE i.return_id = ANY($1)"#,
        )
        .bind(&ids)
        .fetch_all(pool)
        .await?
    };

    Ok(Json(
        rows.into_iter()
            .map(|r| {
                let line_items: Vec<&PurchaseReturnItemRow> =
                    items.iter().filter(|i| i.return_id == r.id).collect();
                json!({
                    "id": r.id, "return_no": r.return_no, "supplier_id": r.supplier_id,
                    "supplier_name": r.supplier_name, "warehouse_id": r.warehouse_id,
                    "warehouse_name": r.warehouse_name, "return_date": r.return_date,
                    "pay_method": r.pay_method, "freight_amount": r.freight_amount,
                    "refund_now": r.refund_now, "reviewer_name": r.reviewer_name,
                    "transport_equipment": r.transport_equipment, "temp_record": r.temp_record,
                    "reason": r.reason, "total_amount": r.total_amount,
                    "operator_name": r.operator_name, "created_at": r.created_at,
                    "items": line_items
                })
            })
            .collect(),
    ))
}

// ===== 5. GSP 采购/查验/入库台账 =====

#[derive(Debug, Deserialize)]
pub struct ExportQuery {
    pub format: Option<String>,
}

#[derive(Debug, FromRow)]
struct GspPurchaseRecordRow {
    inspect_no: String,
    inspect_date: NaiveDate,
    supplier_name: Option<String>,
    product_code: Option<String>,
    product_name: Option<String>,
    batch_no: String,
    sterilization_batch: Option<String>,
    reg_cert_no: Option<String>,
    expiry_date: NaiveDate,
    unit_cost: Decimal,
    qualified_qty: Decimal,
    unqualified_qty: Decimal,
    conclusion: String,
    inspector_name: String,
}

pub async fn gsp_purchase_records(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<ExportQuery>,
) -> ApiResult<Response> {
    actor.require_any_perm(&["report:gsp:view", "purchase:order:view", "purchase:inspect:manage"])?;
    let rows: Vec<GspPurchaseRecordRow> = sqlx::query_as(
        r#"SELECT i.inspect_no, i.inspect_date, s.name AS supplier_name,
                  p.code AS product_code, p.name AS product_name, ii.batch_no,
                  ii.sterilization_batch, COALESCE(ii.orig_reg_cert_no, p.reg_cert_no) AS reg_cert_no,
                  ii.expiry_date, ii.unit_cost, ii.qualified_qty, ii.unqualified_qty,
                  ii.conclusion, i.inspector_name
           FROM incoming_inspection_items ii
           INNER JOIN incoming_inspections i ON i.id = ii.inspect_id
           LEFT JOIN suppliers s ON s.id = i.supplier_id
           LEFT JOIN products p ON p.id = ii.product_id
           ORDER BY i.inspect_date DESC, i.created_at DESC"#,
    )
    .fetch_all(actor.pool(&state))
    .await?;

    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("\u{FEFF}验收单号,验收日期,供应商,器械编码,器械名称,批号,灭菌批号,注册证号,有效期至,单价,合格数量,不合格数量,验收结论,验收员\n");
        for r in rows {
            csv.push_str(&format!(
                "\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",{},{},{},\"{}\",\"{}\"\n",
                r.inspect_no,
                r.inspect_date,
                r.supplier_name.unwrap_or_default(),
                r.product_code.unwrap_or_default(),
                r.product_name.unwrap_or_default(),
                r.batch_no,
                r.sterilization_batch.unwrap_or_default(),
                r.reg_cert_no.unwrap_or_default(),
                r.expiry_date,
                r.unit_cost,
                r.qualified_qty,
                r.unqualified_qty,
                r.conclusion,
                r.inspector_name
            ));
        }
        return Ok((
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                (header::CONTENT_DISPOSITION, "attachment; filename=\"GSP_purchase_inspection_records.csv\""),
            ],
            csv,
        )
            .into_response());
    }

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "inspect_no": r.inspect_no, "inspect_date": r.inspect_date, "supplier_name": r.supplier_name,
                "product_code": r.product_code, "product_name": r.product_name, "batch_no": r.batch_no,
                "sterilization_batch": r.sterilization_batch, "reg_cert_no": r.reg_cert_no,
                "expiry_date": r.expiry_date, "unit_cost": r.unit_cost,
                "qualified_qty": r.qualified_qty, "unqualified_qty": r.unqualified_qty,
                "conclusion": r.conclusion, "inspector_name": r.inspector_name
            })
        })
        .collect();
    Ok(Json(list).into_response())
}
