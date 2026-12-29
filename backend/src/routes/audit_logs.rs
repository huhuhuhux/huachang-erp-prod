use axum::{
    extract::{Query, State},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::ApiResult;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct AuditLogQuery {
    pub username: Option<String>,
    pub action: Option<String>,
    pub resource: Option<String>,
    pub keyword: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AuditLogRow {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub username: String,
    pub real_name: Option<String>,
    pub action: String,
    pub resource: String,
    pub resource_id: Option<String>,
    pub before_json: Option<Value>,
    pub after_json: Option<Value>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_audit_logs(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<AuditLogQuery>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("system:audit:view")?;
    let pool = actor.pool(&state);

    let page = q.page.unwrap_or(1).max(1);
    let page_size = q.page_size.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * page_size;

    let username = q.username.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let action = q.action.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let resource = q.resource.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let kw = q
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s));

    let total: (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM audit_logs
        WHERE ($1::TEXT IS NULL OR username = $1)
          AND ($2::TEXT IS NULL OR action = $2)
          AND ($3::TEXT IS NULL OR resource = $3)
          AND ($4::TIMESTAMPTZ IS NULL OR created_at >= $4)
          AND ($5::TIMESTAMPTZ IS NULL OR created_at <= $5)
          AND ($6::TEXT IS NULL OR username ILIKE $6 OR COALESCE(real_name, '') ILIKE $6
               OR COALESCE(resource_id, '') ILIKE $6 OR COALESCE(after_json::text, '') ILIKE $6
               OR COALESCE(before_json::text, '') ILIKE $6)
        "#,
    )
    .bind(username)
    .bind(action)
    .bind(resource)
    .bind(q.start_time)
    .bind(q.end_time)
    .bind(&kw)
    .fetch_one(pool)
    .await?;

    let items: Vec<AuditLogRow> = sqlx::query_as(
        r#"
        SELECT id, user_id, username, real_name, action, resource, resource_id,
               before_json, after_json, ip, user_agent, created_at
        FROM audit_logs
        WHERE ($1::TEXT IS NULL OR username = $1)
          AND ($2::TEXT IS NULL OR action = $2)
          AND ($3::TEXT IS NULL OR resource = $3)
          AND ($4::TIMESTAMPTZ IS NULL OR created_at >= $4)
          AND ($5::TIMESTAMPTZ IS NULL OR created_at <= $5)
          AND ($6::TEXT IS NULL OR username ILIKE $6 OR COALESCE(real_name, '') ILIKE $6
               OR COALESCE(resource_id, '') ILIKE $6 OR COALESCE(after_json::text, '') ILIKE $6
               OR COALESCE(before_json::text, '') ILIKE $6)
        ORDER BY created_at DESC
        LIMIT $7 OFFSET $8
        "#,
    )
    .bind(username)
    .bind(action)
    .bind(resource)
    .bind(q.start_time)
    .bind(q.end_time)
    .bind(&kw)
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok(Json(json!({
        "items": items,
        "total": total.0,
        "page": page,
        "page_size": page_size
    })))
}
