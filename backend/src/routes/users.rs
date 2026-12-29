use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::auth::hash_password;
use crate::domain::rbac::{
    count_active_role_managers_after_user_role_change,
    count_active_role_managers_excluding_user, validate_role_manage_remains,
};
use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

/// 区分「字段未传 (None)」与「显式传 null 清空 (Some(None))」
fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Some(Option::deserialize(deserializer)?))
}

#[derive(Debug, Deserialize)]
pub struct UserListQuery {
    pub keyword: Option<String>,
    pub department_id: Option<Uuid>,
    pub is_active: Option<bool>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct UserListRow {
    pub id: Uuid,
    pub employee_no: String,
    pub username: String,
    pub real_name: String,
    pub department_id: Option<Uuid>,
    pub department_name: Option<String>,
    pub position_id: Option<Uuid>,
    pub position_name: Option<String>,
    pub company_name: String,
    pub hire_date: Option<NaiveDate>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub is_reviewer: bool,
    pub is_active: bool,
    pub last_login_at: Option<DateTime<Utc>>,
    pub remark: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct UserRoleInfo {
    pub id: Uuid,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct UserDetailResponse {
    #[serde(flatten)]
    pub user: UserListRow,
    pub roles: Vec<UserRoleInfo>,
}

#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub employee_no: String,
    pub username: String,
    pub real_name: String,
    pub password: Option<String>,
    pub department_id: Option<Uuid>,
    pub position_id: Option<Uuid>,
    pub company_name: Option<String>,
    pub hire_date: Option<NaiveDate>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub is_reviewer: Option<bool>,
    pub is_active: Option<bool>,
    pub remark: Option<String>,
    pub role_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateUserRequest {
    pub employee_no: Option<String>,
    pub real_name: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub department_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub position_id: Option<Option<Uuid>>,
    pub company_name: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub hire_date: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub phone: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub email: Option<Option<String>>,
    pub is_reviewer: Option<bool>,
    pub is_active: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub remark: Option<Option<String>>,
}

#[derive(Debug, Deserialize)]
pub struct ResetPasswordRequest {
    pub new_password: String,
}

#[derive(Debug, Deserialize)]
pub struct AssignRolesRequest {
    pub role_ids: Vec<Uuid>,
}

pub async fn list_users(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<UserListQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:user:view")?;
    let pool = actor.pool(&state);

    let page = q.page.unwrap_or(1).max(1);
    let page_size = q.page_size.unwrap_or(50).clamp(1, 200);
    let offset = (page - 1) * page_size;
    let kw = q
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s));

    let total: (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM users u
        WHERE ($1::TEXT IS NULL OR u.username ILIKE $1 OR u.real_name ILIKE $1 OR u.employee_no ILIKE $1 OR COALESCE(u.phone, '') ILIKE $1)
          AND ($2::UUID IS NULL OR u.department_id = $2)
          AND ($3::BOOLEAN IS NULL OR u.is_active = $3)
        "#,
    )
    .bind(&kw)
    .bind(q.department_id)
    .bind(q.is_active)
    .fetch_one(pool)
    .await?;

    let rows: Vec<UserListRow> = sqlx::query_as(
        r#"
        SELECT u.id, u.employee_no, u.username, u.real_name,
               u.department_id, d.name AS department_name,
               u.position_id, p.name AS position_name,
               u.company_name, u.hire_date, u.phone, u.email,
               u.is_reviewer, u.is_active, u.last_login_at, u.remark,
               u.created_at, u.updated_at
        FROM users u
        LEFT JOIN departments d ON d.id = u.department_id
        LEFT JOIN positions p ON p.id = u.position_id
        WHERE ($1::TEXT IS NULL OR u.username ILIKE $1 OR u.real_name ILIKE $1 OR u.employee_no ILIKE $1 OR COALESCE(u.phone, '') ILIKE $1)
          AND ($2::UUID IS NULL OR u.department_id = $2)
          AND ($3::BOOLEAN IS NULL OR u.is_active = $3)
        ORDER BY CASE WHEN u.username = 'admin' THEN 0 ELSE 1 END, u.employee_no ASC
        LIMIT $4 OFFSET $5
        "#,
    )
    .bind(&kw)
    .bind(q.department_id)
    .bind(q.is_active)
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    let user_ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let role_links: Vec<(Uuid, Uuid, String, String)> = if user_ids.is_empty() {
        vec![]
    } else {
        sqlx::query_as(
            r#"
            SELECT ur.user_id, r.id, r.code, r.name
            FROM user_roles ur
            INNER JOIN roles r ON r.id = ur.role_id
            WHERE ur.user_id = ANY($1)
            ORDER BY r.code
            "#,
        )
        .bind(&user_ids)
        .fetch_all(pool)
        .await?
    };

    let items: Vec<UserDetailResponse> = rows
        .into_iter()
        .map(|u| {
            let roles = role_links
                .iter()
                .filter(|(uid, _, _, _)| *uid == u.id)
                .map(|(_, rid, code, name)| UserRoleInfo {
                    id: *rid,
                    code: code.clone(),
                    name: name.clone(),
                })
                .collect();
            UserDetailResponse { user: u, roles }
        })
        .collect();

    Ok(Json(json!({
        "items": items,
        "total": total.0,
        "page": page,
        "page_size": page_size
    })))
}

pub async fn get_user(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<UserDetailResponse>> {
    actor.require_perm("system:user:view")?;
    let pool = actor.pool(&state);

    let row: Option<UserListRow> = sqlx::query_as(
        r#"
        SELECT u.id, u.employee_no, u.username, u.real_name,
               u.department_id, d.name AS department_name,
               u.position_id, p.name AS position_name,
               u.company_name, u.hire_date, u.phone, u.email,
               u.is_reviewer, u.is_active, u.last_login_at, u.remark,
               u.created_at, u.updated_at
        FROM users u
        LEFT JOIN departments d ON d.id = u.department_id
        LEFT JOIN positions p ON p.id = u.position_id
        WHERE u.id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    let user = row.ok_or_else(|| ApiError::NotFound("员工账号不存在".to_string()))?;
    let roles: Vec<(Uuid, String, String)> = sqlx::query_as(
        r#"
        SELECT r.id, r.code, r.name
        FROM user_roles ur
        INNER JOIN roles r ON r.id = ur.role_id
        WHERE ur.user_id = $1
        ORDER BY r.code
        "#,
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    Ok(Json(UserDetailResponse {
        user,
        roles: roles
            .into_iter()
            .map(|(id, code, name)| UserRoleInfo { id, code, name })
            .collect(),
    }))
}

pub async fn create_user(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateUserRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:user:manage")?;
    let employee_no = req.employee_no.trim();
    let username = req.username.trim();
    let real_name = req.real_name.trim();
    if employee_no.is_empty() || username.is_empty() || real_name.is_empty() {
        return Err(ApiError::BadRequest("工号、登录名、姓名均为必填项".to_string()));
    }

    let raw_password = req.password.as_deref().unwrap_or("123456");
    if raw_password.len() < 6 {
        return Err(ApiError::BadRequest("初始密码长度至少为 6 位".to_string()));
    }
    let pw_hash = hash_password(raw_password)?;
    let company_name = req
        .company_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("深圳市华畅医疗创新有限公司");

    let pool = actor.pool(&state);
    let id = Uuid::new_v4();
    let is_reviewer = req.is_reviewer.unwrap_or(false);
    let is_active = req.is_active.unwrap_or(true);

    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"
        INSERT INTO users
            (id, employee_no, username, real_name, password_hash, department_id, position_id,
             company_name, hire_date, phone, email, is_reviewer, is_active, remark)
        VALUES
            ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
        "#,
    )
    .bind(id)
    .bind(employee_no)
    .bind(username)
    .bind(real_name)
    .bind(pw_hash)
    .bind(req.department_id)
    .bind(req.position_id)
    .bind(company_name)
    .bind(req.hire_date)
    .bind(req.phone.as_deref())
    .bind(req.email.as_deref())
    .bind(is_reviewer)
    .bind(is_active)
    .bind(req.remark.as_deref())
    .execute(&mut *tx)
    .await?;

    if let Some(ref role_ids) = req.role_ids {
        if !role_ids.is_empty() {
            actor.require_perm("system:role:manage")?;
            for rid in role_ids {
                sqlx::query(
                    "INSERT INTO user_roles (user_id, role_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
                )
                .bind(id)
                .bind(*rid)
                .execute(&mut *tx)
                .await?;
            }
        }
    }

    // 同事务写审计日志（禁止静默吞错）
    record_user_audit_tx(
        &mut tx,
        &actor,
        "CREATE",
        "user",
        Some(id.to_string()),
        None,
        Some(json!({
            "employee_no": employee_no,
            "username": username,
            "real_name": real_name,
            "company_name": company_name,
            "department_id": req.department_id,
            "position_id": req.position_id,
            "hire_date": req.hire_date,
            "is_reviewer": is_reviewer,
            "is_active": is_active,
            "role_ids": req.role_ids
        })),
    )
    .await?;

    tx.commit().await?;

    Ok(Json(json!({ "id": id, "message": "员工账号创建成功" })))
}

pub async fn update_user(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateUserRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:user:manage")?;
    let pool = actor.pool(&state);

    let before_row: Option<UserListRow> = sqlx::query_as(
        r#"
        SELECT u.id, u.employee_no, u.username, u.real_name,
               u.department_id, d.name AS department_name,
               u.position_id, p.name AS position_name,
               u.company_name, u.hire_date, u.phone, u.email,
               u.is_reviewer, u.is_active, u.last_login_at, u.remark,
               u.created_at, u.updated_at
        FROM users u
        LEFT JOIN departments d ON d.id = u.department_id
        LEFT JOIN positions p ON p.id = u.position_id
        WHERE u.id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    let before = before_row.ok_or_else(|| ApiError::NotFound("员工账号不存在".to_string()))?;

    if let Some(false) = req.is_active {
        if id == actor.user_id {
            return Err(ApiError::Conflict("防自锁保护：禁止停用当前正在使用的登录账号".to_string()));
        }
        let remaining = count_active_role_managers_excluding_user(pool, id).await?;
        validate_role_manage_remains(remaining)?;
    }

    let new_emp_no = req.employee_no.map(|s| s.trim().to_string()).unwrap_or_else(|| before.employee_no.clone());
    let new_real_name = req.real_name.map(|s| s.trim().to_string()).unwrap_or_else(|| before.real_name.clone());
    if new_emp_no.is_empty() || new_real_name.is_empty() {
        return Err(ApiError::BadRequest("工号和姓名不能为空".to_string()));
    }
    let new_dept = match req.department_id {
        Some(v) => v,
        None => before.department_id,
    };
    let new_pos = match req.position_id {
        Some(v) => v,
        None => before.position_id,
    };
    let new_company = req
        .company_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| before.company_name.clone());
    let new_hire = match req.hire_date {
        Some(v) => v,
        None => before.hire_date,
    };
    let new_phone = match req.phone {
        Some(v) => v,
        None => before.phone.clone(),
    };
    let new_email = match req.email {
        Some(v) => v,
        None => before.email.clone(),
    };
    let new_reviewer = req.is_reviewer.unwrap_or(before.is_reviewer);
    let new_active = req.is_active.unwrap_or(before.is_active);
    let new_remark = match req.remark {
        Some(v) => v,
        None => before.remark.clone(),
    };

    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"
        UPDATE users
        SET employee_no = $1, real_name = $2, department_id = $3, position_id = $4,
            company_name = $5, hire_date = $6, phone = $7, email = $8,
            is_reviewer = $9, is_active = $10, remark = $11, updated_at = NOW()
        WHERE id = $12
        "#,
    )
    .bind(&new_emp_no)
    .bind(&new_real_name)
    .bind(new_dept)
    .bind(new_pos)
    .bind(&new_company)
    .bind(new_hire)
    .bind(new_phone.as_deref())
    .bind(new_email.as_deref())
    .bind(new_reviewer)
    .bind(new_active)
    .bind(new_remark.as_deref())
    .bind(id)
    .execute(&mut *tx)
    .await?;

    let action = if new_active != before.is_active {
        "STATUS_CHANGE"
    } else {
        "UPDATE"
    };

    record_user_audit_tx(
        &mut tx,
        &actor,
        action,
        "user",
        Some(id.to_string()),
        Some(json!({
            "employee_no": before.employee_no,
            "username": before.username,
            "real_name": before.real_name,
            "company_name": before.company_name,
            "department_id": before.department_id,
            "position_id": before.position_id,
            "hire_date": before.hire_date,
            "phone": before.phone,
            "email": before.email,
            "is_reviewer": before.is_reviewer,
            "is_active": before.is_active,
            "remark": before.remark
        })),
        Some(json!({
            "employee_no": new_emp_no,
            "username": before.username,
            "real_name": new_real_name,
            "company_name": new_company,
            "department_id": new_dept,
            "position_id": new_pos,
            "hire_date": new_hire,
            "phone": new_phone,
            "email": new_email,
            "is_reviewer": new_reviewer,
            "is_active": new_active,
            "remark": new_remark
        })),
    )
    .await?;

    tx.commit().await?;

    if new_active != before.is_active {
        let _ = state.redis.invalidate_user_permissions(actor.account_set, id).await;
    }

    Ok(Json(json!({ "message": "员工信息已更新" })))
}

pub async fn reset_password(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<ResetPasswordRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:user:reset_password")?;
    if req.new_password.len() < 6 {
        return Err(ApiError::BadRequest("新密码长度至少为 6 位".to_string()));
    }

    let pool = actor.pool(&state);
    let user: Option<(String, String)> =
        sqlx::query_as("SELECT username, real_name FROM users WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    let (username, real_name) = user.ok_or_else(|| ApiError::NotFound("员工账号不存在".to_string()))?;

    let pw_hash = hash_password(&req.new_password)?;
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE users SET password_hash = $1, updated_at = NOW() WHERE id = $2")
        .bind(pw_hash)
        .bind(id)
        .execute(&mut *tx)
        .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "RESET_PASSWORD",
        "user",
        Some(id.to_string()),
        None,
        Some(json!({ "target_username": username, "target_real_name": real_name })),
    )
    .await?;

    tx.commit().await?;

    Ok(Json(json!({ "message": "密码已重置" })))
}

pub async fn assign_roles(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<AssignRolesRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:role:manage")?;
    let pool = actor.pool(&state);

    let exists: Option<(String, String)> =
        sqlx::query_as("SELECT username, real_name FROM users WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    let (username, real_name) = exists.ok_or_else(|| ApiError::NotFound("员工账号不存在".to_string()))?;

    let remaining =
        count_active_role_managers_after_user_role_change(pool, id, &req.role_ids).await?;
    validate_role_manage_remains(remaining)?;

    let before_roles: Vec<String> = sqlx::query_scalar(
        "SELECT r.code FROM roles r INNER JOIN user_roles ur ON ur.role_id = r.id WHERE ur.user_id = $1 ORDER BY r.code",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM user_roles WHERE user_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    for rid in &req.role_ids {
        sqlx::query(
            "INSERT INTO user_roles (user_id, role_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(*rid)
        .execute(&mut *tx)
        .await?;
    }

    let after_roles: Vec<String> = sqlx::query_scalar(
        "SELECT r.code FROM roles r INNER JOIN user_roles ur ON ur.role_id = r.id WHERE ur.user_id = $1 ORDER BY r.code",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "ASSIGN_ROLES",
        "user",
        Some(id.to_string()),
        Some(json!({ "username": username, "real_name": real_name, "roles": before_roles })),
        Some(json!({ "username": username, "real_name": real_name, "roles": after_roles })),
    )
    .await?;

    tx.commit().await?;

    state
        .redis
        .invalidate_user_permissions(actor.account_set, id)
        .await?;

    Ok(Json(json!({ "message": "用户角色已更新，权限缓存已实时刷新" })))
}

pub async fn delete_user(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:user:manage")?;

    if id == actor.user_id {
        return Err(ApiError::Conflict("防自锁保护：禁止删除当前正在登录的管理员账号".to_string()));
    }

    let pool = actor.pool(&state);
    let before: Option<(String, String, String)> =
        sqlx::query_as("SELECT employee_no, username, real_name FROM users WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    let (emp_no, username, real_name) =
        before.ok_or_else(|| ApiError::NotFound("员工账号不存在".to_string()))?;

    let remaining = count_active_role_managers_excluding_user(pool, id).await?;
    validate_role_manage_remains(remaining)?;

    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "DELETE",
        "user",
        Some(id.to_string()),
        Some(json!({ "employee_no": emp_no, "username": username, "real_name": real_name })),
        None,
    )
    .await?;

    tx.commit().await?;

    let _ = state
        .redis
        .invalidate_user_permissions(actor.account_set, id)
        .await;

    Ok(Json(json!({ "message": "员工账号已删除" })))
}
