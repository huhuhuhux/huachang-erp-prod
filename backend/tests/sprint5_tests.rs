mod common;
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
use reqwest::Client;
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

async fn login_as(client: &Client, base: &str, u: &str, p: &str, a: &str) -> Value {
    let res = client
        .post(format!("{}/api/auth/login", base))
        .json(&json!({ "username": u, "password": p, "account_set": a }))
        .send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    res.json().await.unwrap()
}

#[tokio::test]
async fn test_sprint5_full_integration() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();
    let demo_token = login_as(&client, &base, "admin", "admin123", "demo").await["token"].as_str().unwrap().to_string();
    let prod_token = login_as(&client, &base, "admin", "admin123", "prod").await["token"].as_str().unwrap().to_string();

    // 1. Sales return anti-over-return (linked to CK-DEMO-0001 which sold qty 1)
    let obs: Vec<Value> = client.get(format!("{}/api/sales/outbounds", base)).bearer_auth(&demo_token).send().await.unwrap().json().await.unwrap();
    let demo_ob = obs.iter().find(|o| o["outbound_no"] == "CK-DEMO-0001").unwrap();
    let ob_id = demo_ob["id"].as_str().unwrap();
    let ob_item_id = demo_ob["items"][0]["id"].as_str().unwrap();
    let prod_id = demo_ob["items"][0]["product_id"].as_str().unwrap();

    let over_ret = client
        .post(format!("{}/api/quality/return-applies", base))
        .bearer_auth(&demo_token)
        .json(&json!({
            "outbound_id": ob_id,
            "outbound_item_id": ob_item_id,
            "return_qty": 99,
            "reason": "超退拦截测试"
        }))
        .send().await.unwrap();
    assert_eq!(over_ret.status(), StatusCode::UNPROCESSABLE_ENTITY, "销售退回超原单必须 422 阻断！");

    // 2. Recall automatic reverse customer lookup (DEMO-ZC-01 was shipped to KH-001!)
    let recall_res: Value = client
        .post(format!("{}/api/quality/recalls", base))
        .bearer_auth(&demo_token)
        .json(&json!({
            "recall_level": "LEVEL_2",
            "product_id": prod_id,
            "batch_no": "DEMO-ZC-01",
            "reason": "测试自动反查受影响客户"
        }))
        .send().await.unwrap().json().await.unwrap();
    let affected = recall_res["affected_customers"].as_array().unwrap();
    assert!(!affected.is_empty(), "召回必须自动反查出已发往该批号的客户！");
    let recall_id = Uuid::parse_str(recall_res["id"].as_str().unwrap()).unwrap();

    // 3. Quality hold lock + disposal atomic stock deduction
    let prods: Vec<Value> = client.get(format!("{}/api/mdm/products", base)).bearer_auth(&demo_token).send().await.unwrap().json().await.unwrap();
    let cp2_id = prods.iter().find(|p| p["code"] == "CP-002").unwrap()["id"].as_str().unwrap();
    let tag = format!("DISP-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());
    let opening: Value = client
        .post(format!("{}/api/warehouse/opening-stock", base))
        .bearer_auth(&demo_token)
        .json(&json!({
            "product_id": cp2_id, "batch_no": tag,
            "expiry_date": (Local::now().date_naive() + Duration::days(30)).to_string(),
            "qty": 3, "unit_cost": 18
        }))
        .send().await.unwrap().json().await.unwrap();
    let bid = opening["batch_id"].as_str().unwrap();

    let hold_res: Value = client
        .post(format!("{}/api/quality/holds", base))
        .bearer_auth(&demo_token)
        .json(&json!({ "batch_id": bid, "reason": "包装异常锁定测试" }))
        .send().await.unwrap().json().await.unwrap();
    let hold_id = Uuid::parse_str(hold_res["id"].as_str().unwrap()).unwrap();

    // Release hold closure check: LOCKED -> RELEASED and batch status -> NORMAL
    let rel_res = client
        .post(format!("{}/api/quality/holds/{}/release", base, hold_id))
        .bearer_auth(&demo_token)
        .json(&json!({ "comment": "经复检包装完好，批准解锁放行" }))
        .send().await.unwrap();
    assert_eq!(rel_res.status(), StatusCode::OK, "质量负责人解锁疑问报告单必须成功！");
    let rel_body: Value = rel_res.json().await.unwrap();
    assert_eq!(rel_body["status"], "RELEASED");

    let rel_status: (String,) = sqlx::query_as("SELECT status FROM inventory_batches WHERE id = $1")
        .bind(Uuid::parse_str(bid).unwrap()).fetch_one(&state.dbs.demo).await.unwrap();
    assert_eq!(rel_status.0, "NORMAL", "解锁后库存批次状态必须恢复 NORMAL！");

    // Releasing an already-RELEASED hold must be rejected with 422
    let rel_again = client
        .post(format!("{}/api/quality/holds/{}/release", base, hold_id))
        .bearer_auth(&demo_token)
        .json(&json!({ "comment": "重复解锁测试" }))
        .send().await.unwrap();
    assert_eq!(rel_again.status(), StatusCode::UNPROCESSABLE_ENTITY, "已解锁报告单重复解锁必须 422！");

    let disp_res: Value = client
        .post(format!("{}/api/quality/disposals", base))
        .bearer_auth(&demo_token)
        .json(&json!({
            "batch_id": bid, "qty": 3, "reason": "双人监销报废测试", "supervisor_name": "黄铖荣"
        }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(disp_res["disposal_no"].as_str().unwrap().starts_with("XH"), true);
    let disp_id = Uuid::parse_str(disp_res["id"].as_str().unwrap()).unwrap();

    let disp_sub = client
        .post(format!("{}/api/quality/disposals/{}/submit", base, disp_id))
        .bearer_auth(&demo_token)
        .send().await.unwrap();
    assert_eq!(disp_sub.status(), StatusCode::OK, "报废销毁提交审批必须成功！");
    let disp_sub_json: Value = disp_sub.json().await.unwrap();
    let disp_final = common::approve_if_pending(&client, &base, &state.dbs.demo, disp_sub_json).await;
    assert_eq!(disp_final["status"], "APPROVED");

    let final_qty: (rust_decimal::Decimal,) = sqlx::query_as("SELECT qty_on_hand FROM inventory_batches WHERE id = $1")
        .bind(Uuid::parse_str(bid).unwrap()).fetch_one(&state.dbs.demo).await.unwrap();
    assert_eq!(final_qty.0, rust_decimal::Decimal::ZERO, "报废销毁审批过账后库存必须原子扣减为 0！");

    // 4. UDI / Batch full traceability tree
    let trace_res: Value = client
        .get(format!("{}/api/traceability/query?q=DEMO-ZC-01", base))
        .bearer_auth(&demo_token)
        .send().await.unwrap().json().await.unwrap();
    assert!(!trace_res["matched_batches"].as_array().unwrap().is_empty());
    assert!(!trace_res["timeline"].as_array().unwrap().is_empty());

    // 5. Finance AR/AP ledger & aging
    let fin_demo: Value = client.get(format!("{}/api/finance/ledger", base)).bearer_auth(&demo_token).send().await.unwrap().json().await.unwrap();
    assert!(!fin_demo["payable"]["items"].as_array().unwrap().is_empty());
    assert!(!fin_demo["receivable"]["items"].as_array().unwrap().is_empty());

    let fin_prod: Value = client.get(format!("{}/api/finance/ledger", base)).bearer_auth(&prod_token).send().await.unwrap().json().await.unwrap();
    assert!(fin_prod["payable"]["items"].as_array().unwrap().is_empty(), "prod 账套必须保持干净！");

    // Cleanup test records
    let _ = sqlx::query("DELETE FROM product_recalls WHERE id = $1").bind(recall_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM product_disposals WHERE id = $1").bind(disp_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM quality_holds WHERE id = $1").bind(hold_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM inventory_ledger WHERE batch_id = $1").bind(Uuid::parse_str(bid).unwrap()).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM inventory_batches WHERE id = $1").bind(Uuid::parse_str(bid).unwrap()).execute(&state.dbs.demo).await;
    let _ = state.redis.invalidate_alerts(huachang_erp_backend::domain::auth::AccountSet::Demo).await;
}
