mod common;
use axum::http::StatusCode;
use chrono::{Duration, Local};
use huachang_erp_backend::{
    config::AppConfig,
    db::DbPools,
    domain::expiry::{classify_batch_expiry, sort_batches_fefo, validate_outbound_batch, ExpiryStatus, FefoCandidate},
    redis_client::RedisStore,
    routes::build_router,
    seed::seed_all,
    state::AppState,
};
use reqwest::Client;
use rust_decimal::Decimal;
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
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    res.json().await.unwrap()
}

#[test]
fn test_expiry_180_days_and_fefo_pure() {
    let today = Local::now().date_naive();

    assert_eq!(classify_batch_expiry(today, today - Duration::days(1), 180).status, ExpiryStatus::Expired);
    assert_eq!(classify_batch_expiry(today, today + Duration::days(21), 180).status, ExpiryStatus::NearExpiry);
    assert_eq!(classify_batch_expiry(today, today + Duration::days(180), 180).status, ExpiryStatus::NearExpiry);
    assert_eq!(classify_batch_expiry(today, today + Duration::days(181), 180).status, ExpiryStatus::Normal);

    let pid = Uuid::new_v4();
    let cands = vec![
        FefoCandidate {
            batch_id: Uuid::new_v4(), product_id: pid, batch_no: "EXP".into(),
            expiry_date: today - Duration::days(5), qty_available: Decimal::from(10),
            status: "NORMAL".into(), is_sellable_zone: true,
            expiry_eval: classify_batch_expiry(today, today - Duration::days(5), 180),
        },
        FefoCandidate {
            batch_id: Uuid::new_v4(), product_id: pid, batch_no: "LATE".into(),
            expiry_date: today + Duration::days(400), qty_available: Decimal::from(10),
            status: "NORMAL".into(), is_sellable_zone: true,
            expiry_eval: classify_batch_expiry(today, today + Duration::days(400), 180),
        },
        FefoCandidate {
            batch_id: Uuid::new_v4(), product_id: pid, batch_no: "LOCKED".into(),
            expiry_date: today + Duration::days(10), qty_available: Decimal::from(10),
            status: "LOCKED".into(), is_sellable_zone: true,
            expiry_eval: classify_batch_expiry(today, today + Duration::days(10), 180),
        },
        FefoCandidate {
            batch_id: Uuid::new_v4(), product_id: pid, batch_no: "SOON".into(),
            expiry_date: today + Duration::days(30), qty_available: Decimal::from(10),
            status: "NORMAL".into(), is_sellable_zone: true,
            expiry_eval: classify_batch_expiry(today, today + Duration::days(30), 180),
        },
    ];

    let sorted = sort_batches_fefo(today, 180, cands);
    assert_eq!(sorted.len(), 2);
    assert_eq!(sorted[0].batch_no, "SOON");
    assert_eq!(sorted[1].batch_no, "LATE");

    // Hard block expired outbound
    assert!(validate_outbound_batch(today, "EXP", today - Duration::days(1), 180, true, "NORMAL").is_err());
    // Near expiry warns but passes
    assert!(validate_outbound_batch(today, "SOON", today + Duration::days(30), 180, true, "NORMAL").unwrap().is_some());
    // Normal passes silently
    assert!(validate_outbound_batch(today, "LATE", today + Duration::days(400), 180, true, "NORMAL").unwrap().is_none());
}

#[tokio::test]
async fn test_sprint3_full_integration() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();
    let admin_demo = login_as(&client, &base, "admin", "admin123", "demo").await["token"].as_str().unwrap().to_string();
    let admin_prod = login_as(&client, &base, "admin", "admin123", "prod").await["token"].as_str().unwrap().to_string();

    // 1. demo alerts MUST contain 3 expired + 3 near expiry + 1 abnormal temp, while prod stays spotless!
    state.redis.invalidate_alerts(huachang_erp_backend::domain::auth::AccountSet::Demo).await.unwrap();
    let demo_alerts: Value = client
        .get(format!("{}/api/alerts/summary", base))
        .bearer_auth(&admin_demo)
        .send().await.unwrap().json().await.unwrap();
    assert!(demo_alerts["expired_batch_count"].as_i64().unwrap() >= 3, "demo 应至少 3 批过期库存");
    assert!(demo_alerts["near_expiry_batch_count"].as_i64().unwrap() >= 3, "demo 应至少 3 批近效期库存");
    assert!(demo_alerts["abnormal_temp_count"].as_i64().unwrap() >= 1, "demo 应至少 1 条超温异常记录");

    state.redis.invalidate_alerts(huachang_erp_backend::domain::auth::AccountSet::Prod).await.unwrap();
    let prod_alerts: Value = client
        .get(format!("{}/api/alerts/summary", base))
        .bearer_auth(&admin_prod)
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(prod_alerts["expired_batch_count"], 0);
    assert_eq!(prod_alerts["near_expiry_batch_count"], 0);
    assert_eq!(prod_alerts["abnormal_temp_count"], 0);

    // 2. Expired manufacturer license blocks PO submission with HTTP 422!
    let prods: Vec<Value> = client.get(format!("{}/api/mdm/products", base)).bearer_auth(&admin_demo).send().await.unwrap().json().await.unwrap();
    let sups: Vec<Value> = client.get(format!("{}/api/mdm/suppliers", base)).bearer_auth(&admin_demo).send().await.unwrap().json().await.unwrap();
    let sup1 = sups.iter().find(|s| s["code"] == "GF-001").unwrap()["id"].as_str().unwrap();
    let expired_mfg_prod = prods.iter().find(|p| p["code"] == "CP-006").unwrap()["id"].as_str().unwrap(); // linked to CJ-003 expired
    let normal_prod = prods.iter().find(|p| p["code"] == "CP-002").unwrap()["id"].as_str().unwrap();

    let bad_po: Value = client
        .post(format!("{}/api/purchase/orders", base))
        .bearer_auth(&admin_demo)
        .json(&json!({
            "supplier_id": sup1,
            "items": [{ "product_id": expired_mfg_prod, "qty": 5, "unit_price": 280 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let bad_po_id = bad_po["id"].as_str().unwrap();

    let bad_sub = client
        .post(format!("{}/api/purchase/orders/{}/submit", base, bad_po_id))
        .bearer_auth(&admin_demo)
        .send().await.unwrap();
    assert_eq!(bad_sub.status(), StatusCode::UNPROCESSABLE_ENTITY, "过期厂家资质采购单必须被 422 硬拦截！");

    // 3. Full Purchase Closure: PO -> submit (auto-pass) -> receipt -> inspect (qualified + unqualified split!) -> return anti-over-return!
    let good_po: Value = client
        .post(format!("{}/api/purchase/orders", base))
        .bearer_auth(&admin_demo)
        .json(&json!({
            "supplier_id": sup1,
            "items": [{ "product_id": normal_prod, "qty": 10, "unit_price": 18 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let good_po_id = good_po["id"].as_str().unwrap().to_string();

    let good_sub_raw: Value = client
        .post(format!("{}/api/purchase/orders/{}/submit", base, good_po_id))
        .bearer_auth(&admin_demo)
        .send().await.unwrap().json().await.unwrap();
    let good_sub = common::approve_if_pending(&client, &base, &state.dbs.demo, good_sub_raw).await;
    assert_eq!(good_sub["status"], "APPROVED");

    let push_rec: Value = client
        .post(format!("{}/api/purchase/orders/{}/push-receipt", base, good_po_id))
        .bearer_auth(&admin_demo)
        .json(&json!({ "delivery_note_no": "DN-TEST-01" }))
        .send().await.unwrap().json().await.unwrap();
    let rec_id = push_rec["id"].as_str().unwrap().to_string();

    let batch_tag = format!("TEST-IN-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());
    let future_exp = (Local::now().date_naive() + Duration::days(500)).to_string();
    let insp: Value = client
        .post(format!("{}/api/purchase/receipts/{}/inspect", base, rec_id))
        .bearer_auth(&admin_demo)
        .json(&json!({
            "items": [{
                "product_id": normal_prod,
                "batch_no": batch_tag,
                "expiry_date": future_exp,
                "unit_cost": 18,
                "arrived_qty": 10,
                "qualified_qty": 8,
                "unqualified_qty": 2,
                "unqualified_reason": "测试破损2盒"
            }]
        }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(insp["overall_result"], "PARTIAL");
    let insp_id = insp["id"].as_str().unwrap().to_string();

    // Verify both qualified (NORMAL, 8) and unqualified (UNQUALIFIED, 2) batches exist!
    let batches: Vec<Value> = client
        .get(format!("{}/api/warehouse/batches?keyword={}", base, batch_tag))
        .bearer_auth(&admin_demo)
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(batches.len(), 2);
    let qual_batch = batches.iter().find(|b| b["status"] == "NORMAL").unwrap();
    let qual_qty: f64 = qual_batch["qty_on_hand"].as_f64().or_else(|| qual_batch["qty_on_hand"].as_str().and_then(|s| s.parse().ok())).unwrap();
    assert_eq!(qual_qty, 8.0);
    let unqual_batch = batches.iter().find(|b| b["status"] == "UNQUALIFIED").unwrap();
    let unqual_qty: f64 = unqual_batch["qty_on_hand"].as_f64().or_else(|| unqual_batch["qty_on_hand"].as_str().and_then(|s| s.parse().ok())).unwrap();
    assert_eq!(unqual_qty, 2.0);
    let qual_bid = qual_batch["id"].as_str().unwrap();

    // Anti-over-return test: returning 99 > 10/8 must fail with 422!
    let over_ret = client
        .post(format!("{}/api/purchase/returns", base))
        .bearer_auth(&admin_demo)
        .json(&json!({
            "supplier_id": sup1,
            "inspect_id": insp_id,
            "items": [{ "batch_id": qual_bid, "return_qty": 99 }]
        }))
        .send().await.unwrap();
    assert_eq!(over_ret.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 4. Temp log auto abnormal check
    let whs: Vec<Value> = client.get(format!("{}/api/mdm/warehouses", base)).bearer_auth(&admin_demo).send().await.unwrap().json().await.unwrap();
    let wh1 = whs[0]["id"].as_str().unwrap();
    let abn_temp: Value = client
        .post(format!("{}/api/warehouse/temp-logs", base))
        .bearer_auth(&admin_demo)
        .json(&json!({ "warehouse_id": wh1, "period": "MANUAL", "temp_c": 35.0, "humidity_pct": 85.0 }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(abn_temp["is_abnormal"], true);
    let temp_id = Uuid::parse_str(abn_temp["id"].as_str().unwrap()).unwrap();

    // Cleanup test records so demo stays neat
    let _ = sqlx::query("DELETE FROM temp_humidity_logs WHERE id = $1").bind(temp_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_orders WHERE id = $1").bind(Uuid::parse_str(bad_po_id).unwrap()).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM incoming_inspections WHERE id = $1").bind(Uuid::parse_str(&insp_id).unwrap()).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_receipts WHERE id = $1").bind(Uuid::parse_str(&rec_id).unwrap()).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_orders WHERE id = $1").bind(Uuid::parse_str(&good_po_id).unwrap()).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM inventory_ledger WHERE batch_no = $1").bind(&batch_tag).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM inventory_batches WHERE batch_no = $1").bind(&batch_tag).execute(&state.dbs.demo).await;
    let _ = state.redis.invalidate_alerts(huachang_erp_backend::domain::auth::AccountSet::Demo).await;
}
