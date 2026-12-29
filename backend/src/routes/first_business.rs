use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{Datelike, DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::services::workflow::submit_workflow_tx;
use crate::state::AppState;

// ===== 1. 首营申请四表（QR-033/034/035/042） =====

#[derive(Debug, Serialize, FromRow)]
pub struct FirstBusinessRow {
    pub id: Uuid,
    pub app_no: String,
    pub app_type: String,
    pub title: String,
    pub applicant_id: Uuid,
    pub applicant_name: String,
    pub status: String,
    pub payload_json: Value,
    pub workflow_instance_id: Option<Uuid>,
    pub linked_entity_id: Option<Uuid>,
    pub remark: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct ListFbQuery {
    pub app_type: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertFbReq {
    pub app_type: String, // SUPPLIER | PRODUCT | CUSTOMER | CARRIER
    pub title: String,
    pub payload_json: Value,
    pub remark: Option<String>,
}

fn app_type_to_doc_type_and_prefix(app_type: &str) -> ApiResult<(&'static str, &'static str)> {
    match app_type {
        "SUPPLIER" => Ok(("FIRST_SUPPLIER", "SYQY")),
        "PRODUCT" => Ok(("FIRST_PRODUCT", "SYCP")),
        "CUSTOMER" => Ok(("FIRST_CUSTOMER", "KHZZ")),
        "CARRIER" => Ok(("FIRST_CARRIER", "CYZZ")),
        _ => Err(ApiError::BadRequest(format!("未知首营申请类型: {}", app_type))),
    }
}

fn validate_fb_payload(app_type: &str, payload: &Value) -> ApiResult<()> {
    let require_str = |k: &str, label: &str| -> ApiResult<()> {
        let ok = payload
            .get(k)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .map(|s| !s.is_empty())
            .unwrap_or(false);
        if !ok {
            return Err(ApiError::unprocessable(
                format!("首营资料不完整：请填写「{}」", label),
                Some(json!({ "missing_field": k })),
            ));
        }
        Ok(())
    };

    require_str("name", "名称")?;
    match app_type {
        "PRODUCT" => {
            require_str("reg_cert_no", "器械注册证/备案凭证号")?;
            require_str("reg_cert_expiry", "注册证有效期")?;
        }
        "SUPPLIER" => {
            require_str("biz_license_no", "营业执照号")?;
            require_str("med_license_no", "经营/生产许可证号")?;
        }
        "CUSTOMER" => {
            require_str("biz_license_no", "营业执照/执业许可号")?;
            let ctype = payload.get("customer_type").and_then(|v| v.as_str()).unwrap_or("HOSPITAL");
            if matches!(ctype, "RESEARCH" | "OTHER") {
                require_str("usage_requirement", "科研/其他单位使用需求说明")?;
            }
        }
        "CARRIER" => {
            require_str("biz_license_no", "营业执照号")?;
            require_str("transport_license_no", "运输许可/委托协议号")?;
        }
        _ => {}
    }
    Ok(())
}

pub async fn list_applications(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<ListFbQuery>,
) -> ApiResult<Json<Vec<FirstBusinessRow>>> {
    actor.require_any_perm(&[
        "first_business:supplier:view",
        "first_business:product:view",
        "first_business:customer:view",
        "first_business:carrier:view",
    ])?;
    let rows = sqlx::query_as(
        r#"SELECT id, app_no, app_type, title, applicant_id, applicant_name, status,
                  payload_json, workflow_instance_id, linked_entity_id, remark, created_at, updated_at
           FROM first_business_applications
           WHERE ($1::TEXT IS NULL OR app_type = $1)
             AND ($2::TEXT IS NULL OR status = $2)
           ORDER BY created_at DESC"#,
    )
    .bind(q.app_type.as_deref().filter(|s| !s.is_empty()))
    .bind(q.status.as_deref().filter(|s| !s.is_empty()))
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(rows))
}

pub async fn create_application(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<UpsertFbReq>,
) -> ApiResult<Json<Value>> {
    let app_type = req.app_type.trim().to_uppercase();
    let (_, prefix) = app_type_to_doc_type_and_prefix(&app_type)?;
    actor.require_any_perm(&[
        "first_business:supplier:manage",
        "first_business:product:manage",
        "first_business:customer:manage",
        "first_business:carrier:manage",
    ])?;

    validate_fb_payload(&app_type, &req.payload_json)?;

    // Redis 原子 INCR 生成流水号
    let app_no = state.redis.next_doc_no(actor.account_set, prefix).await?;
    let id = Uuid::new_v4();

    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO first_business_applications
            (id, app_no, app_type, title, applicant_id, applicant_name, status, payload_json, remark)
           VALUES ($1,$2,$3,$4,$5,$6,'DRAFT',$7,$8)"#,
    )
    .bind(id)
    .bind(&app_no)
    .bind(&app_type)
    .bind(req.title.trim())
    .bind(actor.user_id)
    .bind(&actor.real_name)
    .bind(&req.payload_json)
    .bind(req.remark.as_deref())
    .execute(&mut *tx)
    .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "CREATE",
        "first_business",
        Some(id.to_string()),
        None,
        Some(json!({ "app_no": app_no, "app_type": app_type, "title": req.title })),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({ "id": id, "app_no": app_no, "message": "首营申请草稿已创建" })))
}

pub async fn update_application(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpsertFbReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&[
        "first_business:supplier:manage",
        "first_business:product:manage",
        "first_business:customer:manage",
        "first_business:carrier:manage",
    ])?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT app_type, status FROM first_business_applications WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (app_type, status) = row.ok_or_else(|| ApiError::NotFound("首营申请单不存在".to_string()))?;
    if !matches!(status.as_str(), "DRAFT" | "RETURNED" | "REJECTED") {
        return Err(ApiError::Conflict("仅草稿或已驳回/拒绝的首营申请允许修改".to_string()));
    }
    validate_fb_payload(&app_type, &req.payload_json)?;

    sqlx::query(
        "UPDATE first_business_applications SET title=$1, payload_json=$2, remark=$3, updated_at=NOW() WHERE id=$4",
    )
    .bind(req.title.trim())
    .bind(&req.payload_json)
    .bind(req.remark.as_deref())
    .bind(id)
    .execute(&mut *tx)
    .await?;

    record_user_audit_tx(&mut tx, &actor, "UPDATE", "first_business", Some(id.to_string()), None, Some(json!({ "title": req.title }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "首营申请已更新" })))
}

pub async fn submit_application(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&[
        "first_business:supplier:manage",
        "first_business:product:manage",
        "first_business:customer:manage",
        "first_business:carrier:manage",
    ])?;

    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String, String, String, Value)> = sqlx::query_as(
        "SELECT app_no, app_type, title, status, payload_json FROM first_business_applications WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (app_no, app_type, title, status, payload) =
        row.ok_or_else(|| ApiError::NotFound("首营申请单不存在".to_string()))?;

    if !matches!(status.as_str(), "DRAFT" | "RETURNED" | "REJECTED") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不允许重复提交", status)));
    }
    validate_fb_payload(&app_type, &payload)?;

    let (doc_type, _) = app_type_to_doc_type_and_prefix(&app_type)?;
    let wf_res = submit_workflow_tx(&mut tx, &actor, doc_type, id, &app_no, &title).await?;

    sqlx::query(
        "UPDATE first_business_applications SET status = $1, workflow_instance_id = $2, updated_at = NOW() WHERE id = $3",
    )
    .bind(&wf_res.status)
    .bind(wf_res.instance_id)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(Json(json!({
        "id": id,
        "app_no": app_no,
        "status": wf_res.status,
        "auto_passed": wf_res.auto_passed,
        "workflow_instance_id": wf_res.instance_id,
        "linked_entity_id": wf_res.linked_entity_id,
        "message": wf_res.message
    })))
}

// ===== 2. 供方年度质量评价表（QR-011） =====

#[derive(Debug, Serialize, FromRow)]
pub struct EvaluationRow {
    pub id: Uuid,
    pub eval_no: String,
    pub supplier_id: Uuid,
    pub supplier_name: Option<String>,
    pub eval_year: i32,
    pub accept_rate_score: Decimal,
    pub delivery_score: Decimal,
    pub quality_score: Decimal,
    pub price_score: Decimal,
    pub service_score: Decimal,
    pub license_change_score: Decimal,
    pub adverse_event_score: Decimal,
    pub total_score: Decimal,
    pub conclusion: String,
    pub evaluator_name: Option<String>,
    pub eval_date: NaiveDate,
    pub comment: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateEvaluationReq {
    pub supplier_id: Uuid,
    pub eval_year: Option<i32>,
    pub accept_rate_score: Decimal,
    pub delivery_score: Decimal,
    pub quality_score: Decimal,
    pub price_score: Decimal,
    pub service_score: Decimal,
    pub license_change_score: Decimal,
    pub adverse_event_score: Decimal,
    pub comment: Option<String>,
}

pub async fn list_evaluations(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<EvaluationRow>>> {
    actor.require_any_perm(&["first_business:supplier:view", "mdm:supplier:view"])?;
    let rows = sqlx::query_as(
        r#"SELECT e.id, e.eval_no, e.supplier_id, s.name AS supplier_name, e.eval_year,
                  e.accept_rate_score, e.delivery_score, e.quality_score, e.price_score,
                  e.service_score, e.license_change_score, e.adverse_event_score,
                  e.total_score, e.conclusion, e.evaluator_name, e.eval_date, e.comment, e.created_at
           FROM supplier_evaluations e
           LEFT JOIN suppliers s ON s.id = e.supplier_id
           ORDER BY e.created_at DESC"#,
    )
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(rows))
}

pub async fn create_evaluation(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateEvaluationReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["first_business:supplier:manage", "mdm:supplier:manage"])?;
    let total = req.accept_rate_score
        + req.delivery_score
        + req.quality_score
        + req.price_score
        + req.service_score
        + req.license_change_score
        + req.adverse_event_score;

    let conclusion = if total >= Decimal::from(80) {
        "QUALIFIED"
    } else if total >= Decimal::from(60) {
        "RECTIFY"
    } else {
        "DISQUALIFIED"
    };

    let eval_no = state.redis.next_doc_no(actor.account_set, "GFPJ").await?;
    let id = Uuid::new_v4();
    let year = req.eval_year.unwrap_or_else(|| Local::now().year());

    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO supplier_evaluations
            (id, eval_no, supplier_id, eval_year, accept_rate_score, delivery_score, quality_score,
             price_score, service_score, license_change_score, adverse_event_score,
             total_score, conclusion, evaluator_id, evaluator_name, comment)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)"#,
    )
    .bind(id)
    .bind(&eval_no)
    .bind(req.supplier_id)
    .bind(year)
    .bind(req.accept_rate_score)
    .bind(req.delivery_score)
    .bind(req.quality_score)
    .bind(req.price_score)
    .bind(req.service_score)
    .bind(req.license_change_score)
    .bind(req.adverse_event_score)
    .bind(total)
    .bind(conclusion)
    .bind(actor.user_id)
    .bind(&actor.real_name)
    .bind(req.comment.as_deref())
    .execute(&mut *tx)
    .await?;

    // 同步更新供应商评级
    let rating = if total >= Decimal::from(90) {
        "A"
    } else if total >= Decimal::from(80) {
        "B"
    } else if total >= Decimal::from(60) {
        "C"
    } else {
        "D"
    };
    sqlx::query("UPDATE suppliers SET quality_rating = $1, updated_at = NOW() WHERE id = $2")
        .bind(rating)
        .bind(req.supplier_id)
        .execute(&mut *tx)
        .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "CREATE",
        "supplier_evaluation",
        Some(id.to_string()),
        None,
        Some(json!({ "eval_no": eval_no, "supplier_id": req.supplier_id, "total_score": total, "conclusion": conclusion })),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({
        "id": id,
        "eval_no": eval_no,
        "total_score": total,
        "conclusion": conclusion,
        "message": if conclusion == "DISQUALIFIED" {
            "评价已提交：总分不合格，建议在供应商档案中停用该供方"
        } else {
            "供方年度质量评价已保存"
        }
    })))
}

// ===== 3. 合格供方目录 (QR-010) & 合格购方名录 (QR-017) =====

pub async fn export_qualified_suppliers_csv(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Response> {
    actor.require_any_perm(&["first_business:supplier:view", "mdm:supplier:view"])?;
    let rows: Vec<(String, String, Option<String>, Option<NaiveDate>, Option<String>, Option<NaiveDate>, String)> =
        sqlx::query_as(
            "SELECT code, name, biz_license_no, biz_license_expiry, med_license_no, med_license_expiry, quality_rating FROM suppliers WHERE is_active = TRUE AND first_business_status = 'APPROVED' ORDER BY code",
        )
        .fetch_all(actor.pool(&state))
        .await?;

    let mut csv = String::from("\u{FEFF}编码,合格供方名称,营业执照号,营业执照效期,经营/生产许可号,许可证效期,质量评级\n");
    for (code, name, bno, bexp, mno, mexp, rating) in rows {
        csv.push_str(&format!(
            "\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"\n",
            code, name, bno.unwrap_or_default(), bexp.map(|d| d.to_string()).unwrap_or_default(),
            mno.unwrap_or_default(), mexp.map(|d| d.to_string()).unwrap_or_default(), rating
        ));
    }
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"QR-010_qualified_suppliers.csv\""),
        ],
        csv,
    )
        .into_response())
}

pub async fn export_qualified_customers_csv(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Response> {
    actor.require_any_perm(&["first_business:customer:view", "mdm:customer:view"])?;
    let rows: Vec<(String, String, String, Option<String>, Option<NaiveDate>, Option<String>, Option<NaiveDate>)> =
        sqlx::query_as(
            "SELECT code, name, customer_type, biz_license_no, biz_license_expiry, med_license_no, med_license_expiry FROM customers WHERE is_active = TRUE AND first_business_status = 'APPROVED' ORDER BY code",
        )
        .fetch_all(actor.pool(&state))
        .await?;

    let mut csv = String::from("\u{FEFF}编码,合格购方名称,客户类型,营业执照/执业许可,执照效期,经营许可/备案,许可效期\n");
    for (code, name, ctype, bno, bexp, mno, mexp) in rows {
        csv.push_str(&format!(
            "\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"\n",
            code, name, ctype, bno.unwrap_or_default(), bexp.map(|d| d.to_string()).unwrap_or_default(),
            mno.unwrap_or_default(), mexp.map(|d| d.to_string()).unwrap_or_default()
        ));
    }
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"QR-017_qualified_customers.csv\""),
        ],
        csv,
    )
        .into_response())
}
