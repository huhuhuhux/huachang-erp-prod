use sqlx::PgPool;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};

/// 核心管理权限点，用于防自锁保护（系统中至少必须保留 1 名启用账号拥有该权限）
pub const PERM_ROLE_MANAGE: &str = "system:role:manage";

/// 纯领域白名单权限判定函数（未授权即拒绝）
pub fn has_permission(user_permissions: &[String], required: &str) -> bool {
    user_permissions.iter().any(|p| p == required)
}

/// 纯领域多权限（任一满足）判定
pub fn has_any_permission(user_permissions: &[String], required: &[&str]) -> bool {
    required.iter().any(|req| has_permission(user_permissions, req))
}

/// 防自锁检查核心规则：判断移除后是否仍存在 >= 1 名启用账号拥有 `system:role:manage`
pub fn validate_role_manage_remains(remaining_active_holders: i64) -> ApiResult<()> {
    if remaining_active_holders <= 0 {
        return Err(ApiError::Conflict(
            "防自锁保护：操作被拒绝，系统中至少必须保留 1 名启用状态且具备「角色权限管理」权限的管理员账号".to_string(),
        ));
    }
    Ok(())
}

/// 从数据库加载某用户的白名单权限集合
pub async fn load_user_permissions_from_db(pool: &PgPool, user_id: Uuid) -> ApiResult<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"
        SELECT DISTINCT p.code
        FROM permissions p
        INNER JOIN role_permissions rp ON rp.permission_id = p.id
        INNER JOIN roles r ON r.id = rp.role_id AND r.is_active = TRUE
        INNER JOIN user_roles ur ON ur.role_id = r.id
        INNER JOIN users u ON u.id = ur.user_id AND u.is_active = TRUE
        WHERE ur.user_id = $1
        ORDER BY p.code
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// 统计当前系统中仍拥有 `system:role:manage` 权限的启用用户数，支持排除指定用户
pub async fn count_active_role_managers_excluding_user(
    pool: &PgPool,
    exclude_user_id: Uuid,
) -> ApiResult<i64> {
    let count: (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(DISTINCT u.id)
        FROM users u
        INNER JOIN user_roles ur ON ur.user_id = u.id
        INNER JOIN roles r ON r.id = ur.role_id AND r.is_active = TRUE
        INNER JOIN role_permissions rp ON rp.role_id = r.id
        INNER JOIN permissions p ON p.id = rp.permission_id
        WHERE u.is_active = TRUE
          AND u.id <> $1
          AND p.code = $2
        "#,
    )
    .bind(exclude_user_id)
    .bind(PERM_ROLE_MANAGE)
    .fetch_one(pool)
    .await?;

    Ok(count.0)
}

/// 统计如果排除某个角色，还剩多少启用用户拥有 `system:role:manage`
pub async fn count_active_role_managers_excluding_role(
    pool: &PgPool,
    exclude_role_id: Uuid,
) -> ApiResult<i64> {
    let count: (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(DISTINCT u.id)
        FROM users u
        INNER JOIN user_roles ur ON ur.user_id = u.id
        INNER JOIN roles r ON r.id = ur.role_id AND r.is_active = TRUE
        INNER JOIN role_permissions rp ON rp.role_id = r.id
        INNER JOIN permissions p ON p.id = rp.permission_id
        WHERE u.is_active = TRUE
          AND r.id <> $1
          AND p.code = $2
        "#,
    )
    .bind(exclude_role_id)
    .bind(PERM_ROLE_MANAGE)
    .fetch_one(pool)
    .await?;

    Ok(count.0)
}

/// 统计如果替换某个用户的角色列表，还剩多少启用用户拥有 `system:role:manage`
pub async fn count_active_role_managers_after_user_role_change(
    pool: &PgPool,
    target_user_id: Uuid,
    new_role_ids: &[Uuid],
) -> ApiResult<i64> {
    let others = count_active_role_managers_excluding_user(pool, target_user_id).await?;
    if others > 0 {
        return Ok(others);
    }
    if new_role_ids.is_empty() {
        return Ok(0);
    }
    let self_keeps: (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(DISTINCT r.id)
        FROM roles r
        INNER JOIN role_permissions rp ON rp.role_id = r.id
        INNER JOIN permissions p ON p.id = rp.permission_id
        WHERE r.is_active = TRUE
          AND r.id = ANY($1)
          AND p.code = $2
        "#,
    )
    .bind(new_role_ids)
    .bind(PERM_ROLE_MANAGE)
    .fetch_one(pool)
    .await?;

    Ok(if self_keeps.0 > 0 { 1 } else { 0 })
}
