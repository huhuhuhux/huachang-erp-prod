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
    let res = client
        .post(format!("{}/api/auth/login", base))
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
async fn test_phase14_chain_stores_and_consignment_full() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();
    let token = login_as(&client, &base, "admin", "admin123", "demo").await;
    let pool = &state.dbs.demo;
    let today = Local::now().date_naive();
    let future_exp = (today + Duration::days(500)).format("%Y-%m-%d").to_string();
    let tag = format!("P14-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());

    // Fetch baseline refs
    let prods: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/mdm/products", base)).bearer_auth(&token).send().await.unwrap(), "products").await
    ).unwrap();
    let sups: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/mdm/suppliers", base)).bearer_auth(&token).send().await.unwrap(), "suppliers").await
    ).unwrap();
    let custs: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/mdm/customers", base)).bearer_auth(&token).send().await.unwrap(), "customers").await
    ).unwrap();
    let batches: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/warehouse/batches", base)).bearer_auth(&token).send().await.unwrap(), "batches").await
    ).unwrap();

    let prod_id = prods.iter().find(|p| p["code"] == "CP-002").unwrap()["id"].as_str().unwrap().to_string();
    let sup_id = sups.iter().find(|s| s["code"] == "GF-001").unwrap()["id"].as_str().unwrap().to_string();
    let cust_id = custs.iter().find(|c| c["code"] == "KH-001").unwrap()["id"].as_str().unwrap().to_string();
    let gq_batch_id = batches.iter().find(|b| b["batch_no"] == "DEMO-GQ-01").unwrap()["id"].as_str().unwrap().to_string();

    // Create clean HQ batch for dispatch & consignment tests
    let hq_bno = format!("{}-HQ", tag);
    let open_res = ok_json(
        client.post(format!("{}/api/warehouse/opening-stock", base)).bearer_auth(&token).json(&json!({
            "product_id": prod_id, "batch_no": hq_bno, "expiry_date": future_exp, "qty": 30, "unit_cost": 20.0
        })).send().await.unwrap(),
        "opening stock"
    ).await;
    let hq_bid = Uuid::parse_str(open_res["batch_id"].as_str().unwrap()).unwrap();

    // =========================================================================
    // 1. 多门店连锁配送全闭环
    // =========================================================================
    let st_res = ok_json(
        client.post(format!("{}/api/chain/stores", base)).bearer_auth(&token).json(&json!({
            "store_code": format!("MD-{}", tag),
            "store_name": format!("{}测试门店", tag),
            "store_type": "DIRECT",
            "region_name": "广东省-深圳市",
            "manager_name": "测试店长",
            "credit_limit": 80000
        })).send().await.unwrap(),
        "create store"
    ).await;
    let store_id = Uuid::parse_str(st_res["id"].as_str().unwrap()).unwrap();

    // LSQH 请货 -> LSPH 配货
    let req_res = ok_json(
        client.post(format!("{}/api/chain/requisitions", base)).bearer_auth(&token).json(&json!({
            "store_id": store_id,
            "items": [{ "product_id": prod_id, "req_qty": 10, "unit_price": 45.0 }]
        })).send().await.unwrap(),
        "create requisition"
    ).await;
    let req_id = Uuid::parse_str(req_res["id"].as_str().unwrap()).unwrap();
    let alloc_res = ok_json(
        client.post(format!("{}/api/chain/requisitions/{}/push-allocation", base, req_id)).bearer_auth(&token).send().await.unwrap(),
        "push allocation"
    ).await;
    let alloc_id = Uuid::parse_str(alloc_res["id"].as_str().unwrap()).unwrap();

    // LSFH 过期批 422 硬拦截验证
    let bad_disp = client.post(format!("{}/api/chain/dispatches", base)).bearer_auth(&token).json(&json!({
        "store_id": store_id,
        "items": [{ "batch_id": gq_batch_id, "qty": 1 }]
    })).send().await.unwrap();
    assert_eq!(bad_disp.status(), StatusCode::UNPROCESSABLE_ENTITY, "门店发货过期批必须 422 硬拦截");
    let bad_disp_body: Value = bad_disp.json().await.unwrap();
    assert_eq!(bad_disp_body["details"]["reason"], "EXPIRED_BATCH_BLOCKED");

    // LSFH 正常发货 10 件
    let disp_res = ok_json(
        client.post(format!("{}/api/chain/dispatches", base)).bearer_auth(&token).json(&json!({
            "alloc_id": alloc_id, "store_id": store_id, "depart_temp_c": 5.0,
            "carrier_name": "顺丰冷运", "waybill_no": format!("WB-{}", tag),
            "items": [{ "batch_id": hq_bid, "qty": 10, "unit_price": 45.0 }]
        })).send().await.unwrap(),
        "create dispatch"
    ).await;
    let disp_id = Uuid::parse_str(disp_res["id"].as_str().unwrap()).unwrap();

    // LSSH 门店签收 (自动加门店库存 = 10)
    let rec_res = ok_json(
        client.post(format!("{}/api/chain/receipts", base)).bearer_auth(&token).json(&json!({
            "dispatch_id": disp_id, "arrival_temp_c": 5.2, "temp_ok": true, "package_ok": true
        })).send().await.unwrap(),
        "create store receipt"
    ).await;
    let rec_id = Uuid::parse_str(rec_res["id"].as_str().unwrap()).unwrap();

    let sinv: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/chain/inventory?store_id={}", base, store_id)).bearer_auth(&token).send().await.unwrap(), "store inv").await
    ).unwrap();
    assert_eq!(dec(&sinv[0]["qty_on_hand"]), 10.0, "签收后门店库存应为 10");

    // LSTH 门店退货 4 件 -> 确认回入总部仓 (门店剩 6)
    let ret_res = ok_json(
        client.post(format!("{}/api/chain/returns", base)).bearer_auth(&token).json(&json!({
            "store_id": store_id, "reason": format!("{} 滞销退回", tag),
            "items": [{ "product_id": prod_id, "batch_no": hq_bno, "expiry_date": future_exp, "qty": 4, "unit_cost": 20.0 }]
        })).send().await.unwrap(),
        "create store return"
    ).await;
    let ret_id = Uuid::parse_str(ret_res["id"].as_str().unwrap()).unwrap();
    let _ = ok_json(
        client.post(format!("{}/api/chain/returns/{}/confirm", base, ret_id)).bearer_auth(&token).send().await.unwrap(),
        "confirm store return"
    ).await;
    let sinv2: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/chain/inventory?store_id={}", base, store_id)).bearer_auth(&token).send().await.unwrap(), "store inv 2").await
    ).unwrap();
    assert_eq!(dec(&sinv2[0]["qty_on_hand"]), 6.0, "退货确认后门店库存应为 6");

    // MDPH 门店铺货 2 件
    let dist_res = ok_json(
        client.post(format!("{}/api/chain/distributions", base)).bearer_auth(&token).json(&json!({
            "title": format!("{} 铺货测试", tag),
            "items": [{ "store_id": store_id, "product_id": prod_id, "batch_id": hq_bid, "qty": 2, "unit_price": 45.0 }]
        })).send().await.unwrap(),
        "create distribution"
    ).await;
    let dist_id = Uuid::parse_str(dist_res["id"].as_str().unwrap()).unwrap();

    // MDTJ 门店调价
    let adj_res = ok_json(
        client.post(format!("{}/api/chain/price-adjustments", base)).bearer_auth(&token).json(&json!({
            "store_id": store_id, "product_id": prod_id,
            "new_retail_price": 52.0, "new_member_price": 46.0, "new_min_price": 38.0,
            "reason": format!("{} 调价", tag)
        })).send().await.unwrap(),
        "store price adj"
    ).await;
    let padj_id = Uuid::parse_str(adj_res["id"].as_str().unwrap()).unwrap();
    let prices: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/chain/prices?store_id={}", base, store_id)).bearer_auth(&token).send().await.unwrap(), "store prices").await
    ).unwrap();
    assert_eq!(dec(&prices[0]["retail_price"]), 52.0);

    // MDJK 门店缴款 + JKHD 缴款调整
    let rm_res = ok_json(
        client.post(format!("{}/api/chain/remittances", base)).bearer_auth(&token).json(&json!({
            "store_id": store_id, "pay_method": "BANK", "amount": 1000.0, "fee_amount": 10.0,
            "bank_ref_no": format!("BK-{}", tag)
        })).send().await.unwrap(),
        "create remittance"
    ).await;
    let remit_id = Uuid::parse_str(rm_res["id"].as_str().unwrap()).unwrap();
    assert_eq!(dec(&rm_res["net_amount"]), 990.0);

    let rma_res = ok_json(
        client.post(format!("{}/api/chain/remittance-adjustments", base)).bearer_auth(&token).json(&json!({
            "remit_id": remit_id, "diff_amount": -20.0, "reason": "银行跨行差额"
        })).send().await.unwrap(),
        "remit adj"
    ).await;
    assert_eq!(dec(&rma_res["final_amount"]), 970.0);

    // =========================================================================
    // 2. 委托/受托代销 8 类单据全闭环
    // =========================================================================
    let st_bno = format!("{}-ST", tag);
    let stsh = ok_json(
        client.post(format!("{}/api/consignment/docs", base)).bearer_auth(&token).json(&json!({
            "doc_type": "STSH", "partner_id": sup_id,
            "items": [{ "product_id": prod_id, "batch_no": st_bno, "expiry_date": future_exp, "qty": 10, "unit_price": 20.0 }]
        })).send().await.unwrap(),
        "STSH"
    ).await;
    let stsb = ok_json(
        client.post(format!("{}/api/consignment/docs", base)).bearer_auth(&token).json(&json!({
            "doc_type": "STSB", "partner_id": sup_id,
            "items": [{ "product_id": prod_id, "batch_no": st_bno, "qty": 0, "unit_price": 25.0 }]
        })).send().await.unwrap(),
        "STSB"
    ).await;
    let stth = ok_json(
        client.post(format!("{}/api/consignment/docs", base)).bearer_auth(&token).json(&json!({
            "doc_type": "STTH", "partner_id": sup_id,
            "items": [{ "product_id": prod_id, "batch_no": st_bno, "qty": 2, "unit_price": 25.0 }]
        })).send().await.unwrap(),
        "STTH"
    ).await;
    let stjs = ok_json(
        client.post(format!("{}/api/consignment/docs", base)).bearer_auth(&token).json(&json!({
            "doc_type": "STJS", "partner_id": sup_id,
            "items": [{ "product_id": prod_id, "batch_no": st_bno, "qty": 5, "unit_price": 25.0 }]
        })).send().await.unwrap(),
        "STJS"
    ).await;
    let stjs_no = stjs["doc_no"].as_str().unwrap().to_string();
    assert_eq!(dec(&stjs["total_amount"]), 125.0);
    assert!(stjs["finance_ref"].as_str().is_some(), "STJS 结算必须自动生成应付记录");

    // 委托方向 WTFH 过期批 422 硬拦截
    let bad_wt = client.post(format!("{}/api/consignment/docs", base)).bearer_auth(&token).json(&json!({
        "doc_type": "WTFH", "partner_id": cust_id,
        "items": [{ "batch_id": gq_batch_id, "qty": 1, "unit_price": 40.0 }]
    })).send().await.unwrap();
    assert_eq!(bad_wt.status(), StatusCode::UNPROCESSABLE_ENTITY, "委托发货过期批必须 422 硬拦截");

    let wtfh = ok_json(
        client.post(format!("{}/api/consignment/docs", base)).bearer_auth(&token).json(&json!({
            "doc_type": "WTFH", "partner_id": cust_id,
            "items": [{ "batch_id": hq_bid, "qty": 8, "unit_price": 40.0 }]
        })).send().await.unwrap(),
        "WTFH"
    ).await;
    let wtsb = ok_json(
        client.post(format!("{}/api/consignment/docs", base)).bearer_auth(&token).json(&json!({
            "doc_type": "WTSB", "partner_id": cust_id,
            "items": [{ "product_id": prod_id, "batch_no": hq_bno, "qty": 0, "unit_price": 45.0 }]
        })).send().await.unwrap(),
        "WTSB"
    ).await;
    let wtth = ok_json(
        client.post(format!("{}/api/consignment/docs", base)).bearer_auth(&token).json(&json!({
            "doc_type": "WTTH", "partner_id": cust_id,
            "items": [{ "product_id": prod_id, "batch_no": hq_bno, "qty": 2, "unit_price": 45.0 }]
        })).send().await.unwrap(),
        "WTTH"
    ).await;
    let wtjs = ok_json(
        client.post(format!("{}/api/consignment/docs", base)).bearer_auth(&token).json(&json!({
            "doc_type": "WTJS", "partner_id": cust_id,
            "items": [{ "product_id": prod_id, "batch_no": hq_bno, "qty": 4, "unit_price": 45.0 }]
        })).send().await.unwrap(),
        "WTJS"
    ).await;
    let wtjs_no = wtjs["doc_no"].as_str().unwrap().to_string();
    assert_eq!(dec(&wtjs["total_amount"]), 180.0);
    assert!(wtjs["finance_ref"].as_str().is_some(), "WTJS 结算必须自动生成应收记录");

    let summary: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/consignment/summary", base)).bearer_auth(&token).send().await.unwrap(), "consign summary").await
    ).unwrap();
    assert!(summary.len() >= 2);

    // =========================================================================
    // 严格清理全部 P14 临时数据（仅 demo，绝不触碰 prod）
    // =========================================================================
    let doc_ids: Vec<Uuid> = [&stsh, &stsb, &stth, &stjs, &wtfh, &wtsb, &wtth, &wtjs]
        .iter().map(|v| Uuid::parse_str(v["id"].as_str().unwrap()).unwrap()).collect();
    sqlx::query("DELETE FROM finance_payments WHERE ref_doc_no IN ($1, $2)")
        .bind(&stjs_no).bind(&wtjs_no).execute(pool).await.unwrap();
    for did in doc_ids {
        sqlx::query("DELETE FROM consignment_docs WHERE id=$1").bind(did).execute(pool).await.unwrap();
    }
    sqlx::query("DELETE FROM consignment_stocks WHERE batch_no LIKE $1").bind(format!("{}%", tag)).execute(pool).await.unwrap();

    sqlx::query("DELETE FROM store_remittances WHERE id=$1").bind(remit_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM store_price_adjustments WHERE id=$1").bind(padj_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM store_initial_distributions WHERE id=$1").bind(dist_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM store_return_applies WHERE id=$1").bind(ret_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM store_receipts WHERE id=$1").bind(rec_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM store_dispatches WHERE id=$1").bind(disp_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM store_allocations WHERE id=$1").bind(alloc_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM store_requisitions WHERE id=$1").bind(req_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM inventory_ledger WHERE batch_id=$1 OR batch_no LIKE $2").bind(hq_bid).bind(format!("{}%", tag)).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM inventory_batches WHERE id=$1 OR batch_no LIKE $2").bind(hq_bid).bind(format!("{}%", tag)).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM retail_stores WHERE id=$1").bind(store_id).execute(pool).await.unwrap();
}
