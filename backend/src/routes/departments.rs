use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

#[derive(Debug, Serialize, FromRow)]
pub struct DepartmentItem {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub parent_id: Option<Uuid>,
    pub sort_order: i32,
    pub manager_user_id: Option<Uuid>,
    pub manager_name: Option<String>,
    pub is_active: bool,
    pub description: Option<String>,
    pub user_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateDepartmentRequest {
    pub code: String,
    pub name: String,
    pub parent_id: Option<Uuid>,
    pub sort_order: Option<i32>,
    pub manager_user_id: Option<Uuid>,
    pub description: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateDepartmentRequest {
    pub name: Option<String>,
    pub parent_id: Option<Uuid>,
    pub sort_order: Option<i32>,
    pub manager_user_id: Option<Uuid>,
    pub description: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PositionItem {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub department_id: Option<Uuid>,
    pub department_name: Option<String>,
    pub managed_department_ids: Vec<Uuid>,
    pub description: Option<String>,
    pub is_active: bool,
    pub user_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePositionRequest {
    pub code: String,
    pub name: String,
    pub department_id: Option<Uuid>,
    pub managed_department_ids: Option<Vec<Uuid>>,
    pub description: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePositionRequest {
    pub name: Option<String>,
    pub department_id: Option<Uuid>,
    pub managed_department_ids: Option<Vec<Uuid>>,
    pub description: Option<String>,
    pub is_active: Option<bool>,
}

pub async fn list_departments(
    State(state): State<AppState>,
    actor: AuthUser,
) -> ApiResult<Json<Vec<DepartmentItem>>> {
    actor.require_any_perm(&["system:dept:view", "system:user:view"])?;
    let pool = actor.pool(&state);

    let rows: Vec<DepartmentItem> = sqlx::query_as(
        r#"
        SELECT d.id, d.code, d.name, d.parent_id, d.sort_order,
               d.manager_user_id, m.real_name AS manager_name,
               d.is_active, d.description,
               (SELECT COUNT(*) FROM users u WHERE u.department_id = d.id) AS user_count,
               d.created_at, d.updated_at
        FROM departments d
        LEFT JOIN users m ON m.id = d.manager_user_id
        ORDER BY d.sort_order ASC, d.code ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(Json(rows))
}

pub async fn create_department(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateDepartmentRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:dept:manage")?;
    let code = req.code.trim();
    let name = req.name.trim();
    if code.is_empty() || name.is_empty() {
        return Err(ApiError::BadRequest("部门编码和名称不能为空".to_string()));
    }

    let pool = actor.pool(&state);
    let id = Uuid::new_v4();
    let sort_order = req.sort_order.unwrap_or(100);
    let is_active = req.is_active.unwrap_or(true);

    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"
        INSERT INTO departments (id, code, name, parent_id, sort_order, manager_user_id, description, is_active)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(code)
    .bind(name)
    .bind(req.parent_id)
    .bind(sort_order)
    .bind(req.manager_user_id)
    .bind(req.description.as_deref())
    .bind(is_active)
    .execute(&mut *tx)
    .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "CREATE",
        "department",
        Some(id.to_string()),
        None,
        Some(json!({ "code": code, "name": name, "parent_id": req.parent_id })),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({ "id": id, "message": "部门创建成功" })))
}

pub async fn update_department(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateDepartmentRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:dept:manage")?;
    if req.parent_id == Some(id) {
        return Err(ApiError::BadRequest("上级部门不能设置为自身".to_string()));
    }

    let pool = actor.pool(&state);
    let before: Option<(String, String, Option<Uuid>, i32, Option<Uuid>, Option<String>, bool)> =
        sqlx::query_as(
            "SELECT code, name, parent_id, sort_order, manager_user_id, description, is_active FROM departments WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(pool)
        .await?;

    let (code, old_name, old_parent, old_sort, old_mgr, old_desc, old_active) =
        before.ok_or_else(|| ApiError::NotFound("部门不存在".to_string()))?;

    let new_name = req.name.map(|s| s.trim().to_string()).unwrap_or(old_name.clone());
    if new_name.is_empty() {
        return Err(ApiError::BadRequest("部门名称不能为空".to_string()));
    }
    let new_parent = if req.parent_id.is_some() { req.parent_id } else { old_parent };
    let new_sort = req.sort_order.unwrap_or(old_sort);
    let new_mgr = if req.manager_user_id.is_some() { req.manager_user_id } else { old_mgr };
    let new_desc = req.description.or(old_desc.clone());
    let new_active = req.is_active.unwrap_or(old_active);

    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"
        UPDATE departments
        SET name = $1, parent_id = $2, sort_order = $3, manager_user_id = $4,
            description = $5, is_active = $6, updated_at = NOW()
        WHERE id = $7
        "#,
    )
    .bind(&new_name)
    .bind(new_parent)
    .bind(new_sort)
    .bind(new_mgr)
    .bind(new_desc.as_deref())
    .bind(new_active)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "UPDATE",
        "department",
        Some(id.to_string()),
        Some(json!({ "code": code, "name": old_name, "sort_order": old_sort, "is_active": old_active, "description": old_desc })),
        Some(json!({ "code": code, "name": new_name, "sort_order": new_sort, "is_active": new_active, "description": new_desc })),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({ "message": "部门更新成功" })))
}

pub async fn delete_department(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:dept:manage")?;
    let pool = actor.pool(&state);

    let before: Option<(String, String)> =
        sqlx::query_as("SELECT code, name FROM departments WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    let (code, name) = before.ok_or_else(|| ApiError::NotFound("部门不存在".to_string()))?;

    let (child_cnt,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM departments WHERE parent_id = $1")
            .bind(id)
            .fetch_one(pool)
            .await?;
    if child_cnt > 0 {
        return Err(ApiError::Conflict("该部门下存在子部门，请先移除或调整子部门".to_string()));
    }

    let (user_cnt,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM users WHERE department_id = $1")
            .bind(id)
            .fetch_one(pool)
            .await?;
    if user_cnt > 0 {
        return Err(ApiError::Conflict(format!(
            "该部门下尚有 {} 名员工，请先调整员工部门后再删除",
            user_cnt
        )));
    }

    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM departments WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "DELETE",
        "department",
        Some(id.to_string()),
        Some(json!({ "code": code, "name": name })),
        None,
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({ "message": "部门已删除" })))
}

pub async fn list_positions(
    State(state): State<AppState>,
    actor: AuthUser,
) -> ApiResult<Json<Vec<PositionItem>>> {
    actor.require_any_perm(&["system:position:view", "system:dept:view", "system:user:view"])?;
    let pool = actor.pool(&state);

    let rows: Vec<PositionItem> = sqlx::query_as(
        r#"
        SELECT p.id, p.code, p.name, p.department_id, d.name AS department_name,
               p.managed_department_ids, p.description, p.is_active,
               (SELECT COUNT(*) FROM users u WHERE u.position_id = p.id) AS user_count,
               p.created_at, p.updated_at
        FROM positions p
        LEFT JOIN departments d ON d.id = p.department_id
        ORDER BY p.code ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(Json(rows))
}

pub async fn create_position(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreatePositionRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:position:manage")?;
    let code = req.code.trim();
    let name = req.name.trim();
    if code.is_empty() || name.is_empty() {
        return Err(ApiError::BadRequest("岗位编码和名称不能为空".to_string()));
    }

    let pool = actor.pool(&state);
    let id = Uuid::new_v4();
    let managed = req.managed_department_ids.unwrap_or_default();
    let is_active = req.is_active.unwrap_or(true);

    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"
        INSERT INTO positions (id, code, name, department_id, managed_department_ids, description, is_active)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(code)
    .bind(name)
    .bind(req.department_id)
    .bind(&managed)
    .bind(req.description.as_deref())
    .bind(is_active)
    .execute(&mut *tx)
    .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "CREATE",
        "position",
        Some(id.to_string()),
        None,
        Some(json!({ "code": code, "name": name, "department_id": req.department_id, "managed_department_ids": managed })),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({ "id": id, "message": "岗位创建成功" })))
}

pub async fn update_position(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdatePositionRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:position:manage")?;
    let pool = actor.pool(&state);

    let before: Option<(String, String, Option<Uuid>, Vec<Uuid>, Option<String>, bool)> =
        sqlx::query_as(
            "SELECT code, name, department_id, managed_department_ids, description, is_active FROM positions WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(pool)
        .await?;

    let (code, old_name, old_dept, old_managed, old_desc, old_active) =
        before.ok_or_else(|| ApiError::NotFound("岗位不存在".to_string()))?;

    let new_name = req.name.map(|s| s.trim().to_string()).unwrap_or(old_name.clone());
    if new_name.is_empty() {
        return Err(ApiError::BadRequest("岗位名称不能为空".to_string()));
    }
    let new_dept = if req.department_id.is_some() { req.department_id } else { old_dept };
    let new_managed = req.managed_department_ids.unwrap_or(old_managed.clone());
    let new_desc = req.description.or(old_desc.clone());
    let new_active = req.is_active.unwrap_or(old_active);

    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"
        UPDATE positions
        SET name = $1, department_id = $2, managed_department_ids = $3,
            description = $4, is_active = $5, updated_at = NOW()
        WHERE id = $6
        "#,
    )
    .bind(&new_name)
    .bind(new_dept)
    .bind(&new_managed)
    .bind(new_desc.as_deref())
    .bind(new_active)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "UPDATE",
        "position",
        Some(id.to_string()),
        Some(json!({ "code": code, "name": old_name, "managed_department_ids": old_managed, "is_active": old_active })),
        Some(json!({ "code": code, "name": new_name, "managed_department_ids": new_managed, "is_active": new_active })),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({ "message": "岗位更新成功" })))
}

pub async fn delete_position(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:position:manage")?;
    let pool = actor.pool(&state);

    let before: Option<(String, String)> =
        sqlx::query_as("SELECT code, name FROM positions WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    let (code, name) = before.ok_or_else(|| ApiError::NotFound("岗位不存在".to_string()))?;

    let (user_cnt,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM users WHERE position_id = $1")
            .bind(id)
            .fetch_one(pool)
            .await?;
    if user_cnt > 0 {
        return Err(ApiError::Conflict(format!(
            "该岗位下尚有 {} 名员工，请先调整员工岗位后再删除",
            user_cnt
        )));
    }

    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM positions WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "DELETE",
        "position",
        Some(id.to_string()),
        Some(json!({ "code": code, "name": name })),
        None,
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({ "message": "岗位已删除" })))
}
