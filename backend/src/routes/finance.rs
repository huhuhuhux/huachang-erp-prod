use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{Local, NaiveDate};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct PaymentReq {
    pub direction: String, // PAYABLE | RECEIVABLE
    pub pay_kind: Option<String>, // SETTLE | PREPAY | OPENING
    pub partner_id: Uuid,
    pub partner_name: String,
    pub ref_doc_no: Option<String>,
    pub amount: Decimal,
    pub pay_method: Option<String>,
    pub pay_date: Option<NaiveDate>,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct InvoiceReq {
    pub invoice_no: String,
    pub invoice_code: Option<String>,
    pub direction: String, // PURCHASE | SALES
    pub partner_id: Uuid,
    pub partner_name: String,
    pub amount_taxed: Decimal,
    pub tax_rate: Option<Decimal>,
    pub invoice_date: Option<NaiveDate>,
    pub remark: Option<String>,
}

pub async fn create_payment(State(state): State<AppState>, actor: AuthUser, Json(req): Json<PaymentReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    if !matches!(req.direction.as_str(), "PAYABLE" | "RECEIVABLE") {
        return Err(ApiError::BadRequest("direction 仅允许 PAYABLE 或 RECEIVABLE".to_string()));
    }
    let kind = req.pay_kind.as_deref().unwrap_or("SETTLE");
    if !matches!(kind, "SETTLE" | "PREPAY" | "OPENING") {
        return Err(ApiError::BadRequest("pay_kind 仅允许 SETTLE / PREPAY / OPENING".to_string()));
    }
    let prefix = match (req.direction.as_str(), kind) {
        ("PAYABLE", "PREPAY") => "YF",
        ("PAYABLE", "OPENING") => "QCYF",
        ("PAYABLE", _) => "FK",
        ("RECEIVABLE", "PREPAY") => "YS",
        ("RECEIVABLE", "OPENING") => "QCYS",
        _ => "SK",
    };
    let no = state.redis.next_doc_no(actor.account_set, prefix).await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO finance_payments (id, pay_no, direction, pay_kind, partner_id, partner_name, ref_doc_no, amount, pay_method, pay_date, remark, operator_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,COALESCE($10, CURRENT_DATE),$11,$12)"#,
    )
    .bind(id).bind(&no).bind(&req.direction).bind(kind).bind(req.partner_id).bind(req.partner_name.trim())
    .bind(req.ref_doc_no.as_deref()).bind(req.amount).bind(req.pay_method.as_deref().unwrap_or("BANK"))
    .bind(req.pay_date).bind(req.remark.as_deref()).bind(&actor.real_name)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "finance_payment", Some(id.to_string()), None, Some(json!({ "pay_no": no, "direction": req.direction, "pay_kind": kind, "amount": req.amount }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "pay_no": no, "message": "往来收付款/预收付/期初单已登记" })))
}

pub async fn delete_payment(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("DELETE FROM finance_payments WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "VOID_DELETE", "finance_payment", Some(id.to_string()), None, Some(json!({ "reason": "财务误录冲正" }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "收付款记录已冲正删除" })))
}

pub async fn create_invoice(State(state): State<AppState>, actor: AuthUser, Json(req): Json<InvoiceReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("finance:invoice:manage")?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO finance_invoices (id, invoice_no, invoice_code, direction, partner_id, partner_name, amount_taxed, tax_rate, invoice_date, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,COALESCE($9, CURRENT_DATE),$10)"#,
    )
    .bind(id).bind(req.invoice_no.trim()).bind(req.invoice_code.as_deref()).bind(&req.direction)
    .bind(req.partner_id).bind(req.partner_name.trim()).bind(req.amount_taxed)
    .bind(req.tax_rate.unwrap_or(Decimal::from(13))).bind(req.invoice_date).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "finance_invoice", Some(id.to_string()), None, Some(json!({ "invoice_no": req.invoice_no, "amount": req.amount_taxed }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "发票登记成功" })))
}

pub async fn delete_invoice(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("finance:invoice:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("DELETE FROM finance_invoices WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "VOID_DELETE", "finance_invoice", Some(id.to_string()), None, Some(json!({ "reason": "发票误录作废" }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "发票记录已作废删除" })))
}

pub async fn list_payments(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view"])?;
    let rows: Vec<(Uuid, String, String, String, Uuid, String, Option<String>, Decimal, String, NaiveDate, Option<String>, String)> = sqlx::query_as(
        "SELECT id, pay_no, direction, pay_kind, partner_id, partner_name, ref_doc_no, amount, pay_method, pay_date, remark, operator_name FROM finance_payments ORDER BY pay_date DESC, created_at DESC",
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, dir, kind, pid, pn, ref_no, amt, m, dt, rem, op)| json!({
        "id": id, "pay_no": no, "direction": dir, "pay_kind": kind, "partner_id": pid,
        "partner_name": pn, "ref_doc_no": ref_no, "amount": amt, "pay_method": m, "pay_date": dt, "remark": rem, "operator_name": op
    })).collect()))
}

pub async fn list_invoices(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["finance:invoice:manage", "finance:payable:view", "finance:receivable:view"])?;
    let rows: Vec<(Uuid, String, Option<String>, String, Uuid, String, Decimal, Decimal, NaiveDate, Option<String>)> = sqlx::query_as(
        "SELECT id, invoice_no, invoice_code, direction, partner_id, partner_name, amount_taxed, tax_rate, invoice_date, remark FROM finance_invoices ORDER BY invoice_date DESC, created_at DESC",
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, code, dir, pid, pn, amt, tr, dt, rem)| json!({
        "id": id, "invoice_no": no, "invoice_code": code, "direction": dir, "partner_id": pid,
        "partner_name": pn, "amount_taxed": amt, "tax_rate": tr, "invoice_date": dt, "remark": rem
    })).collect()))
}

#[derive(Debug, Deserialize)]
pub struct ExportQuery {
    pub format: Option<String>,
}

/// 实时应收/应付账本 + 期初/预收预付 + 账龄分析（0-30 / 31-60 / 61-90 / 90+ 天）
pub async fn ledger_summary(State(state): State<AppState>, actor: AuthUser, Query(q): Query<ExportQuery>) -> ApiResult<Response> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view"])?;
    let pool = actor.pool(&state);
    let today = Local::now().date_naive();

    let mut po_totals: Vec<(Uuid, String, Decimal, NaiveDate)> = sqlx::query_as(
        "SELECT po.supplier_id, s.name, po.total_amount, po.order_date FROM purchase_orders po JOIN suppliers s ON s.id = po.supplier_id WHERE po.status IN ('APPROVED', 'RECEIVED')",
    ).fetch_all(pool).await?;
    // Phase 8: 采购退补单 (JHBT) 补差加应付 / 退差减应付实时并入应付账本
    let adj_rows: Vec<(Uuid, String, String, Decimal, NaiveDate)> = sqlx::query_as(
        "SELECT a.supplier_id, s.name, a.adj_type, a.total_diff_amount, a.adj_date
         FROM purchase_price_adjustments a JOIN suppliers s ON s.id = a.supplier_id WHERE a.status = 'POSTED'",
    ).fetch_all(pool).await?;
    for (sid, sname, atype, amt, dt) in adj_rows {
        let signed = if atype == "REBATE" { -amt } else { amt };
        po_totals.push((sid, sname, signed, dt));
    }
    let paid_rows: Vec<(Uuid, String, String, Decimal, NaiveDate)> = sqlx::query_as(
        "SELECT partner_id, partner_name, pay_kind, amount, pay_date FROM finance_payments WHERE direction = 'PAYABLE'",
    ).fetch_all(pool).await?;

    let mut ob_totals: Vec<(Uuid, String, Decimal, NaiveDate)> = sqlx::query_as(
        "SELECT o.customer_id, c.name, o.total_amount, o.outbound_date FROM sales_outbounds o JOIN customers c ON c.id = o.customer_id WHERE o.status <> 'VOID'",
    ).fetch_all(pool).await?;
    // Phase 10: 销售退补单 (XSBT) 补差加应收 / 退差减应收实时并入应收账本
    let sreb_rows: Vec<(Uuid, String, String, Decimal, NaiveDate)> = sqlx::query_as(
        "SELECT r.customer_id, c.name, r.adj_type, r.total_diff_amount, r.adj_date
         FROM sales_price_rebates r JOIN customers c ON c.id = r.customer_id WHERE r.status = 'POSTED'",
    ).fetch_all(pool).await?;
    for (cid, cname, atype, amt, dt) in sreb_rows {
        let signed = if atype == "REBATE" { -amt } else { amt };
        ob_totals.push((cid, cname, signed, dt));
    }
    let recv_rows: Vec<(Uuid, String, String, Decimal, NaiveDate)> = sqlx::query_as(
        "SELECT partner_id, partner_name, pay_kind, amount, pay_date FROM finance_payments WHERE direction = 'RECEIVABLE'",
    ).fetch_all(pool).await?;

    fn calc_ledger(
        today: NaiveDate,
        docs: Vec<(Uuid, String, Decimal, NaiveDate)>,
        pays: Vec<(Uuid, String, String, Decimal, NaiveDate)>,
    ) -> (Vec<Value>, Decimal, Decimal, Decimal) {
        // (name, doc_total, opening_total, settled_plus_prepay, max_age)
        let mut by_partner: HashMap<Uuid, (String, Decimal, Decimal, Decimal, i64)> = HashMap::new();
        for (pid, pname, amt, dt) in docs {
            let age = (today - dt).num_days().max(0);
            let entry = by_partner.entry(pid).or_insert((pname, Decimal::ZERO, Decimal::ZERO, Decimal::ZERO, 0));
            entry.1 += amt;
            if age > entry.4 { entry.4 = age; }
        }
        for (pid, pname, kind, amt, dt) in pays {
            let age = (today - dt).num_days().max(0);
            let entry = by_partner.entry(pid).or_insert((pname, Decimal::ZERO, Decimal::ZERO, Decimal::ZERO, 0));
            if kind == "OPENING" {
                entry.2 += amt;
                if age > entry.4 { entry.4 = age; }
            } else {
                // SETTLE & PREPAY 均抵减往来余额
                entry.3 += amt;
            }
        }
        let mut items = Vec::new();
        let mut sum_total = Decimal::ZERO;
        let mut sum_settled = Decimal::ZERO;
        let mut sum_bal = Decimal::ZERO;
        for (pid, (pname, doc_tot, opening, settled, max_age)) in by_partner {
            let total = doc_tot + opening;
            let balance = total - settled;
            let aging = if max_age <= 30 { "0-30天" } else if max_age <= 60 { "31-60天" } else if max_age <= 90 { "61-90天" } else { "90+天" };
            sum_total += total;
            sum_settled += settled;
            sum_bal += balance;
            items.push(json!({
                "partner_id": pid, "partner_name": pname, "opening_amount": opening,
                "doc_amount": doc_tot, "total_amount": total, "settled_amount": settled,
                "balance": balance, "max_age_days": max_age, "aging_bucket": aging
            }));
        }
        (items, sum_total, sum_settled, sum_bal)
    }

    let (ap_items, ap_total, ap_paid, ap_bal) = calc_ledger(today, po_totals, paid_rows);
    let (ar_items, ar_total, ar_recv, ar_bal) = calc_ledger(today, ob_totals, recv_rows);

    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("\u{FEFF}方向,往来单位,期初金额,业务发生额,合计应收应付,已收付含预收付,待收付余额,账龄区间\n");
        for i in &ap_items {
            csv.push_str(&format!("应付,\"{}\",{},{},{},{},{},\"{}\"\n", i["partner_name"].as_str().unwrap_or(""), i["opening_amount"], i["doc_amount"], i["total_amount"], i["settled_amount"], i["balance"], i["aging_bucket"].as_str().unwrap_or("")));
        }
        for i in &ar_items {
            csv.push_str(&format!("应收,\"{}\",{},{},{},{},{},\"{}\"\n", i["partner_name"].as_str().unwrap_or(""), i["opening_amount"], i["doc_amount"], i["total_amount"], i["settled_amount"], i["balance"], i["aging_bucket"].as_str().unwrap_or("")));
        }
        return Ok((StatusCode::OK, [(header::CONTENT_TYPE, "text/csv; charset=utf-8"), (header::CONTENT_DISPOSITION, "attachment; filename=\"finance_ar_ap_ledger.csv\"")], csv).into_response());
    }

    Ok(Json(json!({
        "payable": { "total": ap_total, "paid": ap_paid, "balance": ap_bal, "items": ap_items },
        "receivable": { "total": ar_total, "received": ar_recv, "balance": ar_bal, "items": ar_items }
    })).into_response())
}
