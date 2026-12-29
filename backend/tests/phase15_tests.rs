use axum::http::StatusCode;
use chrono::{Duration, Local};
use huachang_erp_backend::{
    config::AppConfig,
    db::DbPools,
    redis_client::RedisStore,
    routes::build_router,
    seed::seed_all,
    state::AppState,
};
use reqwest::{Client, Response};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use uuid::Uuid;

async fn spawn_test_server() -> (String, AppState) {
    let config = AppConfig::from_env();
    let dbs = DbPools::init(&config).await.expect("PG init failed");
    seed_all(&dbs.prod, &dbs.demo).await.expect("Seed failed");
    let redis = RedisStore::init(&config.redis_url).await.expect("Redis init failed");
    let state = AppState { config, dbs, redis };
    let app = build_router(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (format!("http://{}", addr), state)
}

async fn login_as(client: &Client, base: &str, u: &str, p: &str, a: &str) -> String {
    let res = client.post(format!("{}/api/auth/login", base))
        .json(&json!({ "username": u, "password": p, "account_set": a }))
        .send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    res.json::<Value>().await.unwrap()["token"].as_str().unwrap().to_string()
}

async fn ok_json(resp: Response, ctx: &str) -> Value {
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    assert_eq!(status, StatusCode::OK, "[{}] expected 200, got {}: {}", ctx, status, text);
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn dec(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok())).unwrap_or(0.0)
}

#[tokio::test]
async fn test_phase15_hr_crm_promos_stored_card_and_pos() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();
    let token = login_as(&client, &base, "admin", "admin123", "demo").await;
    let pool = &state.dbs.demo;
    let today = Local::now().date_naive();
    let end_date = (today + Duration::days(120)).format("%Y-%m-%d").to_string();
    let tag = format!("P15-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());

    // 1. HR profiles + 7 category records + attendance monthly summary
    let profiles: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/hr/profiles", base)).bearer_auth(&token).send().await.unwrap(), "hr profiles").await
    ).unwrap();
    assert!(profiles.len() >= 9, "应返回华畅 9 位真实员工");
    let uid = profiles[0]["user_id"].as_str().unwrap().to_string();

    let rec = ok_json(
        client.post(format!("{}/api/hr/records", base)).bearer_auth(&token).json(&json!({
            "user_id": uid, "record_category": "ASSESS", "title": format!("{} 季度绩效", tag),
            "role_or_result": "优秀", "score_or_amount": 96.5
        })).send().await.unwrap(),
        "create hr record"
    ).await;
    let rec_id = Uuid::parse_str(rec["id"].as_str().unwrap()).unwrap();

    let att_date = "2025-01-15";
    let att = ok_json(
        client.post(format!("{}/api/hr/attendance", base)).bearer_auth(&token).json(&json!({
            "user_id": uid, "work_date": att_date, "clock_in": "09:15", "clock_out": "19:30",
            "late_minutes": 15, "overtime_hours": 1.5, "attendance_status": "LATE"
        })).send().await.unwrap(),
        "upsert attendance"
    ).await;
    let att_id = Uuid::parse_str(att["id"].as_str().unwrap()).unwrap();
    let att_sum = ok_json(
        client.get(format!("{}/api/hr/attendance/summary?month=2025-01", base)).bearer_auth(&token).send().await.unwrap(),
        "attendance summary"
    ).await;
    let emp_row = att_sum["rows"].as_array().unwrap().iter().find(|r| r["user_id"] == uid).unwrap();
    assert_eq!(emp_row["total_late_mins"], 15);
    assert_eq!(dec(&emp_row["total_overtime_hours"]), 1.5);

    // 2. CRM contacts + opportunity funnel + followup
    let custs: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/mdm/customers", base)).bearer_auth(&token).send().await.unwrap(), "customers").await
    ).unwrap();
    let cid = custs[0]["id"].as_str().unwrap().to_string();

    let ct = ok_json(
        client.post(format!("{}/api/crm/contacts", base)).bearer_auth(&token).json(&json!({
            "customer_id": cid, "contact_name": format!("{}联系人", tag), "decision_role": "关键决策人", "phone": "13911112222"
        })).send().await.unwrap(),
        "crm contact"
    ).await;
    let ct_id = Uuid::parse_str(ct["id"].as_str().unwrap()).unwrap();

    let opp = ok_json(
        client.post(format!("{}/api/crm/opportunities", base)).bearer_auth(&token).json(&json!({
            "opp_name": format!("{}商机", tag), "customer_id": cid, "expected_amount": 50000.0, "stage": "LEAD"
        })).send().await.unwrap(),
        "crm opp"
    ).await;
    let opp_id = Uuid::parse_str(opp["id"].as_str().unwrap()).unwrap();
    let stg = ok_json(
        client.put(format!("{}/api/crm/opportunities/{}/stage", base, opp_id)).bearer_auth(&token).json(&json!({
            "stage": "NEGOTIATION"
        })).send().await.unwrap(),
        "opp stage"
    ).await;
    assert_eq!(stg["win_prob_pct"], 80);

    let fu = ok_json(
        client.post(format!("{}/api/crm/followups", base)).bearer_auth(&token).json(&json!({
            "customer_id": cid, "opp_id": opp_id, "customer_grade": "A", "follow_method": "VISIT",
            "summary": format!("{} 跟进摘要", tag)
        })).send().await.unwrap(),
        "crm followup"
    ).await;
    let fu_id = Uuid::parse_str(fu["id"].as_str().unwrap()).unwrap();
    let funnel: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/crm/funnel-summary", base)).bearer_auth(&token).send().await.unwrap(), "funnel").await
    ).unwrap();
    assert!(!funnel.is_empty());

    // 3. 8 promo rules + point config + batch cards
    let promo = ok_json(
        client.post(format!("{}/api/sales/promo-rules", base)).bearer_auth(&token).json(&json!({
            "rule_code": format!("ZHCJ-{}", tag), "rule_name": format!("{}组合超量", tag),
            "promo_category": "ZHCJ", "end_date": end_date, "rule_json": { "min_qty": 10, "gift": "口罩" }
        })).send().await.unwrap(),
        "promo rule"
    ).await;
    let promo_id = Uuid::parse_str(promo["id"].as_str().unwrap()).unwrap();

    let pt = ok_json(
        client.post(format!("{}/api/pos/point-configs", base)).bearer_auth(&token).json(&json!({
            "config_type": "DOUBLE_PERIOD", "code": format!("PT-{}", tag), "name": "P15双倍积分", "ratio_value": 2.0
        })).send().await.unwrap(),
        "point config"
    ).await;
    let pt_id = Uuid::parse_str(pt["id"].as_str().unwrap()).unwrap();

    let bprefix = format!("BC-{}-", tag);
    let bcards = ok_json(
        client.post(format!("{}/api/pos/members/batch-cards", base)).bearer_auth(&token).json(&json!({
            "prefix": bprefix, "start_no": 1, "count": 3, "level_name": "GOLD"
        })).send().await.unwrap(),
        "batch cards"
    ).await;
    assert_eq!(bcards["created_count"], 3);

    // 4. Stored card recharge / consume (422 insufficient balance block!) / refund
    let card = ok_json(
        client.post(format!("{}/api/pos/stored-cards", base)).bearer_auth(&token).json(&json!({
            "card_no": format!("SVC-{}", tag), "holder_name": format!("{}持卡人", tag), "initial_balance": 100.0
        })).send().await.unwrap(),
        "create stored card"
    ).await;
    let card_id = Uuid::parse_str(card["id"].as_str().unwrap()).unwrap();

    let rchg = ok_json(
        client.post(format!("{}/api/pos/stored-cards/{}/txn", base, card_id)).bearer_auth(&token).json(&json!({
            "txn_type": "RECHARGE", "amount": 50.0
        })).send().await.unwrap(),
        "card recharge"
    ).await;
    assert_eq!(dec(&rchg["balance_after"]), 150.0);

    let over = client.post(format!("{}/api/pos/stored-cards/{}/txn", base, card_id)).bearer_auth(&token).json(&json!({
        "txn_type": "CONSUME", "amount": 200.0
    })).send().await.unwrap();
    assert_eq!(over.status(), StatusCode::UNPROCESSABLE_ENTITY, "储值卡余额不足必须 422 硬拦截");
    let over_body: Value = over.json().await.unwrap();
    assert_eq!(over_body["details"]["reason"], "INSUFFICIENT_CARD_BALANCE");

    let cons = ok_json(
        client.post(format!("{}/api/pos/stored-cards/{}/txn", base, card_id)).bearer_auth(&token).json(&json!({
            "txn_type": "CONSUME", "amount": 80.0
        })).send().await.unwrap(),
        "card consume"
    ).await;
    assert_eq!(dec(&cons["balance_after"]), 70.0);

    // 5. POS configs + cash in/out
    let cfg = ok_json(
        client.post(format!("{}/api/pos/configs", base)).bearer_auth(&token).json(&json!({
            "config_group": "POS_INFO", "config_key": format!("PK-{}", tag), "config_name": "P15测试参数",
            "config_value": { "beep": true }
        })).send().await.unwrap(),
        "pos config"
    ).await;
    let cfg_id = Uuid::parse_str(cfg["id"].as_str().unwrap()).unwrap();

    let cash = ok_json(
        client.post(format!("{}/api/pos/cash-in-out", base)).bearer_auth(&token).json(&json!({
            "entry_type": "MID_REMIT", "amount": 500.0, "reason": format!("{} 中途缴款", tag)
        })).send().await.unwrap(),
        "pos cash in out"
    ).await;
    let cash_id = Uuid::parse_str(cash["id"].as_str().unwrap()).unwrap();

    // Cleanup ALL P15 temporary rows strictly from demo
    sqlx::query("DELETE FROM pos_cash_in_out WHERE id=$1").bind(cash_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM pos_terminal_configs WHERE id=$1").bind(cfg_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM member_stored_cards WHERE id=$1").bind(card_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM pos_members WHERE card_no LIKE $1").bind(format!("{}%", bprefix)).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM member_point_configs WHERE id=$1").bind(pt_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM promo_rules_ext WHERE id=$1").bind(promo_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM crm_followups WHERE id=$1").bind(fu_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM crm_opportunities WHERE id=$1").bind(opp_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM crm_contacts WHERE id=$1").bind(ct_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM hr_attendance_logs WHERE id=$1").bind(att_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM hr_employee_records WHERE id=$1").bind(rec_id).execute(pool).await.unwrap();
}
