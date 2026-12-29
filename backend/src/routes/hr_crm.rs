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
use crate::state::AppState;

// =============================================================================
// 1. HR 员工完整档案 (WORK_BASE)
// =============================================================================

#[derive(Debug, FromRow, Serialize)]
struct HrProfileRow {
    user_id: Uuid,
    employee_no: String,
    username: String,
    real_name: String,
    dept_name: Option<String>,
    position_name: Option<String>,
    native_place: Option<String>,
    ethnicity: Option<String>,
    marital_status: Option<String>,
    political_status: Option<String>,
    education: Option<String>,
    major: Option<String>,
    school: Option<String>,
    job_title: Option<String>,
    license_cert_no: Option<String>,
    emergency_contact: Option<String>,
    emergency_phone: Option<String>,
    contract_type: Option<String>,
    contract_start: Option<NaiveDate>,
    contract_end: Option<NaiveDate>,
    probation_end_date: Option<NaiveDate>,
    social_security_no: Option<String>,
    housing_fund_no: Option<String>,
    bank_name: Option<String>,
    bank_card_no: Option<String>,
    employment_status: Option<String>,
    remark: Option<String>,
}

pub async fn list_hr_profiles(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["gsp_system:health:manage", "system:user:view", "dashboard:view"])?;
    let rows: Vec<HrProfileRow> = sqlx::query_as(
        r#"SELECT u.id AS user_id, u.employee_no, u.username, u.real_name,
                  d.name AS dept_name, p.name AS position_name,
                  hp.native_place, hp.ethnicity, hp.marital_status, hp.political_status,
                  hp.education, hp.major, hp.school, hp.job_title, hp.license_cert_no,
                  hp.emergency_contact, hp.emergency_phone, hp.contract_type,
                  hp.contract_start, hp.contract_end, hp.probation_end_date,
                  hp.social_security_no, hp.housing_fund_no, hp.bank_name, hp.bank_card_no,
                  hp.employment_status, hp.remark
           FROM users u
           LEFT JOIN departments d ON d.id = u.department_id
           LEFT JOIN positions p ON p.id = u.position_id
           LEFT JOIN hr_employee_profiles hp ON hp.user_id = u.id
           WHERE u.username <> 'admin'
           ORDER BY u.employee_no"#,
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, Deserialize)]
pub struct UpsertHrProfileReq {
    pub user_id: Uuid,
    pub native_place: Option<String>,
    pub ethnicity: Option<String>,
    pub marital_status: Option<String>,
    pub political_status: Option<String>,
    pub education: Option<String>,
    pub major: Option<String>,
    pub school: Option<String>,
    pub job_title: Option<String>,
    pub license_cert_no: Option<String>,
    pub emergency_contact: Option<String>,
    pub emergency_phone: Option<String>,
    pub contract_type: Option<String>,
    pub contract_start: Option<NaiveDate>,
    pub contract_end: Option<NaiveDate>,
    pub probation_end_date: Option<NaiveDate>,
    pub social_security_no: Option<String>,
    pub housing_fund_no: Option<String>,
    pub bank_name: Option<String>,
    pub bank_card_no: Option<String>,
    pub employment_status: Option<String>,
    pub remark: Option<String>,
}

pub async fn upsert_hr_profile(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<UpsertHrProfileReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["system:user:manage", "gsp_system:health:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO hr_employee_profiles
            (id, user_id, native_place, ethnicity, marital_status, political_status, education, major, school,
             job_title, license_cert_no, emergency_contact, emergency_phone, contract_type,
             contract_start, contract_end, probation_end_date, social_security_no, housing_fund_no,
             bank_name, bank_card_no, employment_status, remark, updated_at)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,NOW())
           ON CONFLICT (user_id) DO UPDATE SET
             native_place=EXCLUDED.native_place, ethnicity=EXCLUDED.ethnicity,
             marital_status=EXCLUDED.marital_status, political_status=EXCLUDED.political_status,
             education=EXCLUDED.education, major=EXCLUDED.major, school=EXCLUDED.school,
             job_title=EXCLUDED.job_title, license_cert_no=EXCLUDED.license_cert_no,
             emergency_contact=EXCLUDED.emergency_contact, emergency_phone=EXCLUDED.emergency_phone,
             contract_type=EXCLUDED.contract_type, contract_start=EXCLUDED.contract_start,
             contract_end=EXCLUDED.contract_end, probation_end_date=EXCLUDED.probation_end_date,
             social_security_no=EXCLUDED.social_security_no, housing_fund_no=EXCLUDED.housing_fund_no,
             bank_name=EXCLUDED.bank_name, bank_card_no=EXCLUDED.bank_card_no,
             employment_status=EXCLUDED.employment_status, remark=EXCLUDED.remark, updated_at=NOW()"#,
    )
    .bind(id).bind(req.user_id)
    .bind(req.native_place.as_deref()).bind(req.ethnicity.as_deref())
    .bind(req.marital_status.as_deref()).bind(req.political_status.as_deref())
    .bind(req.education.as_deref()).bind(req.major.as_deref()).bind(req.school.as_deref())
    .bind(req.job_title.as_deref()).bind(req.license_cert_no.as_deref())
    .bind(req.emergency_contact.as_deref()).bind(req.emergency_phone.as_deref())
    .bind(req.contract_type.as_deref().unwrap_or("劳动合同"))
    .bind(req.contract_start).bind(req.contract_end).bind(req.probation_end_date)
    .bind(req.social_security_no.as_deref()).bind(req.housing_fund_no.as_deref())
    .bind(req.bank_name.as_deref()).bind(req.bank_card_no.as_deref())
    .bind(req.employment_status.as_deref().unwrap_or("ACTIVE"))
    .bind(req.remark.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "user_id": req.user_id, "message": "员工完整人事档案已保存" })))
}

// =============================================================================
// 2. 7 类人事履历子表 (FAMILY/EDUCATION/WORK_HISTORY/TRAIN/ASSESS/REWARD_PUNISH/CHANGE)
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct HrRecordQuery {
    pub user_id: Option<Uuid>,
    pub record_category: Option<String>,
}

#[derive(Debug, FromRow, Serialize)]
struct HrRecordRow {
    id: Uuid,
    user_id: Uuid,
    real_name: String,
    record_category: String,
    title: String,
    org_or_relation: Option<String>,
    role_or_result: Option<String>,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
    score_or_amount: Option<Decimal>,
    detail: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_hr_records(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<HrRecordQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["gsp_system:health:manage", "system:user:view", "dashboard:view"])?;
    let rows: Vec<HrRecordRow> = sqlx::query_as(
        r#"SELECT r.id, r.user_id, u.real_name, r.record_category, r.title,
                  r.org_or_relation, r.role_or_result, r.start_date, r.end_date,
                  r.score_or_amount, r.detail, r.created_at
           FROM hr_employee_records r JOIN users u ON u.id = r.user_id
           WHERE ($1::UUID IS NULL OR r.user_id = $1)
             AND ($2::VARCHAR IS NULL OR r.record_category = $2)
           ORDER BY r.created_at DESC"#,
    )
    .bind(q.user_id).bind(q.record_category.as_deref())
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, Deserialize)]
pub struct CreateHrRecordReq {
    pub user_id: Uuid,
    pub record_category: String,
    pub title: String,
    pub org_or_relation: Option<String>,
    pub role_or_result: Option<String>,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub score_or_amount: Option<Decimal>,
    pub detail: Option<String>,
}

pub async fn create_hr_record(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateHrRecordReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["system:user:manage", "gsp_system:health:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO hr_employee_records
            (id, user_id, record_category, title, org_or_relation, role_or_result, start_date, end_date, score_or_amount, detail)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)"#,
    )
    .bind(id).bind(req.user_id).bind(&req.record_category).bind(&req.title)
    .bind(req.org_or_relation.as_deref()).bind(req.role_or_result.as_deref())
    .bind(req.start_date).bind(req.end_date).bind(req.score_or_amount).bind(req.detail.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "履历记录已新增" })))
}

pub async fn delete_hr_record(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["system:user:manage", "gsp_system:health:manage"])?;
    sqlx::query("DELETE FROM hr_employee_records WHERE id=$1").bind(id).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "已删除" })))
}

// =============================================================================
// 3. 考勤打卡与月度考勤统计汇总 (WORK_LCQK / TimeCard)
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct AttendanceQuery {
    pub month: Option<String>, // YYYY-MM
    pub user_id: Option<Uuid>,
}

#[derive(Debug, FromRow, Serialize)]
struct AttendanceRow {
    id: Uuid,
    user_id: Uuid,
    real_name: String,
    work_date: NaiveDate,
    shift_name: String,
    clock_in: Option<String>,
    clock_out: Option<String>,
    late_minutes: i32,
    early_leave_mins: i32,
    leave_type: Option<String>,
    leave_hours: Decimal,
    overtime_hours: Decimal,
    attendance_status: String,
    approver_name: Option<String>,
    remark: Option<String>,
}

pub async fn list_attendance(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<AttendanceQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["gsp_system:health:manage", "system:user:view", "dashboard:view"])?;
    let rows: Vec<AttendanceRow> = sqlx::query_as(
        r#"SELECT a.id, a.user_id, u.real_name, a.work_date, a.shift_name, a.clock_in, a.clock_out,
                  a.late_minutes, a.early_leave_mins, a.leave_type, a.leave_hours, a.overtime_hours,
                  a.attendance_status, a.approver_name, a.remark
           FROM hr_attendance_logs a JOIN users u ON u.id = a.user_id
           WHERE ($1::UUID IS NULL OR a.user_id = $1)
             AND ($2::VARCHAR IS NULL OR TO_CHAR(a.work_date, 'YYYY-MM') = $2)
           ORDER BY a.work_date DESC, u.employee_no"#,
    )
    .bind(q.user_id).bind(q.month.as_deref())
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, Deserialize)]
pub struct CreateAttendanceReq {
    pub user_id: Uuid,
    pub work_date: NaiveDate,
    pub shift_name: Option<String>,
    pub clock_in: Option<String>,
    pub clock_out: Option<String>,
    pub late_minutes: Option<i32>,
    pub early_leave_mins: Option<i32>,
    pub leave_type: Option<String>,
    pub leave_hours: Option<Decimal>,
    pub overtime_hours: Option<Decimal>,
    pub attendance_status: Option<String>,
    pub approver_name: Option<String>,
    pub remark: Option<String>,
}

pub async fn upsert_attendance(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateAttendanceReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["system:user:manage", "gsp_system:health:manage"])?;
    let id = Uuid::new_v4();
    let row_id: (Uuid,) = sqlx::query_as(
        r#"INSERT INTO hr_attendance_logs
            (id, user_id, work_date, shift_name, clock_in, clock_out, late_minutes, early_leave_mins,
             leave_type, leave_hours, overtime_hours, attendance_status, approver_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
           ON CONFLICT (user_id, work_date) DO UPDATE SET
             shift_name=EXCLUDED.shift_name, clock_in=EXCLUDED.clock_in, clock_out=EXCLUDED.clock_out,
             late_minutes=EXCLUDED.late_minutes, early_leave_mins=EXCLUDED.early_leave_mins,
             leave_type=EXCLUDED.leave_type, leave_hours=EXCLUDED.leave_hours,
             overtime_hours=EXCLUDED.overtime_hours, attendance_status=EXCLUDED.attendance_status,
             approver_name=EXCLUDED.approver_name, remark=EXCLUDED.remark
           RETURNING id"#,
    )
    .bind(id).bind(req.user_id).bind(req.work_date)
    .bind(req.shift_name.as_deref().unwrap_or("标准白班(09:00-18:00)"))
    .bind(req.clock_in.as_deref()).bind(req.clock_out.as_deref())
    .bind(req.late_minutes.unwrap_or(0)).bind(req.early_leave_mins.unwrap_or(0))
    .bind(req.leave_type.as_deref()).bind(req.leave_hours.unwrap_or(Decimal::ZERO))
    .bind(req.overtime_hours.unwrap_or(Decimal::ZERO))
    .bind(req.attendance_status.as_deref().unwrap_or("NORMAL"))
    .bind(req.approver_name.as_deref()).bind(req.remark.as_deref())
    .fetch_one(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": row_id.0, "message": "考勤打卡记录已保存" })))
}

#[derive(Debug, FromRow, Serialize)]
struct AttendanceSummaryRow {
    user_id: Uuid,
    employee_no: String,
    real_name: String,
    days_recorded: i64,
    normal_days: i64,
    late_days: i64,
    leave_days: i64,
    total_late_mins: i64,
    total_leave_hours: Decimal,
    total_overtime_hours: Decimal,
}

pub async fn attendance_summary(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<AttendanceQuery>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["gsp_system:health:manage", "system:user:view", "dashboard:view"])?;
    let month = q.month.unwrap_or_else(|| Local::now().format("%Y-%m").to_string());
    let rows: Vec<AttendanceSummaryRow> = sqlx::query_as(
        r#"SELECT u.id AS user_id, u.employee_no, u.real_name,
                  COUNT(a.id) AS days_recorded,
                  COUNT(a.id) FILTER (WHERE a.attendance_status IN ('NORMAL', 'OVERTIME')) AS normal_days,
                  COUNT(a.id) FILTER (WHERE a.attendance_status = 'LATE' OR a.late_minutes > 0) AS late_days,
                  COUNT(a.id) FILTER (WHERE a.attendance_status = 'LEAVE') AS leave_days,
                  COALESCE(SUM(a.late_minutes), 0)::BIGINT AS total_late_mins,
                  COALESCE(SUM(a.leave_hours), 0) AS total_leave_hours,
                  COALESCE(SUM(a.overtime_hours), 0) AS total_overtime_hours
           FROM users u
           LEFT JOIN hr_attendance_logs a ON a.user_id = u.id AND TO_CHAR(a.work_date, 'YYYY-MM') = $1
           WHERE u.username <> 'admin'
           GROUP BY u.id, u.employee_no, u.real_name
           ORDER BY u.employee_no"#,
    )
    .bind(&month).fetch_all(actor.pool(&state)).await?;
    Ok(Json(json!({ "month": month, "rows": rows })))
}

// =============================================================================
// 4. 客户关系管理 CRM (联系人 / 商机漏斗 / 拜访跟进)
// =============================================================================

#[derive(Debug, FromRow, Serialize)]
struct CrmContactRow {
    id: Uuid,
    customer_id: Uuid,
    customer_name: String,
    contact_name: String,
    title: Option<String>,
    decision_role: Option<String>,
    phone: Option<String>,
    wechat: Option<String>,
    email: Option<String>,
    birthday: Option<NaiveDate>,
    preferences: Option<String>,
    is_primary: bool,
    remark: Option<String>,
}

pub async fn list_crm_contacts(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "mdm:customer:view", "dashboard:view"])?;
    let rows: Vec<CrmContactRow> = sqlx::query_as(
        r#"SELECT cc.id, cc.customer_id, c.name AS customer_name, cc.contact_name, cc.title,
                  cc.decision_role, cc.phone, cc.wechat, cc.email, cc.birthday,
                  cc.preferences, cc.is_primary, cc.remark
           FROM crm_contacts cc JOIN customers c ON c.id = cc.customer_id
           ORDER BY cc.created_at DESC"#,
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, Deserialize)]
pub struct CreateCrmContactReq {
    pub customer_id: Uuid,
    pub contact_name: String,
    pub title: Option<String>,
    pub decision_role: Option<String>,
    pub phone: Option<String>,
    pub wechat: Option<String>,
    pub email: Option<String>,
    pub birthday: Option<NaiveDate>,
    pub preferences: Option<String>,
    pub is_primary: Option<bool>,
    pub remark: Option<String>,
}

pub async fn create_crm_contact(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateCrmContactReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "mdm:customer:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO crm_contacts (id, customer_id, contact_name, title, decision_role, phone, wechat, email, birthday, preferences, is_primary, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)"#,
    )
    .bind(id).bind(req.customer_id).bind(&req.contact_name)
    .bind(req.title.as_deref()).bind(req.decision_role.as_deref())
    .bind(req.phone.as_deref()).bind(req.wechat.as_deref()).bind(req.email.as_deref())
    .bind(req.birthday).bind(req.preferences.as_deref())
    .bind(req.is_primary.unwrap_or(false)).bind(req.remark.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "客户联系人已保存" })))
}

#[derive(Debug, FromRow, Serialize)]
struct CrmOppRow {
    id: Uuid,
    opp_no: String,
    opp_name: String,
    customer_id: Uuid,
    customer_name: String,
    expected_amount: Decimal,
    stage: String,
    win_prob_pct: i32,
    expected_close_on: Option<NaiveDate>,
    owner_name: String,
    next_step: Option<String>,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_crm_opportunities(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "mdm:customer:view", "dashboard:view"])?;
    let rows: Vec<CrmOppRow> = sqlx::query_as(
        r#"SELECT o.id, o.opp_no, o.opp_name, o.customer_id, c.name AS customer_name,
                  o.expected_amount, o.stage, o.win_prob_pct, o.expected_close_on,
                  o.owner_name, o.next_step, o.remark, o.created_at
           FROM crm_opportunities o JOIN customers c ON c.id = o.customer_id
           ORDER BY o.created_at DESC"#,
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, Deserialize)]
pub struct CreateOppReq {
    pub opp_name: String,
    pub customer_id: Uuid,
    pub expected_amount: Decimal,
    pub stage: Option<String>,
    pub win_prob_pct: Option<i32>,
    pub expected_close_on: Option<NaiveDate>,
    pub next_step: Option<String>,
    pub remark: Option<String>,
}

pub async fn create_crm_opportunity(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateOppReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "mdm:customer:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "OPP").await?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO crm_opportunities (id, opp_no, opp_name, customer_id, expected_amount, stage, win_prob_pct, expected_close_on, owner_name, next_step, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)"#,
    )
    .bind(id).bind(&no).bind(&req.opp_name).bind(req.customer_id)
    .bind(req.expected_amount).bind(req.stage.as_deref().unwrap_or("LEAD"))
    .bind(req.win_prob_pct.unwrap_or(20)).bind(req.expected_close_on)
    .bind(&actor.real_name).bind(req.next_step.as_deref()).bind(req.remark.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "opp_no": no, "message": format!("商机 {} 已建立", no) })))
}

#[derive(Debug, Deserialize)]
pub struct UpdateOppStageReq {
    pub stage: String,
    pub win_prob_pct: Option<i32>,
    pub next_step: Option<String>,
}

pub async fn update_crm_opportunity_stage(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateOppStageReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "mdm:customer:manage"])?;
    let prob = req.win_prob_pct.unwrap_or(match req.stage.as_str() {
        "LEAD" => 15, "QUALIFIED" => 35, "PROPOSAL" => 60, "NEGOTIATION" => 80, "WON" => 100, "LOST" => 0,
        _ => return Err(ApiError::BadRequest("无效商机阶段".to_string())),
    });
    sqlx::query("UPDATE crm_opportunities SET stage=$1, win_prob_pct=$2, next_step=COALESCE($3, next_step), updated_at=NOW() WHERE id=$4")
        .bind(&req.stage).bind(prob).bind(req.next_step.as_deref()).bind(id)
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "stage": req.stage, "win_prob_pct": prob, "message": "商机阶段已流转" })))
}

#[derive(Debug, FromRow, Serialize)]
struct FunnelStageRow {
    stage: String,
    opp_count: i64,
    total_amount: Decimal,
    weighted_amount: Decimal,
}

pub async fn crm_funnel_summary(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "dashboard:view"])?;
    let rows: Vec<FunnelStageRow> = sqlx::query_as(
        r#"SELECT stage, COUNT(*) AS opp_count,
                  COALESCE(SUM(expected_amount), 0) AS total_amount,
                  COALESCE(SUM(expected_amount * win_prob_pct / 100.0), 0)::NUMERIC(14,2) AS weighted_amount
           FROM crm_opportunities
           GROUP BY stage"#,
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, FromRow, Serialize)]
struct CrmFollowupRow {
    id: Uuid,
    customer_id: Uuid,
    customer_name: String,
    opp_id: Option<Uuid>,
    opp_name: Option<String>,
    customer_grade: String,
    follow_method: String,
    follow_date: NaiveDate,
    summary: String,
    next_plan: Option<String>,
    next_date: Option<NaiveDate>,
    operator_name: String,
}

pub async fn list_crm_followups(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "mdm:customer:view", "dashboard:view"])?;
    let rows: Vec<CrmFollowupRow> = sqlx::query_as(
        r#"SELECT f.id, f.customer_id, c.name AS customer_name, f.opp_id, o.opp_name,
                  f.customer_grade, f.follow_method, f.follow_date, f.summary,
                  f.next_plan, f.next_date, f.operator_name
           FROM crm_followups f
           JOIN customers c ON c.id = f.customer_id
           LEFT JOIN crm_opportunities o ON o.id = f.opp_id
           ORDER BY f.follow_date DESC, f.created_at DESC"#,
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, Deserialize)]
pub struct CreateFollowupReq {
    pub customer_id: Uuid,
    pub opp_id: Option<Uuid>,
    pub customer_grade: Option<String>,
    pub follow_method: Option<String>,
    pub follow_date: Option<NaiveDate>,
    pub summary: String,
    pub next_plan: Option<String>,
    pub next_date: Option<NaiveDate>,
}

pub async fn create_crm_followup(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateFollowupReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "mdm:customer:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO crm_followups (id, customer_id, opp_id, customer_grade, follow_method, follow_date, summary, next_plan, next_date, operator_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)"#,
    )
    .bind(id).bind(req.customer_id).bind(req.opp_id)
    .bind(req.customer_grade.as_deref().unwrap_or("B"))
    .bind(req.follow_method.as_deref().unwrap_or("VISIT"))
    .bind(req.follow_date.unwrap_or_else(|| Local::now().date_naive()))
    .bind(&req.summary).bind(req.next_plan.as_deref()).bind(req.next_date)
    .bind(&actor.real_name).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "跟进记录已登记" })))
}
