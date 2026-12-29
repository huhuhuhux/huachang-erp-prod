use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{Local, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

const VIEW_PERMS: &[&str] = &["gsp_system:doc:manage", "gsp_system:equipment:manage", "quality:doubt:manage", "dashboard:view"];
const MANAGE_PERMS: &[&str] = &["gsp_system:doc:manage", "gsp_system:equipment:manage", "gsp_system:training:manage", "gsp_system:audit:manage", "quality:doubt:manage", "quality:nonconforming:manage"];

fn to_vals<T: Serialize>(rows: Vec<T>) -> Json<Vec<Value>> {
    Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect())
}

// 1. GSP 人员档案 & 培训签到
#[derive(Debug, FromRow, Serialize)]
struct GspEmpRow { user_id: Uuid, employee_no: String, real_name: String, dept_name: Option<String>, education: Option<String>, major: Option<String>, post_cert_no: Option<String>, training_status: Option<String>, health_conclusion: Option<String>, on_duty_status: Option<String>, remark: Option<String> }
pub async fn list_gsp_emp_files(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, GspEmpRow>(
        r#"SELECT u.id AS user_id, u.employee_no, u.real_name, d.name AS dept_name,
                  f.education, f.major, f.post_cert_no, f.training_status, f.health_conclusion, f.on_duty_status, f.remark
           FROM users u LEFT JOIN departments d ON d.id=u.department_id LEFT JOIN gsp_employee_files f ON f.user_id=u.id
           WHERE u.username<>'admin' ORDER BY u.employee_no"#,
    ).fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct GspEmpReq { pub user_id: Uuid, pub education: Option<String>, pub major: Option<String>, pub post_cert_no: Option<String>, pub training_status: Option<String>, pub health_conclusion: Option<String>, pub on_duty_status: Option<String>, pub remark: Option<String> }
pub async fn upsert_gsp_emp_file(State(s): State<AppState>, a: AuthUser, Json(r): Json<GspEmpReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    sqlx::query(
        r#"INSERT INTO gsp_employee_files (id, user_id, education, major, post_cert_no, training_status, health_conclusion, on_duty_status, remark, updated_at)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,NOW())
           ON CONFLICT (user_id) DO UPDATE SET education=EXCLUDED.education, major=EXCLUDED.major, post_cert_no=EXCLUDED.post_cert_no,
             training_status=EXCLUDED.training_status, health_conclusion=EXCLUDED.health_conclusion, on_duty_status=EXCLUDED.on_duty_status, remark=EXCLUDED.remark, updated_at=NOW()"#,
    ).bind(Uuid::new_v4()).bind(r.user_id).bind(r.education.as_deref()).bind(r.major.as_deref()).bind(r.post_cert_no.as_deref())
    .bind(r.training_status.as_deref().unwrap_or("QUALIFIED")).bind(r.health_conclusion.as_deref().unwrap_or("QUALIFIED"))
    .bind(r.on_duty_status.as_deref().unwrap_or("ON_DUTY")).bind(r.remark.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "user_id": r.user_id, "message": "GSP质量人员档案已保存" })))
}

#[derive(Debug, FromRow, Serialize)]
struct SigninRow { id: Uuid, plan_no: String, user_id: Option<Uuid>, employee_name: String, signin_time: Option<String>, exam_score: Option<Decimal>, exam_result: String, remark: Option<String> }
pub async fn list_training_signins(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, SigninRow>("SELECT id, plan_no, user_id, employee_name, signin_time, exam_score, exam_result, remark FROM gsp_training_signins ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct SigninReq { pub plan_no: String, pub user_id: Option<Uuid>, pub employee_name: String, pub signin_time: Option<String>, pub exam_score: Option<Decimal>, pub exam_result: Option<String>, pub remark: Option<String> }
pub async fn create_training_signin(State(s): State<AppState>, a: AuthUser, Json(r): Json<SigninReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO gsp_training_signins (id, plan_no, user_id, employee_name, signin_time, exam_score, exam_result, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(id).bind(&r.plan_no).bind(r.user_id).bind(&r.employee_name).bind(r.signin_time.as_deref()).bind(r.exam_score).bind(r.exam_result.as_deref().unwrap_or("PASS")).bind(r.remark.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "message": "培训签到已登记" })))
}

// 2. 设备验收 / 计量器具 / 仓库设施配置
#[derive(Debug, FromRow, Serialize)]
struct DevAccRow { id: Uuid, accept_no: String, device_name: String, model: Option<String>, manufacturer: Option<String>, serial_no: Option<String>, arrival_date: NaiveDate, install_result: Option<String>, conclusion: String, acceptor_name: String, remark: Option<String> }
pub async fn list_device_acceptances(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, DevAccRow>("SELECT id, accept_no, device_name, model, manufacturer, serial_no, arrival_date, install_result, conclusion, acceptor_name, remark FROM gsp_device_acceptances ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct DevAccReq { pub device_name: String, pub model: Option<String>, pub manufacturer: Option<String>, pub serial_no: Option<String>, pub arrival_date: Option<NaiveDate>, pub install_result: Option<String>, pub conclusion: Option<String>, pub remark: Option<String> }
pub async fn create_device_acceptance(State(s): State<AppState>, a: AuthUser, Json(r): Json<DevAccReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, "SBYS").await?;
    sqlx::query("INSERT INTO gsp_device_acceptances (id, accept_no, device_name, model, manufacturer, serial_no, arrival_date, install_result, conclusion, acceptor_name, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)")
        .bind(id).bind(&no).bind(&r.device_name).bind(r.model.as_deref()).bind(r.manufacturer.as_deref()).bind(r.serial_no.as_deref())
        .bind(r.arrival_date.unwrap_or_else(|| Local::now().date_naive())).bind(r.install_result.as_deref())
        .bind(r.conclusion.as_deref().unwrap_or("QUALIFIED")).bind(&a.real_name).bind(r.remark.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "accept_no": no, "message": "设备验收单已保存" })))
}

#[derive(Debug, FromRow, Serialize)]
struct GaugeRow { id: Uuid, gauge_no: String, gauge_name: String, is_mandatory: bool, measure_range: Option<String>, accuracy_grade: Option<String>, cal_cycle_months: i32, last_cal_date: Option<NaiveDate>, next_cal_date: Option<NaiveDate>, internal_error: Option<String>, conclusion: String, custodian_name: Option<String> }
pub async fn list_gauges(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, GaugeRow>("SELECT id, gauge_no, gauge_name, is_mandatory, measure_range, accuracy_grade, cal_cycle_months, last_cal_date, next_cal_date, internal_error, conclusion, custodian_name FROM gsp_gauge_records ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct GaugeReq { pub gauge_no: String, pub gauge_name: String, pub is_mandatory: Option<bool>, pub measure_range: Option<String>, pub accuracy_grade: Option<String>, pub cal_cycle_months: Option<i32>, pub last_cal_date: Option<NaiveDate>, pub next_cal_date: Option<NaiveDate>, pub internal_error: Option<String>, pub conclusion: Option<String>, pub custodian_name: Option<String>, pub remark: Option<String> }
pub async fn create_gauge(State(s): State<AppState>, a: AuthUser, Json(r): Json<GaugeReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO gsp_gauge_records (id, gauge_no, gauge_name, is_mandatory, measure_range, accuracy_grade, cal_cycle_months, last_cal_date, next_cal_date, internal_error, conclusion, custodian_name, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)")
        .bind(id).bind(&r.gauge_no).bind(&r.gauge_name).bind(r.is_mandatory.unwrap_or(true)).bind(r.measure_range.as_deref()).bind(r.accuracy_grade.as_deref())
        .bind(r.cal_cycle_months.unwrap_or(12)).bind(r.last_cal_date).bind(r.next_cal_date).bind(r.internal_error.as_deref())
        .bind(r.conclusion.as_deref().unwrap_or("PASS")).bind(r.custodian_name.as_deref()).bind(r.remark.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "message": "计量器具记录已保存" })))
}

#[derive(Debug, FromRow, Serialize)]
struct WhFacRow { id: Uuid, warehouse_id: Option<Uuid>, warehouse_name: Option<String>, facility_name: String, model: Option<String>, qty: i32, location: Option<String>, run_status: String, remark: Option<String> }
pub async fn list_wh_facilities(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, WhFacRow>("SELECT f.id, f.warehouse_id, w.name AS warehouse_name, f.facility_name, f.model, f.qty, f.location, f.run_status, f.remark FROM gsp_warehouse_facility_configs f LEFT JOIN warehouses w ON w.id=f.warehouse_id ORDER BY f.created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct WhFacReq { pub warehouse_id: Option<Uuid>, pub facility_name: String, pub model: Option<String>, pub qty: Option<i32>, pub location: Option<String>, pub run_status: Option<String>, pub remark: Option<String> }
pub async fn create_wh_facility(State(s): State<AppState>, a: AuthUser, Json(r): Json<WhFacReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO gsp_warehouse_facility_configs (id, warehouse_id, facility_name, model, qty, location, run_status, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(id).bind(r.warehouse_id).bind(&r.facility_name).bind(r.model.as_deref()).bind(r.qty.unwrap_or(1)).bind(r.location.as_deref()).bind(r.run_status.as_deref().unwrap_or("NORMAL")).bind(r.remark.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "message": "仓库设施配置已保存" })))
}

// 3. 文件借阅/归还 + 企业文档柜 + 批号出厂检验报告
#[derive(Debug, FromRow, Serialize)]
struct DocBorrowRow { id: Uuid, borrow_no: String, doc_no: String, doc_name: String, borrower_name: String, borrow_dept: Option<String>, borrow_date: NaiveDate, due_date: Option<NaiveDate>, return_date: Option<NaiveDate>, status: String, remark: Option<String> }
pub async fn list_doc_borrows(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, DocBorrowRow>("SELECT id, borrow_no, doc_no, doc_name, borrower_name, borrow_dept, borrow_date, due_date, return_date, status, remark FROM gsp_doc_borrow_logs ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct DocBorrowReq { pub doc_no: String, pub doc_name: String, pub borrower_name: String, pub borrow_dept: Option<String>, pub due_date: Option<NaiveDate>, pub remark: Option<String> }
pub async fn create_doc_borrow(State(s): State<AppState>, a: AuthUser, Json(r): Json<DocBorrowReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, "WJJY").await?;
    sqlx::query("INSERT INTO gsp_doc_borrow_logs (id, borrow_no, doc_no, doc_name, borrower_name, borrow_dept, due_date, status, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,'BORROWED',$8)")
        .bind(id).bind(&no).bind(&r.doc_no).bind(&r.doc_name).bind(&r.borrower_name).bind(r.borrow_dept.as_deref()).bind(r.due_date).bind(r.remark.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "borrow_no": no, "status": "BORROWED", "message": "文件借阅已登记" })))
}
pub async fn return_doc_borrow(State(s): State<AppState>, a: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let res = sqlx::query("UPDATE gsp_doc_borrow_logs SET status='RETURNED', return_date=CURRENT_DATE WHERE id=$1")
        .bind(id).execute(a.pool(&s)).await?;
    if res.rows_affected() == 0 { return Err(ApiError::NotFound("借阅记录不存在".into())); }
    Ok(Json(json!({ "id": id, "status": "RETURNED", "message": "文件已归还" })))
}

#[derive(Debug, FromRow, Serialize)]
struct FolderRow { id: Uuid, folder_code: String, folder_name: String, parent_id: Option<Uuid>, sort_order: i32, remark: Option<String> }
pub async fn list_doc_folders(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, FolderRow>("SELECT id, folder_code, folder_name, parent_id, sort_order, remark FROM enterprise_doc_folders ORDER BY sort_order, folder_code").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct FolderReq { pub folder_code: String, pub folder_name: String, pub parent_id: Option<Uuid>, pub remark: Option<String> }
pub async fn create_doc_folder(State(s): State<AppState>, a: AuthUser, Json(r): Json<FolderReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO enterprise_doc_folders (id, folder_code, folder_name, parent_id, remark) VALUES ($1,$2,$3,$4,$5)")
        .bind(id).bind(&r.folder_code).bind(&r.folder_name).bind(r.parent_id).bind(r.remark.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "message": "目录已创建" })))
}

#[derive(Debug, FromRow, Serialize)]
struct EntFileRow { id: Uuid, folder_id: Uuid, folder_name: String, file_title: String, security_level: String, version: String, uploader_name: String, tags: Option<String>, attachment_id: Option<Uuid>, remark: Option<String> }
pub async fn list_doc_files(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, EntFileRow>("SELECT f.id, f.folder_id, d.folder_name, f.file_title, f.security_level, f.version, f.uploader_name, f.tags, f.attachment_id, f.remark FROM enterprise_doc_files f JOIN enterprise_doc_folders d ON d.id=f.folder_id ORDER BY f.created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct EntFileReq { pub folder_id: Uuid, pub file_title: String, pub security_level: Option<String>, pub version: Option<String>, pub tags: Option<String>, pub attachment_id: Option<Uuid>, pub remark: Option<String> }
pub async fn create_doc_file(State(s): State<AppState>, a: AuthUser, Json(r): Json<EntFileReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO enterprise_doc_files (id, folder_id, file_title, security_level, version, uploader_name, tags, attachment_id, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)")
        .bind(id).bind(r.folder_id).bind(&r.file_title).bind(r.security_level.as_deref().unwrap_or("INTERNAL"))
        .bind(r.version.as_deref().unwrap_or("V1.0")).bind(&a.real_name).bind(r.tags.as_deref()).bind(r.attachment_id).bind(r.remark.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "message": "文档已归档" })))
}

#[derive(Debug, FromRow, Serialize)]
struct BatchInspRow { id: Uuid, report_no: String, product_id: Uuid, product_name: String, batch_no: String, inspect_org: String, inspect_date: NaiveDate, conclusion: String, summary: Option<String>, attachment_id: Option<Uuid>, operator_name: String }
pub async fn list_batch_reports(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, BatchInspRow>("SELECT r.id, r.report_no, r.product_id, p.name AS product_name, r.batch_no, r.inspect_org, r.inspect_date, r.conclusion, r.summary, r.attachment_id, r.operator_name FROM batch_inspection_reports r JOIN products p ON p.id=r.product_id ORDER BY r.created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct BatchInspReq { pub report_no: Option<String>, pub product_id: Uuid, pub batch_no: String, pub inspect_org: String, pub inspect_date: Option<NaiveDate>, pub conclusion: Option<String>, pub summary: Option<String>, pub attachment_id: Option<Uuid> }
pub async fn create_batch_report(State(s): State<AppState>, a: AuthUser, Json(r): Json<BatchInspReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4();
    let no = match r.report_no { Some(x) if !x.trim().is_empty() => x, _ => s.redis.next_doc_no(a.account_set, "JYBG").await? };
    sqlx::query("INSERT INTO batch_inspection_reports (id, report_no, product_id, batch_no, inspect_org, inspect_date, conclusion, summary, attachment_id, operator_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
        .bind(id).bind(&no).bind(r.product_id).bind(&r.batch_no).bind(&r.inspect_org).bind(r.inspect_date.unwrap_or_else(|| Local::now().date_naive()))
        .bind(r.conclusion.as_deref().unwrap_or("QUALIFIED")).bind(r.summary.as_deref()).bind(r.attachment_id).bind(&a.real_name).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "report_no": no, "message": "批号出厂检验报告已建档" })))
}

// 4. 质量管控与评审专项（凭证交接/满意度/反馈/CAPA/方针检查/质量档案/处理通知/信息传递/专项记录）
#[derive(Debug, FromRow, Serialize)]
struct HandoverRow { id: Uuid, handover_no: String, handover_date: NaiveDate, voucher_type: String, voucher_count: i32, from_user: String, to_user: String, remark: Option<String> }
pub async fn list_handovers(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, HandoverRow>("SELECT id, handover_no, handover_date, voucher_type, voucher_count, from_user, to_user, remark FROM gsp_voucher_handovers ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct HandoverReq { pub voucher_type: String, pub voucher_count: i32, pub from_user: String, pub to_user: String, pub remark: Option<String> }
pub async fn create_handover(State(s): State<AppState>, a: AuthUser, Json(r): Json<HandoverReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, "PZJJ").await?;
    sqlx::query("INSERT INTO gsp_voucher_handovers (id, handover_no, voucher_type, voucher_count, from_user, to_user, remark) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(id).bind(&no).bind(&r.voucher_type).bind(r.voucher_count).bind(&r.from_user).bind(&r.to_user).bind(r.remark.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "handover_no": no, "message": "凭证交接已登记" })))
}

#[derive(Debug, FromRow, Serialize)]
struct SatRow { id: Uuid, survey_no: String, customer_name: String, survey_date: NaiveDate, quality_score: i32, delivery_score: i32, service_score: i32, total_score: Decimal, suggestion: Option<String>, operator_name: String }
pub async fn list_satisfactions(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, SatRow>("SELECT id, survey_no, customer_name, survey_date, quality_score, delivery_score, service_score, total_score, suggestion, operator_name FROM gsp_customer_satisfactions ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct SatReq { pub customer_id: Option<Uuid>, pub customer_name: String, pub quality_score: i32, pub delivery_score: i32, pub service_score: i32, pub suggestion: Option<String> }
pub async fn create_satisfaction(State(s): State<AppState>, a: AuthUser, Json(r): Json<SatReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, "MYD").await?;
    let total = (Decimal::from(r.quality_score + r.delivery_score + r.service_score) / Decimal::from(3)).round_dp(2);
    sqlx::query("INSERT INTO gsp_customer_satisfactions (id, survey_no, customer_id, customer_name, quality_score, delivery_score, service_score, total_score, suggestion, operator_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
        .bind(id).bind(&no).bind(r.customer_id).bind(&r.customer_name).bind(r.quality_score).bind(r.delivery_score).bind(r.service_score).bind(total).bind(r.suggestion.as_deref()).bind(&a.real_name).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "survey_no": no, "total_score": total, "message": format!("满意度调查已登记，综合分 {}", total) })))
}

#[derive(Debug, FromRow, Serialize)]
struct FeedbackRow { id: Uuid, feedback_no: String, customer_name: String, product_name: Option<String>, feedback_date: NaiveDate, feedback_type: String, content: String, reply_action: Option<String>, status: String }
pub async fn list_feedbacks(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, FeedbackRow>("SELECT id, feedback_no, customer_name, product_name, feedback_date, feedback_type, content, reply_action, status FROM gsp_quality_service_feedbacks ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct FeedbackReq { pub customer_name: String, pub product_name: Option<String>, pub feedback_type: Option<String>, pub content: String, pub reply_action: Option<String> }
pub async fn create_feedback(State(s): State<AppState>, a: AuthUser, Json(r): Json<FeedbackReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, "ZLFK").await?;
    sqlx::query("INSERT INTO gsp_quality_service_feedbacks (id, feedback_no, customer_name, product_name, feedback_type, content, reply_action, status, operator_name) VALUES ($1,$2,$3,$4,$5,$6,$7,'OPEN',$8)")
        .bind(id).bind(&no).bind(&r.customer_name).bind(r.product_name.as_deref()).bind(r.feedback_type.as_deref().unwrap_or("QUALITY")).bind(&r.content).bind(r.reply_action.as_deref()).bind(&a.real_name).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "feedback_no": no, "message": "反馈记录已保存" })))
}

#[derive(Debug, FromRow, Serialize)]
struct CapaRow { id: Uuid, capa_no: String, source_type: String, nonconformity: String, root_cause: Option<String>, correct_action: Option<String>, prevent_action: Option<String>, owner_name: String, due_date: Option<NaiveDate>, verify_result: Option<String>, status: String }
pub async fn list_capa(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, CapaRow>("SELECT id, capa_no, source_type, nonconformity, root_cause, correct_action, prevent_action, owner_name, due_date, verify_result, status FROM gsp_capa_orders ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct CapaReq { pub source_type: Option<String>, pub nonconformity: String, pub root_cause: Option<String>, pub correct_action: Option<String>, pub prevent_action: Option<String>, pub owner_name: String, pub due_date: Option<NaiveDate>, pub verify_result: Option<String>, pub status: Option<String> }
pub async fn create_capa(State(s): State<AppState>, a: AuthUser, Json(r): Json<CapaReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, "CAPA").await?;
    sqlx::query("INSERT INTO gsp_capa_orders (id, capa_no, source_type, nonconformity, root_cause, correct_action, prevent_action, owner_name, due_date, verify_result, status) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)")
        .bind(id).bind(&no).bind(r.source_type.as_deref().unwrap_or("内审/自查")).bind(&r.nonconformity).bind(r.root_cause.as_deref()).bind(r.correct_action.as_deref()).bind(r.prevent_action.as_deref()).bind(&r.owner_name).bind(r.due_date).bind(r.verify_result.as_deref()).bind(r.status.as_deref().unwrap_or("OPEN")).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "capa_no": no, "message": "CAPA处理单已建立" })))
}
pub async fn update_capa(State(s): State<AppState>, a: AuthUser, Path(id): Path<Uuid>, Json(r): Json<CapaReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    sqlx::query("UPDATE gsp_capa_orders SET root_cause=$1, correct_action=$2, prevent_action=$3, verify_result=$4, status=$5, updated_at=NOW() WHERE id=$6")
        .bind(r.root_cause.as_deref()).bind(r.correct_action.as_deref()).bind(r.prevent_action.as_deref()).bind(r.verify_result.as_deref()).bind(r.status.as_deref().unwrap_or("CLOSED")).bind(id).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "status": r.status.unwrap_or_else(|| "CLOSED".into()), "message": "CAPA闭环状态已更新" })))
}

#[derive(Debug, FromRow, Serialize)]
struct PolicyRow { id: Uuid, check_no: String, check_type: String, check_year: i32, target_item: String, target_value: Option<String>, actual_value: Option<String>, result: String, checker_name: String }
pub async fn list_policy_checks(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, PolicyRow>("SELECT id, check_no, check_type, check_year, target_item, target_value, actual_value, result, checker_name FROM gsp_policy_checks ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct PolicyReq { pub check_type: Option<String>, pub check_year: Option<i32>, pub target_item: String, pub target_value: Option<String>, pub actual_value: Option<String>, pub result: Option<String>, pub remark: Option<String> }
pub async fn create_policy_check(State(s): State<AppState>, a: AuthUser, Json(r): Json<PolicyReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, "FZJC").await?;
    sqlx::query("INSERT INTO gsp_policy_checks (id, check_no, check_type, check_year, target_item, target_value, actual_value, result, checker_name, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
        .bind(id).bind(&no).bind(r.check_type.as_deref().unwrap_or("POLICY_CHECK")).bind(r.check_year.unwrap_or(2026)).bind(&r.target_item).bind(r.target_value.as_deref()).bind(r.actual_value.as_deref()).bind(r.result.as_deref().unwrap_or("PASS")).bind(&a.real_name).bind(r.remark.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "check_no": no, "message": "检查记录已保存" })))
}

#[derive(Debug, FromRow, Serialize)]
struct QaArchiveRow { id: Uuid, archive_no: String, product_id: Uuid, product_name: String, reg_cert_no: Option<String>, manufacturer: Option<String>, quality_standard: Option<String>, storage_cond: Option<String>, risk_summary: Option<String>, maintainer_name: String }
pub async fn list_qa_archives(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, QaArchiveRow>("SELECT q.id, q.archive_no, q.product_id, p.name AS product_name, q.reg_cert_no, q.manufacturer, q.quality_standard, q.storage_cond, q.risk_summary, q.maintainer_name FROM gsp_device_quality_archives q JOIN products p ON p.id=q.product_id ORDER BY q.created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct QaArchiveReq { pub product_id: Uuid, pub reg_cert_no: Option<String>, pub manufacturer: Option<String>, pub quality_standard: Option<String>, pub storage_cond: Option<String>, pub risk_summary: Option<String> }
pub async fn create_qa_archive(State(s): State<AppState>, a: AuthUser, Json(r): Json<QaArchiveReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, "ZLDA").await?;
    sqlx::query("INSERT INTO gsp_device_quality_archives (id, archive_no, product_id, reg_cert_no, manufacturer, quality_standard, storage_cond, risk_summary, maintainer_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)")
        .bind(id).bind(&no).bind(r.product_id).bind(r.reg_cert_no.as_deref()).bind(r.manufacturer.as_deref()).bind(r.quality_standard.as_deref()).bind(r.storage_cond.as_deref()).bind(r.risk_summary.as_deref()).bind(&a.real_name).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "archive_no": no, "message": "器械质量档案已建立" })))
}

#[derive(Debug, FromRow, Serialize)]
struct DealNoticeRow { id: Uuid, notice_no: String, product_name: String, batch_no: String, qty: Decimal, issue_desc: String, deal_measure: String, owner_name: String, status: String }
pub async fn list_deal_notices(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, DealNoticeRow>("SELECT id, notice_no, product_name, batch_no, qty, issue_desc, deal_measure, owner_name, status FROM gsp_quality_deal_notices ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct DealNoticeReq { pub product_name: String, pub batch_no: String, pub qty: Decimal, pub issue_desc: String, pub deal_measure: String }
pub async fn create_deal_notice(State(s): State<AppState>, a: AuthUser, Json(r): Json<DealNoticeReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, "CLTZ").await?;
    sqlx::query("INSERT INTO gsp_quality_deal_notices (id, notice_no, product_name, batch_no, qty, issue_desc, deal_measure, owner_name, status) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,'OPEN')")
        .bind(id).bind(&no).bind(&r.product_name).bind(&r.batch_no).bind(r.qty).bind(&r.issue_desc).bind(&r.deal_measure).bind(&a.real_name).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "notice_no": no, "message": "质量处理通知单已发出" })))
}

#[derive(Debug, FromRow, Serialize)]
struct InfoTransRow { id: Uuid, trans_no: String, trans_date: NaiveDate, from_dept: String, to_dept: String, subject: String, content: String, feedback_note: Option<String>, status: String }
pub async fn list_info_trans(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, InfoTransRow>("SELECT id, trans_no, trans_date, from_dept, to_dept, subject, content, feedback_note, status FROM gsp_info_trans_feedbacks ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct InfoTransReq { pub from_dept: String, pub to_dept: String, pub subject: String, pub content: String, pub feedback_note: Option<String> }
pub async fn create_info_trans(State(s): State<AppState>, a: AuthUser, Json(r): Json<InfoTransReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, "XXCD").await?;
    sqlx::query("INSERT INTO gsp_info_trans_feedbacks (id, trans_no, from_dept, to_dept, subject, content, feedback_note, status) VALUES ($1,$2,$3,$4,$5,$6,$7,'SENT')")
        .bind(id).bind(&no).bind(&r.from_dept).bind(&r.to_dept).bind(&r.subject).bind(&r.content).bind(r.feedback_note.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "trans_no": no, "message": "信息传递单已发送" })))
}

#[derive(Debug, FromRow, Serialize)]
struct SpecialRecRow { id: Uuid, record_no: String, record_type: String, item_name: String, batch_no: Option<String>, qty: Option<Decimal>, check_date: NaiveDate, conclusion: String, operator_name: String, remark: Option<String> }
pub async fn list_special_records(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(VIEW_PERMS)?;
    Ok(to_vals(sqlx::query_as::<_, SpecialRecRow>("SELECT id, record_no, record_type, item_name, batch_no, qty, check_date, conclusion, operator_name, remark FROM gsp_special_records ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct SpecialRecReq { pub record_type: String, pub item_name: String, pub batch_no: Option<String>, pub qty: Option<Decimal>, pub conclusion: Option<String>, pub remark: Option<String> }
pub async fn create_special_record(State(s): State<AppState>, a: AuthUser, Json(r): Json<SpecialRecReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(MANAGE_PERMS)?;
    let id = Uuid::new_v4(); let no = s.redis.next_doc_no(a.account_set, "ZXJL").await?;
    sqlx::query("INSERT INTO gsp_special_records (id, record_no, record_type, item_name, batch_no, qty, conclusion, operator_name, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)")
        .bind(id).bind(&no).bind(&r.record_type).bind(&r.item_name).bind(r.batch_no.as_deref()).bind(r.qty).bind(r.conclusion.as_deref().unwrap_or("合格")).bind(&a.real_name).bind(r.remark.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "id": id, "record_no": no, "message": "专项台账记录已保存" })))
}
