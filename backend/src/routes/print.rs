use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct PrintPoHead {
    po_no: String,
    supplier_name: Option<String>,
    warehouse_name: Option<String>,
    order_date: NaiveDate,
    expected_date: Option<NaiveDate>,
    pay_method: String,
    tax_type: String,
    subtotal_excl_tax: Decimal,
    total_tax: Decimal,
    total_amount: Decimal,
    status: String,
    buyer_name: String,
}

#[derive(Debug, FromRow)]
struct PrintPoItem {
    product_code: Option<String>,
    product_name: Option<String>,
    spec: Option<String>,
    model: Option<String>,
    unit: Option<String>,
    manufacturer_name: Option<String>,
    reg_cert_no: Option<String>,
    qty: Decimal,
    unit_price: Decimal,
    tax_rate: Decimal,
    tax_amount: Decimal,
    line_amount: Decimal,
}

#[derive(Debug, FromRow)]
struct PrintInspHead {
    inspect_no: String,
    receipt_no: String,
    po_no: Option<String>,
    supplier_name: Option<String>,
    inspect_date: NaiveDate,
    delivery_note_no: Option<String>,
    invoice_no: Option<String>,
    overall_result: String,
    inspector_name: String,
    reviewer_name: Option<String>,
    is_cold_chain: bool,
    arrival_temp_c: Option<Decimal>,
    subtotal_excl_tax: Decimal,
    total_tax: Decimal,
    total_amount: Decimal,
}

#[derive(Debug, FromRow)]
struct PrintInspItem {
    product_name: Option<String>,
    spec: Option<String>,
    model: Option<String>,
    manufacturer_name: Option<String>,
    registrant_name: Option<String>,
    reg_cert_no: Option<String>,
    storage_condition: Option<String>,
    batch_no: String,
    sterilization_batch: Option<String>,
    udi_code: Option<String>,
    production_date: Option<NaiveDate>,
    expiry_date: NaiveDate,
    arrived_qty: Decimal,
    qualified_qty: Decimal,
    unqualified_qty: Decimal,
    tax_rate: Decimal,
    line_amount: Decimal,
    conclusion: String,
}

#[derive(Debug, FromRow)]
struct PrintSoHead {
    so_no: String,
    customer_name: Option<String>,
    order_date: NaiveDate,
    expected_ship_date: Option<NaiveDate>,
    shipping_address: Option<String>,
    contact_name: Option<String>,
    pay_method: String,
    subtotal_excl_tax: Decimal,
    total_tax: Decimal,
    total_amount: Decimal,
    status: String,
    sales_rep_name: String,
}

#[derive(Debug, FromRow)]
struct PrintSoItem {
    product_name: Option<String>,
    spec: Option<String>,
    model: Option<String>,
    unit: Option<String>,
    manufacturer_name: Option<String>,
    reg_cert_no: Option<String>,
    qty: Decimal,
    unit_price: Decimal,
    tax_rate: Decimal,
    line_amount: Decimal,
}

#[derive(Debug, FromRow)]
struct PrintObHead {
    outbound_no: String,
    customer_name: Option<String>,
    outbound_date: NaiveDate,
    shipping_address: Option<String>,
    transport_mode: Option<String>,
    temp_record: Option<String>,
    subtotal_excl_tax: Decimal,
    total_tax: Decimal,
    total_amount: Decimal,
    review_status: String,
    operator_name: String,
    reviewer_name: Option<String>,
}

#[derive(Debug, FromRow)]
struct PrintObItem {
    product_name: Option<String>,
    spec: Option<String>,
    model: Option<String>,
    manufacturer_name: Option<String>,
    registrant_name: Option<String>,
    reg_cert_no: Option<String>,
    storage_condition: Option<String>,
    batch_no: String,
    sterilization_batch: Option<String>,
    udi_code: Option<String>,
    production_date: Option<NaiveDate>,
    expiry_date: NaiveDate,
    qty: Decimal,
    unit_price: Decimal,
    tax_rate: Decimal,
    line_amount: Decimal,
}

#[derive(Debug, FromRow)]
struct PrintReviewRow {
    review_no: String,
    outbound_no: String,
    review_date: NaiveDate,
    result: String,
    check_qty_ok: bool,
    check_batch_ok: bool,
    check_cert_ok: bool,
    check_pack_ok: bool,
    check_temp_ok: bool,
    reviewer_name: String,
    comment: Option<String>,
}

#[derive(Debug, FromRow)]
struct PrintTempRow {
    warehouse_name: String,
    created_at: DateTime<Utc>,
    device_code: Option<String>,
    outdoor_temp_c: Option<Decimal>,
    outdoor_humidity_pct: Option<Decimal>,
    temp_c: Decimal,
    humidity_pct: Decimal,
    is_abnormal: bool,
    action_taken: Option<String>,
    after_temp_c: Option<Decimal>,
    after_humidity_pct: Option<Decimal>,
    recheck_time: Option<String>,
    recorder_name: String,
}

#[derive(Debug, FromRow)]
struct PrintStockInspRow {
    inspect_date: NaiveDate,
    product_name: Option<String>,
    batch_no: String,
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
    inspector_name: String,
}

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

// ===== 1. 46 份 QR-* 打印模板查询与持久化编辑 =====

pub async fn list_templates(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["print:template:view", "print:execute", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, String, String, String, String, Option<String>, Option<String>, Value, Value, DateTime<Utc>)> =
        sqlx::query_as(
            "SELECT id, code, title, category, source_type, version, company_title, header_note, footer_note, columns_json, signatures_json, updated_at
             FROM print_templates ORDER BY code ASC",
        )
        .fetch_all(actor.pool(&state))
        .await?;
    Ok(Json(rows.into_iter().map(|(id, code, title, cat, src, ver, comp, hn, fn_, cols, sigs, ua)| json!({
        "id": id, "code": code, "title": title, "category": cat, "source_type": src,
        "version": ver, "company_title": comp, "header_note": hn, "footer_note": fn_,
        "columns": cols, "signatures": sigs, "updated_at": ua
    })).collect()))
}

#[derive(Debug, Deserialize)]
pub struct UpdateTemplateReq {
    pub title: Option<String>,
    pub version: Option<String>,
    pub company_title: Option<String>,
    pub header_note: Option<String>,
    pub footer_note: Option<String>,
}

pub async fn update_template(State(state): State<AppState>, actor: AuthUser, Path(code): Path<String>, Json(req): Json<UpdateTemplateReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["print:template:manage", "print:execute"])?;
    let code_up = code.trim().to_uppercase();
    let mut tx = actor.pool(&state).begin().await?;
    let updated = sqlx::query(
        "UPDATE print_templates SET title=COALESCE($1,title), version=COALESCE($2,version), company_title=COALESCE($3,company_title),
         header_note=COALESCE($4,header_note), footer_note=COALESCE($5,footer_note), updated_at=NOW() WHERE code=$6",
    )
    .bind(req.title.as_deref()).bind(req.version.as_deref()).bind(req.company_title.as_deref())
    .bind(req.header_note.as_deref()).bind(req.footer_note.as_deref()).bind(&code_up)
    .execute(&mut *tx).await?;
    if updated.rows_affected() == 0 {
        return Err(ApiError::NotFound(format!("未找到打印模板 {}", code_up)));
    }
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "print_template", Some(code_up.clone()), None, Some(json!({ "version": req.version, "company_title": req.company_title }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "code": code_up, "message": format!("模板 {} 已持久化保存，零重启立即生效", code_up) })))
}

// ===== 2. 列出某个模板对应的可选真实数据库单据 =====

pub async fn list_template_docs(State(state): State<AppState>, actor: AuthUser, Path(code): Path<String>) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["print:template:view", "print:execute", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let src: Option<(String,)> = sqlx::query_as("SELECT source_type FROM print_templates WHERE code = $1")
        .bind(code.trim().to_uppercase()).fetch_optional(pool).await?;
    let source = src.ok_or_else(|| ApiError::NotFound(format!("未找到模板 {}", code)))?.0;

    let sql = match source.as_str() {
        "purchase_order" => Some("SELECT id, po_no, COALESCE((SELECT name FROM suppliers s WHERE s.id=supplier_id),'') || ' | ¥' || total_amount::text, order_date::text FROM purchase_orders ORDER BY created_at DESC LIMIT 50"),
        "incoming_inspection" => Some("SELECT id, inspect_no, receipt_no || ' | ' || overall_result, inspect_date::text FROM incoming_inspections ORDER BY created_at DESC LIMIT 50"),
        "purchase_return" => Some("SELECT id, return_no, '采购退货 | ' || status, return_date::text FROM purchase_returns ORDER BY created_at DESC LIMIT 50"),
        "sales_order" => Some("SELECT id, so_no, COALESCE((SELECT name FROM customers c WHERE c.id=customer_id),'') || ' | ¥' || total_amount::text, order_date::text FROM sales_orders ORDER BY created_at DESC LIMIT 50"),
        "sales_outbound" => Some("SELECT id, outbound_no, COALESCE((SELECT name FROM customers c WHERE c.id=customer_id),'') || ' | ¥' || total_amount::text, outbound_date::text FROM sales_outbounds ORDER BY created_at DESC LIMIT 50"),
        "outbound_review" => Some("SELECT id, review_no, outbound_no || ' | ' || result, review_date::text FROM outbound_reviews ORDER BY created_at DESC LIMIT 50"),
        "delivery_note" => Some("SELECT id, note_no, outbound_no || ' | ' || COALESCE((SELECT name FROM customers c WHERE c.id=customer_id),''), ship_date::text FROM delivery_notes ORDER BY created_at DESC LIMIT 50"),
        "after_sale" => Some("SELECT id, service_no, COALESCE((SELECT name FROM customers c WHERE c.id=customer_id),'') || ' | ' || service_type, service_date::text FROM after_sales_records ORDER BY created_at DESC LIMIT 50"),
        "customer_complaint" => Some("SELECT id, complaint_no, COALESCE((SELECT name FROM customers c WHERE c.id=customer_id),'') || ' | ' || severity, complaint_date::text FROM customer_complaints ORDER BY created_at DESC LIMIT 50"),
        "sales_return_apply" => Some("SELECT id, return_no, outbound_no || ' | ' || status, apply_date::text FROM sales_return_applies ORDER BY created_at DESC LIMIT 50"),
        "quality_hold" => Some("SELECT id, hold_no, batch_no || ' | ' || status, created_at::date::text FROM quality_holds ORDER BY created_at DESC LIMIT 50"),
        "product_disposal" => Some("SELECT id, disposal_no, batch_no || ' | ' || status, created_at::date::text FROM product_disposals ORDER BY created_at DESC LIMIT 50"),
        "adverse_event" => Some("SELECT id, event_no, COALESCE(batch_no,'') || ' | ' || severity, event_date::text FROM adverse_events ORDER BY created_at DESC LIMIT 50"),
        "product_recall" | "product_recall_report" => Some("SELECT id, recall_no, batch_no || ' | ' || recall_level, created_at::date::text FROM product_recalls ORDER BY created_at DESC LIMIT 50"),
        "quality_accident" => Some("SELECT id, accident_no, title, occur_date::text FROM quality_accidents ORDER BY created_at DESC LIMIT 50"),
        "qms_doc_change" => Some("SELECT id, request_no, doc_no || ' ' || doc_name, created_at::date::text FROM qms_document_change_requests ORDER BY created_at DESC LIMIT 50"),
        "first_business_product" => Some("SELECT id, app_no, title, created_at::date::text FROM first_business_applications WHERE app_type='PRODUCT' ORDER BY created_at DESC LIMIT 50"),
        "first_business_supplier" => Some("SELECT id, app_no, title, created_at::date::text FROM first_business_applications WHERE app_type='SUPPLIER' ORDER BY created_at DESC LIMIT 50"),
        "first_business_customer" => Some("SELECT id, app_no, title, created_at::date::text FROM first_business_applications WHERE app_type='CUSTOMER' ORDER BY created_at DESC LIMIT 50"),
        "first_business_carrier" => Some("SELECT id, app_no, title, created_at::date::text FROM first_business_applications WHERE app_type='CARRIER' ORDER BY created_at DESC LIMIT 50"),
        "supplier_evaluation" => Some("SELECT id, COALESCE((SELECT name FROM suppliers s WHERE s.id=supplier_id),'') || ' (' || eval_year || ')', conclusion, eval_date::text FROM supplier_evaluations ORDER BY eval_date DESC LIMIT 50"),
        _ => None, // 台账类模板无需选单，直接渲染全量实时台账！
    };

    if let Some(q) = sql {
        let rows: Vec<(Uuid, String, String, String)> = sqlx::query_as(q).fetch_all(pool).await?;
        Ok(Json(rows.into_iter().map(|(id, doc_no, summary, date)| json!({ "id": id, "doc_no": doc_no, "summary": summary, "date": date })).collect()))
    } else {
        Ok(Json(vec![]))
    }
}

// ===== 3. 真实数据库渲染引擎（单张 & 批量连续打印） =====

#[derive(Debug, Deserialize)]
pub struct RenderQuery {
    pub doc_id: Option<Uuid>,
}

pub async fn render_template(State(state): State<AppState>, actor: AuthUser, Path(code): Path<String>, Query(q): Query<RenderQuery>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["print:template:view", "print:execute", "dashboard:view"])?;
    let data = render_single_doc(actor.pool(&state), &code.trim().to_uppercase(), q.doc_id).await?;
    Ok(Json(data))
}

#[derive(Debug, Deserialize)]
pub struct BatchRenderReq {
    pub template_code: String,
    pub doc_ids: Vec<Uuid>,
}

pub async fn batch_render(State(state): State<AppState>, actor: AuthUser, Json(req): Json<BatchRenderReq>) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["print:template:view", "print:execute"])?;
    let code_up = req.template_code.trim().to_uppercase();
    let pool = actor.pool(&state);
    if req.doc_ids.is_empty() {
        return Ok(Json(vec![render_single_doc(pool, &code_up, None).await?]));
    }
    let mut out = Vec::new();
    for did in req.doc_ids {
        out.push(render_single_doc(pool, &code_up, Some(did)).await?);
    }
    Ok(Json(out))
}

async fn render_single_doc(pool: &PgPool, code: &str, doc_id: Option<Uuid>) -> ApiResult<Value> {
    let tpl: Option<(String, String, String, String, Option<String>, Option<String>, Value, Value)> = sqlx::query_as(
        "SELECT title, source_type, version, company_title, header_note, footer_note, columns_json, signatures_json
         FROM print_templates WHERE code = $1",
    ).bind(code).fetch_optional(pool).await?;
    let (title, source_type, version, company_title, _header_note, footer_note, columns, sigs) =
        tpl.ok_or_else(|| ApiError::NotFound(format!("未找到打印模板 {}", code)))?;

    let today_str = Local::now().format("%Y-%m-%d").to_string();
    let mut doc_no = format!("{}-{}", code.replace('-', ""), Local::now().format("%Y%m%d"));
    let mut doc_date = today_str.clone();
    let mut meta: Vec<Value> = vec![];
    let mut rows: Vec<Value> = vec![];

    match source_type.as_str() {
        "purchase_order" => {
            if let Some(id) = doc_id {
                let po: Option<PrintPoHead> = sqlx::query_as(
                    r#"SELECT po.po_no, s.name AS supplier_name, w.name AS warehouse_name,
                              po.order_date, po.expected_date, po.pay_method, po.tax_type,
                              po.subtotal_excl_tax, po.total_tax, po.total_amount, po.status, po.buyer_name
                       FROM purchase_orders po
                       LEFT JOIN suppliers s ON s.id=po.supplier_id
                       LEFT JOIN warehouses w ON w.id=po.warehouse_id
                       WHERE po.id=$1"#,
                ).bind(id).fetch_optional(pool).await?;
                if let Some(h) = po {
                    doc_no = h.po_no; doc_date = h.order_date.to_string();
                    meta = vec![
                        json!({"label":"供应商","value":h.supplier_name.unwrap_or_default()}),
                        json!({"label":"仓库 / 交货日","value":format!("{} / {}", h.warehouse_name.unwrap_or_default(), h.expected_date.map(|d| d.to_string()).unwrap_or_default())}),
                        json!({"label":"结算 / 税种","value":format!("{} / {}", h.pay_method, h.tax_type)}),
                        json!({"label":"不含税 / 税额 / 价税合计","value":format!("¥{} / ¥{} / ¥{}", h.subtotal_excl_tax, h.total_tax, h.total_amount)}),
                        json!({"label":"采购员 / 状态","value":format!("{} / {}", h.buyer_name, h.status)}),
                    ];
                    let items: Vec<PrintPoItem> = sqlx::query_as(
                        r#"SELECT p.code AS product_code, p.name AS product_name, p.spec, p.model, p.unit,
                                  m.name AS manufacturer_name, p.reg_cert_no, i.qty, i.unit_price,
                                  i.tax_rate, i.tax_amount, i.line_amount
                           FROM purchase_order_items i
                           LEFT JOIN products p ON p.id=i.product_id
                           LEFT JOIN manufacturers m ON m.id=p.manufacturer_id
                           WHERE i.po_id=$1"#,
                    ).bind(id).fetch_all(pool).await?;
                    rows = items.into_iter().map(|i| json!({
                        "product_code":i.product_code,"product_name":i.product_name,
                        "spec":format!("{} {}", i.spec.unwrap_or_default(), i.model.unwrap_or_default()).trim().to_string(),
                        "unit":i.unit,"manufacturer_name":i.manufacturer_name,"reg_cert_no":i.reg_cert_no,
                        "qty":i.qty,"unit_price":i.unit_price,"tax_rate":i.tax_rate,
                        "tax_amount":i.tax_amount,"line_amount":i.line_amount
                    })).collect();
                }
            }
        }
        "incoming_inspection" => {
            if let Some(id) = doc_id {
                let ins: Option<PrintInspHead> = sqlx::query_as(
                    r#"SELECT i.inspect_no, i.receipt_no, i.po_no, s.name AS supplier_name, i.inspect_date,
                              i.delivery_note_no, i.invoice_no, i.overall_result, i.inspector_name, i.reviewer_name,
                              i.is_cold_chain, i.arrival_temp_c, i.subtotal_excl_tax, i.total_tax, i.total_amount
                       FROM incoming_inspections i
                       LEFT JOIN suppliers s ON s.id=i.supplier_id
                       WHERE i.id=$1"#,
                ).bind(id).fetch_optional(pool).await?;
                if let Some(h) = ins {
                    doc_no = h.inspect_no; doc_date = h.inspect_date.to_string();
                    meta = vec![
                        json!({"label":"供应商","value":h.supplier_name.unwrap_or_default()}),
                        json!({"label":"关联单号","value":format!("收货:{} / 采购:{} / 随货:{}", h.receipt_no, h.po_no.unwrap_or_default(), h.delivery_note_no.unwrap_or_default())}),
                        json!({"label":"发票号 / 价税合计","value":format!("{} / ¥{} (税¥{})", h.invoice_no.unwrap_or_else(|| "-".into()), h.total_amount, h.total_tax)}),
                        json!({"label":"验收员 / 复核员 / 温控","value":format!("{} / {} / {}", h.inspector_name, h.reviewer_name.unwrap_or_else(|| "-".into()), if h.is_cold_chain { format!("冷链 {}℃", h.arrival_temp_c.map(|x| x.to_string()).unwrap_or_else(|| "-".into())) } else { "常温".into() })}),
                        json!({"label":"总体结论 / 不含税","value":format!("{} / ¥{}", h.overall_result, h.subtotal_excl_tax)}),
                    ];
                    let items: Vec<PrintInspItem> = sqlx::query_as(
                        r#"SELECT p.name AS product_name, p.spec, p.model, m.name AS manufacturer_name,
                                  p.registrant_name, COALESCE(ii.orig_reg_cert_no, p.reg_cert_no) AS reg_cert_no,
                                  p.storage_condition, ii.batch_no, ii.sterilization_batch, ii.udi_code,
                                  ii.production_date, ii.expiry_date, ii.arrived_qty, ii.qualified_qty,
                                  ii.unqualified_qty, ii.tax_rate, ii.line_amount, ii.conclusion
                           FROM incoming_inspection_items ii
                           LEFT JOIN products p ON p.id=ii.product_id
                           LEFT JOIN manufacturers m ON m.id=p.manufacturer_id
                           WHERE ii.inspect_id=$1"#,
                    ).bind(id).fetch_all(pool).await?;
                    rows = items.into_iter().map(|i| json!({
                        "product_name":i.product_name,
                        "spec":format!("{} {}", i.spec.unwrap_or_default(), i.model.unwrap_or_default()).trim().to_string(),
                        "manufacturer_name":i.manufacturer_name,"registrant_name":i.registrant_name,
                        "reg_cert_no":i.reg_cert_no,"storage_condition":i.storage_condition,
                        "batch_no":i.batch_no,"sterilization_batch":i.sterilization_batch,"udi_code":i.udi_code,
                        "production_date":i.production_date,"expiry_date":i.expiry_date,
                        "arrived_qty":i.arrived_qty,"qualified_qty":i.qualified_qty,"unqualified_qty":i.unqualified_qty,
                        "tax_rate":i.tax_rate,"line_amount":i.line_amount,"conclusion":i.conclusion
                    })).collect();
                }
            }
        }
        "sales_order" => {
            if let Some(id) = doc_id {
                let so: Option<PrintSoHead> = sqlx::query_as(
                    r#"SELECT o.so_no, c.name AS customer_name, o.order_date, o.expected_ship_date,
                              o.shipping_address, o.contact_name, o.pay_method,
                              o.subtotal_excl_tax, o.total_tax, o.total_amount, o.status, o.sales_rep_name
                       FROM sales_orders o
                       LEFT JOIN customers c ON c.id=o.customer_id
                       WHERE o.id=$1"#,
                ).bind(id).fetch_optional(pool).await?;
                if let Some(h) = so {
                    doc_no = h.so_no; doc_date = h.order_date.to_string();
                    meta = vec![
                        json!({"label":"购货客户","value":h.customer_name.unwrap_or_default()}),
                        json!({"label":"联系人 / 交货日","value":format!("{} / {}", h.contact_name.unwrap_or_default(), h.expected_ship_date.map(|d| d.to_string()).unwrap_or_default())}),
                        json!({"label":"收货地址","value":h.shipping_address.unwrap_or_default()}),
                        json!({"label":"结算 / 价税合计","value":format!("{} / ¥{} (不含税¥{}, 税¥{})", h.pay_method, h.total_amount, h.subtotal_excl_tax, h.total_tax)}),
                        json!({"label":"销售员 / 状态","value":format!("{} / {}", h.sales_rep_name, h.status)}),
                    ];
                    let items: Vec<PrintSoItem> = sqlx::query_as(
                        r#"SELECT p.name AS product_name, p.spec, p.model, p.unit, m.name AS manufacturer_name,
                                  p.reg_cert_no, i.qty, i.unit_price, i.tax_rate, i.line_amount
                           FROM sales_order_items i
                           LEFT JOIN products p ON p.id=i.product_id
                           LEFT JOIN manufacturers m ON m.id=p.manufacturer_id
                           WHERE i.so_id=$1"#,
                    ).bind(id).fetch_all(pool).await?;
                    rows = items.into_iter().map(|i| json!({
                        "product_name":i.product_name,
                        "spec":format!("{} {}", i.spec.unwrap_or_default(), i.model.unwrap_or_default()).trim().to_string(),
                        "unit":i.unit,"manufacturer_name":i.manufacturer_name,"reg_cert_no":i.reg_cert_no,
                        "qty":i.qty,"unit_price":i.unit_price,"tax_rate":i.tax_rate,"line_amount":i.line_amount
                    })).collect();
                }
            }
        }
        "sales_outbound" => {
            if let Some(id) = doc_id {
                let ob: Option<PrintObHead> = sqlx::query_as(
                    r#"SELECT o.outbound_no, c.name AS customer_name, o.outbound_date, o.shipping_address,
                              o.transport_mode, o.temp_record, o.subtotal_excl_tax, o.total_tax,
                              o.total_amount, o.review_status, o.operator_name, o.reviewer_name
                       FROM sales_outbounds o
                       LEFT JOIN customers c ON c.id=o.customer_id
                       WHERE o.id=$1"#,
                ).bind(id).fetch_optional(pool).await?;
                if let Some(h) = ob {
                    doc_no = h.outbound_no; doc_date = h.outbound_date.to_string();
                    meta = vec![
                        json!({"label":"购货客户","value":h.customer_name.unwrap_or_default()}),
                        json!({"label":"收货地址","value":h.shipping_address.unwrap_or_default()}),
                        json!({"label":"运输 / 温度记录","value":format!("{} / {}", h.transport_mode.unwrap_or_else(|| "-".into()), h.temp_record.unwrap_or_else(|| "-".into()))}),
                        json!({"label":"不含税 / 税额 / 价税合计","value":format!("¥{} / ¥{} / ¥{}", h.subtotal_excl_tax, h.total_tax, h.total_amount)}),
                        json!({"label":"制单 / 复核","value":format!("{} / {} ({})", h.operator_name, h.reviewer_name.unwrap_or_else(|| "-".into()), h.review_status)}),
                    ];
                    let items: Vec<PrintObItem> = sqlx::query_as(
                        r#"SELECT p.name AS product_name, p.spec, p.model, m.name AS manufacturer_name,
                                  p.registrant_name, COALESCE(i.orig_reg_cert_no, p.reg_cert_no) AS reg_cert_no,
                                  p.storage_condition, i.batch_no, i.sterilization_batch, i.udi_code,
                                  i.production_date, i.expiry_date, i.qty, i.unit_price, i.tax_rate, i.line_amount
                           FROM sales_outbound_items i
                           LEFT JOIN products p ON p.id=i.product_id
                           LEFT JOIN manufacturers m ON m.id=p.manufacturer_id
                           WHERE i.outbound_id=$1"#,
                    ).bind(id).fetch_all(pool).await?;
                    rows = items.into_iter().map(|i| json!({
                        "product_name":i.product_name,
                        "spec":format!("{} {}", i.spec.unwrap_or_default(), i.model.unwrap_or_default()).trim().to_string(),
                        "manufacturer_name":i.manufacturer_name,"registrant_name":i.registrant_name,
                        "reg_cert_no":i.reg_cert_no,"storage_condition":i.storage_condition,
                        "batch_no":i.batch_no,"sterilization_batch":i.sterilization_batch,"udi_code":i.udi_code,
                        "production_date":i.production_date,"expiry_date":i.expiry_date,
                        "qty":i.qty,"unit_price":i.unit_price,"tax_rate":i.tax_rate,"line_amount":i.line_amount
                    })).collect();
                }
            }
        }
        "delivery_note" => {
            if let Some(id) = doc_id {
                let dn: Option<(String, Uuid, String, Option<String>, NaiveDate, Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
                    "SELECT d.note_no, d.outbound_id, d.outbound_no, c.name, d.ship_date, d.shipping_address, d.maker_name, d.reviewer_name
                     FROM delivery_notes d LEFT JOIN customers c ON c.id=d.customer_id WHERE d.id=$1",
                ).bind(id).fetch_optional(pool).await?;
                if let Some((no, oid, ono, cname, sd, addr, mk, rv)) = dn {
                    doc_no = no; doc_date = sd.to_string();
                    meta = vec![json!({"label":"购货单位","value":cname.unwrap_or_default()}), json!({"label":"关联出库单","value":ono}), json!({"label":"收货地址","value":addr.unwrap_or_default()}), json!({"label":"制单 / 复核","value":format!("{} / {}", mk.unwrap_or_default(), rv.unwrap_or_default())})];
                    let items: Vec<PrintObItem> = sqlx::query_as(
                        r#"SELECT p.name AS product_name, p.spec, p.model, m.name AS manufacturer_name,
                                  p.registrant_name, COALESCE(i.orig_reg_cert_no, p.reg_cert_no) AS reg_cert_no,
                                  p.storage_condition, i.batch_no, i.sterilization_batch, i.udi_code,
                                  i.production_date, i.expiry_date, i.qty, i.unit_price, i.tax_rate, i.line_amount
                           FROM sales_outbound_items i
                           LEFT JOIN products p ON p.id=i.product_id
                           LEFT JOIN manufacturers m ON m.id=p.manufacturer_id
                           WHERE i.outbound_id=$1"#,
                    ).bind(oid).fetch_all(pool).await?;
                    rows = items.into_iter().map(|i| json!({
                        "product_name":i.product_name,
                        "spec":format!("{} {}", i.spec.unwrap_or_default(), i.model.unwrap_or_default()).trim().to_string(),
                        "reg_cert_no":i.reg_cert_no,"manufacturer_name":i.manufacturer_name,
                        "registrant_name":i.registrant_name,"storage_condition":i.storage_condition,
                        "batch_no":i.batch_no,"sterilization_batch":i.sterilization_batch,
                        "udi_code":i.udi_code,"production_date":i.production_date,
                        "expiry_date":i.expiry_date,"qty":i.qty,"unit_price":i.unit_price,
                        "tax_rate":i.tax_rate,"line_amount":i.line_amount
                    })).collect();
                }
            }
        }
        "outbound_review" => {
            if let Some(id) = doc_id {
                let rv: Option<PrintReviewRow> = sqlx::query_as(
                    r#"SELECT review_no, outbound_no, review_date, result,
                              check_qty_ok, check_batch_ok, check_cert_ok, check_pack_ok, check_temp_ok,
                              reviewer_name, comment
                       FROM outbound_reviews WHERE id=$1"#,
                ).bind(id).fetch_optional(pool).await?;
                if let Some(r) = rv {
                    doc_no = r.review_no.clone(); doc_date = r.review_date.to_string();
                    let checks = format!(
                        "数量:{} 批号效期:{} 注册证:{} 包装:{} 温控:{}",
                        if r.check_qty_ok { "✓" } else { "✗" },
                        if r.check_batch_ok { "✓" } else { "✗" },
                        if r.check_cert_ok { "✓" } else { "✗" },
                        if r.check_pack_ok { "✓" } else { "✗" },
                        if r.check_temp_ok { "✓" } else { "✗" },
                    );
                    meta = vec![json!({"label":"5项GSP复核","value":checks})];
                    rows = vec![json!({"review_no":r.review_no,"outbound_no":r.outbound_no,"review_date":r.review_date,"result":r.result,"checks":checks,"reviewer_name":r.reviewer_name,"comment":r.comment})];
                }
            }
        }
        "sales_return_apply" => {
            if let Some(id) = doc_id {
                let sr: Option<(String, String, Option<String>, NaiveDate, String, String)> = sqlx::query_as(
                    "SELECT r.return_no, r.outbound_no, c.name, r.apply_date, r.reason, r.status
                     FROM sales_return_applies r LEFT JOIN customers c ON c.id=r.customer_id WHERE r.id=$1",
                ).bind(id).fetch_optional(pool).await?;
                if let Some((no, ono, cname, dt, r, st)) = sr {
                    doc_no = no; doc_date = dt.to_string();
                    meta = vec![json!({"label":"原出库单","value":ono}), json!({"label":"客户","value":cname.unwrap_or_default()}), json!({"label":"状态","value":st})];
                    let items: Vec<(Option<String>, String, NaiveDate, Decimal, Decimal, Decimal)> = sqlx::query_as(
                        "SELECT p.name, i.batch_no, i.expiry_date, i.return_qty, i.qualified_qty, i.unqualified_qty
                         FROM sales_return_apply_items i LEFT JOIN products p ON p.id=i.product_id WHERE i.return_apply_id=$1",
                    ).bind(id).fetch_all(pool).await?;
                    rows = items.into_iter().map(|(pn, bn, ed, rq, qq, uq)| json!({"product_name":pn,"batch_no":bn,"expiry_date":ed,"return_qty":rq,"qualified_qty":qq,"unqualified_qty":uq,"reason":r})).collect();
                }
            }
        }
        "quality_hold" => {
            if let Some(id) = doc_id {
                let qh: Option<(String, Option<String>, String, Decimal, String, String, String, String)> = sqlx::query_as(
                    "SELECT h.hold_no, p.name, h.batch_no, h.qty, h.reason, h.disposition, h.status, h.reporter_name
                     FROM quality_holds h LEFT JOIN products p ON p.id=h.product_id WHERE h.id=$1",
                ).bind(id).fetch_optional(pool).await?;
                if let Some((no, pn, bn, q, r, d, st, rn)) = qh {
                    doc_no = no.clone();
                    meta = vec![json!({"label":"报告人","value":rn})];
                    rows = vec![json!({"hold_no":no,"product_name":pn,"batch_no":bn,"qty":q,"reason":r,"disposition":d,"status":st})];
                }
            }
        }
        "product_disposal" => {
            if let Some(id) = doc_id {
                let pd: Option<(String, Option<String>, String, Decimal, String, String, String, String, String)> = sqlx::query_as(
                    "SELECT d.disposal_no, p.name, d.batch_no, d.qty, d.method, d.location, d.reason, d.destroyer_name, d.supervisor_name
                     FROM product_disposals d LEFT JOIN products p ON p.id=d.product_id WHERE d.id=$1",
                ).bind(id).fetch_optional(pool).await?;
                if let Some((no, pn, bn, q, m, loc, r, dn, sn)) = pd {
                    doc_no = no.clone();
                    meta = vec![json!({"label":"销毁人 / 监销人","value":format!("{} / {}", dn, sn)})];
                    rows = vec![json!({"disposal_no":no,"product_name":pn,"batch_no":bn,"qty":q,"method":m,"location":loc,"reason":r})];
                }
            }
        }
        "product_recall" | "product_recall_report" => {
            if let Some(id) = doc_id {
                let pr: Option<(String, String, Option<String>, String, String, Option<Value>, Option<String>, i32, Decimal, Option<String>)> = sqlx::query_as(
                    "SELECT r.recall_no, r.recall_level, p.name, r.batch_no, r.reason, r.affected_json, r.plan_summary, r.notify_count, r.actual_recovered_qty, r.disposal_method
                     FROM product_recalls r LEFT JOIN products p ON p.id=r.product_id WHERE r.id=$1",
                ).bind(id).fetch_optional(pool).await?;
                if let Some((no, lv, pn, bn, r, aff, ps, nc, rq, dm)) = pr {
                    doc_no = no.clone();
                    let aff_cnt = aff.as_ref().and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
                    let pb = format!("{} / {}", pn.clone().unwrap_or_default(), bn);
                    rows = vec![json!({"recall_no":no,"recall_level":lv,"product_name":pn,"batch_no":bn,"product_batch":pb,"reason":r,"affected_summary":format!("涉及 {} 条出库记录", aff_cnt),"notify_count":nc,"actual_recovered_qty":rq,"disposal_method":dm,"plan_summary":ps})];
                }
            }
        }
        "adverse_event" => {
            if let Some(id) = doc_id {
                let ae: Option<(String, NaiveDate, String, Option<String>, Option<String>, String, String)> = sqlx::query_as(
                    "SELECT a.event_no, a.event_date, a.severity, p.name, a.batch_no, a.description, a.report_status
                     FROM adverse_events a LEFT JOIN products p ON p.id=a.product_id WHERE a.id=$1",
                ).bind(id).fetch_optional(pool).await?;
                if let Some((no, dt, sev, pn, bn, d, rs)) = ae {
                    doc_no = no.clone(); doc_date = dt.to_string();
                    rows = vec![json!({"event_no":no,"severity":sev,"product_name":pn,"batch_no":bn,"description":d,"report_status":rs})];
                }
            }
        }
        "quality_accident" => {
            if let Some(id) = doc_id {
                let qa: Option<(String, NaiveDate, String, Option<String>, Option<String>, String)> = sqlx::query_as(
                    "SELECT accident_no, occur_date, title, root_cause, capa_plan, status FROM quality_accidents WHERE id=$1",
                ).bind(id).fetch_optional(pool).await?;
                if let Some((no, dt, t, rc, cp, st)) = qa {
                    doc_no = no.clone(); doc_date = dt.to_string();
                    rows = vec![json!({"accident_no":no,"occur_date":dt,"title":t,"root_cause":rc,"capa_plan":cp,"status":st})];
                }
            }
        }
        "qms_doc_change" => {
            if let Some(id) = doc_id {
                let qc: Option<(String, String, String, Option<String>, Option<String>, String)> = sqlx::query_as(
                    "SELECT request_no, doc_no, change_type, old_version, new_version, change_content FROM qms_document_change_requests WHERE id=$1",
                ).bind(id).fetch_optional(pool).await?;
                if let Some((no, dno, ct, ov, nv, cc)) = qc {
                    doc_no = no.clone();
                    rows = vec![json!({"request_no":no,"doc_no":dno,"change_type":ct,"old_version":ov,"new_version":nv,"change_content":cc})];
                }
            }
        }
        "first_business_product" | "first_business_supplier" | "first_business_customer" | "first_business_carrier" => {
            if let Some(id) = doc_id {
                let fb: Option<(String, String, String, String, Value)> = sqlx::query_as(
                    "SELECT app_no, title, applicant_name, status, payload_json FROM first_business_applications WHERE id=$1",
                ).bind(id).fetch_optional(pool).await?;
                if let Some((no, t, app, st, payload)) = fb {
                    doc_no = no.clone();
                    meta = vec![json!({"label":"标题","value":t}), json!({"label":"申请人 / 状态","value":format!("{} / {}", app, st)})];
                    if let Some(obj) = payload.as_object() {
                        rows = obj.iter().map(|(k, v)| {
                            let val_str = match v { Value::String(s) => s.clone(), Value::Bool(b) => if *b { "是".into() } else { "否".into() }, other => other.to_string() };
                            json!({ "app_no": no, "field": k, "value": val_str })
                        }).collect();
                    }
                }
            }
        }
        "supplier_evaluation" => {
            let list: Vec<(Option<String>, i32, Decimal, Decimal, String, Option<String>)> = sqlx::query_as(
                "SELECT s.name, e.eval_year, e.license_change_score, e.quality_score, e.conclusion, e.evaluator_name
                 FROM supplier_evaluations e LEFT JOIN suppliers s ON s.id=e.supplier_id
                 WHERE ($1::UUID IS NULL OR e.id=$1) ORDER BY e.eval_date DESC LIMIT 30",
            ).bind(doc_id).fetch_all(pool).await?;
            rows = list.into_iter().map(|(sn, yr, ls, qs, c, ev)| json!({"supplier_name":sn,"eval_year":yr,"license_score":ls,"quality_score":qs,"conclusion":c,"evaluator_name":ev.unwrap_or_default()})).collect();
        }
        "qms_documents" => {
            let list: Vec<(String, String, String, String, NaiveDate, String)> = sqlx::query_as("SELECT doc_no, doc_name, category, version, issue_date, status FROM qms_documents ORDER BY doc_no").fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, nm, c, v, dt, st)| json!({"doc_no":no,"doc_name":nm,"category":c,"version":v,"issue_date":dt,"status":st})).collect();
        }
        "qms_external_documents" => {
            let list: Vec<(String, String, String, NaiveDate, String)> = sqlx::query_as("SELECT doc_no, doc_name, version, issue_date, status FROM qms_documents WHERE is_external=TRUE ORDER BY doc_no").fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, nm, v, dt, st)| json!({"doc_no":no,"doc_name":nm,"version":v,"issue_date":dt,"status":st})).collect();
        }
        "qms_obsolete_documents" => {
            let list: Vec<(String, String, String, NaiveDate, String)> = sqlx::query_as("SELECT doc_no, doc_name, version, issue_date, status FROM qms_documents WHERE status='OBSOLETE' ORDER BY doc_no").fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, nm, v, dt, st)| json!({"doc_no":no,"doc_name":nm,"version":v,"issue_date":dt,"status":st})).collect();
        }
        "qms_distributions" => {
            let list: Vec<(String, String, String, Option<String>, String, NaiveDate)> = sqlx::query_as("SELECT q.doc_no, q.doc_name, d.action_type, d.copy_no, d.recipient_name, d.action_date FROM qms_document_distributions d JOIN qms_documents q ON q.id=d.document_id ORDER BY d.action_date DESC LIMIT 50").fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, nm, at, cn, rn, dt)| json!({"doc_no":no,"doc_name":nm,"action_type":at,"copy_no":cn,"recipient_name":rn,"action_date":dt})).collect();
        }
        "qualified_suppliers" => {
            let list: Vec<(String, String, Option<String>, Option<NaiveDate>, Option<String>, Option<String>)> = sqlx::query_as("SELECT code, name, med_license_no, med_license_expiry, contact_name, contact_phone FROM suppliers WHERE first_business_status='APPROVED' ORDER BY code").fetch_all(pool).await?;
            rows = list.into_iter().map(|(c, n, m, e, cn, cp)| json!({"code":c,"name":n,"med_license_no":m,"med_license_expiry":e,"contact_name":cn,"contact_phone":cp})).collect();
        }
        "qualified_customers" => {
            let list: Vec<(String, String, String, Option<String>, Option<NaiveDate>, Option<String>)> = sqlx::query_as("SELECT code, name, customer_type, med_license_no, med_license_expiry, contact_name FROM customers WHERE first_business_status='APPROVED' ORDER BY code").fetch_all(pool).await?;
            rows = list.into_iter().map(|(c, n, t, m, e, cn)| json!({"code":c,"name":n,"customer_type":t,"med_license_no":m,"med_license_expiry":e,"contact_name":cn})).collect();
        }
        "temp_humidity_logs" => {
            let list: Vec<PrintTempRow> = sqlx::query_as(
                r#"SELECT w.name AS warehouse_name, t.created_at, t.device_code,
                          t.outdoor_temp_c, t.outdoor_humidity_pct, t.temp_c, t.humidity_pct,
                          t.is_abnormal, t.action_taken, t.after_temp_c, t.after_humidity_pct,
                          t.recheck_time, t.recorder_name
                   FROM temp_humidity_logs t
                   JOIN warehouses w ON w.id=t.warehouse_id
                   ORDER BY t.created_at DESC LIMIT 50"#,
            ).fetch_all(pool).await?;
            rows = list.into_iter().map(|t| json!({
                "warehouse_name":t.warehouse_name,
                "recorded_at":t.created_at.format("%Y-%m-%d %H:%M").to_string(),
                "device_code":t.device_code,
                "outdoor_temp_c":t.outdoor_temp_c,"outdoor_humidity_pct":t.outdoor_humidity_pct,
                "temperature_c":t.temp_c,"humidity_pct":t.humidity_pct,
                "is_abnormal":if t.is_abnormal {"越界报警"} else {"正常"},
                "action_taken":t.action_taken,"after_temp_c":t.after_temp_c,
                "after_humidity_pct":t.after_humidity_pct,"recheck_time":t.recheck_time,
                "operator_name":t.recorder_name
            })).collect();
        }
        "stock_inspections" => {
            let list: Vec<PrintStockInspRow> = sqlx::query_as(
                r#"SELECT s.inspect_date, p.name AS product_name, s.batch_no, s.maintain_type,
                          s.check_qty, s.appearance_ok, s.packaging_ok, s.label_ok, s.expiry_ok,
                          s.hygiene_ok, s.storage_cond_ok, s.recheck_needed, s.conclusion, s.inspector_name
                   FROM stock_inspections s
                   LEFT JOIN products p ON p.id=s.product_id
                   ORDER BY s.inspect_date DESC LIMIT 50"#,
            ).fetch_all(pool).await?;
            rows = list.into_iter().map(|s| json!({
                "inspect_date":s.inspect_date,"product_name":s.product_name,"batch_no":s.batch_no,
                "inspect_type":s.maintain_type,"check_qty":s.check_qty,
                "checks":format!("外{} 包{} 标{} 效{} 卫{} 储{}",
                    if s.appearance_ok {"✓"} else {"✗"}, if s.packaging_ok {"✓"} else {"✗"},
                    if s.label_ok {"✓"} else {"✗"}, if s.expiry_ok {"✓"} else {"✗"},
                    if s.hygiene_ok {"✓"} else {"✗"}, if s.storage_cond_ok {"✓"} else {"✗"}),
                "recheck_needed":if s.recheck_needed {"需复检"} else {"否"},
                "result":s.conclusion,"inspector_name":s.inspector_name
            })).collect();
        }
        "equipment_list" => {
            let list: Vec<(String, String, Option<String>, Option<String>, Option<NaiveDate>, Option<NaiveDate>, String)> = sqlx::query_as("SELECT eq_no, name, model, location, last_cal_date, next_cal_date, status FROM equipment ORDER BY eq_no").fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, nm, m, loc, lc, nc, st)| json!({"eq_no":no,"name":nm,"model":m,"location":loc,"last_cal_date":lc,"next_cal_date":nc,"status":st})).collect();
        }
        "equipment_calibrations" => {
            let list: Vec<(String, NaiveDate, Option<NaiveDate>, Option<String>, Option<String>, String)> = sqlx::query_as("SELECT e.name, c.plan_date, c.actual_date, c.cal_org, c.cert_no, c.result FROM equipment_calibrations c JOIN equipment e ON e.id=c.equipment_id ORDER BY c.plan_date DESC LIMIT 50").fetch_all(pool).await?;
            rows = list.into_iter().map(|(en, pd, ad, org, cn, r)| json!({"equipment_name":en,"plan_date":pd,"actual_date":ad,"cal_org":org,"cert_no":cn,"result":r})).collect();
        }
        "equipment_maintenances" => {
            let list: Vec<(String, NaiveDate, String, String, String, String)> = sqlx::query_as("SELECT e.name, m.maintain_date, m.maintain_type, m.content, m.result, m.operator_name FROM equipment_maintenances m JOIN equipment e ON e.id=m.equipment_id ORDER BY m.maintain_date DESC LIMIT 50").fetch_all(pool).await?;
            rows = list.into_iter().map(|(en, dt, mt, cont, r, op)| json!({"equipment_name":en,"maintain_date":dt,"maintain_type":mt,"content":cont,"result":r,"operator_name":op})).collect();
        }
        "equipment_scraps" => {
            let list: Vec<(String, String, String, NaiveDate, Decimal, String)> = sqlx::query_as("SELECT s.scrap_no, e.eq_no, e.name, s.scrap_date, s.residual_value, s.reason FROM equipment_scraps s JOIN equipment e ON e.id=s.equipment_id ORDER BY s.scrap_date DESC LIMIT 50").fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, eno, en, dt, rv, r)| json!({"scrap_no":no,"eq_no":eno,"equipment_name":en,"scrap_date":dt,"residual_value":rv,"reason":r})).collect();
        }
        "health_records" => {
            let list: Vec<(String, NaiveDate, String, String, Option<NaiveDate>)> = sqlx::query_as("SELECT u.real_name, h.check_date, h.hospital, h.result, h.next_date FROM employee_health_records h JOIN users u ON u.id=h.user_id ORDER BY h.check_date DESC LIMIT 50").fetch_all(pool).await?;
            rows = list.into_iter().map(|(rn, cd, hp, res, nd)| json!({"real_name":rn,"check_date":cd,"hospital":hp,"result":res,"next_date":nd})).collect();
        }
        "training_plans" => {
            let list: Vec<(String, i32, String, NaiveDate, String, Decimal)> = sqlx::query_as("SELECT plan_no, plan_year, title, train_date, trainer, hours FROM training_records WHERE record_type='PLAN' ORDER BY train_date DESC").fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, yr, t, dt, tr, h)| json!({"plan_no":no,"plan_year":yr,"title":t,"train_date":dt,"trainer":tr,"hours":h})).collect();
        }
        "training_records" => {
            let list: Vec<(String, String, NaiveDate, String, String, String)> = sqlx::query_as("SELECT plan_no, title, train_date, trainer, attendees, exam_result FROM training_records WHERE record_type='RECORD' ORDER BY train_date DESC").fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, t, dt, tr, att, er)| json!({"plan_no":no,"title":t,"train_date":dt,"trainer":tr,"attendees":att,"exam_result":er})).collect();
        }
        "training_requests" => {
            let list: Vec<(String, String, Option<String>, NaiveDate, Option<String>, String)> = sqlx::query_as("SELECT plan_no, title, department_name, train_date, content, status FROM training_records WHERE record_type='REQUEST' ORDER BY train_date DESC").fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, t, dp, dt, c, st)| json!({"plan_no":no,"title":t,"department_name":dp,"train_date":dt,"content":c,"status":st})).collect();
        }
        "internal_audit_plannings" => {
            let list: Vec<(String, i32, String, Option<String>, String)> = sqlx::query_as("SELECT audit_no, audit_year, scope, dept_scope, auditor_name FROM internal_audits WHERE audit_stage='PLANNING' ORDER BY audit_date DESC").fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, yr, s, ds, an)| json!({"audit_no":no,"audit_year":yr,"scope":s,"dept_scope":ds,"auditor_name":an})).collect();
        }
        "internal_audit_plans" => {
            let list: Vec<(String, NaiveDate, String, Option<String>, String)> = sqlx::query_as("SELECT audit_no, audit_date, scope, dept_scope, auditor_name FROM internal_audits WHERE audit_stage='PLAN' ORDER BY audit_date DESC").fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, dt, s, ds, an)| json!({"audit_no":no,"audit_date":dt,"scope":s,"dept_scope":ds,"auditor_name":an})).collect();
        }
        "internal_audit_records" => {
            let list: Vec<(String, NaiveDate, Option<String>, String, Option<String>, String)> = sqlx::query_as("SELECT audit_no, audit_date, clause_ref, findings, capa_plan, capa_status FROM internal_audits WHERE audit_stage='RECORD' ORDER BY audit_date DESC").fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, dt, cr, f, cp, cs)| json!({"audit_no":no,"audit_date":dt,"clause_ref":cr,"findings":f,"capa_plan":cp,"capa_status":cs})).collect();
        }
        "return_disinfections" => {
            let list: Vec<(String, NaiveDate, String, String, String, Option<String>)> = sqlx::query_as("SELECT r.return_no, d.disinfect_date, d.method, d.area_name, d.operator_name, d.note FROM return_disinfection_logs d JOIN sales_return_applies r ON r.id=d.return_apply_id ORDER BY d.disinfect_date DESC LIMIT 50").fetch_all(pool).await?;
            rows = list.into_iter().map(|(rn, dt, m, a, op, n)| json!({"return_no":rn,"disinfect_date":dt,"method":m,"area_name":a,"operator_name":op,"note":n})).collect();
        }
        "risk_consultations" => {
            let list: Vec<(String, NaiveDate, String, String, String, Option<String>)> = sqlx::query_as("SELECT consult_no, consult_date, attendees, topic, assessment, decision FROM risk_consultations ORDER BY consult_date DESC LIMIT 50").fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, dt, att, t, a, d)| json!({"consult_no":no,"consult_date":dt,"attendees":att,"topic":t,"assessment":a,"decision":d})).collect();
        }
        "customer_complaint" => {
            let list: Vec<(String, Option<String>, Option<String>, String, String, String)> = sqlx::query_as("SELECT cc.complaint_no, c.name, cc.batch_no, cc.severity, cc.content, cc.status FROM customer_complaints cc LEFT JOIN customers c ON c.id=cc.customer_id WHERE ($1::UUID IS NULL OR cc.id=$1) ORDER BY cc.complaint_date DESC LIMIT 30").bind(doc_id).fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, cn, bn, sev, ct, st)| json!({"complaint_no":no,"customer_name":cn,"product_batch":bn,"severity":sev,"content":ct,"status":st})).collect();
        }
        "after_sale" => {
            let list: Vec<(String, Option<String>, Option<String>, String, String, Option<String>)> = sqlx::query_as("SELECT a.service_no, c.name, p.name, a.service_type, a.description, a.result FROM after_sales_records a LEFT JOIN customers c ON c.id=a.customer_id LEFT JOIN products p ON p.id=a.product_id WHERE ($1::UUID IS NULL OR a.id=$1) ORDER BY a.service_date DESC LIMIT 30").bind(doc_id).fetch_all(pool).await?;
            rows = list.into_iter().map(|(no, cn, pn, st, d, r)| json!({"service_no":no,"customer_name":cn,"product_name":pn,"service_type":st,"description":d,"result":r})).collect();
        }
        "purchase_return" => {
            if let Some(id) = doc_id {
                let pr: Option<(String, Option<String>, NaiveDate)> = sqlx::query_as("SELECT r.return_no, s.name, r.return_date FROM purchase_returns r LEFT JOIN suppliers s ON s.id=r.supplier_id WHERE r.id=$1").bind(id).fetch_optional(pool).await?;
                if let Some((no, sname, dt)) = pr {
                    doc_no = no; doc_date = dt.to_string();
                    meta = vec![json!({"label":"供应商","value":sname.unwrap_or_default()})];
                    let items: Vec<(Option<String>, String, NaiveDate, Decimal, Option<String>)> = sqlx::query_as("SELECT p.name, i.batch_no, i.expiry_date, i.return_qty, i.reason FROM purchase_return_items i LEFT JOIN products p ON p.id=i.product_id WHERE i.return_id=$1").bind(id).fetch_all(pool).await?;
                    rows = items.into_iter().map(|(pn, bn, ed, q, r)| json!({"product_name":pn,"batch_no":bn,"expiry_date":ed,"return_qty":q,"reason":r})).collect();
                }
            }
        }
        _ => {}
    }

    Ok(json!({
        "companyName": company_title,
        "docTitle": title,
        "qrCode": code,
        "version": version,
        "docNo": doc_no,
        "date": doc_date,
        "meta": meta,
        "columns": columns,
        "rows": rows,
        "footerNote": footer_note,
        "signatures": sigs
    }))
}
