use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::rbac::{
    count_active_role_managers_excluding_role, validate_role_manage_remains, PERM_ROLE_MANAGE,
};
use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

#[derive(Debug, Serialize, FromRow)]
pub struct RoleRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    pub data_scope: String,
    pub is_system: bool,
    pub is_active: bool,
    pub user_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct RoleWithPermissions {
    #[serde(flatten)]
    pub role: RoleRow,
    pub permission_codes: Vec<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PermissionRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub module: String,
    pub module_name: String,
    pub perm_type: String,
    pub sort_order: i32,
}

#[derive(Debug, Serialize)]
pub struct PermissionModuleGroup {
    pub module: String,
    pub module_name: String,
    pub permissions: Vec<PermissionRow>,
}

#[derive(Debug, Deserialize)]
pub struct CreateRoleRequest {
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    pub data_scope: Option<String>,
    pub permission_codes: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateRoleRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub data_scope: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct AssignPermissionsRequest {
    pub permission_codes: Vec<String>,
}

pub async fn list_roles(
    State(state): State<AppState>,
    actor: AuthUser,
) -> ApiResult<Json<Vec<RoleWithPermissions>>> {
    actor.require_any_perm(&["system:role:view", "system:user:view"])?;
    let pool = actor.pool(&state);

    let rows: Vec<RoleRow> = sqlx::query_as(
        r#"
        SELECT r.id, r.code, r.name, r.description, r.data_scope,
               r.is_system, r.is_active,
               (SELECT COUNT(*) FROM user_roles ur WHERE ur.role_id = r.id) AS user_count,
               r.created_at, r.updated_at
        FROM roles r
        ORDER BY r.is_system DESC, r.code ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    let links: Vec<(Uuid, String)> = sqlx::query_as(
        r#"
        SELECT rp.role_id, p.code
        FROM role_permissions rp
        INNER JOIN permissions p ON p.id = rp.permission_id
        ORDER BY p.sort_order ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|role| {
            let permission_codes = links
                .iter()
                .filter(|(rid, _)| *rid == role.id)
                .map(|(_, code)| code.clone())
                .collect();
            RoleWithPermissions {
                role,
                permission_codes,
            }
        })
        .collect();

    Ok(Json(items))
}

pub async fn list_permissions(
    State(state): State<AppState>,
    actor: AuthUser,
) -> ApiResult<Json<Vec<PermissionModuleGroup>>> {
    actor.require_perm("system:role:view")?;
    let pool = actor.pool(&state);

    let rows: Vec<PermissionRow> = sqlx::query_as(
        r#"
        SELECT id, code, name, module, module_name, perm_type, sort_order
        FROM permissions
        ORDER BY sort_order ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    let mut groups: Vec<PermissionModuleGroup> = Vec::new();
    for row in rows {
        if let Some(g) = groups.iter_mut().find(|g| g.module == row.module) {
            g.permissions.push(row);
        } else {
            groups.push(PermissionModuleGroup {
                module: row.module.clone(),
                module_name: row.module_name.clone(),
                permissions: vec![row],
            });
        }
    }

    Ok(Json(groups))
}

pub async fn create_role(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateRoleRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:role:manage")?;
    let code = req.code.trim();
    let name = req.name.trim();
    if code.is_empty() || name.is_empty() {
        return Err(ApiError::BadRequest("角色编码和名称不能为空".to_string()));
    }
    let data_scope = req.data_scope.as_deref().unwrap_or("DEPT");
    if !matches!(data_scope, "ALL" | "DEPT" | "SELF") {
        return Err(ApiError::BadRequest("数据范围仅允许 ALL / DEPT / SELF".to_string()));
    }

    let pool = actor.pool(&state);
    let id = Uuid::new_v4();

    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"
        INSERT INTO roles (id, code, name, description, data_scope, is_system, is_active)
        VALUES ($1, $2, $3, $4, $5, FALSE, TRUE)
        "#,
    )
    .bind(id)
    .bind(code)
    .bind(name)
    .bind(req.description.as_deref())
    .bind(data_scope)
    .execute(&mut *tx)
    .await?;

    if let Some(ref codes) = req.permission_codes {
        for pcode in codes {
            sqlx::query(
                r#"
                INSERT INTO role_permissions (role_id, permission_id)
                SELECT $1, id FROM permissions WHERE code = $2
                ON CONFLICT DO NOTHING
                "#,
            )
            .bind(id)
            .bind(pcode)
            .execute(&mut *tx)
            .await?;
        }
    }
    record_user_audit_tx(
        &mut tx,
        &actor,
        "CREATE",
        "role",
        Some(id.to_string()),
        None,
        Some(json!({ "code": code, "name": name, "data_scope": data_scope, "permission_codes": req.permission_codes })),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({ "id": id, "message": "角色创建成功" })))
}

pub async fn update_role(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRoleRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:role:manage")?;
    let pool = actor.pool(&state);

    let before: Option<(String, String, Option<String>, String, bool, bool)> = sqlx::query_as(
        "SELECT code, name, description, data_scope, is_system, is_active FROM roles WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    let (code, old_name, old_desc, old_scope, _is_system, old_active) =
        before.ok_or_else(|| ApiError::NotFound("角色不存在".to_string()))?;

    // 防自锁：停用角色前检查是否还有其他角色保留 system:role:manage
    if let Some(false) = req.is_active {
        let remaining = count_active_role_managers_excluding_role(pool, id).await?;
        validate_role_manage_remains(remaining)?;
    }

    let new_name = req.name.map(|s| s.trim().to_string()).unwrap_or(old_name.clone());
    if new_name.is_empty() {
        return Err(ApiError::BadRequest("角色名称不能为空".to_string()));
    }
    let new_scope = req.data_scope.unwrap_or(old_scope.clone());
    if !matches!(new_scope.as_str(), "ALL" | "DEPT" | "SELF") {
        return Err(ApiError::BadRequest("数据范围仅允许 ALL / DEPT / SELF".to_string()));
    }
    let new_desc = req.description.or(old_desc.clone());
    let new_active = req.is_active.unwrap_or(old_active);

    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"
        UPDATE roles
        SET name = $1, description = $2, data_scope = $3, is_active = $4, updated_at = NOW()
        WHERE id = $5
        "#,
    )
    .bind(&new_name)
    .bind(new_desc.as_deref())
    .bind(&new_scope)
    .bind(new_active)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    let affected_users: Vec<Uuid> =
        sqlx::query_scalar("SELECT user_id FROM user_roles WHERE role_id = $1")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "UPDATE",
        "role",
        Some(id.to_string()),
        Some(json!({ "code": code, "name": old_name, "data_scope": old_scope, "is_active": old_active })),
        Some(json!({ "code": code, "name": new_name, "data_scope": new_scope, "is_active": new_active })),
    )
    .await?;
    tx.commit().await?;

    let _ = state
        .redis
        .invalidate_users_permissions(actor.account_set, &affected_users)
        .await;

    Ok(Json(json!({ "message": "角色已更新" })))
}

pub async fn assign_permissions(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<AssignPermissionsRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:role:manage")?;
    let pool = actor.pool(&state);

    let role_info: Option<(String, String)> =
        sqlx::query_as("SELECT code, name FROM roles WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    let (code, name) = role_info.ok_or_else(|| ApiError::NotFound("角色不存在".to_string()))?;

    // 防自锁检查：如果新权限集合移除了 system:role:manage，则必须还有其他角色的用户保留该权限
    let keeps_role_manage = req
        .permission_codes
        .iter()
        .any(|p| p == PERM_ROLE_MANAGE);
    if !keeps_role_manage {
        let remaining = count_active_role_managers_excluding_role(pool, id).await?;
        validate_role_manage_remains(remaining)?;
    }

    let before_perms: Vec<String> = sqlx::query_scalar(
        "SELECT p.code FROM permissions p INNER JOIN role_permissions rp ON rp.permission_id = p.id WHERE rp.role_id = $1 ORDER BY p.code",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM role_permissions WHERE role_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    for pcode in &req.permission_codes {
        sqlx::query(
            r#"
            INSERT INTO role_permissions (role_id, permission_id)
            SELECT $1, id FROM permissions WHERE code = $2
            ON CONFLICT DO NOTHING
            "#,
        )
        .bind(id)
        .bind(pcode)
        .execute(&mut *tx)
        .await?;
    }
    let after_perms: Vec<String> = sqlx::query_scalar(
        "SELECT p.code FROM permissions p INNER JOIN role_permissions rp ON rp.permission_id = p.id WHERE rp.role_id = $1 ORDER BY p.code",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    let affected_users: Vec<Uuid> =
        sqlx::query_scalar("SELECT user_id FROM user_roles WHERE role_id = $1")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "ASSIGN_PERMISSIONS",
        "role",
        Some(id.to_string()),
        Some(json!({ "code": code, "name": name, "permission_count": before_perms.len(), "permissions": before_perms })),
        Some(json!({ "code": code, "name": name, "permission_count": after_perms.len(), "permissions": after_perms })),
    )
    .await?;
    tx.commit().await?;

    // 实时失效该角色下所有用户的 Redis 权限缓存
    state
        .redis
        .invalidate_users_permissions(actor.account_set, &affected_users)
        .await?;

    Ok(Json(json!({
        "message": "角色权限已保存，受影响账号的 Redis 权限缓存已实时刷新",
        "affected_users": affected_users.len()
    })))
}

pub async fn delete_role(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<serde_json::Value>> {
    actor.require_perm("system:role:manage")?;
    let pool = actor.pool(&state);

    let role_info: Option<(String, String, bool)> =
        sqlx::query_as("SELECT code, name, is_system FROM roles WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    let (code, name, is_system) =
        role_info.ok_or_else(|| ApiError::NotFound("角色不存在".to_string()))?;

    if is_system {
        return Err(ApiError::Conflict("系统内置核心角色不允许删除".to_string()));
    }

    let remaining = count_active_role_managers_excluding_role(pool, id).await?;
    validate_role_manage_remains(remaining)?;

    let mut tx = pool.begin().await?;
    let affected_users: Vec<Uuid> =
        sqlx::query_scalar("SELECT user_id FROM user_roles WHERE role_id = $1")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;

    sqlx::query("DELETE FROM roles WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "DELETE",
        "role",
        Some(id.to_string()),
        Some(json!({ "code": code, "name": name })),
        None,
    )
    .await?;
    tx.commit().await?;

    let _ = state
        .redis
        .invalidate_users_permissions(actor.account_set, &affected_users)
        .await;

    Ok(Json(json!({ "message": "角色已删除" })))
}
