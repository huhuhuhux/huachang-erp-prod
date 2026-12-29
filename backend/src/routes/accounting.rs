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
use crate::state::AppState;

// ===== 1. 币种、会计科目树与期初试算平衡 =====

pub async fn list_currencies(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, Decimal, bool, bool)> =
        sqlx::query_as("SELECT id, code, name, exchange_rate, is_base, is_active FROM fin_currencies ORDER BY is_base DESC, code")
            .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, c, n, r, b, a)| json!({
        "id": id, "code": c, "name": n, "exchange_rate": r, "is_base": b, "is_active": a
    })).collect()))
}

#[derive(Debug, Deserialize)]
pub struct AccountReq {
    pub code: String,
    pub name: String,
    pub category: String,
    pub balance_direction: String,
    pub parent_code: Option<String>,
    pub level_no: Option<i32>,
    pub aux_type: Option<String>,
    pub opening_balance: Option<Decimal>,
}

pub async fn list_accounts(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, String, String, Option<String>, i32, Option<String>, Decimal, bool)> =
        sqlx::query_as(
            "SELECT id, code, name, category, balance_direction, parent_code, level_no, aux_type, opening_balance, is_active
             FROM fin_accounts ORDER BY code ASC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, code, name, cat, dir, pc, lv, aux, op, act)| json!({
        "id": id, "code": code, "name": name, "category": cat, "balance_direction": dir,
        "parent_code": pc, "level_no": lv, "aux_type": aux, "opening_balance": op, "is_active": act
    })).collect()))
}

pub async fn create_account(State(state): State<AppState>, actor: AuthUser, Json(req): Json<AccountReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO fin_accounts (id, code, name, category, balance_direction, parent_code, level_no, aux_type, opening_balance) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
    )
    .bind(id).bind(req.code.trim()).bind(req.name.trim()).bind(&req.category).bind(&req.balance_direction)
    .bind(req.parent_code.as_deref()).bind(req.level_no.unwrap_or(1)).bind(req.aux_type.as_deref())
    .bind(req.opening_balance.unwrap_or(Decimal::ZERO)).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "code": req.code.trim(), "message": "会计科目已新增" })))
}

#[derive(Debug, Deserialize)]
pub struct UpdateOpeningReq {
    pub opening_balance: Decimal,
}

pub async fn update_account_opening(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateOpeningReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    sqlx::query("UPDATE fin_accounts SET opening_balance=$1 WHERE id=$2").bind(req.opening_balance).bind(id).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "opening_balance": req.opening_balance, "message": "期初余额已更新" })))
}

pub async fn opening_trial(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<(String, Decimal)> = sqlx::query_as("SELECT balance_direction, opening_balance FROM fin_accounts").fetch_all(actor.pool(&state)).await?;
    let mut debit_sum = Decimal::ZERO;
    let mut credit_sum = Decimal::ZERO;
    for (dir, ob) in rows {
        if dir == "DEBIT" { debit_sum += ob; } else { credit_sum += ob; }
    }
    Ok(Json(json!({
        "debit_total": debit_sum,
        "credit_total": credit_sum,
        "diff": debit_sum - credit_sum,
        "is_balanced": debit_sum == credit_sum
    })))
}

pub async fn list_summaries(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, i32)> = sqlx::query_as("SELECT id, text, sort_order FROM fin_voucher_summaries ORDER BY sort_order, text").fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, t, s)| json!({ "id": id, "text": t, "sort_order": s })).collect()))
}

// ===== 2. 财务凭证 (CWPZ) — 借贷绝对平衡 422 硬拦截 + 审核/反审核/过账 =====

#[derive(Debug, Deserialize)]
pub struct VoucherLineInput {
    pub summary: String,
    pub account_code: String,
    pub debit_amount: Decimal,
    pub credit_amount: Decimal,
    pub currency: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub pay_method: Option<String>,
    pub project_name: Option<String>,
    pub aux_qty: Option<Decimal>,
    pub aux_price: Option<Decimal>,
    pub partner_name: Option<String>,
    pub dept_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct VoucherReq {
    pub period_code: Option<String>,
    pub voucher_type: Option<String>,
    pub voucher_date: Option<NaiveDate>,
    pub attachment_count: Option<i32>,
    pub lines: Vec<VoucherLineInput>,
}

fn validate_voucher_balance(lines: &[VoucherLineInput]) -> ApiResult<(Decimal, Decimal)> {
    if lines.len() < 2 {
        return Err(ApiError::unprocessable("记账凭证至少需要 2 行借贷分录", None));
    }
    let mut tot_d = Decimal::ZERO;
    let mut tot_c = Decimal::ZERO;
    for l in lines {
        if l.debit_amount < Decimal::ZERO || l.credit_amount < Decimal::ZERO {
            return Err(ApiError::unprocessable("借贷金额不能为负数", None));
        }
        tot_d += l.debit_amount.round_dp(2);
        tot_c += l.credit_amount.round_dp(2);
    }
    if tot_d <= Decimal::ZERO || tot_d != tot_c {
        return Err(ApiError::unprocessable(
            format!("借贷不平衡拦截：借方合计 {}，贷方合计 {}，差额 {}！", tot_d, tot_c, tot_d - tot_c),
            Some(json!({ "reason": "VOUCHER_UNBALANCED", "debit_total": tot_d, "credit_total": tot_c, "diff": tot_d - tot_c })),
        ));
    }
    Ok((tot_d, tot_c))
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct VoucherLineDbRow {
    id: Uuid,
    line_no: i32,
    summary: String,
    account_code: String,
    account_name: Option<String>,
    debit_amount: Decimal,
    credit_amount: Decimal,
    currency: String,
    exchange_rate: Decimal,
    pay_method: Option<String>,
    project_name: Option<String>,
    aux_qty: Decimal,
    aux_price: Decimal,
    partner_name: Option<String>,
    dept_name: Option<String>,
}

pub async fn list_vouchers(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, String, String, NaiveDate, i32, Decimal, Decimal, String, Option<String>, Option<String>, String, Option<String>, Option<String>, DateTime<Utc>)> =
        sqlx::query_as(
            "SELECT id, voucher_no, period_code, voucher_type, voucher_date, attachment_count, total_debit, total_credit,
                    status, source_doc_type, source_doc_no, maker_name, reviewer_name, poster_name, created_at
             FROM fin_vouchers ORDER BY voucher_date DESC, created_at DESC",
        ).fetch_all(pool).await?;
    let mut out = Vec::new();
    for (id, no, pc, vt, vd, ac, td, tc, st, sdt, sdn, mk, rv, po, ca) in rows {
        let lines: Vec<VoucherLineDbRow> = sqlx::query_as(
            r#"SELECT l.id, l.line_no, l.summary, l.account_code, a.name AS account_name,
                      l.debit_amount, l.credit_amount, l.currency, l.exchange_rate,
                      l.pay_method, l.project_name, l.aux_qty, l.aux_price,
                      l.partner_name, l.dept_name
               FROM fin_voucher_lines l LEFT JOIN fin_accounts a ON a.code=l.account_code
               WHERE l.voucher_id=$1 ORDER BY l.line_no"#,
        ).bind(id).fetch_all(pool).await?;
        out.push(json!({
            "id": id, "voucher_no": no, "period_code": pc, "voucher_type": vt, "voucher_date": vd,
            "attachment_count": ac, "total_debit": td, "total_credit": tc, "status": st,
            "source_doc_type": sdt, "source_doc_no": sdn, "maker_name": mk, "reviewer_name": rv, "poster_name": po,
            "created_at": ca, "lines": lines
        }));
    }
    Ok(Json(out))
}

pub(crate) async fn insert_voucher_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    actor: &AuthUser,
    voucher_no: &str,
    period_code: &str,
    voucher_type: &str,
    voucher_date: NaiveDate,
    attachment_count: i32,
    source_doc_type: Option<&str>,
    source_doc_no: Option<&str>,
    lines: &[VoucherLineInput],
) -> ApiResult<(Uuid, Decimal, Decimal)> {
    let (tot_d, tot_c) = validate_voucher_balance(lines)?;
    let vid = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO fin_vouchers
            (id, voucher_no, period_code, voucher_type, voucher_date, attachment_count, total_debit, total_credit, status, source_doc_type, source_doc_no, maker_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,'DRAFT',$9,$10,$11)"#,
    )
    .bind(vid).bind(voucher_no).bind(period_code).bind(voucher_type).bind(voucher_date)
    .bind(attachment_count).bind(tot_d).bind(tot_c).bind(source_doc_type).bind(source_doc_no).bind(&actor.real_name)
    .execute(&mut **tx).await?;
    for (idx, l) in lines.iter().enumerate() {
        sqlx::query(
            r#"INSERT INTO fin_voucher_lines
                (id, voucher_id, line_no, summary, account_code, debit_amount, credit_amount,
                 currency, exchange_rate, pay_method, project_name, aux_qty, aux_price,
                 partner_name, dept_name)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)"#,
        )
        .bind(Uuid::new_v4()).bind(vid).bind((idx + 1) as i32).bind(l.summary.trim()).bind(l.account_code.trim())
        .bind(l.debit_amount.round_dp(2)).bind(l.credit_amount.round_dp(2))
        .bind(l.currency.as_deref().unwrap_or("CNY"))
        .bind(l.exchange_rate.unwrap_or(Decimal::ONE))
        .bind(l.pay_method.as_deref()).bind(l.project_name.as_deref())
        .bind(l.aux_qty.unwrap_or(Decimal::ZERO)).bind(l.aux_price.unwrap_or(Decimal::ZERO))
        .bind(l.partner_name.as_deref()).bind(l.dept_name.as_deref())
        .execute(&mut **tx).await?;
    }
    Ok((vid, tot_d, tot_c))
}

pub async fn create_voucher(State(state): State<AppState>, actor: AuthUser, Json(req): Json<VoucherReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "PZ").await?;
    let vdate = req.voucher_date.unwrap_or_else(|| Local::now().date_naive());
    let pcode = req.period_code.as_deref().unwrap_or("2026-12");
    let mut tx = actor.pool(&state).begin().await?;
    let (vid, td, tc) = insert_voucher_tx(
        &mut tx, &actor, &no, pcode, req.voucher_type.as_deref().unwrap_or("记"),
        vdate, req.attachment_count.unwrap_or(0), None, None, &req.lines,
    ).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "fin_voucher", Some(vid.to_string()), None, Some(json!({ "voucher_no": no, "total_debit": td, "total_credit": tc }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": vid, "voucher_no": no, "total_debit": td, "total_credit": tc, "status": "DRAFT", "message": "记账凭证草稿已保存" })))
}

pub async fn review_voucher(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, Decimal, Decimal)> = sqlx::query_as("SELECT status, total_debit, total_credit FROM fin_vouchers WHERE id=$1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (st, td, tc) = row.ok_or_else(|| ApiError::NotFound("凭证不存在".to_string()))?;
    if st != "DRAFT" {
        return Err(ApiError::Conflict(format!("仅草稿凭证可审核，当前状态为 [{}]", st)));
    }
    if td != tc || td <= Decimal::ZERO {
        return Err(ApiError::unprocessable("借贷不平衡，禁止审核", None));
    }
    sqlx::query("UPDATE fin_vouchers SET status='REVIEWED', reviewer_name=$1, reviewed_at=NOW() WHERE id=$2")
        .bind(&actor.real_name).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "status": "REVIEWED", "message": "凭证已审核" })))
}

pub async fn unreview_voucher(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String,)> = sqlx::query_as("SELECT status FROM fin_vouchers WHERE id=$1 FOR UPDATE").bind(id).fetch_optional(&mut *tx).await?;
    let (st,) = row.ok_or_else(|| ApiError::NotFound("凭证不存在".to_string()))?;
    if st != "REVIEWED" {
        return Err(ApiError::Conflict(format!("仅已审核(REVIEWED)且未过账凭证可反审核，当前状态为 [{}]", st)));
    }
    sqlx::query("UPDATE fin_vouchers SET status='DRAFT', reviewer_name=NULL, reviewed_at=NULL WHERE id=$1").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "status": "DRAFT", "message": "凭证已反审核退回草稿" })))
}

pub async fn post_voucher(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, Decimal, Decimal)> = sqlx::query_as("SELECT status, total_debit, total_credit FROM fin_vouchers WHERE id=$1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (st, td, tc) = row.ok_or_else(|| ApiError::NotFound("凭证不存在".to_string()))?;
    if st != "REVIEWED" {
        return Err(ApiError::unprocessable(format!("仅已审核(REVIEWED)的凭证可过账登账，当前状态为 [{}]", st), None));
    }
    if td != tc || td <= Decimal::ZERO {
        return Err(ApiError::unprocessable("借贷不平衡，禁止过账", None));
    }
    sqlx::query("UPDATE fin_vouchers SET status='POSTED', poster_name=$1, posted_at=NOW() WHERE id=$2")
        .bind(&actor.real_name).bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "POST_VOUCHER", "fin_voucher", Some(id.to_string()), None, Some(json!({ "status": "POSTED", "amount": td }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "status": "POSTED", "message": "凭证已过账登账，三大报表已实时刷新" })))
}

// ===== 3. 业务单据一键自动生成财务凭证 (SetCV_PZ) & 结转损益 =====

#[derive(Debug, Deserialize)]
pub struct ConvertBizReq {
    pub doc_type: String, // PURCHASE_ORDER | SALES_OUTBOUND | PAYMENT
    pub doc_id: Uuid,
}

pub async fn convert_business_to_voucher(State(state): State<AppState>, actor: AuthUser, Json(req): Json<ConvertBizReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let (doc_no, lines): (String, Vec<VoucherLineInput>) = match req.doc_type.as_str() {
        "PURCHASE_ORDER" => {
            let row: Option<(String, Decimal, String)> = sqlx::query_as("SELECT po.po_no, po.total_amount, s.name FROM purchase_orders po JOIN suppliers s ON s.id=po.supplier_id WHERE po.id=$1")
                .bind(req.doc_id).fetch_optional(&mut *tx).await?;
            let (no, amt, sn) = row.ok_or_else(|| ApiError::NotFound("采购订单不存在".to_string()))?;
            (no.clone(), vec![
                VoucherLineInput { summary: format!("采购入库 {}", no), account_code: "1405".into(), debit_amount: amt, credit_amount: Decimal::ZERO, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: Some(sn.clone()), dept_name: None },
                VoucherLineInput { summary: format!("应付供方 {}", sn), account_code: "2202".into(), debit_amount: Decimal::ZERO, credit_amount: amt, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: Some(sn), dept_name: None },
            ])
        }
        "SALES_OUTBOUND" => {
            let row: Option<(String, Decimal, String)> = sqlx::query_as("SELECT o.outbound_no, o.total_amount, c.name FROM sales_outbounds o JOIN customers c ON c.id=o.customer_id WHERE o.id=$1")
                .bind(req.doc_id).fetch_optional(&mut *tx).await?;
            let (no, amt, cn) = row.ok_or_else(|| ApiError::NotFound("销售出库单不存在".to_string()))?;
            (no.clone(), vec![
                VoucherLineInput { summary: format!("销售出库应收 {}", no), account_code: "1122".into(), debit_amount: amt, credit_amount: Decimal::ZERO, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: Some(cn.clone()), dept_name: None },
                VoucherLineInput { summary: format!("确认主营收入 {}", no), account_code: "6001".into(), debit_amount: Decimal::ZERO, credit_amount: amt, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: Some(cn), dept_name: None },
            ])
        }
        "PAYMENT" => {
            let row: Option<(String, String, String, Decimal)> = sqlx::query_as("SELECT pay_no, direction, partner_name, amount FROM finance_payments WHERE id=$1")
                .bind(req.doc_id).fetch_optional(&mut *tx).await?;
            let (no, dir, pn, amt) = row.ok_or_else(|| ApiError::NotFound("收付款单不存在".to_string()))?;
            let ls = if dir == "RECEIVABLE" {
                vec![
                    VoucherLineInput { summary: format!("收款 {}", no), account_code: "1002".into(), debit_amount: amt, credit_amount: Decimal::ZERO, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: Some(pn.clone()), dept_name: None },
                    VoucherLineInput { summary: format!("冲减应收 {}", pn), account_code: "1122".into(), debit_amount: Decimal::ZERO, credit_amount: amt, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: Some(pn), dept_name: None },
                ]
            } else {
                vec![
                    VoucherLineInput { summary: format!("冲减应付 {}", pn), account_code: "2202".into(), debit_amount: amt, credit_amount: Decimal::ZERO, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: Some(pn.clone()), dept_name: None },
                    VoucherLineInput { summary: format!("付款 {}", no), account_code: "1002".into(), debit_amount: Decimal::ZERO, credit_amount: amt, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: Some(pn), dept_name: None },
                ]
            };
            (no, ls)
        }
        _ => return Err(ApiError::BadRequest("doc_type 仅允许 PURCHASE_ORDER / SALES_OUTBOUND / PAYMENT".to_string())),
    };

    let vno = state.redis.next_doc_no(actor.account_set, "PZ").await?;
    let (vid, td, _) = insert_voucher_tx(&mut tx, &actor, &vno, "2026-12", "记", Local::now().date_naive(), 1, Some(&req.doc_type), Some(&doc_no), &lines).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": vid, "voucher_no": vno, "amount": td, "message": format!("已由业务单据 {} 自动生成凭证 {}", doc_no, vno) })))
}

#[derive(Debug, Deserialize)]
pub struct ClosePlReq {
    pub period_code: Option<String>,
}

pub async fn close_profit_loss(State(state): State<AppState>, actor: AuthUser, body: Option<Json<ClosePlReq>>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let pcode = body.and_then(|b| b.0.period_code).unwrap_or_else(|| "2026-12".to_string());
    let mut tx = actor.pool(&state).begin().await?;
    let rows: Vec<(String, String, String, Decimal, Decimal)> = sqlx::query_as(
        r#"SELECT a.code, a.name, a.category, COALESCE(SUM(l.debit_amount),0), COALESCE(SUM(l.credit_amount),0)
           FROM fin_accounts a
           JOIN fin_voucher_lines l ON l.account_code = a.code
           JOIN fin_vouchers v ON v.id = l.voucher_id
           WHERE v.status = 'POSTED' AND v.period_code = $1 AND a.category IN ('INCOME', 'EXPENSE')
           GROUP BY a.code, a.name, a.category"#,
    ).bind(&pcode).fetch_all(&mut *tx).await?;

    let mut lines = Vec::new();
    let mut net_to_profit = Decimal::ZERO; // positive = net profit (credit to 4103)
    for (code, name, cat, deb, cred) in rows {
        if cat == "INCOME" {
            let bal = cred - deb;
            if bal != Decimal::ZERO {
                if bal > Decimal::ZERO {
                    lines.push(VoucherLineInput { summary: format!("结转收入 {}", name), account_code: code, debit_amount: bal, credit_amount: Decimal::ZERO, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None });
                } else {
                    lines.push(VoucherLineInput { summary: format!("结转收入 {}", name), account_code: code, debit_amount: Decimal::ZERO, credit_amount: -bal, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None });
                }
                net_to_profit += bal;
            }
        } else {
            let bal = deb - cred;
            if bal != Decimal::ZERO {
                if bal > Decimal::ZERO {
                    lines.push(VoucherLineInput { summary: format!("结转费用 {}", name), account_code: code, debit_amount: Decimal::ZERO, credit_amount: bal, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None });
                } else {
                    lines.push(VoucherLineInput { summary: format!("结转费用 {}", name), account_code: code, debit_amount: -bal, credit_amount: Decimal::ZERO, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None });
                }
                net_to_profit -= bal;
            }
        }
    }
    if lines.is_empty() {
        return Err(ApiError::unprocessable(format!("期间 {} 无可结转的损益科目发生额", pcode), None));
    }
    if net_to_profit > Decimal::ZERO {
        lines.push(VoucherLineInput { summary: "结转本期净利润".into(), account_code: "4103".into(), debit_amount: Decimal::ZERO, credit_amount: net_to_profit, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None });
    } else if net_to_profit < Decimal::ZERO {
        lines.push(VoucherLineInput { summary: "结转本期净亏损".into(), account_code: "4103".into(), debit_amount: -net_to_profit, credit_amount: Decimal::ZERO, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None });
    }
    let vno = state.redis.next_doc_no(actor.account_set, "PZ").await?;
    let (vid, td, _) = insert_voucher_tx(&mut tx, &actor, &vno, &pcode, "转", Local::now().date_naive(), 0, Some("CLOSE_PL"), Some(&pcode), &lines).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": vid, "voucher_no": vno, "net_profit": net_to_profit, "total": td, "message": format!("已生成结转损益凭证 {}（净利润 ￥{}）", vno, net_to_profit) })))
}

// ===== 4. 法定账簿与三大财务报表（全部动态由期初 + 已过账凭证计算，支持 CSV 导出） =====

#[derive(Debug, Deserialize)]
pub struct LedgerQuery {
    pub account_code: Option<String>,
    pub format: Option<String>,
}

struct AccountBalanceRow {
    code: String,
    name: String,
    category: String,
    direction: String,
    opening: Decimal,
    debit: Decimal,
    credit: Decimal,
    ending: Decimal, // signed in natural balance direction
}

async fn compute_account_balances(pool: &sqlx::PgPool) -> ApiResult<Vec<AccountBalanceRow>> {
    let accts: Vec<(String, String, String, String, Decimal)> =
        sqlx::query_as("SELECT code, name, category, balance_direction, opening_balance FROM fin_accounts ORDER BY code")
            .fetch_all(pool).await?;
    let moves: Vec<(String, Decimal, Decimal)> = sqlx::query_as(
        r#"SELECT l.account_code, COALESCE(SUM(l.debit_amount),0), COALESCE(SUM(l.credit_amount),0)
           FROM fin_voucher_lines l
           JOIN fin_vouchers v ON v.id = l.voucher_id
           WHERE v.status = 'POSTED'
           GROUP BY l.account_code"#,
    ).fetch_all(pool).await?;
    let mut mmap: HashMap<String, (Decimal, Decimal)> = HashMap::new();
    for (c, d, cr) in moves {
        mmap.insert(c, (d, cr));
    }
    let mut out = Vec::new();
    for (code, name, category, direction, opening) in accts {
        let (d, cr) = mmap.get(&code).copied().unwrap_or((Decimal::ZERO, Decimal::ZERO));
        let ending = if direction == "DEBIT" { opening + d - cr } else { opening + cr - d };
        out.push(AccountBalanceRow { code, name, category, direction, opening, debit: d, credit: cr, ending });
    }
    Ok(out)
}

fn csv_resp(filename: &str, body: String) -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{}\"", filename)),
        ],
        format!("\u{feff}{}", body),
    ).into_response()
}

pub async fn trial_balance(State(state): State<AppState>, actor: AuthUser, Query(q): Query<LedgerQuery>) -> ApiResult<Response> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let rows = compute_account_balances(actor.pool(&state)).await?;
    let mut open_d = Decimal::ZERO; let mut open_c = Decimal::ZERO;
    let mut move_d = Decimal::ZERO; let mut move_c = Decimal::ZERO;
    let mut end_d = Decimal::ZERO; let mut end_c = Decimal::ZERO;

    let mut items = Vec::new();
    for r in &rows {
        if r.direction == "DEBIT" { open_d += r.opening; } else { open_c += r.opening; }
        move_d += r.debit; move_c += r.credit;
        if r.direction == "DEBIT" { end_d += r.ending; } else { end_c += r.ending; }
        if r.opening != Decimal::ZERO || r.debit != Decimal::ZERO || r.credit != Decimal::ZERO || r.ending != Decimal::ZERO {
            items.push(json!({
                "code": r.code, "name": r.name, "category": r.category, "direction": r.direction,
                "opening": r.opening, "period_debit": r.debit, "period_credit": r.credit, "ending": r.ending
            }));
        }
    }

    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("科目编码,科目名称,类别,方向,期初余额,本期借方,本期贷方,期末余额\n");
        for r in &rows {
            csv.push_str(&format!("{},\"{}\",{},{},{},{},{},{}\n", r.code, r.name, r.category, r.direction, r.opening, r.debit, r.credit, r.ending));
        }
        return Ok(csv_resp("trial_balance.csv", csv));
    }

    Ok(Json(json!({
        "opening_debit": open_d, "opening_credit": open_c,
        "period_debit": move_d, "period_credit": move_c,
        "ending_debit": end_d, "ending_credit": end_c,
        "is_balanced": move_d == move_c && end_d == end_c,
        "rows": items
    })).into_response())
}

pub async fn general_ledger(State(state): State<AppState>, actor: AuthUser, Query(q): Query<LedgerQuery>) -> ApiResult<Response> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let rows = compute_account_balances(actor.pool(&state)).await?;
    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("科目编码,科目名称,方向,期初,借方发生,贷方发生,期末\n");
        for r in &rows {
            csv.push_str(&format!("{},\"{}\",{},{},{},{},{}\n", r.code, r.name, r.direction, r.opening, r.debit, r.credit, r.ending));
        }
        return Ok(csv_resp("general_ledger.csv", csv));
    }
    Ok(Json(rows.into_iter().map(|r| json!({
        "code": r.code, "name": r.name, "category": r.category, "direction": r.direction,
        "opening": r.opening, "debit": r.debit, "credit": r.credit, "ending": r.ending
    })).collect::<Vec<_>>()).into_response())
}

pub async fn detail_ledger(State(state): State<AppState>, actor: AuthUser, Query(q): Query<LedgerQuery>) -> ApiResult<Response> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<(NaiveDate, String, String, String, String, Decimal, Decimal)> = sqlx::query_as(
        r#"SELECT v.voucher_date, v.voucher_no, l.account_code, a.name, l.summary, l.debit_amount, l.credit_amount
           FROM fin_voucher_lines l
           JOIN fin_vouchers v ON v.id=l.voucher_id
           JOIN fin_accounts a ON a.code=l.account_code
           WHERE v.status='POSTED' AND ($1::text IS NULL OR l.account_code=$1)
           ORDER BY v.voucher_date, v.voucher_no, l.line_no"#,
    ).bind(q.account_code.as_deref().filter(|s| !s.is_empty())).fetch_all(actor.pool(&state)).await?;

    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("日期,凭证号,科目编码,科目名称,摘要,借方,贷方\n");
        for (dt, vn, ac, an, sum, d, c) in &rows {
            csv.push_str(&format!("{},{},{},\"{}\",\"{}\",{},{}\n", dt, vn, ac, an, sum, d, c));
        }
        return Ok(csv_resp("detail_ledger.csv", csv));
    }
    Ok(Json(rows.into_iter().map(|(dt, vn, ac, an, sum, d, c)| json!({
        "voucher_date": dt, "voucher_no": vn, "account_code": ac, "account_name": an,
        "summary": sum, "debit_amount": d, "credit_amount": c
    })).collect::<Vec<_>>()).into_response())
}

pub async fn balance_sheet(State(state): State<AppState>, actor: AuthUser, Query(q): Query<LedgerQuery>) -> ApiResult<Response> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let rows = compute_account_balances(actor.pool(&state)).await?;
    let mut assets = Vec::new(); let mut liabs = Vec::new(); let mut equities = Vec::new();
    let mut asset_total = Decimal::ZERO; let mut liab_total = Decimal::ZERO; let mut equity_total = Decimal::ZERO;
    let mut unclosed_pl = Decimal::ZERO;

    for r in rows {
        match r.category.as_str() {
            "ASSET" | "COST" => {
                let signed = if r.direction == "DEBIT" { r.ending } else { -r.ending };
                asset_total += signed;
                if signed != Decimal::ZERO { assets.push(json!({ "code": r.code, "name": r.name, "amount": signed })); }
            }
            "LIABILITY" => {
                let signed = if r.direction == "CREDIT" { r.ending } else { -r.ending };
                liab_total += signed;
                if signed != Decimal::ZERO { liabs.push(json!({ "code": r.code, "name": r.name, "amount": signed })); }
            }
            "EQUITY" => {
                let signed = if r.direction == "CREDIT" { r.ending } else { -r.ending };
                equity_total += signed;
                if signed != Decimal::ZERO { equities.push(json!({ "code": r.code, "name": r.name, "amount": signed })); }
            }
            "INCOME" => { unclosed_pl += r.ending; }
            "EXPENSE" => { unclosed_pl -= r.ending; }
            _ => {}
        }
    }
    if unclosed_pl != Decimal::ZERO {
        equity_total += unclosed_pl;
        equities.push(json!({ "code": "UNCLOSED_PL", "name": "未结转损益(本期净利润)", "amount": unclosed_pl }));
    }

    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("项目类别,编码,名称,金额\n");
        for i in &assets { csv.push_str(&format!("资产,{},\"{}\",{}\n", i["code"].as_str().unwrap_or(""), i["name"].as_str().unwrap_or(""), i["amount"])); }
        for i in &liabs { csv.push_str(&format!("负债,{},\"{}\",{}\n", i["code"].as_str().unwrap_or(""), i["name"].as_str().unwrap_or(""), i["amount"])); }
        for i in &equities { csv.push_str(&format!("所有者权益,{},\"{}\",{}\n", i["code"].as_str().unwrap_or(""), i["name"].as_str().unwrap_or(""), i["amount"])); }
        return Ok(csv_resp("balance_sheet.csv", csv));
    }

    Ok(Json(json!({
        "assets": assets, "asset_total": asset_total,
        "liabilities": liabs, "liability_total": liab_total,
        "equities": equities, "equity_total": equity_total,
        "liability_plus_equity": liab_total + equity_total,
        "is_balanced": asset_total == (liab_total + equity_total)
    })).into_response())
}

pub async fn income_statement(State(state): State<AppState>, actor: AuthUser, Query(q): Query<LedgerQuery>) -> ApiResult<Response> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let rows = compute_account_balances(actor.pool(&state)).await?;
    let mut rev_total = Decimal::ZERO; let mut cogs_total = Decimal::ZERO; let mut exp_total = Decimal::ZERO;
    let mut items = Vec::new();
    for r in rows {
        if r.category == "INCOME" {
            let amt = r.credit - r.debit;
            rev_total += amt;
            if amt != Decimal::ZERO { items.push(json!({ "group": "收入", "code": r.code, "name": r.name, "amount": amt })); }
        } else if r.category == "EXPENSE" {
            let amt = r.debit - r.credit;
            if r.code.starts_with("6401") || r.code.starts_with("6402") { cogs_total += amt; } else { exp_total += amt; }
            if amt != Decimal::ZERO { items.push(json!({ "group": "成本费用", "code": r.code, "name": r.name, "amount": amt })); }
        }
    }
    let gross_profit = rev_total - cogs_total;
    let net_profit = gross_profit - exp_total;

    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("项目,编码,名称,金额\n");
        for i in &items { csv.push_str(&format!("{},{},\"{}\",{}\n", i["group"].as_str().unwrap_or(""), i["code"].as_str().unwrap_or(""), i["name"].as_str().unwrap_or(""), i["amount"])); }
        csv.push_str(&format!("汇总,NET,净利润,{}\n", net_profit));
        return Ok(csv_resp("income_statement.csv", csv));
    }

    Ok(Json(json!({
        "revenue_total": rev_total, "cogs_total": cogs_total, "gross_profit": gross_profit,
        "expense_total": exp_total, "net_profit": net_profit, "items": items
    })).into_response())
}

pub async fn cash_flow_statement(State(state): State<AppState>, actor: AuthUser, Query(q): Query<LedgerQuery>) -> ApiResult<Response> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<(String, String, Decimal, Decimal)> = sqlx::query_as(
        r#"SELECT l.account_code, l.summary, l.debit_amount, l.credit_amount
           FROM fin_voucher_lines l JOIN fin_vouchers v ON v.id=l.voucher_id
           WHERE v.status='POSTED' AND l.account_code IN ('1001','1002','1012')
           ORDER BY v.voucher_date, l.line_no"#,
    ).fetch_all(actor.pool(&state)).await?;
    let mut inflow = Decimal::ZERO; let mut outflow = Decimal::ZERO;
    for (_, _, d, c) in &rows { inflow += *d; outflow += *c; }
    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("科目,摘要,现金流入,现金流出\n");
        for (ac, s, d, c) in &rows { csv.push_str(&format!("{},\"{}\",{},{}\n", ac, s, d, c)); }
        return Ok(csv_resp("cash_flow.csv", csv));
    }
    Ok(Json(json!({
        "cash_inflow": inflow, "cash_outflow": outflow, "net_cash_flow": inflow - outflow,
        "details": rows.into_iter().map(|(ac, s, d, c)| json!({ "account_code": ac, "summary": s, "inflow": d, "outflow": c })).collect::<Vec<_>>()
    })).into_response())
}

// ===== 5. 出纳日记账 (CWCN) =====
#[derive(Debug, Deserialize)]
pub struct CashierReq {
    pub entry_date: Option<NaiveDate>,
    pub account_code: Option<String>,
    pub category: Option<String>,
    pub summary: String,
    pub income_amount: Option<Decimal>,
    pub expense_amount: Option<Decimal>,
}

pub async fn list_cashier_entries(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, NaiveDate, String, String, String, Decimal, Decimal, Decimal, String, Option<Uuid>)> =
        sqlx::query_as("SELECT id, entry_no, entry_date, account_code, category, summary, income_amount, expense_amount, balance_after, operator_name, linked_voucher_id FROM fin_cashier_entries ORDER BY entry_date DESC, created_at DESC")
            .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, dt, ac, cat, sum, inc, exp, bal, op, lvid)| json!({
        "id": id, "entry_no": no, "entry_date": dt, "account_code": ac, "category": cat, "summary": sum,
        "income_amount": inc, "expense_amount": exp, "balance_after": bal, "operator_name": op, "linked_voucher_id": lvid
    })).collect()))
}

pub async fn create_cashier_entry(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CashierReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "CN").await?;
    let ac = req.account_code.as_deref().unwrap_or("1002");
    let inc = req.income_amount.unwrap_or(Decimal::ZERO);
    let exp = req.expense_amount.unwrap_or(Decimal::ZERO);
    let mut tx = actor.pool(&state).begin().await?;
    let last_bal: Option<(Decimal,)> = sqlx::query_as("SELECT balance_after FROM fin_cashier_entries WHERE account_code=$1 ORDER BY created_at DESC LIMIT 1")
        .bind(ac).fetch_optional(&mut *tx).await?;
    let prev = match last_bal {
        Some((b,)) => b,
        None => sqlx::query_scalar::<_, Decimal>("SELECT opening_balance FROM fin_accounts WHERE code=$1").bind(ac).fetch_optional(&mut *tx).await?.unwrap_or(Decimal::ZERO),
    };
    let bal_after = prev + inc - exp;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO fin_cashier_entries (id, entry_no, entry_date, account_code, category, summary, income_amount, expense_amount, balance_after, operator_name) VALUES ($1,$2,COALESCE($3, CURRENT_DATE),$4,$5,$6,$7,$8,$9,$10)",
    )
    .bind(id).bind(&no).bind(req.entry_date).bind(ac).bind(req.category.as_deref().unwrap_or("日常收支"))
    .bind(req.summary.trim()).bind(inc).bind(exp).bind(bal_after).bind(&actor.real_name)
    .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "entry_no": no, "balance_after": bal_after, "message": format!("出纳日记账已登记，最新结余 ￥{}", bal_after) })))
}

pub async fn cashier_to_voucher(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String, String, Decimal, Decimal)> = sqlx::query_as("SELECT entry_no, account_code, summary, income_amount, expense_amount FROM fin_cashier_entries WHERE id=$1")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (eno, ac, sum, inc, exp) = row.ok_or_else(|| ApiError::NotFound("出纳日记账不存在".to_string()))?;
    let lines = if inc > Decimal::ZERO {
        vec![
            VoucherLineInput { summary: sum.clone(), account_code: ac, debit_amount: inc, credit_amount: Decimal::ZERO, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None },
            VoucherLineInput { summary: sum, account_code: "6051".into(), debit_amount: Decimal::ZERO, credit_amount: inc, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None },
        ]
    } else {
        vec![
            VoucherLineInput { summary: sum.clone(), account_code: "6602".into(), debit_amount: exp, credit_amount: Decimal::ZERO, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None },
            VoucherLineInput { summary: sum, account_code: ac, debit_amount: Decimal::ZERO, credit_amount: exp, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None },
        ]
    };
    let vno = state.redis.next_doc_no(actor.account_set, "PZ").await?;
    let (vid, _, _) = insert_voucher_tx(&mut tx, &actor, &vno, "2026-12", "记", Local::now().date_naive(), 1, Some("CASHIER"), Some(&eno), &lines).await?;
    sqlx::query("UPDATE fin_cashier_entries SET linked_voucher_id=$1 WHERE id=$2").bind(vid).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "voucher_id": vid, "voucher_no": vno, "message": format!("已由出纳日记账生成凭证 {}", vno) })))
}

// ===== 6. 固定资产卡片与月度计提折旧 (GDZC) =====
#[derive(Debug, Deserialize)]
pub struct AssetReq {
    pub asset_code: String,
    pub name: String,
    pub spec_model: Option<String>,
    pub category: Option<String>,
    pub use_dept: Option<String>,
    pub custodian_name: Option<String>,
    pub add_method: Option<String>,
    pub usage_status: Option<String>,
    pub supplier_name: Option<String>,
    pub start_dep_date: Option<NaiveDate>,
    pub location: Option<String>,
    pub original_value: Decimal,
    pub residual_rate: Option<Decimal>,
    pub useful_months: Option<i32>,
    pub expense_account_code: Option<String>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct FixedAssetDbRow {
    id: Uuid,
    asset_code: String,
    name: String,
    spec_model: Option<String>,
    category: String,
    use_dept: Option<String>,
    custodian_name: Option<String>,
    add_method: String,
    usage_status: String,
    supplier_name: Option<String>,
    start_dep_date: Option<NaiveDate>,
    monthly_dep: Decimal,
    location: Option<String>,
    purchase_date: NaiveDate,
    original_value: Decimal,
    residual_rate: Decimal,
    useful_months: i32,
    accumulated_depreciation: Decimal,
    net_value: Decimal,
    expense_account_code: String,
    status: String,
}

pub async fn list_fixed_assets(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<FixedAssetDbRow> = sqlx::query_as(
        r#"SELECT id, asset_code, name, spec_model, category, use_dept, custodian_name,
                  add_method, usage_status, supplier_name, start_dep_date, monthly_dep,
                  location, purchase_date, original_value, residual_rate, useful_months,
                  accumulated_depreciation, net_value, expense_account_code, status
           FROM fin_fixed_assets ORDER BY created_at DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

pub async fn create_fixed_asset(State(state): State<AppState>, actor: AuthUser, Json(req): Json<AssetReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let id = Uuid::new_v4();
    let rr = req.residual_rate.unwrap_or(Decimal::new(5, 2));
    let months = req.useful_months.unwrap_or(60).max(1);
    let monthly_dep = ((req.original_value * (Decimal::ONE - rr)) / Decimal::from(months)).round_dp(2);
    sqlx::query(
        r#"INSERT INTO fin_fixed_assets
            (id, asset_code, name, spec_model, category, use_dept, custodian_name,
             add_method, usage_status, supplier_name, start_dep_date, monthly_dep,
             location, original_value, residual_rate, useful_months, net_value, expense_account_code)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$14,$17)"#,
    )
    .bind(id).bind(req.asset_code.trim()).bind(req.name.trim()).bind(req.spec_model.as_deref())
    .bind(req.category.as_deref().unwrap_or("电子与冷链设备"))
    .bind(req.use_dept.as_deref()).bind(req.custodian_name.as_deref())
    .bind(req.add_method.as_deref().unwrap_or("外购"))
    .bind(req.usage_status.as_deref().unwrap_or("在用"))
    .bind(req.supplier_name.as_deref()).bind(req.start_dep_date).bind(monthly_dep)
    .bind(req.location.as_deref()).bind(req.original_value).bind(rr).bind(months)
    .bind(req.expense_account_code.as_deref().unwrap_or("6602"))
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "monthly_dep": monthly_dep, "message": "固定资产卡片已登记" })))
}

#[derive(Debug, Deserialize)]
pub struct DepreciateReq {
    pub period_code: Option<String>,
}

pub async fn depreciate_asset(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, body: Option<Json<DepreciateReq>>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let pcode = body.and_then(|b| b.0.period_code).unwrap_or_else(|| "2026-12".to_string());
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, Decimal, Decimal, i32, Decimal, String)> = sqlx::query_as(
        "SELECT name, original_value, residual_rate, useful_months, accumulated_depreciation, expense_account_code FROM fin_fixed_assets WHERE id=$1 FOR UPDATE",
    ).bind(id).fetch_optional(&mut *tx).await?;
    let (name, orig, res_rate, months, acc, exp_code) = row.ok_or_else(|| ApiError::NotFound("固定资产不存在".to_string()))?;
    let residual = (orig * res_rate).round_dp(2);
    let max_dep = orig - residual;
    let monthly = ((orig - residual) / Decimal::from(months)).round_dp(2);
    let dep = monthly.min((max_dep - acc).max(Decimal::ZERO));
    if dep <= Decimal::ZERO {
        return Err(ApiError::unprocessable("该固定资产已提足折旧", None));
    }
    let after_acc = acc + dep;
    let after_net = orig - after_acc;

    let vno = state.redis.next_doc_no(actor.account_set, "PZ").await?;
    let lines = vec![
        VoucherLineInput { summary: format!("计提折旧 {}", name), account_code: exp_code, debit_amount: dep, credit_amount: Decimal::ZERO, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None },
        VoucherLineInput { summary: format!("累计折旧 {}", name), account_code: "1602".into(), debit_amount: Decimal::ZERO, credit_amount: dep, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None },
    ];
    let (vid, _, _) = insert_voucher_tx(&mut tx, &actor, &vno, &pcode, "记", Local::now().date_naive(), 0, Some("DEPRECIATION"), Some(&name), &lines).await?;
    sqlx::query("UPDATE fin_fixed_assets SET accumulated_depreciation=$1, net_value=$2 WHERE id=$3").bind(after_acc).bind(after_net).bind(id).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO fin_depreciation_logs (id, asset_id, period_code, amount, after_accumulated, after_net, linked_voucher_id, operator_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(Uuid::new_v4()).bind(id).bind(&pcode).bind(dep).bind(after_acc).bind(after_net).bind(vid).bind(&actor.real_name)
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "amount": dep, "after_net": after_net, "voucher_id": vid, "voucher_no": vno, "message": format!("已计提折旧 ￥{} 并自动生成凭证 {}", dep, vno) })))
}

// ===== 7. 工资管理与计提转凭证 (GZ) =====
#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct PayrollItemDbRow {
    id: Uuid,
    employee_name: String,
    dept_name: Option<String>,
    base_salary: Decimal,
    position_allowance: Decimal,
    overtime_pay: Decimal,
    performance_pay: Decimal,
    piece_rate_pay: Decimal,
    social_deduction: Decimal,
    leave_deduction: Decimal,
    tax_deduction: Decimal,
    gross_pay: Decimal,
    net_pay: Decimal,
    bank_card_no: Option<String>,
    remark: Option<String>,
}

pub async fn list_payroll_sheets(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["finance:payable:view", "gsp_system:health:manage", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, String, String, Decimal, Decimal, Decimal, String, Option<Uuid>)> =
        sqlx::query_as("SELECT id, sheet_no, period_code, title, total_gross, total_deduction, total_net, status, linked_voucher_id FROM fin_payroll_sheets ORDER BY created_at DESC")
            .fetch_all(pool).await?;
    let mut out = Vec::new();
    for (id, no, pc, t, tg, td, tn, st, lvid) in rows {
        let items: Vec<PayrollItemDbRow> = sqlx::query_as(
            r#"SELECT id, employee_name, dept_name, base_salary, position_allowance, overtime_pay,
                      performance_pay, piece_rate_pay, social_deduction, leave_deduction, tax_deduction,
                      gross_pay, net_pay, bank_card_no, remark
               FROM fin_payroll_items WHERE sheet_id=$1 ORDER BY employee_name"#,
        ).bind(id).fetch_all(pool).await?;
        out.push(json!({
            "id": id, "sheet_no": no, "period_code": pc, "title": t, "total_gross": tg, "total_deduction": td,
            "total_net": tn, "status": st, "linked_voucher_id": lvid, "items": items
        }));
    }
    Ok(Json(out))
}

#[derive(Debug, Deserialize)]
pub struct GeneratePayrollReq {
    pub period_code: Option<String>,
    pub title: Option<String>,
    pub default_base: Option<Decimal>,
    pub default_piece: Option<Decimal>,
    pub default_allowance: Option<Decimal>,
    pub default_overtime: Option<Decimal>,
    pub default_leave_deduction: Option<Decimal>,
    pub default_tax_deduction: Option<Decimal>,
}

pub async fn generate_payroll_sheet(State(state): State<AppState>, actor: AuthUser, Json(req): Json<GeneratePayrollReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "system:user:manage"])?;
    let pcode = req.period_code.as_deref().unwrap_or("2026-12");
    let no = state.redis.next_doc_no(actor.account_set, "GZ").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let users: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        "SELECT u.id, u.real_name, d.name FROM users u LEFT JOIN departments d ON d.id=u.department_id WHERE u.is_active=TRUE AND u.username<>'admin' ORDER BY u.employee_no",
    ).fetch_all(&mut *tx).await?;
    let base = req.default_base.unwrap_or(Decimal::from(8000));
    let piece = req.default_piece.unwrap_or(Decimal::from(500));
    let allowance = req.default_allowance.unwrap_or(Decimal::from(300));
    let overtime = req.default_overtime.unwrap_or(Decimal::ZERO);
    let perf = Decimal::from(1000);
    let social = Decimal::from(800);
    let leave_d = req.default_leave_deduction.unwrap_or(Decimal::ZERO);
    let tax_d = req.default_tax_deduction.unwrap_or(Decimal::ZERO);
    let mut tot_g = Decimal::ZERO; let mut tot_d = Decimal::ZERO; let mut tot_n = Decimal::ZERO;

    sqlx::query("INSERT INTO fin_payroll_sheets (id, sheet_no, period_code, title, status, operator_name) VALUES ($1,$2,$3,$4,'DRAFT',$5)")
        .bind(id).bind(&no).bind(pcode).bind(req.title.as_deref().unwrap_or(&format!("{} 月度工资表", pcode))).bind(&actor.real_name)
        .execute(&mut *tx).await?;
    for (uid, rname, dname) in users {
        let gp = base + allowance + overtime + perf + piece;
        let ded = social + leave_d + tax_d;
        let np = gp - ded;
        tot_g += gp; tot_d += ded; tot_n += np;
        sqlx::query(
            r#"INSERT INTO fin_payroll_items
                (id, sheet_id, user_id, employee_name, dept_name, base_salary,
                 position_allowance, overtime_pay, performance_pay, piece_rate_pay,
                 social_deduction, leave_deduction, tax_deduction, gross_pay, net_pay)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)"#,
        )
        .bind(Uuid::new_v4()).bind(id).bind(uid).bind(&rname).bind(dname.as_deref())
        .bind(base).bind(allowance).bind(overtime).bind(perf).bind(piece)
        .bind(social).bind(leave_d).bind(tax_d).bind(gp).bind(np).execute(&mut *tx).await?;
    }
    sqlx::query("UPDATE fin_payroll_sheets SET total_gross=$1, total_deduction=$2, total_net=$3 WHERE id=$4")
        .bind(tot_g).bind(tot_d).bind(tot_n).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "sheet_no": no, "total_gross": tot_g, "total_net": tot_n, "message": format!("已生成工资表 {}（应发合计 ￥{}）", no, tot_g) })))
}

pub async fn payroll_to_voucher(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String, Decimal, String)> = sqlx::query_as("SELECT sheet_no, period_code, total_gross, status FROM fin_payroll_sheets WHERE id=$1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (no, pcode, tg, st) = row.ok_or_else(|| ApiError::NotFound("工资表不存在".to_string()))?;
    if st == "VOUCHERED" {
        return Err(ApiError::Conflict("该工资表已生成记账凭证".to_string()));
    }
    let lines = vec![
        VoucherLineInput { summary: format!("计提工资 {}", no), account_code: "6602".into(), debit_amount: tg, credit_amount: Decimal::ZERO, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None },
        VoucherLineInput { summary: format!("应付职工薪酬 {}", no), account_code: "2211".into(), debit_amount: Decimal::ZERO, credit_amount: tg, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None },
    ];
    let vno = state.redis.next_doc_no(actor.account_set, "PZ").await?;
    let (vid, _, _) = insert_voucher_tx(&mut tx, &actor, &vno, &pcode, "记", Local::now().date_naive(), 1, Some("PAYROLL"), Some(&no), &lines).await?;
    sqlx::query("UPDATE fin_payroll_sheets SET status='VOUCHERED', linked_voucher_id=$1 WHERE id=$2").bind(vid).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "voucher_id": vid, "voucher_no": vno, "amount": tg, "message": format!("已生成工资计提凭证 {}", vno) })))
}
