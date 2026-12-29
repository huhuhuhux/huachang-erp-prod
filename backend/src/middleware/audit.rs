use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::error::ApiResult;
use crate::middleware::auth::AuthUser;

pub struct AuditEntry<'a> {
    pub user_id: Option<Uuid>,
    pub username: &'a str,
    pub real_name: Option<&'a str>,
    pub action: &'a str,
    pub resource: &'a str,
    pub resource_id: Option<String>,
    pub before_json: Option<Value>,
    pub after_json: Option<Value>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
}

/// 独立审计写入（仅用于登录失败、未开启事务的轻量认证日志等场景）
pub async fn record_audit(pool: &PgPool, entry: AuditEntry<'_>) -> ApiResult<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        r#"
        INSERT INTO audit_logs
            (id, user_id, username, real_name, action, resource, resource_id, before_json, after_json, ip, user_agent)
        VALUES
            ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        "#,
    )
    .bind(id)
    .bind(entry.user_id)
    .bind(entry.username)
    .bind(entry.real_name)
    .bind(entry.action)
    .bind(entry.resource)
    .bind(entry.resource_id)
    .bind(entry.before_json)
    .bind(entry.after_json)
    .bind(entry.ip)
    .bind(entry.user_agent)
    .execute(pool)
    .await?;

    Ok(id)
}

/// 同事务审计写入（核心业务强制使用，确保业务变更与审计日志原子提交，禁止静默吞错）
pub async fn record_audit_tx(
    tx: &mut Transaction<'_, Postgres>,
    entry: AuditEntry<'_>,
) -> ApiResult<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        r#"
        INSERT INTO audit_logs
            (id, user_id, username, real_name, action, resource, resource_id, before_json, after_json, ip, user_agent)
        VALUES
            ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        "#,
    )
    .bind(id)
    .bind(entry.user_id)
    .bind(entry.username)
    .bind(entry.real_name)
    .bind(entry.action)
    .bind(entry.resource)
    .bind(entry.resource_id)
    .bind(entry.before_json)
    .bind(entry.after_json)
    .bind(entry.ip)
    .bind(entry.user_agent)
    .execute(&mut **tx)
    .await?;

    Ok(id)
}

pub async fn record_user_audit(
    pool: &PgPool,
    actor: &AuthUser,
    action: &str,
    resource: &str,
    resource_id: Option<String>,
    before_json: Option<Value>,
    after_json: Option<Value>,
) -> ApiResult<Uuid> {
    record_audit(
        pool,
        AuditEntry {
            user_id: Some(actor.user_id),
            username: &actor.username,
            real_name: Some(&actor.real_name),
            action,
            resource,
            resource_id,
            before_json,
            after_json,
            ip: actor.ip.clone(),
            user_agent: actor.user_agent.clone(),
        },
    )
    .await
}

pub async fn record_user_audit_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor: &AuthUser,
    action: &str,
    resource: &str,
    resource_id: Option<String>,
    before_json: Option<Value>,
    after_json: Option<Value>,
) -> ApiResult<Uuid> {
    record_audit_tx(
        tx,
        AuditEntry {
            user_id: Some(actor.user_id),
            username: &actor.username,
            real_name: Some(&actor.real_name),
            action,
            resource,
            resource_id,
            before_json,
            after_json,
            ip: actor.ip.clone(),
            user_agent: actor.user_agent.clone(),
        },
    )
    .await
}
