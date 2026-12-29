use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{Local, NaiveDate};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::services::workflow::submit_workflow_tx;
use crate::state::AppState;

// ===== 1. 体系文件 (QR-001~005) =====

#[derive(Debug, Deserialize)]
pub struct QmsDocReq {
    pub doc_no: String,
    pub doc_name: String,
    pub category: Option<String>,
    pub version: Option<String>,
    pub is_external: Option<bool>,
    pub status: Option<String>,
    pub drafter_name: Option<String>,
    pub reviewer_name: Option<String>,
    pub approver_name: Option<String>,
    pub effective_date: Option<NaiveDate>,
    pub owner_dept: Option<String>,
    pub controlled_copies: Option<i32>,
    pub issue_date: Option<NaiveDate>,
    pub remark: Option<String>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct QmsDocDbRow {
    id: Uuid,
    doc_no: String,
    doc_name: String,
    category: String,
    version: String,
    is_external: bool,
    status: String,
    drafter_name: Option<String>,
    reviewer_name: Option<String>,
    approver_name: Option<String>,
    effective_date: Option<NaiveDate>,
    owner_dept: Option<String>,
    controlled_copies: i32,
    issue_date: NaiveDate,
    remark: Option<String>,
    distribution_count: i64,
}

pub async fn list_qms_docs(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["gsp_system:doc:manage", "dashboard:view"])?;
    let rows: Vec<QmsDocDbRow> = sqlx::query_as(
        r#"SELECT d.id, d.doc_no, d.doc_name, d.category, d.version, d.is_external, d.status,
                  d.drafter_name, d.reviewer_name, d.approver_name, d.effective_date,
                  d.owner_dept, d.controlled_copies, d.issue_date, d.remark,
                  (SELECT COUNT(*) FROM qms_document_distributions dist WHERE dist.document_id = d.id) AS distribution_count
           FROM qms_documents d ORDER BY d.doc_no"#,
    )
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

pub async fn create_qms_doc(State(state): State<AppState>, actor: AuthUser, Json(req): Json<QmsDocReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:doc:manage")?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO qms_documents
            (id, doc_no, doc_name, category, version, is_external, status,
             drafter_name, reviewer_name, approver_name, effective_date, owner_dept,
             controlled_copies, issue_date, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,COALESCE($14,CURRENT_DATE),$15)"#,
    )
    .bind(id).bind(req.doc_no.trim()).bind(req.doc_name.trim())
    .bind(req.category.as_deref().unwrap_or("SOP")).bind(req.version.as_deref().unwrap_or("A/0"))
    .bind(req.is_external.unwrap_or(false)).bind(req.status.as_deref().unwrap_or("ACTIVE"))
    .bind(req.drafter_name.as_deref()).bind(req.reviewer_name.as_deref())
    .bind(req.approver_name.as_deref()).bind(req.effective_date)
    .bind(req.owner_dept.as_deref()).bind(req.controlled_copies.unwrap_or(1))
    .bind(req.issue_date).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "qms_document", Some(id.to_string()), None, Some(json!({ "doc_no": req.doc_no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "体系文件已登记" })))
}

pub async fn update_qms_doc(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<QmsDocReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:doc:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"UPDATE qms_documents
           SET doc_no=$1, doc_name=$2, category=$3, version=$4, is_external=$5, status=$6,
               drafter_name=$7, reviewer_name=$8, approver_name=$9, effective_date=$10,
               owner_dept=$11, controlled_copies=COALESCE($12,controlled_copies),
               issue_date=COALESCE($13,issue_date), remark=$14
           WHERE id=$15"#,
    )
    .bind(req.doc_no.trim()).bind(req.doc_name.trim())
    .bind(req.category.as_deref().unwrap_or("SOP")).bind(req.version.as_deref().unwrap_or("A/0"))
    .bind(req.is_external.unwrap_or(false)).bind(req.status.as_deref().unwrap_or("ACTIVE"))
    .bind(req.drafter_name.as_deref()).bind(req.reviewer_name.as_deref())
    .bind(req.approver_name.as_deref()).bind(req.effective_date)
    .bind(req.owner_dept.as_deref()).bind(req.controlled_copies)
    .bind(req.issue_date).bind(req.remark.as_deref()).bind(id)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "qms_document", Some(id.to_string()), None, Some(json!({ "doc_no": req.doc_no, "version": req.version }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "体系文件已更新" })))
}

pub async fn delete_qms_doc(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:doc:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("DELETE FROM qms_documents WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DELETE", "qms_document", Some(id.to_string()), None, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "体系文件已删除" })))
}

// 1.1 文件发放/回收/销毁记录 (QR-003)
#[derive(Debug, Deserialize)]
pub struct DistReq {
    pub action_type: String, // ISSUE | RECALL | DESTROY
    pub recipient_dept: Option<String>,
    pub recipient_name: String,
    pub copy_no: Option<String>,
    pub qty: Option<i32>,
    pub action_date: Option<NaiveDate>,
    pub remark: Option<String>,
}

pub async fn list_doc_distributions(State(state): State<AppState>, actor: AuthUser, Path(doc_id): Path<Uuid>) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["gsp_system:doc:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, Uuid, String, Option<String>, String, Option<String>, i32, NaiveDate, String, Option<String>)> =
        sqlx::query_as(
            "SELECT id, document_id, action_type, recipient_dept, recipient_name, copy_no, qty, action_date, operator_name, remark
             FROM qms_document_distributions WHERE document_id = $1 ORDER BY action_date DESC, created_at DESC",
        )
        .bind(doc_id)
        .fetch_all(actor.pool(&state))
        .await?;
    Ok(Json(rows.into_iter().map(|(id, did, at, rd, rn, cn, q, dt, op, rem)| json!({
        "id": id, "document_id": did, "action_type": at, "recipient_dept": rd, "recipient_name": rn,
        "copy_no": cn, "qty": q, "action_date": dt, "operator_name": op, "remark": rem
    })).collect()))
}

pub async fn create_doc_distribution(State(state): State<AppState>, actor: AuthUser, Path(doc_id): Path<Uuid>, Json(req): Json<DistReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:doc:manage")?;
    if !matches!(req.action_type.as_str(), "ISSUE" | "RECALL" | "DESTROY") {
        return Err(ApiError::BadRequest("action_type 仅允许 ISSUE / RECALL / DESTROY".to_string()));
    }
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "INSERT INTO qms_document_distributions (id, document_id, action_type, recipient_dept, recipient_name, copy_no, qty, action_date, operator_name, remark)
         VALUES ($1,$2,$3,$4,$5,$6,$7,COALESCE($8,CURRENT_DATE),$9,$10)",
    )
    .bind(id).bind(doc_id).bind(&req.action_type).bind(req.recipient_dept.as_deref())
    .bind(req.recipient_name.trim()).bind(req.copy_no.as_deref()).bind(req.qty.unwrap_or(1))
    .bind(req.action_date).bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DOC_DIST", "qms_document", Some(doc_id.to_string()), None, Some(json!({ "action_type": req.action_type, "recipient": req.recipient_name }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "文件发放/回收/销毁记录已保存（QR-003）" })))
}

// 1.2 文件编制/更改/作废申请 (QR-004 / QR-005，走 QMS_DOC_CHANGE 审批流)
#[derive(Debug, Deserialize)]
pub struct DocChangeReq {
    pub document_id: Option<Uuid>,
    pub doc_no: String,
    pub doc_name: String,
    pub change_type: String, // CREATE | REVISE | OBSOLETE | DESTROY
    pub old_version: Option<String>,
    pub new_version: Option<String>,
    pub reason: String,
    pub change_content: String,
}

pub async fn list_qms_doc_changes(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["gsp_system:doc:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Option<Uuid>, String, String, String, Option<String>, Option<String>, String, String, String, Option<Uuid>, String)> =
        sqlx::query_as(
            "SELECT id, request_no, document_id, doc_no, doc_name, change_type, old_version, new_version, reason, change_content, status, workflow_instance_id, applicant_name
             FROM qms_document_change_requests ORDER BY created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, did, dno, dname, ct, ov, nv, r, cc, st, wfid, app)| json!({
        "id": id, "request_no": no, "document_id": did, "doc_no": dno, "doc_name": dname, "change_type": ct,
        "old_version": ov, "new_version": nv, "reason": r, "change_content": cc, "status": st,
        "workflow_instance_id": wfid, "applicant_name": app
    })).collect()))
}

pub async fn create_qms_doc_change(State(state): State<AppState>, actor: AuthUser, Json(req): Json<DocChangeReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:doc:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "WJBG").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "INSERT INTO qms_document_change_requests (id, request_no, document_id, doc_no, doc_name, change_type, old_version, new_version, reason, change_content, status, applicant_name)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,'DRAFT',$11)",
    )
    .bind(id).bind(&no).bind(req.document_id).bind(req.doc_no.trim()).bind(req.doc_name.trim())
    .bind(&req.change_type).bind(req.old_version.as_deref()).bind(req.new_version.as_deref())
    .bind(req.reason.trim()).bind(req.change_content.trim()).bind(&actor.real_name)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "qms_doc_change", Some(id.to_string()), None, Some(json!({ "request_no": no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "request_no": no, "message": "文件更改申请草稿已创建（QR-004）" })))
}

pub async fn submit_qms_doc_change(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:doc:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String, String)> = sqlx::query_as("SELECT request_no, doc_no, status FROM qms_document_change_requests WHERE id = $1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (no, doc_no, status) = row.ok_or_else(|| ApiError::NotFound("文件更改申请单不存在".to_string()))?;
    if !matches!(status.as_str(), "DRAFT" | "RETURNED" | "REJECTED") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不允许提交审批", status)));
    }
    let wf = submit_workflow_tx(&mut tx, &actor, "QMS_DOC_CHANGE", id, &no, &format!("文件更改申请 {} ({})", no, doc_no)).await?;
    sqlx::query("UPDATE qms_document_change_requests SET status=$1, workflow_instance_id=$2, updated_at=NOW() WHERE id=$3")
        .bind(&wf.status).bind(wf.instance_id).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "status": wf.status, "auto_passed": wf.auto_passed, "message": wf.message })))
}

// ===== 2. 员工健康档案 (QR-024) =====
#[derive(Debug, Deserialize)]
pub struct HealthReq {
    pub user_id: Uuid,
    pub position_name: Option<String>,
    pub check_items: Option<String>,
    pub health_cert_no: Option<String>,
    pub issue_date: Option<NaiveDate>,
    pub transfer_record: Option<String>,
    pub check_date: NaiveDate,
    pub hospital: String,
    pub result: Option<String>,
    pub next_date: Option<NaiveDate>,
    pub remark: Option<String>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct HealthDbRow {
    id: Uuid,
    user_id: Uuid,
    real_name: String,
    position_name: Option<String>,
    check_items: String,
    health_cert_no: Option<String>,
    issue_date: Option<NaiveDate>,
    transfer_record: Option<String>,
    check_date: NaiveDate,
    hospital: String,
    result: String,
    next_date: Option<NaiveDate>,
    remark: Option<String>,
}

pub async fn list_health_records(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["gsp_system:health:manage", "dashboard:view"])?;
    let today = Local::now().date_naive();
    let rows: Vec<HealthDbRow> = sqlx::query_as(
        r#"SELECT h.id, h.user_id, u.real_name, h.position_name, h.check_items,
                  h.health_cert_no, h.issue_date, h.transfer_record,
                  h.check_date, h.hospital, h.result, h.next_date, h.remark
           FROM employee_health_records h JOIN users u ON u.id = h.user_id
           ORDER BY h.check_date DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| {
        let days_left = r.next_date.map(|d| (d - today).num_days());
        let mut v = serde_json::to_value(&r).unwrap_or_else(|_| json!({}));
        if let Some(obj) = v.as_object_mut() {
            obj.insert("days_until_due".to_string(), json!(days_left));
            obj.insert("is_expiring".to_string(), json!(days_left.map(|d| d <= 30).unwrap_or(false)));
        }
        v
    }).collect()))
}

pub async fn create_health_record(State(state): State<AppState>, actor: AuthUser, Json(req): Json<HealthReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:health:manage")?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO employee_health_records
            (id, user_id, position_name, check_items, health_cert_no, issue_date, transfer_record,
             check_date, hospital, result, next_date, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)"#,
    )
    .bind(id).bind(req.user_id).bind(req.position_name.as_deref())
    .bind(req.check_items.as_deref().unwrap_or("常规内科、肝功能、胸透、皮肤病及传染病筛查"))
    .bind(req.health_cert_no.as_deref()).bind(req.issue_date).bind(req.transfer_record.as_deref())
    .bind(req.check_date).bind(req.hospital.trim())
    .bind(req.result.as_deref().unwrap_or("QUALIFIED")).bind(req.next_date).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "health_record", Some(id.to_string()), None, Some(json!({ "user_id": req.user_id }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "员工健康档案已登记（QR-024）" })))
}

pub async fn update_health_record(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<HealthReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:health:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"UPDATE employee_health_records
           SET user_id=$1, position_name=$2, check_items=COALESCE($3,check_items),
               health_cert_no=$4, issue_date=$5, transfer_record=$6,
               check_date=$7, hospital=$8, result=$9, next_date=$10, remark=$11
           WHERE id=$12"#,
    )
    .bind(req.user_id).bind(req.position_name.as_deref()).bind(req.check_items.as_deref())
    .bind(req.health_cert_no.as_deref()).bind(req.issue_date).bind(req.transfer_record.as_deref())
    .bind(req.check_date).bind(req.hospital.trim())
    .bind(req.result.as_deref().unwrap_or("QUALIFIED")).bind(req.next_date).bind(req.remark.as_deref()).bind(id)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "health_record", Some(id.to_string()), None, Some(json!({ "user_id": req.user_id }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "员工健康档案已更新" })))
}

pub async fn delete_health_record(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:health:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("DELETE FROM employee_health_records WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DELETE", "health_record", Some(id.to_string()), None, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "员工健康档案已删除" })))
}

// ===== 3. 培训计划/申请/记录 (QR-025/026/027) =====
#[derive(Debug, Deserialize)]
pub struct TrainingQuery {
    pub record_type: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TrainingReq {
    pub record_type: Option<String>, // PLAN | REQUEST | RECORD
    pub plan_year: Option<i32>,
    pub department_name: Option<String>,
    pub location: Option<String>,
    pub content: Option<String>,
    pub status: Option<String>,
    pub title: String,
    pub train_date: Option<NaiveDate>,
    pub trainer: String,
    pub attendees: String,
    pub hours: Option<Decimal>,
    pub exam_result: Option<String>,
}

pub async fn list_trainings(State(state): State<AppState>, actor: AuthUser, Query(q): Query<TrainingQuery>) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["gsp_system:training:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, NaiveDate, String, String, Decimal, String, String, i32, Option<String>, Option<String>, Option<String>, String)> =
        sqlx::query_as(
            "SELECT id, plan_no, title, train_date, trainer, attendees, hours, exam_result, record_type, plan_year, department_name, location, content, status
             FROM training_records WHERE ($1::TEXT IS NULL OR record_type = $1) ORDER BY train_date DESC, created_at DESC",
        )
        .bind(q.record_type.as_deref().filter(|s| !s.is_empty()))
        .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, t, dt, tr, att, h, er, rt, py, dept, loc, cont, st)| json!({
        "id": id, "plan_no": no, "title": t, "train_date": dt, "trainer": tr, "attendees": att,
        "hours": h, "exam_result": er, "record_type": rt, "plan_year": py,
        "department_name": dept, "location": loc, "content": cont, "status": st
    })).collect()))
}

pub async fn create_training(State(state): State<AppState>, actor: AuthUser, Json(req): Json<TrainingReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:training:manage")?;
    let rtype = req.record_type.as_deref().unwrap_or("RECORD");
    let prefix = match rtype { "PLAN" => "PXJH", "REQUEST" => "PXSQ", _ => "PX" };
    let no = state.redis.next_doc_no(actor.account_set, prefix).await?;
    let id = Uuid::new_v4();
    let default_status = match rtype { "PLAN" => "PLANNED", "REQUEST" => "PENDING", _ => "COMPLETED" };
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "INSERT INTO training_records (id, plan_no, title, train_date, trainer, attendees, hours, exam_result, record_type, plan_year, department_name, location, content, status)
         VALUES ($1,$2,$3,COALESCE($4, CURRENT_DATE),$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)",
    )
    .bind(id).bind(&no).bind(req.title.trim()).bind(req.train_date).bind(req.trainer.trim()).bind(req.attendees.trim())
    .bind(req.hours.unwrap_or(Decimal::from(2))).bind(req.exam_result.as_deref().unwrap_or("全员考核合格"))
    .bind(rtype).bind(req.plan_year.unwrap_or(2026)).bind(req.department_name.as_deref())
    .bind(req.location.as_deref()).bind(req.content.as_deref()).bind(req.status.as_deref().unwrap_or(default_status))
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "training_record", Some(id.to_string()), None, Some(json!({ "plan_no": no, "record_type": rtype }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "plan_no": no, "message": "培训记录已保存" })))
}

pub async fn update_training(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<TrainingReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:training:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "UPDATE training_records SET title=$1, train_date=COALESCE($2,train_date), trainer=$3, attendees=$4, hours=$5, exam_result=$6,
         record_type=COALESCE($7,record_type), plan_year=COALESCE($8,plan_year), department_name=$9, location=$10, content=$11, status=COALESCE($12,status) WHERE id=$13",
    )
    .bind(req.title.trim()).bind(req.train_date).bind(req.trainer.trim()).bind(req.attendees.trim())
    .bind(req.hours.unwrap_or(Decimal::from(2))).bind(req.exam_result.as_deref().unwrap_or("全员考核合格"))
    .bind(req.record_type.as_deref()).bind(req.plan_year).bind(req.department_name.as_deref())
    .bind(req.location.as_deref()).bind(req.content.as_deref()).bind(req.status.as_deref()).bind(id)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "training_record", Some(id.to_string()), None, Some(json!({ "title": req.title }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "培训记录已更新" })))
}

pub async fn delete_training(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:training:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("DELETE FROM training_records WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DELETE", "training_record", Some(id.to_string()), None, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "培训记录已删除" })))
}

// ===== 4. 设施设备与校准/维保/报废 (QR-021/022/023/041) =====
#[derive(Debug, Deserialize)]
pub struct EquipmentReq {
    pub eq_no: String,
    pub name: String,
    pub eq_category: Option<String>,
    pub serial_no: Option<String>,
    pub manufacturer: Option<String>,
    pub purchase_date: Option<NaiveDate>,
    pub enable_date: Option<NaiveDate>,
    pub original_value: Option<Decimal>,
    pub cal_cycle_months: Option<i32>,
    pub is_mandatory_cal: Option<bool>,
    pub custodian_name: Option<String>,
    pub model: Option<String>,
    pub location: Option<String>,
    pub last_cal_date: Option<NaiveDate>,
    pub next_cal_date: Option<NaiveDate>,
    pub status: Option<String>,
    pub remark: Option<String>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct EquipmentDbRow {
    id: Uuid,
    eq_no: String,
    name: String,
    eq_category: String,
    serial_no: Option<String>,
    manufacturer: Option<String>,
    purchase_date: Option<NaiveDate>,
    enable_date: Option<NaiveDate>,
    original_value: Decimal,
    cal_cycle_months: i32,
    is_mandatory_cal: bool,
    custodian_name: Option<String>,
    model: Option<String>,
    location: Option<String>,
    last_cal_date: Option<NaiveDate>,
    next_cal_date: Option<NaiveDate>,
    status: String,
    remark: Option<String>,
    calibration_count: i64,
    maintenance_count: i64,
}

pub async fn list_equipment(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["gsp_system:equipment:manage", "dashboard:view"])?;
    let rows: Vec<EquipmentDbRow> = sqlx::query_as(
        r#"SELECT e.id, e.eq_no, e.name, e.eq_category, e.serial_no, e.manufacturer,
                  e.purchase_date, e.enable_date, e.original_value, e.cal_cycle_months,
                  e.is_mandatory_cal, e.custodian_name, e.model, e.location,
                  e.last_cal_date, e.next_cal_date, e.status, e.remark,
                  (SELECT COUNT(*) FROM equipment_calibrations c WHERE c.equipment_id = e.id) AS calibration_count,
                  (SELECT COUNT(*) FROM equipment_maintenances m WHERE m.equipment_id = e.id) AS maintenance_count
           FROM equipment e ORDER BY e.eq_no"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

pub async fn create_equipment(State(state): State<AppState>, actor: AuthUser, Json(req): Json<EquipmentReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:equipment:manage")?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO equipment
            (id, eq_no, name, eq_category, serial_no, manufacturer, purchase_date, enable_date,
             original_value, cal_cycle_months, is_mandatory_cal, custodian_name,
             model, location, last_cal_date, next_cal_date, status, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)"#,
    )
    .bind(id).bind(req.eq_no.trim()).bind(req.name.trim())
    .bind(req.eq_category.as_deref().unwrap_or("计量器具"))
    .bind(req.serial_no.as_deref()).bind(req.manufacturer.as_deref())
    .bind(req.purchase_date).bind(req.enable_date)
    .bind(req.original_value.unwrap_or(Decimal::ZERO))
    .bind(req.cal_cycle_months.unwrap_or(12))
    .bind(req.is_mandatory_cal.unwrap_or(true))
    .bind(req.custodian_name.as_deref())
    .bind(req.model.as_deref()).bind(req.location.as_deref())
    .bind(req.last_cal_date).bind(req.next_cal_date)
    .bind(req.status.as_deref().unwrap_or("ACTIVE")).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "equipment", Some(id.to_string()), None, Some(json!({ "eq_no": req.eq_no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "设施设备台账已登记（QR-021）" })))
}

pub async fn update_equipment(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<EquipmentReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:equipment:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"UPDATE equipment
           SET eq_no=$1, name=$2, eq_category=COALESCE($3,eq_category), serial_no=$4,
               manufacturer=$5, purchase_date=$6, enable_date=$7,
               original_value=COALESCE($8,original_value), cal_cycle_months=COALESCE($9,cal_cycle_months),
               is_mandatory_cal=COALESCE($10,is_mandatory_cal), custodian_name=$11,
               model=$12, location=$13, last_cal_date=$14, next_cal_date=$15,
               status=COALESCE($16,status), remark=$17
           WHERE id=$18"#,
    )
    .bind(req.eq_no.trim()).bind(req.name.trim()).bind(req.eq_category.as_deref())
    .bind(req.serial_no.as_deref()).bind(req.manufacturer.as_deref())
    .bind(req.purchase_date).bind(req.enable_date).bind(req.original_value)
    .bind(req.cal_cycle_months).bind(req.is_mandatory_cal).bind(req.custodian_name.as_deref())
    .bind(req.model.as_deref()).bind(req.location.as_deref())
    .bind(req.last_cal_date).bind(req.next_cal_date).bind(req.status.as_deref()).bind(req.remark.as_deref()).bind(id)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "equipment", Some(id.to_string()), None, Some(json!({ "eq_no": req.eq_no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "设施设备台账已更新" })))
}

pub async fn delete_equipment(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:equipment:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("DELETE FROM equipment WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DELETE", "equipment", Some(id.to_string()), None, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "设施设备已删除" })))
}

#[derive(Debug, Deserialize)]
pub struct CalibrationReq {
    pub plan_date: NaiveDate,
    pub actual_date: Option<NaiveDate>,
    pub cal_org: Option<String>,
    pub cert_no: Option<String>,
    pub result: Option<String>, // PLANNED | PASS | FAIL
    pub next_due_date: Option<NaiveDate>,
    pub remark: Option<String>,
}

pub async fn list_calibrations(State(state): State<AppState>, actor: AuthUser, Path(eq_id): Path<Uuid>) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["gsp_system:equipment:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, NaiveDate, Option<NaiveDate>, Option<String>, Option<String>, String, Option<NaiveDate>, String, Option<String>)> =
        sqlx::query_as("SELECT id, plan_date, actual_date, cal_org, cert_no, result, next_due_date, operator_name, remark FROM equipment_calibrations WHERE equipment_id=$1 ORDER BY plan_date DESC")
            .bind(eq_id).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, pd, ad, org, cn, res, nd, op, rem)| json!({
        "id": id, "plan_date": pd, "actual_date": ad, "cal_org": org, "cert_no": cn,
        "result": res, "next_due_date": nd, "operator_name": op, "remark": rem
    })).collect()))
}

pub async fn create_calibration(State(state): State<AppState>, actor: AuthUser, Path(eq_id): Path<Uuid>, Json(req): Json<CalibrationReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:equipment:manage")?;
    let id = Uuid::new_v4();
    let res = req.result.as_deref().unwrap_or("PLANNED");
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "INSERT INTO equipment_calibrations (id, equipment_id, plan_date, actual_date, cal_org, cert_no, result, next_due_date, operator_name, remark)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
    )
    .bind(id).bind(eq_id).bind(req.plan_date).bind(req.actual_date).bind(req.cal_org.as_deref())
    .bind(req.cert_no.as_deref()).bind(res).bind(req.next_due_date).bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    // 自动回写设备上次/下次校准日期
    if req.actual_date.is_some() || req.next_due_date.is_some() {
        sqlx::query("UPDATE equipment SET last_cal_date=COALESCE($1,last_cal_date), next_cal_date=COALESCE($2,next_cal_date) WHERE id=$3")
            .bind(req.actual_date).bind(req.next_due_date).bind(eq_id).execute(&mut *tx).await?;
    }
    record_user_audit_tx(&mut tx, &actor, "CALIBRATION", "equipment", Some(eq_id.to_string()), None, Some(json!({ "cert_no": req.cert_no, "result": res }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "校准计划/记录已保存并同步设备校准日期（QR-022）" })))
}

#[derive(Debug, Deserialize)]
pub struct MaintainReq {
    pub maintain_date: Option<NaiveDate>,
    pub maintain_type: Option<String>, // ROUTINE | REPAIR | CLEANING | CHECK
    pub content: String,
    pub result: Option<String>,
    pub remark: Option<String>,
}

pub async fn list_maintenances(State(state): State<AppState>, actor: AuthUser, Path(eq_id): Path<Uuid>) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["gsp_system:equipment:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, NaiveDate, String, String, String, String, Option<String>)> =
        sqlx::query_as("SELECT id, maintain_date, maintain_type, content, result, operator_name, remark FROM equipment_maintenances WHERE equipment_id=$1 ORDER BY maintain_date DESC")
            .bind(eq_id).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, dt, mt, cont, res, op, rem)| json!({
        "id": id, "maintain_date": dt, "maintain_type": mt, "content": cont, "result": res, "operator_name": op, "remark": rem
    })).collect()))
}

pub async fn create_maintenance(State(state): State<AppState>, actor: AuthUser, Path(eq_id): Path<Uuid>, Json(req): Json<MaintainReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:equipment:manage")?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "INSERT INTO equipment_maintenances (id, equipment_id, maintain_date, maintain_type, content, result, operator_name, remark)
         VALUES ($1,$2,COALESCE($3,CURRENT_DATE),$4,$5,$6,$7,$8)",
    )
    .bind(id).bind(eq_id).bind(req.maintain_date).bind(req.maintain_type.as_deref().unwrap_or("ROUTINE"))
    .bind(req.content.trim()).bind(req.result.as_deref().unwrap_or("正常")).bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "MAINTENANCE", "equipment", Some(eq_id.to_string()), None, Some(json!({ "content": req.content }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "设施设备维护保养记录已保存（QR-023）" })))
}

#[derive(Debug, Deserialize)]
pub struct ScrapReq {
    pub scrap_date: Option<NaiveDate>,
    pub reason: String,
    pub residual_value: Option<Decimal>,
    pub approver_name: Option<String>,
}

pub async fn scrap_equipment(State(state): State<AppState>, actor: AuthUser, Path(eq_id): Path<Uuid>, Json(req): Json<ScrapReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:equipment:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "SBBF").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "INSERT INTO equipment_scraps (id, scrap_no, equipment_id, scrap_date, reason, residual_value, status, applicant_name, approver_name)
         VALUES ($1,$2,$3,COALESCE($4,CURRENT_DATE),$5,$6,'APPROVED',$7,$8)",
    )
    .bind(id).bind(&no).bind(eq_id).bind(req.scrap_date).bind(req.reason.trim())
    .bind(req.residual_value.unwrap_or(Decimal::ZERO)).bind(&actor.real_name).bind(req.approver_name.as_deref().unwrap_or(&actor.real_name))
    .execute(&mut *tx).await?;
    sqlx::query("UPDATE equipment SET status='SCRAPPED' WHERE id=$1").bind(eq_id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "SCRAP", "equipment", Some(eq_id.to_string()), None, Some(json!({ "scrap_no": no, "reason": req.reason }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "scrap_no": no, "message": "设备报废单已生成并更新设备状态为 SCRAPPED（QR-041）" })))
}

// ===== 5. 体系自查与内审 (QR-030/031/032) =====
#[derive(Debug, Deserialize)]
pub struct AuditQuery {
    pub audit_stage: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AuditReq {
    pub audit_stage: Option<String>, // PLANNING | PLAN | RECORD
    pub audit_year: Option<i32>,
    pub audit_date: Option<NaiveDate>,
    pub dept_scope: Option<String>,
    pub clause_ref: Option<String>,
    pub scope: String,
    pub findings: String,
    pub capa_plan: Option<String>,
    pub capa_due_date: Option<NaiveDate>,
    pub verify_result: Option<String>,
    pub capa_status: Option<String>,
}

pub async fn list_internal_audits(State(state): State<AppState>, actor: AuthUser, Query(q): Query<AuditQuery>) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["gsp_system:audit:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, NaiveDate, String, String, String, String, String, i32, Option<String>, Option<String>, Option<String>, Option<NaiveDate>, Option<String>)> =
        sqlx::query_as(
            "SELECT id, audit_no, audit_date, scope, findings, capa_status, auditor_name, audit_stage, audit_year, dept_scope, clause_ref, capa_plan, capa_due_date, verify_result
             FROM internal_audits WHERE ($1::TEXT IS NULL OR audit_stage = $1) ORDER BY audit_date DESC, created_at DESC",
        )
        .bind(q.audit_stage.as_deref().filter(|s| !s.is_empty()))
        .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, dt, sc, f, cs, an, stg, yr, ds, cr, cp, cd, vr)| json!({
        "id": id, "audit_no": no, "audit_date": dt, "scope": sc, "findings": f, "capa_status": cs,
        "auditor_name": an, "audit_stage": stg, "audit_year": yr, "dept_scope": ds,
        "clause_ref": cr, "capa_plan": cp, "capa_due_date": cd, "verify_result": vr
    })).collect()))
}

pub async fn create_internal_audit(State(state): State<AppState>, actor: AuthUser, Json(req): Json<AuditReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:audit:manage")?;
    let stage = req.audit_stage.as_deref().unwrap_or("RECORD");
    let prefix = match stage { "PLANNING" => "NSCH", "PLAN" => "NSJH", _ => "NS" };
    let no = state.redis.next_doc_no(actor.account_set, prefix).await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "INSERT INTO internal_audits (id, audit_no, audit_date, scope, findings, capa_status, auditor_name, audit_stage, audit_year, dept_scope, clause_ref, capa_plan, capa_due_date, verify_result)
         VALUES ($1,$2,COALESCE($3,CURRENT_DATE),$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)",
    )
    .bind(id).bind(&no).bind(req.audit_date).bind(req.scope.trim()).bind(req.findings.trim())
    .bind(req.capa_status.as_deref().unwrap_or("OPEN")).bind(&actor.real_name)
    .bind(stage).bind(req.audit_year.unwrap_or(2026)).bind(req.dept_scope.as_deref())
    .bind(req.clause_ref.as_deref()).bind(req.capa_plan.as_deref()).bind(req.capa_due_date).bind(req.verify_result.as_deref())
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "internal_audit", Some(id.to_string()), None, Some(json!({ "audit_no": no, "stage": stage }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "audit_no": no, "message": "体系内审自查记录已保存" })))
}

pub async fn update_internal_audit(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<AuditReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:audit:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "UPDATE internal_audits SET audit_date=COALESCE($1,audit_date), scope=$2, findings=$3, capa_status=COALESCE($4,capa_status),
         audit_stage=COALESCE($5,audit_stage), audit_year=COALESCE($6,audit_year), dept_scope=$7, clause_ref=$8,
         capa_plan=$9, capa_due_date=$10, verify_result=$11 WHERE id=$12",
    )
    .bind(req.audit_date).bind(req.scope.trim()).bind(req.findings.trim()).bind(req.capa_status.as_deref())
    .bind(req.audit_stage.as_deref()).bind(req.audit_year).bind(req.dept_scope.as_deref()).bind(req.clause_ref.as_deref())
    .bind(req.capa_plan.as_deref()).bind(req.capa_due_date).bind(req.verify_result.as_deref()).bind(id)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "internal_audit", Some(id.to_string()), None, Some(json!({ "capa_status": req.capa_status }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "体系内审/CAPA 整改记录已更新" })))
}

pub async fn delete_internal_audit(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("gsp_system:audit:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("DELETE FROM internal_audits WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DELETE", "internal_audit", Some(id.to_string()), None, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "体系内审记录已删除" })))
}
