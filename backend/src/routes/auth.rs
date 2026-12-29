use axum::{
    extract::{Query, State},
    http::HeaderMap,
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::auth::{issue_jwt, verify_password, AccountSet};
use crate::domain::rbac::load_user_permissions_from_db;
use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::{record_audit, record_user_audit, AuditEntry};
use crate::middleware::auth::AuthUser;
use crate::redis_client::SessionRecord;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct LoginUsersQuery {
    pub account_set: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct LoginUserOption {
    pub username: String,
    pub employee_no: String,
    pub real_name: String,
    pub department_name: Option<String>,
    pub position_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    pub account_set: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RoleBrief {
    pub id: Uuid,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct UserProfile {
    pub id: Uuid,
    pub employee_no: String,
    pub username: String,
    pub real_name: String,
    pub company_name: String,
    pub department_id: Option<Uuid>,
    pub department_name: Option<String>,
    pub position_id: Option<Uuid>,
    pub position_name: Option<String>,
    pub hire_date: Option<NaiveDate>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub is_reviewer: bool,
    pub is_active: bool,
    pub last_login_at: Option<DateTime<Utc>>,
    pub roles: Vec<RoleBrief>,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub expires_at: i64,
    pub account_set: AccountSet,
    pub account_set_name: &'static str,
    pub user: UserProfile,
    pub permissions: Vec<String>,
}

#[derive(Debug, FromRow)]
struct UserAuthRow {
    id: Uuid,
    employee_no: String,
    username: String,
    real_name: String,
    password_hash: String,
    company_name: String,
    department_id: Option<Uuid>,
    department_name: Option<String>,
    position_id: Option<Uuid>,
    position_name: Option<String>,
    hire_date: Option<NaiveDate>,
    phone: Option<String>,
    email: Option<String>,
    is_reviewer: bool,
    is_active: bool,
    last_login_at: Option<DateTime<Utc>>,
}

/// 供登录页下拉选择员工（仅返回公开的非敏感标识信息）
pub async fn list_login_users(
    State(state): State<AppState>,
    Query(query): Query<LoginUsersQuery>,
) -> ApiResult<Json<Vec<LoginUserOption>>> {
    let account_set = AccountSet::parse_strict(query.account_set.as_deref().unwrap_or("prod"))?;
    let pool = state.pool(account_set);

    let rows: Vec<LoginUserOption> = sqlx::query_as(
        r#"
        SELECT u.username, u.employee_no, u.real_name,
               d.name AS department_name, p.name AS position_name
        FROM users u
        LEFT JOIN departments d ON d.id = u.department_id
        LEFT JOIN positions p ON p.id = u.position_id
        WHERE u.is_active = TRUE
        ORDER BY CASE WHEN u.username = 'admin' THEN 0 ELSE 1 END, u.employee_no ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(Json(rows))
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> ApiResult<Json<LoginResponse>> {
    let username = req.username.trim();
    if username.is_empty() || req.password.is_empty() {
        return Err(ApiError::BadRequest("请输入账号和密码".to_string()));
    }

    let account_set = AccountSet::parse_strict(req.account_set.as_deref().unwrap_or("prod"))?;
    let pool = state.pool(account_set);

    let ip = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.split(',').next().unwrap_or(s).trim().to_string())
        .or_else(|| {
            headers
                .get("x-real-ip")
                .and_then(|v| v.to_str().ok())
                .map(|s| s.trim().to_string())
        });
    let ua = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let user_row: Option<UserAuthRow> = sqlx::query_as(
        r#"
        SELECT u.id, u.employee_no, u.username, u.real_name, u.password_hash,
               u.company_name, u.department_id, d.name AS department_name,
               u.position_id, p.name AS position_name, u.hire_date,
               u.phone, u.email, u.is_reviewer, u.is_active, u.last_login_at
        FROM users u
        LEFT JOIN departments d ON d.id = u.department_id
        LEFT JOIN positions p ON p.id = u.position_id
        WHERE u.username = $1 OR u.employee_no = $1
        LIMIT 1
        "#,
    )
    .bind(username)
    .fetch_optional(pool)
    .await?;

    let row = match user_row {
        Some(r) => r,
        None => {
            let _ = record_audit(
                pool,
                AuditEntry {
                    user_id: None,
                    username,
                    real_name: None,
                    action: "LOGIN_FAILED",
                    resource: "auth",
                    resource_id: None,
                    before_json: None,
                    after_json: Some(json!({ "reason": "账号不存在", "account_set": account_set.as_str() })),
                    ip,
                    user_agent: ua,
                },
            )
            .await;
            return Err(ApiError::Unauthorized("账号或密码错误".to_string()));
        }
    };

    if !row.is_active {
        let _ = record_audit(
            pool,
            AuditEntry {
                user_id: Some(row.id),
                username: &row.username,
                real_name: Some(&row.real_name),
                action: "LOGIN_FAILED",
                resource: "auth",
                resource_id: Some(row.id.to_string()),
                before_json: None,
                after_json: Some(json!({ "reason": "账号已停用", "account_set": account_set.as_str() })),
                ip,
                user_agent: ua,
            },
        )
        .await;
        return Err(ApiError::Forbidden("该账号已被停用，请联系管理员启用".to_string()));
    }

    if !verify_password(&req.password, &row.password_hash) {
        let _ = record_audit(
            pool,
            AuditEntry {
                user_id: Some(row.id),
                username: &row.username,
                real_name: Some(&row.real_name),
                action: "LOGIN_FAILED",
                resource: "auth",
                resource_id: Some(row.id.to_string()),
                before_json: None,
                after_json: Some(json!({ "reason": "密码错误", "account_set": account_set.as_str() })),
                ip,
                user_agent: ua,
            },
        )
        .await;
        return Err(ApiError::Unauthorized("账号或密码错误".to_string()));
    }

    // 加载角色与权限
    let role_rows: Vec<(Uuid, String, String)> = sqlx::query_as(
        r#"
        SELECT r.id, r.code, r.name
        FROM roles r
        INNER JOIN user_roles ur ON ur.role_id = r.id
        WHERE ur.user_id = $1 AND r.is_active = TRUE
        ORDER BY r.code
        "#,
    )
    .bind(row.id)
    .fetch_all(pool)
    .await?;

    let roles: Vec<RoleBrief> = role_rows
        .into_iter()
        .map(|(id, code, name)| RoleBrief { id, code, name })
        .collect();

    let permissions = load_user_permissions_from_db(pool, row.id).await?;

    // 签发 JWT（绑定 account_set）
    let (token, claims) = issue_jwt(
        &state.config.jwt_secret,
        state.config.jwt_expire_hours,
        row.id,
        &row.username,
        &row.real_name,
        account_set,
    )?;

    // 写入 Redis 会话与权限缓存
    let ttl_secs = (state.config.jwt_expire_hours.max(1) * 3600) as u64;
    state
        .redis
        .set_session(
            &claims.jti,
            &SessionRecord {
                user_id: row.id,
                username: row.username.clone(),
                account_set: account_set.as_str().to_string(),
            },
            ttl_secs,
        )
        .await?;
    state
        .redis
        .set_user_permissions(account_set, row.id, &permissions)
        .await?;

    // 更新最后登录时间 & 写审计日志
    let now = Utc::now();
    sqlx::query("UPDATE users SET last_login_at = $1 WHERE id = $2")
        .bind(now)
        .bind(row.id)
        .execute(pool)
        .await?;

    let _ = record_audit(
        pool,
        AuditEntry {
            user_id: Some(row.id),
            username: &row.username,
            real_name: Some(&row.real_name),
            action: "LOGIN",
            resource: "auth",
            resource_id: Some(row.id.to_string()),
            before_json: None,
            after_json: Some(json!({
                "account_set": account_set.as_str(),
                "account_set_name": account_set.display_name(),
                "permission_count": permissions.len(),
                "roles": roles.iter().map(|r| &r.code).collect::<Vec<_>>()
            })),
            ip,
            user_agent: ua,
        },
    )
    .await;

    Ok(Json(LoginResponse {
        token,
        expires_at: claims.exp,
        account_set,
        account_set_name: account_set.display_name(),
        user: UserProfile {
            id: row.id,
            employee_no: row.employee_no,
            username: row.username,
            real_name: row.real_name,
            company_name: row.company_name,
            department_id: row.department_id,
            department_name: row.department_name,
            position_id: row.position_id,
            position_name: row.position_name,
            hire_date: row.hire_date,
            phone: row.phone,
            email: row.email,
            is_reviewer: row.is_reviewer,
            is_active: row.is_active,
            last_login_at: Some(now),
            roles,
        },
        permissions,
    }))
}

pub async fn logout(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<serde_json::Value>> {
    let now = Utc::now().timestamp();
    let remaining = (actor.exp - now).max(60) as u64;
    state.redis.revoke_session(&actor.jti, remaining).await?;

    let pool = actor.pool(&state);
    let _ = record_user_audit(
        pool,
        &actor,
        "LOGOUT",
        "auth",
        Some(actor.user_id.to_string()),
        None,
        Some(json!({ "account_set": actor.account_set.as_str() })),
    )
    .await;

    Ok(Json(json!({ "message": "已安全退出登录" })))
}

pub async fn me(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<serde_json::Value>> {
    let pool = actor.pool(&state);

    let row: Option<UserAuthRow> = sqlx::query_as(
        r#"
        SELECT u.id, u.employee_no, u.username, u.real_name, u.password_hash,
               u.company_name, u.department_id, d.name AS department_name,
               u.position_id, p.name AS position_name, u.hire_date,
               u.phone, u.email, u.is_reviewer, u.is_active, u.last_login_at
        FROM users u
        LEFT JOIN departments d ON d.id = u.department_id
        LEFT JOIN positions p ON p.id = u.position_id
        WHERE u.id = $1
        "#,
    )
    .bind(actor.user_id)
    .fetch_optional(pool)
    .await?;

    let row = row.ok_or_else(|| ApiError::NotFound("当前用户信息不存在".to_string()))?;

    let role_rows: Vec<(Uuid, String, String)> = sqlx::query_as(
        r#"
        SELECT r.id, r.code, r.name
        FROM roles r
        INNER JOIN user_roles ur ON ur.role_id = r.id
        WHERE ur.user_id = $1 AND r.is_active = TRUE
        ORDER BY r.code
        "#,
    )
    .bind(row.id)
    .fetch_all(pool)
    .await?;

    let roles: Vec<RoleBrief> = role_rows
        .into_iter()
        .map(|(id, code, name)| RoleBrief { id, code, name })
        .collect();

    Ok(Json(json!({
        "account_set": actor.account_set,
        "account_set_name": actor.account_set.display_name(),
        "user": UserProfile {
            id: row.id,
            employee_no: row.employee_no,
            username: row.username,
            real_name: row.real_name,
            company_name: row.company_name,
            department_id: row.department_id,
            department_name: row.department_name,
            position_id: row.position_id,
            position_name: row.position_name,
            hire_date: row.hire_date,
            phone: row.phone,
            email: row.email,
            is_reviewer: row.is_reviewer,
            is_active: row.is_active,
            last_login_at: row.last_login_at,
            roles,
        },
        "permissions": actor.permissions,
    })))
}
