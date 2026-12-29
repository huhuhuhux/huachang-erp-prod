use anyhow::Result;
use std::net::SocketAddr;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use huachang_erp_backend::{
    config::AppConfig,
    db::DbPools,
    redis_client::RedisStore,
    routes::build_router,
    seed::seed_all,
    state::AppState,
};

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,huachang_erp_backend=debug,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = AppConfig::from_env();
    tracing::info!("正在启动 华畅医疗器械经营 GSP/ERP 后端服务 (Sprint 1)...");

    let dbs = DbPools::init(&config).await?;
    seed_all(&dbs.prod, &dbs.demo).await?;
    let redis = RedisStore::init(&config.redis_url).await?;

    let state = AppState {
        config: config.clone(),
        dbs,
        redis,
    };

    let app = build_router(state);
    let addr: SocketAddr = format!("{}:{}", config.server_host, config.server_port).parse()?;
    tracing::info!(
        "服务已就绪: http://{} （正式库: {} | 演示库: {} | Redis: {}）",
        addr,
        config.pg_prod_db,
        config.pg_demo_db,
        config.redis_url
    );

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
