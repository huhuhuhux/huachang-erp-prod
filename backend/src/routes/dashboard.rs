use axum::{extract::State, Json};
use chrono::{Duration, Local, NaiveDate};
use serde_json::{json, Value};

use crate::domain::expiry::{classify_batch_expiry, ExpiryStatus};
use crate::domain::license::scan_all_license_issues;
use crate::error::ApiResult;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

pub async fn summary(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Value>> {
    actor.require_perm("dashboard:view")?;
    let pool = actor.pool(&state);
    let today = Local::now().date_naive();

    let (dept_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM departments WHERE is_active = TRUE").fetch_one(pool).await?;
    let (user_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE is_active = TRUE").fetch_one(pool).await?;
    let (reviewer_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE is_active = TRUE AND is_reviewer = TRUE").fetch_one(pool).await?;
    let (role_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM roles WHERE is_active = TRUE").fetch_one(pool).await?;
    let (perm_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM permissions").fetch_one(pool).await?;
    let (audit_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM audit_logs").fetch_one(pool).await?;

    let (product_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM products WHERE is_active = TRUE").fetch_one(pool).await?;
    let (supplier_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM suppliers WHERE is_active = TRUE AND first_business_status = 'APPROVED'").fetch_one(pool).await?;
    let (customer_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM customers WHERE is_active = TRUE AND first_business_status = 'APPROVED'").fetch_one(pool).await?;
    let (pending_approvals,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM workflow_tasks WHERE assignee_user_id = $1 AND status = 'PENDING'").bind(actor.user_id).fetch_one(pool).await?;
    let license_report = scan_all_license_issues(pool).await?;
    let license_warnings = (license_report.blockers.len() + license_report.warnings.len()) as i64;

    // Sprint 3 真实效期与温湿度统计
    let near_val: Option<(Value,)> = sqlx::query_as("SELECT value FROM system_settings WHERE key = 'expiry_near_days'").fetch_optional(pool).await?;
    let near_days = near_val.and_then(|(v,)| v.as_i64()).unwrap_or(180) as i32;
    let expiry_dates: Vec<(NaiveDate,)> = sqlx::query_as("SELECT expiry_date FROM inventory_batches WHERE qty_on_hand > 0").fetch_all(pool).await?;
    let mut expired_cnt = 0i64;
    let mut near_cnt = 0i64;
    for (ed,) in expiry_dates {
        match classify_batch_expiry(today, ed, near_days).status {
            ExpiryStatus::Expired => expired_cnt += 1,
            ExpiryStatus::NearExpiry => near_cnt += 1,
            ExpiryStatus::Normal => {}
        }
    }
    let (abnormal_temp_count,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM temp_humidity_logs WHERE is_abnormal = TRUE AND resolved = FALSE AND log_date >= $1",
    )
    .bind(today - Duration::days(7))
    .fetch_one(pool)
    .await?;

    let setting_rows: Vec<(String, Value)> = sqlx::query_as(
        "SELECT key, value FROM system_settings WHERE key IN ('company_name', 'expiry_near_days', 'expiry_block_outbound', 'outbound_fefo_enabled', 'workflow_empty_auto_pass', 'temp_min_c', 'temp_max_c', 'humidity_min_pct', 'humidity_max_pct')",
    )
    .fetch_all(pool)
    .await?;
    let mut params = serde_json::Map::new();
    for (k, v) in setting_rows {
        params.insert(k, v);
    }

    let recent_audits: Vec<(String, String, Option<String>, String, String, chrono::DateTime<chrono::Utc>)> =
        sqlx::query_as("SELECT id::text, username, real_name, action, resource, created_at FROM audit_logs ORDER BY created_at DESC LIMIT 8")
            .fetch_all(pool)
            .await?;

    let can_view_audit = actor.permissions.iter().any(|p| p == "system:audit:view");
    let recent_logs: Vec<Value> = if can_view_audit {
        recent_audits
            .into_iter()
            .map(|(id, username, real_name, action, resource, created_at)| {
                json!({ "id": id, "username": username, "real_name": real_name, "action": action, "resource": resource, "created_at": created_at })
            })
            .collect()
    } else {
        vec![]
    };

    Ok(Json(json!({
        "account_set": actor.account_set,
        "account_set_name": actor.account_set.display_name(),
        "stats": {
            "dept_count": dept_count,
            "user_count": user_count,
            "reviewer_count": reviewer_count,
            "role_count": role_count,
            "perm_count": perm_count,
            "audit_count": audit_count,
            "product_count": product_count,
            "supplier_count": supplier_count,
            "customer_count": customer_count,
            "pending_approvals": pending_approvals,
            "near_expiry_batches": near_cnt,
            "expired_locked_batches": expired_cnt,
            "abnormal_temp_count": abnormal_temp_count,
            "license_warnings": license_warnings,
            "license_blockers": license_report.blockers.len()
        },
        "policy": params,
        "recent_audits": recent_logs,
        "roadmap": [
            { "sprint": "Sprint 1", "name": "底座、双账套、认证、RBAC、组织、参数与审计", "status": "done" },
            { "sprint": "Sprint 2", "name": "基础主数据、证照预警、审批引擎与首营四表", "status": "done" },
            { "sprint": "Sprint 3", "name": "采购收验入库、批次库存、温湿度养护与180天效期预警", "status": "active" },
            { "sprint": "Sprint 4", "name": "销售出库(FEFO+过期硬拦截)、复核、随货同行与运输售后", "status": "planned" },
            { "sprint": "Sprint 5", "name": "退换货/不合格/召回、体系保障、往来开票、UDI追溯与打印", "status": "planned" }
        ]
    })))
}
