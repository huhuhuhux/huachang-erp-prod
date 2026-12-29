use axum::{extract::State, Json};
use chrono::{Duration, Local, NaiveDate};
use rust_decimal::Decimal;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::domain::expiry::{classify_batch_expiry, ExpiryStatus};
use crate::domain::license::scan_all_license_issues;
use crate::error::ApiResult;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

/// 升级版实时预警汇总：5 大类（证照阻断/预警 + 过期批次 + 180天近效期 + 温湿度异常 + 待我审批）
/// 账套级快照写入 Redis `alerts:{account_set}` (TTL 60s)，数据变动即失效
pub async fn summary(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Value>> {
    actor.require_perm("dashboard:view")?;
    let pool = actor.pool(&state);

    let mut base: Value = match state.redis.get_alerts_snapshot(actor.account_set).await.ok().flatten() {
        Some(cached) => serde_json::from_str(&cached).unwrap_or_else(|_| json!({})),
        None => Value::Null,
    };

    if base.is_null() || base.get("license_blockers").is_none() {
        let today = Local::now().date_naive();
        let license_report = scan_all_license_issues(pool).await?;

        // 系统近效期天数（默认 180）
        let near_days_val: Option<(Value,)> = sqlx::query_as(
            "SELECT value FROM system_settings WHERE key = 'expiry_near_days'",
        )
        .fetch_optional(pool)
        .await?;
        let near_days = near_days_val
            .and_then(|(v,)| v.as_i64())
            .unwrap_or(180) as i32;

        // 扫描所有在库批次（qty_on_hand > 0）
        let batch_rows: Vec<(Uuid, String, String, String, NaiveDate, Decimal, String, String)> =
            sqlx::query_as(
                r#"SELECT b.id, b.batch_no, p.name, p.code, b.expiry_date, b.qty_on_hand, b.status, z.name
                   FROM inventory_batches b
                   INNER JOIN products p ON p.id = b.product_id
                   INNER JOIN warehouse_zones z ON z.id = b.zone_id
                   WHERE b.qty_on_hand > 0
                   ORDER BY b.expiry_date ASC"#,
            )
            .fetch_all(pool)
            .await?;

        let mut expired_batches = Vec::new();
        let mut near_expiry_batches = Vec::new();
        for (bid, batch_no, prod_name, prod_code, expiry_date, qty, status, zone_name) in batch_rows {
            let eval = classify_batch_expiry(today, expiry_date, near_days);
            let item = json!({
                "batch_id": bid,
                "batch_no": batch_no,
                "product_code": prod_code,
                "product_name": prod_name,
                "zone_name": zone_name,
                "expiry_date": expiry_date,
                "qty_on_hand": qty,
                "status": status,
                "days_remaining": eval.days_remaining,
                "label": eval.label
            });
            match eval.status {
                ExpiryStatus::Expired => expired_batches.push(item),
                ExpiryStatus::NearExpiry => near_expiry_batches.push(item),
                ExpiryStatus::Normal => {}
            }
        }

        // 近 7 天未闭环温湿度异常
        let since = today - Duration::days(7);
        let temp_rows: Vec<(Uuid, NaiveDate, String, Decimal, Decimal, Option<String>, String)> =
            sqlx::query_as(
                r#"SELECT t.id, t.log_date, t.period, t.temp_c, t.humidity_pct, t.abnormal_note, w.name
                   FROM temp_humidity_logs t
                   INNER JOIN warehouses w ON w.id = t.warehouse_id
                   WHERE t.is_abnormal = TRUE AND t.resolved = FALSE AND t.log_date >= $1
                   ORDER BY t.log_date DESC, t.created_at DESC"#,
            )
            .bind(since)
            .fetch_all(pool)
            .await?;

        let abnormal_temp_logs: Vec<Value> = temp_rows
            .into_iter()
            .map(|(id, log_date, period, temp_c, humidity_pct, note, wh_name)| {
                json!({
                    "id": id,
                    "warehouse_name": wh_name,
                    "log_date": log_date,
                    "period": period,
                    "temp_c": temp_c,
                    "humidity_pct": humidity_pct,
                    "abnormal_note": note
                })
            })
            .collect();

        base = json!({
            "expiry_near_days": near_days,
            "license_blocker_count": license_report.blockers.len(),
            "license_warning_count": license_report.warnings.len(),
            "expired_batch_count": expired_batches.len(),
            "near_expiry_batch_count": near_expiry_batches.len(),
            "abnormal_temp_count": abnormal_temp_logs.len(),
            "license_blockers": license_report.blockers,
            "license_warnings": license_report.warnings,
            "expired_batches": expired_batches,
            "near_expiry_batches": near_expiry_batches,
            "abnormal_temp_logs": abnormal_temp_logs
        });

        let _ = state
            .redis
            .set_alerts_snapshot(actor.account_set, &base.to_string())
            .await;
    }

    // 待我审批任务按当前用户实时查询（不共用缓存）
    let (pending_approvals,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM workflow_tasks WHERE assignee_user_id = $1 AND status = 'PENDING'",
    )
    .bind(actor.user_id)
    .fetch_one(pool)
    .await?;

    let lb = base["license_blocker_count"].as_i64().unwrap_or(0);
    let lw = base["license_warning_count"].as_i64().unwrap_or(0);
    let eb = base["expired_batch_count"].as_i64().unwrap_or(0);
    let nb = base["near_expiry_batch_count"].as_i64().unwrap_or(0);
    let at = base["abnormal_temp_count"].as_i64().unwrap_or(0);
    let total_badge = lb + lw + eb + nb + at + pending_approvals;

    if let Some(obj) = base.as_object_mut() {
        obj.insert("account_set".to_string(), json!(actor.account_set));
        obj.insert("pending_approvals".to_string(), json!(pending_approvals));
        obj.insert("total_badge".to_string(), json!(total_badge));
    }

    Ok(Json(base))
}
