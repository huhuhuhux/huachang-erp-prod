use anyhow::{Context, Result};
use chrono::Local;
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::collections::HashMap;
use std::time::Duration;

use crate::config::AppConfig;
use crate::domain::auth::AccountSet;

#[derive(Clone)]
pub struct DbPools {
    pub prod: PgPool,
    pub demo: PgPool,
}

impl DbPools {
    pub fn pool_for(&self, account_set: AccountSet) -> &PgPool {
        match account_set {
            AccountSet::Prod => &self.prod,
            AccountSet::Demo => &self.demo,
        }
    }

    /// Connect to maintenance DB, ensure prod & demo DBs exist, open pools, and run migrations.
    pub async fn init(config: &AppConfig) -> Result<Self> {
        ensure_database_exists(&config.pg_admin_url, &config.pg_prod_db).await?;
        ensure_database_exists(&config.pg_admin_url, &config.pg_demo_db).await?;

        let prod = PgPoolOptions::new()
            .max_connections(15)
            .acquire_timeout(Duration::from_secs(5))
            .connect(&config.prod_db_url())
            .await
            .with_context(|| format!("连接正式账套数据库 {} 失败", config.pg_prod_db))?;

        let demo = PgPoolOptions::new()
            .max_connections(10)
            .acquire_timeout(Duration::from_secs(5))
            .connect(&config.demo_db_url())
            .await
            .with_context(|| format!("连接演示账套数据库 {} 失败", config.pg_demo_db))?;

        tracing::info!("正在执行正式账套 ({}) 迁移...", config.pg_prod_db);
        sqlx::migrate!("./migrations")
            .run(&prod)
            .await
            .context("正式账套数据库迁移失败")?;

        tracing::info!("正在执行非正式演示账套 ({}) 迁移...", config.pg_demo_db);
        sqlx::migrate!("./migrations")
            .run(&demo)
            .await
            .context("演示账套数据库迁移失败")?;

        let prod_synced = sync_doc_sequences_from_db(&prod).await.unwrap_or(0);
        let demo_synced = sync_doc_sequences_from_db(&demo).await.unwrap_or(0);
        tracing::info!(
            "已完成持久化单据序列水位对齐 (prod={} 个前缀, demo={} 个前缀)",
            prod_synced,
            demo_synced
        );

        Ok(Self { prod, demo })
    }
}

async fn ensure_database_exists(admin_url: &str, db_name: &str) -> Result<()> {
    // Strict whitelist check for database identifier to prevent SQL injection
    if !db_name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
        || db_name.is_empty()
    {
        anyhow::bail!("非法的数据库名称: {}", db_name);
    }

    let admin_pool = PgPoolOptions::new()
        .max_connections(2)
        .acquire_timeout(Duration::from_secs(5))
        .connect(admin_url)
        .await
        .with_context(|| format!("连接 PostgreSQL 管理库失败: {}", admin_url))?;

    let exists: Option<(i32,)> =
        sqlx::query_as("SELECT 1 FROM pg_database WHERE datname = $1")
            .bind(db_name)
            .fetch_optional(&admin_pool)
            .await?;

    if exists.is_none() {
        tracing::info!("数据库 {} 不存在，正在自动创建...", db_name);
        let create_sql = format!("CREATE DATABASE \"{}\" ENCODING 'UTF8'", db_name);
        sqlx::query(&create_sql).execute(&admin_pool).await?;
    }

    admin_pool.close().await;
    Ok(())
}

/// 启动时扫描所有业务单据表当日最大流水号并幂等对齐 doc_no_sequences 水位线，
/// 彻底杜绝重启或历史数据导入后出现单据号/编码撞号 409。
pub async fn sync_doc_sequences_from_db(pool: &PgPool) -> Result<usize> {
    let today = Local::now().format("%Y%m%d").to_string();
    let cols: Vec<(String, String)> = sqlx::query_as(
        r#"SELECT table_name, column_name
           FROM information_schema.columns
           WHERE table_schema = 'public'
             AND (
                 column_name LIKE '%\_no' ESCAPE '\'
                 OR column_name LIKE '%\_code' ESCAPE '\'
                 OR column_name = 'code'
             )
             AND data_type IN ('character varying', 'text')
             AND table_name <> 'doc_no_sequences'"#,
    )
    .fetch_all(pool)
    .await?;

    let mut max_by_key: HashMap<String, i64> = HashMap::new();
    let pat = format!("^[A-Z][A-Z_]*{}[0-9]{{4,}}$", today);

    for (tbl, col) in cols {
        if !tbl.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            || !col.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            continue;
        }
        let sql = format!("SELECT \"{}\" FROM \"{}\" WHERE \"{}\" ~ $1", col, tbl, col);
        let vals: Vec<(String,)> = match sqlx::query_as(&sql).bind(&pat).fetch_all(pool).await {
            Ok(v) => v,
            Err(_) => continue,
        };
        for (v,) in vals {
            if let Some(pos) = v.rfind(&today) {
                let prefix = &v[..pos];
                let seq_part = &v[pos + today.len()..];
                if !prefix.is_empty()
                    && prefix
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c == '_')
                    && seq_part.chars().all(|c| c.is_ascii_digit())
                {
                    if let Ok(n) = seq_part.parse::<i64>() {
                        let key = format!("{}:{}", prefix, today);
                        let entry = max_by_key.entry(key).or_insert(0);
                        if n > *entry {
                            *entry = n;
                        }
                    }
                }
            }
        }
    }

    let count = max_by_key.len();
    for (key, max_val) in max_by_key {
        sqlx::query(
            r#"INSERT INTO doc_no_sequences (seq_key, last_seq, updated_at)
               VALUES ($1, $2, NOW())
               ON CONFLICT (seq_key) DO UPDATE
               SET last_seq = GREATEST(doc_no_sequences.last_seq, EXCLUDED.last_seq),
                   updated_at = NOW()"#,
        )
        .bind(&key)
        .bind(max_val)
        .execute(pool)
        .await?;
    }

    Ok(count)
}
