use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

#[derive(Debug, Serialize, FromRow)]
pub struct SystemSettingItem {
    pub id: Uuid,
    pub key: String,
    pub value: Value,
    pub value_type: String,
    pub category: String,
    pub label: String,
    pub description: Option<String>,
    pub updated_by: Option<Uuid>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct SingleSettingUpdate {
    pub value: Value,
}

#[derive(Debug, Deserialize)]
pub struct BatchSettingItem {
    pub key: String,
    pub value: Value,
}

#[derive(Debug, Deserialize)]
pub struct BatchUpdateSettingsRequest {
    pub items: Vec<BatchSettingItem>,
}

fn validate_setting_value(value_type: &str, key: &str, value: &Value) -> ApiResult<()> {
    match value_type {
        "boolean" => {
            if !value.is_boolean() {
                return Err(ApiError::BadRequest(format!("参数 [{}] 必须是布尔值 (true/false)", key)));
            }
        }
        "number" => {
            if !value.is_number() {
                return Err(ApiError::BadRequest(format!("参数 [{}] 必须是数值", key)));
            }
            if key == "expiry_near_days" || key == "license_warn_days" {
                if let Some(n) = value.as_f64() {
                    if n < 0.0 || n > 3650.0 {
                        return Err(ApiError::BadRequest(format!("预警天数 [{}] 必须在 0~3650 之间", key)));
                    }
                }
            }
        }
        "string" => {
            if !value.is_string() {
                return Err(ApiError::BadRequest(format!("参数 [{}] 必须是文本字符串", key)));
            }
        }
        _ => {}
    }
    Ok(())
}

pub async fn list_settings(
    State(state): State<AppState>,
    actor: AuthUser,
) -> ApiResult<Json<Vec<SystemSettingItem>>> {
    actor.require_perm("system:setting:view")?;
    let pool = actor.pool(&state);

    let rows: Vec<SystemSettingItem> = sqlx::query_as(
        r#"
        SELECT id, key, value, value_type, category, label, description, updated_by, updated_at
        FROM system_settings
        ORDER BY category ASC, key ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(Json(rows))
}

pub async fn update_single_setting(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(key): Path<String>,
    Json(req): Json<SingleSettingUpdate>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("system:setting:manage")?;
    let pool = actor.pool(&state);

    let before: Option<(Uuid, Value, String, String)> =
        sqlx::query_as("SELECT id, value, value_type, label FROM system_settings WHERE key = $1")
            .bind(&key)
            .fetch_optional(pool)
            .await?;

    let (id, old_val, vtype, label) =
        before.ok_or_else(|| ApiError::NotFound(format!("系统参数 [{}] 不存在", key)))?;
    validate_setting_value(&vtype, &key, &req.value)?;

    let mut tx = pool.begin().await?;
    sqlx::query(
        "UPDATE system_settings SET value = $1, updated_by = $2, updated_at = NOW() WHERE key = $3",
    )
    .bind(&req.value)
    .bind(actor.user_id)
    .bind(&key)
    .execute(&mut *tx)
    .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "UPDATE",
        "setting",
        Some(id.to_string()),
        Some(json!({ "key": key, "label": label, "value": old_val })),
        Some(json!({ "key": key, "label": label, "value": req.value })),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({ "message": "系统参数已更新" })))
}

pub async fn batch_update_settings(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<BatchUpdateSettingsRequest>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("system:setting:manage")?;
    if req.items.is_empty() {
        return Ok(Json(json!({ "message": "无待更新参数", "updated": 0 })));
    }

    let pool = actor.pool(&state);
    let mut tx = pool.begin().await?;
    let mut before_map = serde_json::Map::new();
    let mut after_map = serde_json::Map::new();

    for item in &req.items {
        let row: Option<(Value, String)> =
            sqlx::query_as("SELECT value, value_type FROM system_settings WHERE key = $1")
                .bind(&item.key)
                .fetch_optional(&mut *tx)
                .await?;
        let (old_val, vtype) =
            row.ok_or_else(|| ApiError::NotFound(format!("系统参数 [{}] 不存在", item.key)))?;
        validate_setting_value(&vtype, &item.key, &item.value)?;

        if old_val != item.value {
            sqlx::query(
                "UPDATE system_settings SET value = $1, updated_by = $2, updated_at = NOW() WHERE key = $3",
            )
            .bind(&item.value)
            .bind(actor.user_id)
            .bind(&item.key)
            .execute(&mut *tx)
            .await?;

            before_map.insert(item.key.clone(), old_val);
            after_map.insert(item.key.clone(), item.value.clone());
        }
    }

    let updated_count = after_map.len();
    if updated_count > 0 {
        record_user_audit_tx(
            &mut tx,
            &actor,
            "UPDATE",
            "setting",
            Some("batch".to_string()),
            Some(Value::Object(before_map)),
            Some(Value::Object(after_map)),
        )
        .await?;
    }

    tx.commit().await?;

    Ok(Json(json!({
        "message": format!("已保存 {} 项参数变更", updated_count),
        "updated": updated_count
    })))
}
