use axum::{extract::State, Json};
use serde_json::{json, Value};

use crate::state::AppState;

pub async fn health_check(State(state): State<AppState>) -> Json<Value> {
    let prod_ok = sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.dbs.prod)
        .await
        .is_ok();
    let demo_ok = sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.dbs.demo)
        .await
        .is_ok();
    let mut redis = state.redis.clone();
    let redis_ok = redis.ping().await.is_ok();

    let status = if prod_ok && demo_ok && redis_ok {
        "ok"
    } else {
        "degraded"
    };

    Json(json!({
        "status": status,
        "service": "huachang-erp-backend",
        "version": "0.1.0",
        "sprint": 1,
        "checks": {
            "postgres_prod": prod_ok,
            "postgres_demo": demo_ok,
            "redis": redis_ok
        }
    }))
}
