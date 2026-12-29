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

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;
use crate::routes::accounting::{insert_voucher_tx, VoucherLineInput};
use crate::state::AppState;

fn to_vals<T: Serialize>(rows: Vec<T>) -> Json<Vec<Value>> {
    Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect())
}

// 1. 营业外收支与调拨 (YYSR / YYZC / SRDB / ZCDB) + 一键转凭证
#[derive(Debug, FromRow, Serialize)]
struct NonOpRow { id: Uuid, entry_no: String, entry_type: String, entry_date: NaiveDate, account_code: String, category_name: String, amount: Decimal, partner_name: Option<String>, linked_voucher_id: Option<Uuid>, operator_name: String, remark: Option<String> }
pub async fn list_non_operating(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    Ok(to_vals(sqlx::query_as::<_, NonOpRow>("SELECT id, entry_no, entry_type, entry_date, account_code, category_name, amount, partner_name, linked_voucher_id, operator_name, remark FROM non_operating_entries ORDER BY entry_date DESC, created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct NonOpReq { pub entry_type: String, pub entry_date: Option<NaiveDate>, pub account_code: Option<String>, pub category_name: String, pub amount: Decimal, pub partner_name: Option<String>, pub remark: Option<String> }
pub async fn create_non_operating(State(s): State<AppState>, a: AuthUser, Json(r): Json<NonOpReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, &r.entry_type).await?;
    sqlx::query("INSERT INTO non_operating_entries (id, entry_no, entry_type, entry_date, account_code, category_name, amount, partner_name, operator_name, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
        .bind(id).bind(&no).bind(&r.entry_type).bind(r.entry_date.unwrap_or_else(|| Local::now().date_naive()))
        .bind(r.account_code.as_deref().unwrap_or("1002")).bind(&r.category_name).bind(r.amount)
        .bind(r.partner_name.as_deref()).bind(&a.real_name).bind(r.remark.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "entry_no": no, "message": format!("单据 {} 已登记", no) })))
}
pub async fn non_operating_to_voucher(State(s): State<AppState>, a: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["finance:payable:manage", "finance:receivable:manage"])?;
    let mut tx = a.pool(&s).begin().await?;
    let row: Option<(String, String, NaiveDate, String, String, Decimal, Option<Uuid>)> = sqlx::query_as(
        "SELECT entry_no, entry_type, entry_date, account_code, category_name, amount, linked_voucher_id FROM non_operating_entries WHERE id=$1 FOR UPDATE",
    ).bind(id).fetch_optional(&mut *tx).await?;
    let (eno, etype, edate, acct, cat, amt, lvid) = row.ok_or_else(|| ApiError::NotFound("营业外单据不存在".into()))?;
    if lvid.is_some() { return Err(ApiError::Conflict("该单据已生成记账凭证".into())); }
    let vno = s.redis.next_doc_no(a.account_set, "PZ").await?;
    let pcode = edate.format("%Y-%m").to_string();
    let is_in = matches!(etype.as_str(), "YYSR" | "SRDB");
    let lines = if is_in {
        vec![
            VoucherLineInput { summary: format!("{} {}", cat, eno), account_code: acct.clone(), debit_amount: amt, credit_amount: Decimal::ZERO, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None },
            VoucherLineInput { summary: format!("{} {}", cat, eno), account_code: "6001".into(), debit_amount: Decimal::ZERO, credit_amount: amt, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None },
        ]
    } else {
        vec![
            VoucherLineInput { summary: format!("{} {}", cat, eno), account_code: "6602".into(), debit_amount: amt, credit_amount: Decimal::ZERO, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None },
            VoucherLineInput { summary: format!("{} {}", cat, eno), account_code: acct.clone(), debit_amount: Decimal::ZERO, credit_amount: amt, currency: None, exchange_rate: None, pay_method: None, project_name: None, aux_qty: None, aux_price: None, partner_name: None, dept_name: None },
        ]
    };
    let (vid, _, _) = insert_voucher_tx(&mut tx, &a, &vno, &pcode, "记", edate, 1, Some(&etype), Some(&eno), &lines).await?;
    sqlx::query("UPDATE non_operating_entries SET linked_voucher_id=$1 WHERE id=$2").bind(vid).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "voucher_id": vid, "voucher_no": vno, "message": format!("已自动生成记账凭证 {}", vno) })))
}

// 2. 企业资金总账与收支流水聚合 (ZJ_HZ / ZJ_MX)
#[derive(Debug, FromRow, Serialize)]
struct FundRow { source_type: String, doc_no: String, biz_date: NaiveDate, summary: String, inflow: Decimal, outflow: Decimal }
pub async fn fund_ledger(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["finance:payable:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<FundRow> = sqlx::query_as(
        r#"SELECT '往来收付' AS source_type, pay_no AS doc_no, pay_date AS biz_date, partner_name AS summary,
                  CASE WHEN direction='RECEIVABLE' THEN amount ELSE 0 END AS inflow,
                  CASE WHEN direction='PAYABLE' THEN amount ELSE 0 END AS outflow
           FROM finance_payments
           UNION ALL
           SELECT '出纳日记账', entry_no, entry_date, summary, income_amount, expense_amount FROM fin_cashier_entries
           UNION ALL
           SELECT '门店缴款', remit_no, remit_date, '门店营业款汇缴', final_amount, 0 FROM store_remittances
           UNION ALL
           SELECT '营业外收支', entry_no, entry_date, category_name,
                  CASE WHEN entry_type IN ('YYSR','SRDB') THEN amount ELSE 0 END,
                  CASE WHEN entry_type IN ('YYZC','ZCDB') THEN amount ELSE 0 END
           FROM non_operating_entries
           ORDER BY biz_date DESC, doc_no DESC LIMIT 300"#,
    ).fetch_all(a.pool(&s)).await?;
    let tot_in: Decimal = rows.iter().map(|r| r.inflow).sum();
    let tot_out: Decimal = rows.iter().map(|r| r.outflow).sum();
    Ok(Json(json!({ "total_inflow": tot_in, "total_outflow": tot_out, "net_balance": tot_in - tot_out, "items": rows })))
}

// 3. 市场调查 (SCDC) / 销售排行 (XSPH)
#[derive(Debug, FromRow, Serialize)]
struct SurveyRow { id: Uuid, survey_no: String, survey_date: NaiveDate, competitor_name: String, product_name: String, comp_price: Decimal, our_price: Decimal, market_feedback: String, surveyor_name: String }
pub async fn list_market_surveys(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(&["sales:order:view", "dashboard:view"])?;
    Ok(to_vals(sqlx::query_as::<_, SurveyRow>("SELECT id, survey_no, survey_date, competitor_name, product_name, comp_price, our_price, market_feedback, surveyor_name FROM market_surveys ORDER BY survey_date DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct SurveyReq { pub competitor_name: String, pub product_name: String, pub comp_price: Decimal, pub our_price: Decimal, pub market_feedback: String }
pub async fn create_market_survey(State(s): State<AppState>, a: AuthUser, Json(r): Json<SurveyReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["sales:order:manage"])?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, "SCDC").await?;
    sqlx::query("INSERT INTO market_surveys (id, survey_no, competitor_name, product_name, comp_price, our_price, market_feedback, surveyor_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(id).bind(&no).bind(&r.competitor_name).bind(&r.product_name).bind(r.comp_price).bind(r.our_price).bind(&r.market_feedback).bind(&a.real_name).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "survey_no": no, "message": "市场调查单已登记" })))
}

#[derive(Debug, Deserialize)]
pub struct RankQuery { pub sort_by: Option<String>, pub top_n: Option<i64> }
#[derive(Debug, FromRow, Serialize)]
struct RankRow { product_id: Uuid, product_code: String, product_name: String, total_qty: Decimal, total_amount: Decimal, total_profit: Decimal }
pub async fn sales_ranking(State(s): State<AppState>, a: AuthUser, Query(q): Query<RankQuery>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["sales:order:view", "report:gsp:view", "dashboard:view"])?;
    let sort_by = q.sort_by.as_deref().unwrap_or("amount");
    let order = match sort_by { "qty" => "total_qty DESC", "profit" => "total_profit DESC", _ => "total_amount DESC" };
    let sql = format!(
        r#"SELECT p.id AS product_id, p.code AS product_code, p.name AS product_name,
                  COALESCE(SUM(i.qty), 0) AS total_qty,
                  COALESCE(SUM(i.qty * i.unit_price), 0)::NUMERIC(14,2) AS total_amount,
                  COALESCE(SUM(i.qty * (i.unit_price - COALESCE(i.unit_cost, 0))), 0)::NUMERIC(14,2) AS total_profit
           FROM sales_outbound_items i JOIN products p ON p.id=i.product_id
           GROUP BY p.id, p.code, p.name ORDER BY {} LIMIT $1"#, order
    );
    let rows: Vec<RankRow> = sqlx::query_as(&sql).bind(q.top_n.unwrap_or(20)).fetch_all(a.pool(&s)).await?;
    Ok(Json(json!({ "sort_by": sort_by, "rows": rows })))
}

// 4. 标签打印 (BQDY) & 晶体条码规则 (JTTXMSZ)
#[derive(Debug, FromRow, Serialize)]
struct LabelRow { id: Uuid, job_no: String, label_type: String, product_id: Option<Uuid>, product_name: String, spec_model: Option<String>, batch_no: Option<String>, expiry_date: Option<NaiveDate>, udi_code: Option<String>, bin_code: Option<String>, copies: i32, operator_name: String }
pub async fn list_label_jobs(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(&["print:execute", "warehouse:inventory:view", "dashboard:view"])?;
    Ok(to_vals(sqlx::query_as::<_, LabelRow>("SELECT id, job_no, label_type, product_id, product_name, spec_model, batch_no, expiry_date, udi_code, bin_code, copies, operator_name FROM label_print_jobs ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct LabelReq { pub label_type: Option<String>, pub product_id: Option<Uuid>, pub product_name: String, pub spec_model: Option<String>, pub batch_no: Option<String>, pub expiry_date: Option<NaiveDate>, pub udi_code: Option<String>, pub bin_code: Option<String>, pub copies: Option<i32> }
pub async fn create_label_job(State(s): State<AppState>, a: AuthUser, Json(r): Json<LabelReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["print:execute", "warehouse:inventory:view", "dashboard:view"])?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, "BQDY").await?;
    sqlx::query("INSERT INTO label_print_jobs (id, job_no, label_type, product_id, product_name, spec_model, batch_no, expiry_date, udi_code, bin_code, copies, operator_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)")
        .bind(id).bind(&no).bind(r.label_type.as_deref().unwrap_or("DEVICE_BARCODE")).bind(r.product_id).bind(&r.product_name)
        .bind(r.spec_model.as_deref()).bind(r.batch_no.as_deref()).bind(r.expiry_date).bind(r.udi_code.as_deref())
        .bind(r.bin_code.as_deref()).bind(r.copies.unwrap_or(1)).bind(&a.real_name).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "job_no": no, "message": format!("标签打印作业 {} 已生成", no) })))
}

#[derive(Debug, FromRow, Serialize)]
struct LensRuleRow { id: Uuid, rule_code: String, rule_name: String, barcode_prefix: Option<String>, di_segment: Option<String>, pi_parser_tpl: Option<String>, is_active: bool, remark: Option<String> }
pub async fn list_lens_rules(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(&["warehouse:inventory:view", "dashboard:view"])?;
    Ok(to_vals(sqlx::query_as::<_, LensRuleRow>("SELECT id, rule_code, rule_name, barcode_prefix, di_segment, pi_parser_tpl, is_active, remark FROM lens_barcode_rules ORDER BY rule_code").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct LensRuleReq { pub rule_code: String, pub rule_name: String, pub barcode_prefix: Option<String>, pub di_segment: Option<String>, pub pi_parser_tpl: Option<String>, pub remark: Option<String> }
pub async fn upsert_lens_rule(State(s): State<AppState>, a: AuthUser, Json(r): Json<LensRuleReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["system:setting:manage", "warehouse:transfer:manage"])?;
    let rid: (Uuid,) = sqlx::query_as(
        r#"INSERT INTO lens_barcode_rules (id, rule_code, rule_name, barcode_prefix, di_segment, pi_parser_tpl, remark, updated_at)
           VALUES ($1,$2,$3,$4,$5,$6,$7,NOW())
           ON CONFLICT (rule_code) DO UPDATE SET rule_name=EXCLUDED.rule_name, barcode_prefix=EXCLUDED.barcode_prefix, di_segment=EXCLUDED.di_segment, pi_parser_tpl=EXCLUDED.pi_parser_tpl, remark=EXCLUDED.remark, updated_at=NOW()
           RETURNING id"#,
    ).bind(Uuid::new_v4()).bind(&r.rule_code).bind(&r.rule_name).bind(r.barcode_prefix.as_deref()).bind(r.di_segment.as_deref()).bind(r.pi_parser_tpl.as_deref()).bind(r.remark.as_deref()).fetch_one(a.pool(&s)).await?;
    Ok(Json(json!({ "id": rid.0, "message": "晶体条码规则已保存" })))
}

// 5. 站内消息公告 (MSGBUFF / MSGREADBUFF)
#[derive(Debug, FromRow, Serialize)]
struct MsgRow { id: Uuid, msg_type: String, title: String, content: String, sender_name: String, target_scope: String, is_pinned: bool, is_read: bool, created_at: DateTime<Utc> }
pub async fn list_messages(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(&["dashboard:view"])?;
    Ok(to_vals(sqlx::query_as::<_, MsgRow>(
        r#"SELECT m.id, m.msg_type, m.title, m.content, m.sender_name, m.target_scope, m.is_pinned,
                  (r.message_id IS NOT NULL) AS is_read, m.created_at
           FROM internal_messages m
           LEFT JOIN internal_message_reads r ON r.message_id=m.id AND r.user_id=$1
           ORDER BY m.is_pinned DESC, m.created_at DESC"#,
    ).bind(a.user_id).fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct MsgReq { pub msg_type: Option<String>, pub title: String, pub content: String, pub target_scope: Option<String>, pub is_pinned: Option<bool> }
pub async fn create_message(State(s): State<AppState>, a: AuthUser, Json(r): Json<MsgReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["system:setting:manage", "dashboard:view"])?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO internal_messages (id, msg_type, title, content, sender_name, target_scope, is_pinned) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(id).bind(r.msg_type.as_deref().unwrap_or("NOTICE")).bind(&r.title).bind(&r.content).bind(&a.real_name)
        .bind(r.target_scope.as_deref().unwrap_or("ALL")).bind(r.is_pinned.unwrap_or(false)).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "message": "站内公告已发布" })))
}
pub async fn mark_message_read(State(s): State<AppState>, a: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["dashboard:view"])?;
    sqlx::query("INSERT INTO internal_message_reads (message_id, user_id) VALUES ($1,$2) ON CONFLICT DO NOTHING")
        .bind(id).bind(a.user_id).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "message_id": id, "is_read": true, "message": "已标记为已读" })))
}
