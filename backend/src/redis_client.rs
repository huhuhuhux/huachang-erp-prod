use anyhow::{Context, Result};
use redis::{aio::ConnectionManager, AsyncCommands};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::sync::{Arc, OnceLock};
use uuid::Uuid;

use crate::domain::auth::AccountSet;

#[derive(Clone)]
pub struct RedisStore {
    conn: ConnectionManager,
    pg_pools: Arc<OnceLock<(PgPool, PgPool)>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecord {
    pub user_id: Uuid,
    pub username: String,
    pub account_set: String,
}

impl RedisStore {
    pub async fn init(redis_url: &str) -> Result<Self> {
        let client = redis::Client::open(redis_url)
            .with_context(|| format!("无效的 Redis 连接地址: {}", redis_url))?;
        let conn = ConnectionManager::new(client)
            .await
            .context("连接 Redis 失败，请确认 Redis 服务已启动")?;
        let mut store = Self {
            conn,
            pg_pools: Arc::new(OnceLock::new()),
        };
        store.ping().await.context("Redis PING 失败")?;
        Ok(store)
    }

    /// 绑定双账套 PostgreSQL 连接池，供持久化原子单据发号器 `next_doc_no` 使用
    pub fn attach_dbs(&self, prod: PgPool, demo: PgPool) {
        let _ = self.pg_pools.set((prod, demo));
    }

    pub async fn ping(&mut self) -> Result<()> {
        let pong: String = redis::cmd("PING").query_async(&mut self.conn).await?;
        if pong.to_uppercase() != "PONG" {
            anyhow::bail!("Redis PING 返回异常: {}", pong);
        }
        Ok(())
    }

    fn session_key(jti: &str) -> String {
        format!("session:{}", jti)
    }

    fn blacklist_key(jti: &str) -> String {
        format!("blacklist:{}", jti)
    }

    fn perm_key(account_set: AccountSet, user_id: Uuid) -> String {
        format!("perm:{}:{}", account_set.as_str(), user_id)
    }

    pub async fn set_session(
        &self,
        jti: &str,
        record: &SessionRecord,
        ttl_secs: u64,
    ) -> redis::RedisResult<()> {
        let mut conn = self.conn.clone();
        let val = serde_json::to_string(record).unwrap_or_default();
        conn.set_ex(Self::session_key(jti), val, ttl_secs).await
    }

    pub async fn get_session(&self, jti: &str) -> redis::RedisResult<Option<SessionRecord>> {
        let mut conn = self.conn.clone();
        let val: Option<String> = conn.get(Self::session_key(jti)).await?;
        Ok(val.and_then(|s| serde_json::from_str(&s).ok()))
    }

    pub async fn revoke_session(&self, jti: &str, remaining_ttl_secs: u64) -> redis::RedisResult<()> {
        let mut conn = self.conn.clone();
        let _: () = conn.del(Self::session_key(jti)).await?;
        let ttl = remaining_ttl_secs.max(60);
        conn.set_ex(Self::blacklist_key(jti), "1", ttl).await
    }

    pub async fn is_blacklisted(&self, jti: &str) -> redis::RedisResult<bool> {
        let mut conn = self.conn.clone();
        let exists: bool = conn.exists(Self::blacklist_key(jti)).await?;
        Ok(exists)
    }

    pub async fn set_user_permissions(
        &self,
        account_set: AccountSet,
        user_id: Uuid,
        perms: &[String],
    ) -> redis::RedisResult<()> {
        let mut conn = self.conn.clone();
        let val = serde_json::to_string(perms).unwrap_or_else(|_| "[]".to_string());
        // 1 hour TTL; invalidated immediately on role/permission mutation
        conn.set_ex(Self::perm_key(account_set, user_id), val, 3600).await
    }

    pub async fn get_user_permissions(
        &self,
        account_set: AccountSet,
        user_id: Uuid,
    ) -> redis::RedisResult<Option<Vec<String>>> {
        let mut conn = self.conn.clone();
        let val: Option<String> = conn.get(Self::perm_key(account_set, user_id)).await?;
        Ok(val.and_then(|s| serde_json::from_str(&s).ok()))
    }

    pub async fn invalidate_user_permissions(
        &self,
        account_set: AccountSet,
        user_id: Uuid,
    ) -> redis::RedisResult<()> {
        let mut conn = self.conn.clone();
        conn.del(Self::perm_key(account_set, user_id)).await
    }

    pub async fn invalidate_users_permissions(
        &self,
        account_set: AccountSet,
        user_ids: &[Uuid],
    ) -> redis::RedisResult<()> {
        if user_ids.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.clone();
        let keys: Vec<String> = user_ids
            .iter()
            .map(|id| Self::perm_key(account_set, *id))
            .collect();
        conn.del(keys).await
    }

    /// 原子递增生成业务单据流水号（例：SYCP202612250001）。
    /// 优先使用 PostgreSQL `doc_no_sequences` 持久化原子自增（彻底消除 Redis 重启/淘汰撞号 409）。
    pub async fn next_doc_no(
        &self,
        account_set: AccountSet,
        prefix: &str,
    ) -> redis::RedisResult<String> {
        let date_str = chrono::Local::now().format("%Y%m%d").to_string();
        if let Some((prod, demo)) = self.pg_pools.get() {
            let pool = match account_set {
                AccountSet::Prod => prod,
                AccountSet::Demo => demo,
            };
            let seq_key = format!("{}:{}", prefix, date_str);
            let seq: i64 = sqlx::query_scalar(
                r#"INSERT INTO doc_no_sequences (seq_key, last_seq, updated_at)
                   VALUES ($1, 1, NOW())
                   ON CONFLICT (seq_key) DO UPDATE
                   SET last_seq = doc_no_sequences.last_seq + 1, updated_at = NOW()
                   RETURNING last_seq"#,
            )
            .bind(&seq_key)
            .fetch_one(pool)
            .await
            .map_err(|e| {
                redis::RedisError::from((
                    redis::ErrorKind::IoError,
                    "pg doc_no sequence error",
                    e.to_string(),
                ))
            })?;
            return Ok(format!("{}{}{:04}", prefix, date_str, seq));
        }

        let mut conn = self.conn.clone();
        let key = format!("seq:{}:{}:{}", account_set.as_str(), prefix, date_str);
        let seq: i64 = conn.incr(&key, 1).await?;
        if seq == 1 {
            let _: bool = conn.expire(&key, 7 * 24 * 3600).await?;
        }
        Ok(format!("{}{}{:04}", prefix, date_str, seq))
    }

    /// 测试或强制踢下线时删除 session key（不写 blacklist，用于验证孤儿 JWT 拦截）
    pub async fn delete_session(&self, jti: &str) -> redis::RedisResult<()> {
        let mut conn = self.conn.clone();
        conn.del(Self::session_key(jti)).await
    }

    fn alerts_cache_key(account_set: AccountSet) -> String {
        format!("alerts:{}", account_set.as_str())
    }

    pub async fn get_alerts_snapshot(&self, account_set: AccountSet) -> redis::RedisResult<Option<String>> {
        let mut conn = self.conn.clone();
        conn.get(Self::alerts_cache_key(account_set)).await
    }

    pub async fn set_alerts_snapshot(&self, account_set: AccountSet, json_str: &str) -> redis::RedisResult<()> {
        let mut conn = self.conn.clone();
        conn.set_ex(Self::alerts_cache_key(account_set), json_str, 60).await
    }

    pub async fn invalidate_alerts(&self, account_set: AccountSet) -> redis::RedisResult<()> {
        let mut conn = self.conn.clone();
        conn.del(Self::alerts_cache_key(account_set)).await
    }
}
