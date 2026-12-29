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
async fn test_sprint4_full_integration_and_concurrency() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();
    let admin_token = login_as(&client, &base, "admin", "admin123", "demo").await["token"].as_str().unwrap().to_string();
    let insp_token = login_as(&client, &base, "0014", "123456", "demo").await["token"].as_str().unwrap().to_string();

    let custs: Vec<Value> = client.get(format!("{}/api/mdm/customers", base)).bearer_auth(&admin_token).send().await.unwrap().json().await.unwrap();
    let cust_id = custs.iter().find(|c| c["code"] == "KH-001").unwrap()["id"].as_str().unwrap().to_string();
    let carriers: Vec<Value> = client.get(format!("{}/api/mdm/carriers", base)).bearer_auth(&admin_token).send().await.unwrap().json().await.unwrap();
    let carrier_id = carriers[0]["id"].as_str().unwrap().to_string();
    let prods: Vec<Value> = client.get(format!("{}/api/mdm/products", base)).bearer_auth(&admin_token).send().await.unwrap().json().await.unwrap();
    let prod_id = prods.iter().find(|p| p["code"] == "CP-002").unwrap()["id"].as_str().unwrap().to_string();

    let batches: Vec<Value> = client.get(format!("{}/api/warehouse/batches", base)).bearer_auth(&admin_token).send().await.unwrap().json().await.unwrap();
    let gq_batch = batches.iter().find(|b| b["batch_no"] == "DEMO-GQ-01").unwrap();
    let gq_id = gq_batch["id"].as_str().unwrap().to_string();
    let jxq_batch = batches.iter().find(|b| b["batch_no"] == "DEMO-JXQ-01").unwrap();
    let jxq_id = jxq_batch["id"].as_str().unwrap().to_string();

    // 1. Expired batch DEMO-GQ-01 MUST be HARD BLOCKED with HTTP 422 + EXPIRED_BATCH_BLOCKED!
    let exp_res = client
        .post(format!("{}/api/sales/outbounds", base))
        .bearer_auth(&admin_token)
        .json(&json!({
            "customer_id": cust_id,
            "items": [{ "batch_id": gq_id, "qty": 1, "unit_price": 32 }]
        }))
        .send().await.unwrap();
    assert_eq!(exp_res.status(), StatusCode::UNPROCESSABLE_ENTITY, "过期批次必须被 422 硬拦截！");
    let exp_body: Value = exp_res.json().await.unwrap();
    assert_eq!(exp_body["details"]["reason"], "EXPIRED_BATCH_BLOCKED");

    // 2. Near-expiry batch DEMO-JXQ-01 returns warning and PASSES!
    let near_res = client
        .post(format!("{}/api/sales/outbounds", base))
        .bearer_auth(&admin_token)
        .json(&json!({
            "customer_id": cust_id,
            "items": [{ "batch_id": jxq_id, "qty": 1, "unit_price": 32 }]
        }))
        .send().await.unwrap();
    assert_eq!(near_res.status(), StatusCode::OK);
    let near_body: Value = near_res.json().await.unwrap();
    assert_eq!(near_body["has_near_expiry"], true);
    assert!(!near_body["warnings"].as_array().unwrap().is_empty());
    let near_ob_id = Uuid::parse_str(near_body["id"].as_str().unwrap()).unwrap();

    // Restore DEMO-JXQ-01 qty immediately
    sqlx::query("UPDATE inventory_batches SET qty_on_hand = qty_on_hand + 1 WHERE id = $1")
        .bind(Uuid::parse_str(&jxq_id).unwrap()).execute(&state.dbs.demo).await.unwrap();
    sqlx::query("DELETE FROM inventory_ledger WHERE biz_doc_id = $1").bind(near_ob_id).execute(&state.dbs.demo).await.unwrap();
    sqlx::query("DELETE FROM sales_outbounds WHERE id = $1").bind(near_ob_id).execute(&state.dbs.demo).await.unwrap();

    // 3. REAL tokio 10-way concurrent race grabbing 5 units (strictly 5 succeed, 5 get 422, final qty = 0!)
    let race_tag = format!("RACE-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());
    let race_exp = (Local::now().date_naive() + Duration::days(500)).to_string();
    let opening: Value = client
        .post(format!("{}/api/warehouse/opening-stock", base))
        .bearer_auth(&admin_token)
        .json(&json!({
            "product_id": prod_id, "batch_no": race_tag, "expiry_date": race_exp, "qty": 5, "unit_cost": 18
        }))
        .send().await.unwrap().json().await.unwrap();
    let race_bid = opening["batch_id"].as_str().unwrap().to_string();

    let mut handles = Vec::new();
    for _ in 0..10 {
        let c = client.clone();
        let u = format!("{}/api/sales/outbounds", base);
        let tok = admin_token.clone();
        let cid = cust_id.clone();
        let bid = race_bid.clone();
        handles.push(tokio::spawn(async move {
            c.post(&u)
                .bearer_auth(&tok)
                .json(&json!({
                    "customer_id": cid,
                    "items": [{ "batch_id": bid, "qty": 1, "unit_price": 32 }]
                }))
                .send().await.unwrap()
        }));
    }

    let mut ok_count = 0;
    let mut reject_count = 0;
    let mut created_race_obs = Vec::new();
    for h in handles {
        let resp = h.await.unwrap();
        if resp.status() == StatusCode::OK {
            ok_count += 1;
            let body: Value = resp.json().await.unwrap();
            created_race_obs.push(Uuid::parse_str(body["id"].as_str().unwrap()).unwrap());
        } else if resp.status() == StatusCode::UNPROCESSABLE_ENTITY {
            reject_count += 1;
        }
    }
    assert_eq!(ok_count, 5, "10 并发抢 5 件必须恰好 5 次成功！");
    assert_eq!(reject_count, 5, "10 并发抢 5 件必须恰好 5 次 422 拒单！");

    let final_qty: (rust_decimal::Decimal,) = sqlx::query_as("SELECT qty_on_hand FROM inventory_batches WHERE id = $1")
        .bind(Uuid::parse_str(&race_bid).unwrap())
        .fetch_one(&state.dbs.demo).await.unwrap();
    assert_eq!(final_qty.0, rust_decimal::Decimal::ZERO, "并发抢购后最终库存必须严格为 0！");

    // 4. Locked batch MUST be rejected with 422 (use proper opening-stock so HeAllKu ledger stays 100% balanced!)
    let flow_tag = format!("S4-FLOW-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());
    let flow_open: Value = client
        .post(format!("{}/api/warehouse/opening-stock", base))
        .bearer_auth(&admin_token)
        .json(&json!({
            "product_id": prod_id, "batch_no": flow_tag, "expiry_date": race_exp, "qty": 2, "unit_cost": 18
        }))
        .send().await.unwrap().json().await.unwrap();
    let race_bid = flow_open["batch_id"].as_str().unwrap().to_string();
    let race_uuid = Uuid::parse_str(&race_bid).unwrap();
    sqlx::query("UPDATE inventory_batches SET status = 'LOCKED' WHERE id = $1")
        .bind(race_uuid).execute(&state.dbs.demo).await.unwrap();
    let lock_res = client
        .post(format!("{}/api/sales/outbounds", base))
        .bearer_auth(&admin_token)
        .json(&json!({
            "customer_id": cust_id,
            "items": [{ "batch_id": race_bid, "qty": 1, "unit_price": 32 }]
        }))
        .send().await.unwrap();
    assert_eq!(lock_res.status(), StatusCode::UNPROCESSABLE_ENTITY, "锁定批次必须禁止出库！");

    // 5. Full closure: SO -> submit -> approve (if multi-step) -> outbound -> review(PASS) -> delivery note -> shipment -> sign!
    sqlx::query("UPDATE inventory_batches SET status = 'NORMAL' WHERE id = $1")
        .bind(race_uuid).execute(&state.dbs.demo).await.unwrap();
    let so: Value = client
        .post(format!("{}/api/sales/orders", base))
        .bearer_auth(&admin_token)
        .json(&json!({
            "customer_id": cust_id,
            "items": [{ "product_id": prod_id, "qty": 1, "unit_price": 32 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let so_id = so["id"].as_str().unwrap().to_string();
    let so_sub_raw: Value = client.post(format!("{}/api/sales/orders/{}/submit", base, so_id)).bearer_auth(&admin_token).send().await.unwrap().json().await.unwrap();
    let so_sub = common::approve_if_pending(&client, &base, &state.dbs.demo, so_sub_raw).await;
    assert_eq!(so_sub["status"], "APPROVED");

    let ob: Value = client
        .post(format!("{}/api/sales/outbounds", base))
        .bearer_auth(&admin_token)
        .json(&json!({
            "so_id": so_id, "customer_id": cust_id,
            "items": [{ "batch_id": race_bid, "qty": 1, "unit_price": 32 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let ob_id = ob["id"].as_str().unwrap().to_string();

    let rev: Value = client
        .post(format!("{}/api/sales/outbounds/{}/review", base, ob_id))
        .bearer_auth(&insp_token)
        .json(&json!({ "result": "PASS", "comment": "双人复核通过" }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(rev["result"], "PASS");
    let dn_id = rev["delivery_note_id"].as_str().unwrap().to_string();

    let ship: Value = client
        .post(format!("{}/api/sales/shipments", base))
        .bearer_auth(&admin_token)
        .json(&json!({ "delivery_note_id": dn_id, "carrier_id": carrier_id, "tracking_no": "SF-TEST-01" }))
        .send().await.unwrap().json().await.unwrap();
    let ship_id = ship["id"].as_str().unwrap().to_string();

    let sign: Value = client
        .post(format!("{}/api/sales/shipments/{}/sign", base, ship_id))
        .bearer_auth(&admin_token)
        .json(&json!({ "signer_name": "医院张护士" }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(sign["status"], "SIGNED");

    // 6. Expired customer license blocks SO submission with HTTP 422!
    let exp_cust_id = Uuid::new_v4();
    let exp_code = format!("KH-EXP-{}", &Uuid::new_v4().to_string()[..4]);
    sqlx::query("INSERT INTO customers (id, code, name, customer_type, biz_license_no, biz_license_expiry, first_business_status) VALUES ($1,$2,'过期测试客户','HOSPITAL','BL-EXP',$3,'APPROVED')")
        .bind(exp_cust_id).bind(&exp_code).bind(Local::now().date_naive() - Duration::days(15))
        .execute(&state.dbs.demo).await.unwrap();
    let bad_so: Value = client
        .post(format!("{}/api/sales/orders", base))
        .bearer_auth(&admin_token)
        .json(&json!({
            "customer_id": exp_cust_id,
            "items": [{ "product_id": prod_id, "qty": 1, "unit_price": 32 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let bad_so_id = bad_so["id"].as_str().unwrap();
    let bad_so_sub = client.post(format!("{}/api/sales/orders/{}/submit", base, bad_so_id)).bearer_auth(&admin_token).send().await.unwrap();
    assert_eq!(bad_so_sub.status(), StatusCode::UNPROCESSABLE_ENTITY, "过期客户资质必须阻断销售订单提交！");

    // Cleanup all temporary test artifacts from demo DB
    let _ = sqlx::query("DELETE FROM shipments WHERE id = $1").bind(Uuid::parse_str(&ship_id).unwrap()).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM delivery_notes WHERE id = $1").bind(Uuid::parse_str(&dn_id).unwrap()).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM outbound_reviews WHERE outbound_id = $1").bind(Uuid::parse_str(&ob_id).unwrap()).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM sales_outbounds WHERE id = $1").bind(Uuid::parse_str(&ob_id).unwrap()).execute(&state.dbs.demo).await;
    for oid in created_race_obs {
        let _ = sqlx::query("DELETE FROM sales_outbounds WHERE id = $1").bind(oid).execute(&state.dbs.demo).await;
    }
    let _ = sqlx::query("DELETE FROM sales_orders WHERE id = ANY($1)").bind(vec![Uuid::parse_str(&so_id).unwrap(), Uuid::parse_str(bad_so_id).unwrap()]).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM customers WHERE id = $1").bind(exp_cust_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM inventory_ledger WHERE batch_id = $1").bind(race_uuid).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM inventory_batches WHERE id = $1").bind(race_uuid).execute(&state.dbs.demo).await;
    let _ = state.redis.invalidate_alerts(huachang_erp_backend::domain::auth::AccountSet::Demo).await;
}
