use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::error::ApiResult;
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

// ===== 1. 质量查询便函 & 质量信息台账 =====
#[derive(Debug, Deserialize)]
pub struct QueryNoteReq {
    pub target_type: Option<String>,
    pub target_name: String,
    pub product_id: Option<Uuid>,
    pub batch_no: Option<String>,
    pub query_reason: String,
    pub reply_content: Option<String>,
}

pub async fn list_query_notes(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:doubt:manage", "gsp_system:doc:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, String, Option<Uuid>, Option<String>, Option<String>, String, Option<String>, String, String, DateTime<Utc>)> =
        sqlx::query_as(
            "SELECT q.id, q.query_no, q.target_type, q.target_name, q.product_id, p.name, q.batch_no, q.query_reason, q.reply_content, q.status, q.operator_name, q.created_at
             FROM quality_query_notes q LEFT JOIN products p ON p.id=q.product_id ORDER BY q.created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, tt, tn, pid, pn, bn, qr, rc, st, op, ca)| json!({
        "id": id, "query_no": no, "target_type": tt, "target_name": tn, "product_id": pid, "product_name": pn,
        "batch_no": bn, "query_reason": qr, "reply_content": rc, "status": st, "operator_name": op, "created_at": ca
    })).collect()))
}

pub async fn create_query_note(State(state): State<AppState>, actor: AuthUser, Json(req): Json<QueryNoteReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:doubt:manage", "gsp_system:doc:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "ZLCX").await?;
    let id = Uuid::new_v4();
    let status = if req.reply_content.as_deref().map(str::trim).filter(|s| !s.is_empty()).is_some() { "REPLIED" } else { "OPEN" };
    sqlx::query(
        "INSERT INTO quality_query_notes (id, query_no, target_type, target_name, product_id, batch_no, query_reason, reply_content, status, operator_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
    )
    .bind(id).bind(&no).bind(req.target_type.as_deref().unwrap_or("SUPPLIER")).bind(req.target_name.trim())
    .bind(req.product_id).bind(req.batch_no.as_deref()).bind(req.query_reason.trim()).bind(req.reply_content.as_deref()).bind(status).bind(&actor.real_name)
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "query_no": no, "message": "质量查询便函已登记" })))
}

#[derive(Debug, Deserialize)]
pub struct QualityInfoReq {
    pub source_name: String,
    pub risk_level: Option<String>,
    pub title: String,
    pub feedback_dept: Option<String>,
    pub feedback_note: Option<String>,
}

pub async fn list_quality_infos(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:doubt:manage", "gsp_system:doc:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, String, String, Option<String>, Option<String>, String, String)> =
        sqlx::query_as("SELECT id, info_no, source_name, risk_level, title, feedback_dept, feedback_note, status, operator_name FROM quality_info_records ORDER BY created_at DESC")
            .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, sn, rl, t, fd, fn_, st, op)| json!({
        "id": id, "info_no": no, "source_name": sn, "risk_level": rl, "title": t, "feedback_dept": fd, "feedback_note": fn_, "status": st, "operator_name": op
    })).collect()))
}

pub async fn create_quality_info(State(state): State<AppState>, actor: AuthUser, Json(req): Json<QualityInfoReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:doubt:manage", "gsp_system:doc:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "ZLXX").await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO quality_info_records (id, info_no, source_name, risk_level, title, feedback_dept, feedback_note, operator_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(id).bind(&no).bind(req.source_name.trim()).bind(req.risk_level.as_deref().unwrap_or("MEDIUM"))
        .bind(req.title.trim()).bind(req.feedback_dept.as_deref()).bind(req.feedback_note.as_deref()).bind(&actor.real_name)
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "info_no": no, "message": "质量信息台账已记录" })))
}

// ===== 2. 复检通知单 & 停售通知单（一键锁批！） =====
#[derive(Debug, Deserialize)]
pub struct RecheckNoticeReq {
    pub batch_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
    pub batch_no: String,
    pub reason: String,
    pub result: Option<String>,
    pub status: Option<String>,
}

pub async fn list_recheck_notices(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:doubt:manage", "warehouse:inventory:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<Uuid>, Option<String>, String, String, Option<String>, String, String)> =
        sqlx::query_as(
            "SELECT r.id, r.notice_no, r.batch_id, r.product_id, p.name, r.batch_no, r.reason, r.result, r.status, r.operator_name
             FROM quality_recheck_notices r LEFT JOIN products p ON p.id=r.product_id ORDER BY r.created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, bid, pid, pn, bn, rea, res, st, op)| json!({
        "id": id, "notice_no": no, "batch_id": bid, "product_id": pid, "product_name": pn,
        "batch_no": bn, "reason": rea, "result": res, "status": st, "operator_name": op
    })).collect()))
}

pub async fn create_recheck_notice(State(state): State<AppState>, actor: AuthUser, Json(req): Json<RecheckNoticeReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:doubt:manage", "quality:nonconforming:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "ZLFJ").await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO quality_recheck_notices (id, notice_no, batch_id, product_id, batch_no, reason, result, status, operator_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)")
        .bind(id).bind(&no).bind(req.batch_id).bind(req.product_id).bind(req.batch_no.trim()).bind(req.reason.trim())
        .bind(req.result.as_deref()).bind(req.status.as_deref().unwrap_or("PENDING")).bind(&actor.real_name)
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "notice_no": no, "message": "质量复检通知单已下发" })))
}

#[derive(Debug, Deserialize)]
pub struct StopSaleReq {
    pub batch_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
    pub batch_no: String,
    pub reason: String,
    pub auto_lock: Option<bool>,
}

pub async fn list_stop_sale_notices(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:doubt:manage", "warehouse:inventory:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<Uuid>, Option<String>, String, String, bool, String, String)> =
        sqlx::query_as(
            "SELECT s.id, s.notice_no, s.batch_id, s.product_id, p.name, s.batch_no, s.reason, s.auto_locked, s.status, s.issuer_name
             FROM quality_stop_sale_notices s LEFT JOIN products p ON p.id=s.product_id ORDER BY s.created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, bid, pid, pn, bn, rea, al, st, iss)| json!({
        "id": id, "notice_no": no, "batch_id": bid, "product_id": pid, "product_name": pn,
        "batch_no": bn, "reason": rea, "auto_locked": al, "status": st, "issuer_name": iss
    })).collect()))
}

pub async fn create_stop_sale_notice(State(state): State<AppState>, actor: AuthUser, Json(req): Json<StopSaleReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:doubt:manage", "quality:nonconforming:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "TSTZ").await?;
    let id = Uuid::new_v4();
    let auto_lock = req.auto_lock.unwrap_or(true);
    let mut tx = actor.pool(&state).begin().await?;
    let mut locked_count = 0u64;

    if auto_lock {
        if let Some(bid) = req.batch_id {
            let res = sqlx::query("UPDATE inventory_batches SET status='LOCKED', lock_reason=$1, updated_at=NOW() WHERE id=$2")
                .bind(format!("停售通知单 {} 自动锁定: {}", no, req.reason.trim())).bind(bid).execute(&mut *tx).await?;
            locked_count = res.rows_affected();
        } else {
            let res = sqlx::query("UPDATE inventory_batches SET status='LOCKED', lock_reason=$1, updated_at=NOW() WHERE batch_no=$2")
                .bind(format!("停售通知单 {} 自动锁定: {}", no, req.reason.trim())).bind(req.batch_no.trim()).execute(&mut *tx).await?;
            locked_count = res.rows_affected();
        }
    }

    sqlx::query("INSERT INTO quality_stop_sale_notices (id, notice_no, batch_id, product_id, batch_no, reason, auto_locked, status, issuer_name) VALUES ($1,$2,$3,$4,$5,$6,$7,'ACTIVE',$8)")
        .bind(id).bind(&no).bind(req.batch_id).bind(req.product_id).bind(req.batch_no.trim()).bind(req.reason.trim()).bind(auto_lock).bind(&actor.real_name)
        .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "STOP_SALE_NOTICE", "quality_stop_sale", Some(id.to_string()), None, Some(json!({ "notice_no": no, "batch_no": req.batch_no, "locked_batches": locked_count }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "notice_no": no, "locked_batches": locked_count, "message": format!("停售通知单已下发，已自动锁定 {} 个关联批次", locked_count) })))
}

pub async fn lift_stop_sale_notice(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:doubt:manage", "quality:nonconforming:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("UPDATE quality_stop_sale_notices SET status='LIFTED' WHERE id=$1").bind(id).execute(&mut *tx).await?;
    let row: Option<(Option<Uuid>, String)> = sqlx::query_as("SELECT batch_id, batch_no FROM quality_stop_sale_notices WHERE id=$1").bind(id).fetch_optional(&mut *tx).await?;
    if let Some((opt_bid, bno)) = row {
        if let Some(bid) = opt_bid {
            sqlx::query("UPDATE inventory_batches SET status='NORMAL', lock_reason=NULL, updated_at=NOW() WHERE id=$1").bind(bid).execute(&mut *tx).await?;
        } else {
            sqlx::query("UPDATE inventory_batches SET status='NORMAL', lock_reason=NULL, updated_at=NOW() WHERE batch_no=$1").bind(bno).execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "status": "LIFTED", "message": "已解除停售并恢复批次状态" })))
}

// ===== 3. 抽样记录、重点养护确定表、器械追回、年度管理评审 =====
#[derive(Debug, Deserialize)]
pub struct SamplingReq {
    pub batch_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
    pub batch_no: String,
    pub sample_qty: Decimal,
    pub test_items: String,
    pub conclusion: Option<String>,
}

pub async fn list_samplings(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:doubt:manage", "purchase:inspect:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<String>, String, Decimal, String, String, String, NaiveDate)> =
        sqlx::query_as(
            "SELECT s.id, s.sample_no, s.product_id, p.name, s.batch_no, s.sample_qty, s.test_items, s.conclusion, s.sampler_name, s.sample_date
             FROM quality_sampling_records s LEFT JOIN products p ON p.id=s.product_id ORDER BY s.created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, pid, pn, bn, q, ti, con, sn, sd)| json!({
        "id": id, "sample_no": no, "product_id": pid, "product_name": pn, "batch_no": bn,
        "sample_qty": q, "test_items": ti, "conclusion": con, "sampler_name": sn, "sample_date": sd
    })).collect()))
}

pub async fn create_sampling(State(state): State<AppState>, actor: AuthUser, Json(req): Json<SamplingReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:doubt:manage", "purchase:inspect:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "CYJL").await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO quality_sampling_records (id, sample_no, batch_id, product_id, batch_no, sample_qty, test_items, conclusion, sampler_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)")
        .bind(id).bind(&no).bind(req.batch_id).bind(req.product_id).bind(req.batch_no.trim()).bind(req.sample_qty)
        .bind(req.test_items.trim()).bind(req.conclusion.as_deref().unwrap_or("QUALIFIED")).bind(&actor.real_name)
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "sample_no": no, "message": "抽样记录已登记" })))
}

#[derive(Debug, Deserialize)]
pub struct KeyMaintReq {
    pub product_id: Uuid,
    pub basis_reason: String,
    pub cycle_days: Option<i32>,
    pub owner_name: Option<String>,
}

pub async fn list_key_maintenance(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:maintain:manage", "quality:doubt:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, Uuid, Option<String>, Option<String>, String, i32, String, NaiveDate)> =
        sqlx::query_as(
            "SELECT k.id, k.product_id, p.code, p.name, k.basis_reason, k.cycle_days, k.owner_name, k.effective_date
             FROM key_maintenance_catalog k LEFT JOIN products p ON p.id=k.product_id ORDER BY k.created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, pid, pc, pn, br, cd, on, ed)| json!({
        "id": id, "product_id": pid, "product_code": pc, "product_name": pn, "basis_reason": br, "cycle_days": cd, "owner_name": on, "effective_date": ed
    })).collect()))
}

pub async fn upsert_key_maintenance(State(state): State<AppState>, actor: AuthUser, Json(req): Json<KeyMaintReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:maintain:manage", "quality:doubt:manage", "mdm:product:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO key_maintenance_catalog (id, product_id, basis_reason, cycle_days, owner_name, effective_date)
           VALUES ($1,$2,$3,$4,$5,CURRENT_DATE)
           ON CONFLICT (product_id) DO UPDATE SET basis_reason=EXCLUDED.basis_reason, cycle_days=EXCLUDED.cycle_days, owner_name=EXCLUDED.owner_name"#,
    )
    .bind(id).bind(req.product_id).bind(req.basis_reason.trim()).bind(req.cycle_days.unwrap_or(30)).bind(req.owner_name.as_deref().unwrap_or(&actor.real_name))
    .execute(&mut *tx).await?;
    // 同步置位 products.is_key_maintenance = TRUE
    sqlx::query("UPDATE products SET is_key_maintenance=TRUE WHERE id=$1").bind(req.product_id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "SET_KEY_MAINTENANCE", "product", Some(req.product_id.to_string()), None, Some(json!({ "basis_reason": req.basis_reason.trim() }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "已纳入重点养护品种目录并同步商品标记" })))
}

#[derive(Debug, Deserialize)]
pub struct RecoveryReq {
    pub product_id: Option<Uuid>,
    pub batch_no: String,
    pub customer_id: Option<Uuid>,
    pub recovery_qty: Decimal,
    pub reason: String,
    pub disposition: Option<String>,
}

pub async fn list_device_recoveries(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["quality:recall:manage", "quality:doubt:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<String>, String, Option<Uuid>, Option<String>, Decimal, String, Option<String>, String, String)> =
        sqlx::query_as(
            "SELECT d.id, d.recovery_no, d.product_id, p.name, d.batch_no, d.customer_id, c.name, d.recovery_qty, d.reason, d.disposition, d.status, d.operator_name
             FROM device_recoveries d LEFT JOIN products p ON p.id=d.product_id LEFT JOIN customers c ON c.id=d.customer_id ORDER BY d.created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, pid, pn, bn, cid, cn, q, rea, disp, st, op)| json!({
        "id": id, "recovery_no": no, "product_id": pid, "product_name": pn, "batch_no": bn,
        "customer_id": cid, "customer_name": cn, "recovery_qty": q, "reason": rea, "disposition": disp, "status": st, "operator_name": op
    })).collect()))
}

pub async fn create_device_recovery(State(state): State<AppState>, actor: AuthUser, Json(req): Json<RecoveryReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["quality:recall:manage", "quality:doubt:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "QXZH").await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO device_recoveries (id, recovery_no, product_id, batch_no, customer_id, recovery_qty, reason, disposition, operator_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)")
        .bind(id).bind(&no).bind(req.product_id).bind(req.batch_no.trim()).bind(req.customer_id).bind(req.recovery_qty)
        .bind(req.reason.trim()).bind(req.disposition.as_deref()).bind(&actor.real_name)
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "recovery_no": no, "message": "器械追回记录已建立" })))
}

#[derive(Debug, Deserialize)]
pub struct AnnualReviewReq {
    pub review_year: i32,
    pub topic: String,
    pub input_summary: String,
    pub action_items: Option<String>,
    pub conclusion: Option<String>,
}

pub async fn list_annual_reviews(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["gsp_system:audit:manage", "gsp_system:doc:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, i32, String, String, Option<String>, Option<String>, String, String)> =
        sqlx::query_as("SELECT id, review_no, review_year, topic, input_summary, action_items, conclusion, approver_name, status FROM annual_quality_reviews ORDER BY review_year DESC, created_at DESC")
            .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, yr, tp, isum, ai, con, ap, st)| json!({
        "id": id, "review_no": no, "review_year": yr, "topic": tp, "input_summary": isum, "action_items": ai, "conclusion": con, "approver_name": ap, "status": st
    })).collect()))
}

pub async fn create_annual_review(State(state): State<AppState>, actor: AuthUser, Json(req): Json<AnnualReviewReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["gsp_system:audit:manage", "gsp_system:doc:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "AQR").await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO annual_quality_reviews (id, review_no, review_year, topic, input_summary, action_items, conclusion, approver_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(id).bind(&no).bind(req.review_year).bind(req.topic.trim()).bind(req.input_summary.trim())
        .bind(req.action_items.as_deref()).bind(req.conclusion.as_deref()).bind(&actor.real_name)
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "review_no": no, "message": "年度内审与管理评审报告已归档" })))
}
