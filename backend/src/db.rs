use anyhow::{Context, Result};
use sqlx::{postgres::PgPoolOptions, PgPool};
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
