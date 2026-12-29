mod common;
use axum::http::StatusCode;
use chrono::{Duration, Local};
use huachang_erp_backend::{
    config::AppConfig,
    db::DbPools,
    domain::auth::AccountSet,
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

async fn login_as(client: &Client, base: &str, u: &str, p: &str, a: &str) -> String {
    let res = client
        .post(format!("{}/api/auth/login", base))
        .json(&json!({ "username": u, "password": p, "account_set": a }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    res.json::<Value>().await.unwrap()["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn test_phase8_full_procurement_udi_and_mdm() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();
    let token = login_as(&client, &base, "admin", "admin123", "demo").await;
    let today = Local::now().date_naive();

    let sups: Vec<Value> = client.get(format!("{}/api/mdm/suppliers", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let custs: Vec<Value> = client.get(format!("{}/api/mdm/customers", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let prods: Vec<Value> = client.get(format!("{}/api/mdm/products", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let sup_id = Uuid::parse_str(sups[0]["id"].as_str().unwrap()).unwrap();
    let cust_id = Uuid::parse_str(custs[0]["id"].as_str().unwrap()).unwrap();
    let p_id = Uuid::parse_str(prods[0]["id"].as_str().unwrap()).unwrap();

    // 1. Purchase Plan -> Approve -> Push Inquiry -> Select to PO -> Price Memory Updated
    let plan: Value = client.post(format!("{}/api/purchase/plans", base)).bearer_auth(&token)
        .json(&json!({ "plan_type": "REGULAR", "dept_name": "采购部", "items": [{ "product_id": p_id, "suggested_supplier_id": sup_id, "plan_qty": 5, "est_unit_price": 123.45 }] }))
        .send().await.unwrap().json().await.unwrap();
    let plan_id = Uuid::parse_str(plan["id"].as_str().unwrap()).unwrap();

    let plan_sub_raw: Value = client.post(format!("{}/api/purchase/plans/{}/submit", base, plan_id)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    let plan_sub = common::approve_if_pending(&client, &base, &state.dbs.demo, plan_sub_raw).await;
    assert_eq!(plan_sub["status"], "APPROVED");

    let inq: Value = client.post(format!("{}/api/purchase/plans/{}/push-inquiry", base, plan_id)).bearer_auth(&token)
        .json(&json!({ "supplier_id": sup_id }))
        .send().await.unwrap().json().await.unwrap();
    let inq_id = Uuid::parse_str(inq["id"].as_str().unwrap()).unwrap();

    let po_from_inq: Value = client.post(format!("{}/api/purchase/inquiries/{}/select-to-po", base, inq_id)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    let po1_id = Uuid::parse_str(po_from_inq["id"].as_str().unwrap()).unwrap();

    let mems: Vec<Value> = client.get(format!("{}/api/purchase/price-memory?supplier_id={}&product_id={}", base, sup_id, p_id)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    assert!(!mems.is_empty(), "定标下推PO后必须自动刷新供商价格记忆！");

    // 2. Purchase Contract -> Approve -> Push PO (OK within qty, 422 over remaining!)
    let ct: Value = client.post(format!("{}/api/purchase/contracts", base)).bearer_auth(&token)
        .json(&json!({
            "title": "Phase8 测试合同", "supplier_id": sup_id,
            "start_date": today.to_string(), "end_date": (today + Duration::days(180)).to_string(),
            "items": [{ "product_id": p_id, "contract_qty": 10, "unit_price": 100 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let ct_id = Uuid::parse_str(ct["id"].as_str().unwrap()).unwrap();
    let ct_sub: Value = client.post(format!("{}/api/purchase/contracts/{}/submit", base, ct_id)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(ct_sub["status"], "ACTIVE");

    let cts: Vec<Value> = client.get(format!("{}/api/purchase/contracts", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let my_ct = cts.iter().find(|c| c["id"] == ct_id.to_string()).unwrap();
    let ct_item_id = Uuid::parse_str(my_ct["items"][0]["id"].as_str().unwrap()).unwrap();

    let over_res = client.post(format!("{}/api/purchase/contracts/{}/push-po", base, ct_id)).bearer_auth(&token)
        .json(&json!({ "items": [{ "contract_item_id": ct_item_id, "qty": 999 }] }))
        .send().await.unwrap();
    assert_eq!(over_res.status(), StatusCode::UNPROCESSABLE_ENTITY, "超合同余量下推必须 422 拦截！");

    let ok_po: Value = client.post(format!("{}/api/purchase/contracts/{}/push-po", base, ct_id)).bearer_auth(&token)
        .json(&json!({ "items": [{ "contract_item_id": ct_item_id, "qty": 4 }] }))
        .send().await.unwrap().json().await.unwrap();
    let po2_id = Uuid::parse_str(ok_po["id"].as_str().unwrap()).unwrap();

    // 3. Purchase Return Apply -> Submit -> Push Return deducts stock + Price Adjustment reflects in AP ledger
    let tag = format!("P8-RET-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());
    let op: Value = client.post(format!("{}/api/warehouse/opening-stock", base)).bearer_auth(&token)
        .json(&json!({ "product_id": p_id, "batch_no": tag, "expiry_date": (today + Duration::days(300)).to_string(), "qty": 5, "unit_cost": 10 }))
        .send().await.unwrap().json().await.unwrap();
    let bid = Uuid::parse_str(op["batch_id"].as_str().unwrap()).unwrap();

    let rta: Value = client.post(format!("{}/api/purchase/return-applies", base)).bearer_auth(&token)
        .json(&json!({ "supplier_id": sup_id, "batch_id": bid, "return_qty": 2, "reason": "Phase8 采购退回测试" }))
        .send().await.unwrap().json().await.unwrap();
    let rta_id = Uuid::parse_str(rta["id"].as_str().unwrap()).unwrap();
    let rta_sub_raw: Value = client.post(format!("{}/api/purchase/return-applies/{}/submit", base, rta_id)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let _ = common::approve_if_pending(&client, &base, &state.dbs.demo, rta_sub_raw).await;
    let push_ret: Value = client.post(format!("{}/api/purchase/return-applies/{}/push-return", base, rta_id)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let pret_id = Uuid::parse_str(push_ret["id"].as_str().unwrap()).unwrap();

    let after_ret_qty: (Decimal,) = sqlx::query_as("SELECT qty_on_hand FROM inventory_batches WHERE id=$1").bind(bid).fetch_one(&state.dbs.demo).await.unwrap();
    assert_eq!(after_ret_qty.0, Decimal::from(3), "采购退回申请下推退货后库存必须扣减 2！");

    let ledger_before: Value = client.get(format!("{}/api/finance/ledger", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let ap_before: Decimal = ledger_before["payable"]["total"].as_str().unwrap().parse().unwrap();
    let adj: Value = client.post(format!("{}/api/purchase/price-adjustments", base)).bearer_auth(&token)
        .json(&json!({ "supplier_id": sup_id, "adj_type": "REBATE", "product_id": p_id, "qty": 1, "diff_price": 100, "remark": "Phase8 退差测试" }))
        .send().await.unwrap().json().await.unwrap();
    let adj_id = Uuid::parse_str(adj["id"].as_str().unwrap()).unwrap();
    let ledger_after: Value = client.get(format!("{}/api/finance/ledger", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let ap_after: Decimal = ledger_after["payable"]["total"].as_str().unwrap().parse().unwrap();
    assert_eq!(ap_after, ap_before - Decimal::from(100), "采购退补单 REBATE 必须实时抵减应付总额！");

    // 4. Direct-ship purchase & inspection + CSV export
    let ds: Value = client.post(format!("{}/api/purchase/direct-ships", base)).bearer_auth(&token)
        .json(&json!({
            "supplier_id": sup_id, "customer_id": cust_id, "product_id": p_id,
            "batch_no": "P8-ZD-01", "expiry_date": (today + Duration::days(365)).to_string(),
            "qty": 1, "purchase_price": 100, "sales_price": 150, "inspect_result": "QUALIFIED"
        }))
        .send().await.unwrap().json().await.unwrap();
    let ds_id = Uuid::parse_str(ds["id"].as_str().unwrap()).unwrap();
    let ds_csv = client.get(format!("{}/api/purchase/direct-ships?format=csv", base)).bearer_auth(&token).send().await.unwrap().text().await.unwrap();
    assert!(ds_csv.contains("P8-ZD-01"));

    // 5. GS1 UDI parse (parenthesized + compact) + verify + correct
    let parsed1: Value = client.post(format!("{}/api/udi/parse", base)).bearer_auth(&token)
        .json(&json!({ "code": "(01)06901234567890(11)250101(17)281231(10)LOT99(21)SN99" }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(parsed1["parsed_ok"], true);
    assert_eq!(parsed1["di_code"], "06901234567890");
    assert_eq!(parsed1["batch_no"], "LOT99");
    assert_eq!(parsed1["serial_no"], "SN99");
    assert_eq!(parsed1["expiry_date"], "2028-12-31");

    let parsed2: Value = client.post(format!("{}/api/udi/parse", base)).bearer_auth(&token)
        .json(&json!({ "code": "01069012345678901728123110LOT88" }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(parsed2["di_code"], "06901234567890");
    assert_eq!(parsed2["batch_no"], "LOT88");

    let ver: Value = client.post(format!("{}/api/udi/verifications", base)).bearer_auth(&token)
        .json(&json!({ "verify_type": "UDI", "code_value": "(01)06901234567890(17)281231(10)LOT99(21)SN99", "direction": "IN" }))
        .send().await.unwrap().json().await.unwrap();
    let ver_id = Uuid::parse_str(ver["id"].as_str().unwrap()).unwrap();
    let corr = client.put(format!("{}/api/udi/verifications/{}", base, ver_id)).bearer_auth(&token)
        .json(&json!({ "batch_no": "LOT99-FIX", "remark": "Phase8 测试更正" }))
        .send().await.unwrap();
    assert_eq!(corr.status(), StatusCode::OK);

    // 6. Product CSV bulk import (dry_run + real) & stock limit replenish plan
    let csv = "code,name,spec,unit,reg_cert_no,reg_cert_expiry\nP8-IMP-01,Phase8测试导入纱布,10x10,包,粤械注准2026001,2030-12-31\n";
    let dry: Value = client.post(format!("{}/api/mdm/products/import-csv", base)).bearer_auth(&token)
        .json(&json!({ "csv_text": csv, "dry_run": true }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(dry["ok_count"], 1);
    let real_imp: Value = client.post(format!("{}/api/mdm/products/import-csv", base)).bearer_auth(&token)
        .json(&json!({ "csv_text": csv, "dry_run": false }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(real_imp["ok_count"], 1);

    let limits: Vec<Value> = client.get(format!("{}/api/warehouse/stock-limits", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    assert!(!limits.is_empty());

    // Cleanup all test artifacts cleanly
    let _ = sqlx::query("DELETE FROM udi_verifications WHERE id=$1").bind(ver_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM direct_ship_purchases WHERE id=$1").bind(ds_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_price_adjustment_items WHERE adj_id=$1").bind(adj_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_price_adjustments WHERE id=$1").bind(adj_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_return_items WHERE return_id=$1").bind(pret_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_returns WHERE id=$1").bind(pret_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_return_apply_items WHERE apply_id=$1").bind(rta_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_return_applies WHERE id=$1").bind(rta_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM inventory_ledger WHERE batch_id=$1").bind(bid).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM inventory_batches WHERE id=$1").bind(bid).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_order_items WHERE po_id = ANY($1)").bind(vec![po1_id, po2_id]).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_orders WHERE id = ANY($1)").bind(vec![po1_id, po2_id]).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_contract_items WHERE contract_id=$1").bind(ct_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_contracts WHERE id=$1").bind(ct_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_inquiry_items WHERE inquiry_id=$1").bind(inq_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_inquiries WHERE id=$1").bind(inq_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_plan_items WHERE plan_id=$1").bind(plan_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM purchase_plans WHERE id=$1").bind(plan_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM supplier_price_memories WHERE supplier_id=$1 AND product_id=$2").bind(sup_id).bind(p_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM products WHERE code='P8-IMP-01'").execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM workflow_instances WHERE doc_id = ANY($1)").bind(vec![plan_id, ct_id, rta_id]).execute(&state.dbs.demo).await;
    let _ = state.redis.invalidate_alerts(AccountSet::Demo).await;
}
