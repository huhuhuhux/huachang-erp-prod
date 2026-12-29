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
async fn test_phase10_full_sales_pos_carrier_quality_and_reports() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();
    let token = login_as(&client, &base, "admin", "admin123", "demo").await;
    let today = Local::now().date_naive();
    let pool = &state.dbs.demo;

    let custs: Vec<Value> = client.get(format!("{}/api/mdm/customers", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let prods: Vec<Value> = client.get(format!("{}/api/mdm/products", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let carriers: Vec<Value> = client.get(format!("{}/api/mdm/carriers", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let cust_id = Uuid::parse_str(custs[0]["id"].as_str().unwrap()).unwrap();
    let p1_id = Uuid::parse_str(prods[0]["id"].as_str().unwrap()).unwrap();
    let car_id = Uuid::parse_str(carriers[0]["id"].as_str().unwrap()).unwrap();

    let rtag = &Uuid::new_v4().to_string()[..6].to_uppercase();
    let b_ok_no = format!("P10-OK-{}", rtag);
    let b_bad_no = format!("P10-EXP-{}", rtag);
    let plate_no = format!("粤B{}", rtag);
    let exp_ok = (today + Duration::days(365)).format("%Y-%m-%d").to_string();
    let exp_bad = (today - Duration::days(10)).format("%Y-%m-%d").to_string();

    let b_ok: Value = client.post(format!("{}/api/warehouse/opening-stock", base)).bearer_auth(&token)
        .json(&json!({ "product_id": p1_id, "batch_no": b_ok_no, "expiry_date": exp_ok, "qty": 10, "unit_cost": 10 }))
        .send().await.unwrap().json().await.unwrap();
    let b_ok_id = Uuid::parse_str(b_ok["batch_id"].as_str().unwrap()).unwrap();

    let b_bad: Value = client.post(format!("{}/api/warehouse/opening-stock", base)).bearer_auth(&token)
        .json(&json!({ "product_id": p1_id, "batch_no": b_bad_no, "expiry_date": exp_bad, "qty": 2, "unit_cost": 10 }))
        .send().await.unwrap().json().await.unwrap();
    let b_bad_id = Uuid::parse_str(b_bad["batch_id"].as_str().unwrap()).unwrap();

    // ===== 1. 销售合同审批 -> 下推订单 + 客户价格记忆 + 销售退补单实时影响应收账本 =====
    let ct: Value = client.post(format!("{}/api/sales/contracts", base)).bearer_auth(&token)
        .json(&json!({ "customer_id": cust_id, "items": [{ "product_id": p1_id, "qty": 5, "unit_price": 199.00 }] }))
        .send().await.unwrap().json().await.unwrap();
    let ct_id = Uuid::parse_str(ct["id"].as_str().unwrap()).unwrap();

    let ct_sub_raw: Value = client.post(format!("{}/api/sales/contracts/{}/submit", base, ct_id)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    let ct_sub = common::approve_if_pending(&client, &base, &state.dbs.demo, ct_sub_raw).await;
    assert_eq!(ct_sub["status"], "APPROVED");

    let so_push: Value = client.post(format!("{}/api/sales/contracts/{}/push-so", base, ct_id)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    let so_id = Uuid::parse_str(so_push["id"].as_str().unwrap()).unwrap();

    let mems: Vec<Value> = client.get(format!("{}/api/sales/price-memory?customer_id={}&product_id={}", base, cust_id, p1_id)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    assert!(!mems.is_empty());

    let ledger_before: Value = client.get(format!("{}/api/finance/ledger", base)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    let ar_before: f64 = ledger_before["receivable"]["total"].to_string().trim_matches('"').parse().unwrap();

    let reb: Value = client.post(format!("{}/api/sales/rebates", base)).bearer_auth(&token)
        .json(&json!({ "customer_id": cust_id, "adj_type": "SUPPLEMENT", "total_diff_amount": 300.00, "reason": "P10补差" }))
        .send().await.unwrap().json().await.unwrap();
    let reb_id = Uuid::parse_str(reb["id"].as_str().unwrap()).unwrap();

    let ledger_after: Value = client.get(format!("{}/api/finance/ledger", base)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    let ar_after: f64 = ledger_after["receivable"]["total"].to_string().trim_matches('"').parse().unwrap();
    assert!((ar_after - ar_before - 300.0).abs() < 0.01, "销售补差必须实时增加应收账款！");

    // ===== 2. POS 收银（过期批 422 拦截 + 会员折扣 + 现金券抵扣 + 积分累计）-> POS 日结 =====
    let mem: Value = client.post(format!("{}/api/pos/members", base)).bearer_auth(&token)
        .json(&json!({ "member_name": "P10测试会员", "level_name": "GOLD" }))
        .send().await.unwrap().json().await.unwrap();
    let mem_id = Uuid::parse_str(mem["id"].as_str().unwrap()).unwrap();

    let vch: Value = client.post(format!("{}/api/pos/vouchers", base)).bearer_auth(&token)
        .json(&json!({ "member_id": mem_id, "face_value": 20, "min_spend": 50, "expiry_date": exp_ok }))
        .send().await.unwrap().json().await.unwrap();
    let vch_id = Uuid::parse_str(vch["id"].as_str().unwrap()).unwrap();
    let vch_code = vch["voucher_code"].as_str().unwrap().to_string();

    let pos_exp = client.post(format!("{}/api/pos/sales", base)).bearer_auth(&token)
        .json(&json!({ "items": [{ "batch_id": b_bad_id, "qty": 1, "unit_price": 100 }] }))
        .send().await.unwrap();
    assert_eq!(pos_exp.status(), StatusCode::UNPROCESSABLE_ENTITY, "POS收银必须硬拦截过期批次！");

    let pos_ok: Value = client.post(format!("{}/api/pos/sales", base)).bearer_auth(&token)
        .json(&json!({
            "member_id": mem_id, "voucher_code": vch_code, "pay_method": "WECHAT",
            "items": [{ "batch_id": b_ok_id, "qty": 2, "unit_price": 100 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let pos_sale_id = Uuid::parse_str(pos_ok["id"].as_str().unwrap()).unwrap();
    // 200 * 0.90 - 20 = 160
    assert_eq!(pos_ok["payable_amount"].to_string().trim_matches('"'), "160.00");

    let closing: Value = client.post(format!("{}/api/pos/daily-closings", base)).bearer_auth(&token)
        .json(&json!({}))
        .send().await.unwrap().json().await.unwrap();
    let closing_id = Uuid::parse_str(closing["id"].as_str().unwrap()).unwrap();
    assert!(closing["order_count"].as_i64().unwrap() >= 1);

    // ===== 3. 承运全栈（车辆/冷藏箱/评估 QR-033/保险理赔/冷链在途超温告警） =====
    let veh: Value = client.post(format!("{}/api/carrier/vehicles", base)).bearer_auth(&token)
        .json(&json!({ "plate_no": plate_no, "carrier_id": car_id, "is_refrigerated": true, "temp_range": "2~8℃" }))
        .send().await.unwrap().json().await.unwrap();
    let veh_id = Uuid::parse_str(veh["id"].as_str().unwrap()).unwrap();

    let eval: Value = client.post(format!("{}/api/carrier/evaluations", base)).bearer_auth(&token)
        .json(&json!({ "carrier_id": car_id, "qual_score": 19, "cold_chain_score": 18, "timeliness_score": 17, "damage_rate_score": 18, "service_score": 19 }))
        .send().await.unwrap().json().await.unwrap();
    let eval_id = Uuid::parse_str(eval["id"].as_str().unwrap()).unwrap();
    assert_eq!(eval["conclusion"], "QUALIFIED");

    let claim: Value = client.post(format!("{}/api/carrier/insurance-claims", base)).bearer_auth(&token)
        .json(&json!({ "carrier_id": car_id, "waybill_no": "WB-P10", "insured_amt": 5000, "claim_amt": 500, "loss_detail": "外箱受潮" }))
        .send().await.unwrap().json().await.unwrap();
    let claim_id = Uuid::parse_str(claim["id"].as_str().unwrap()).unwrap();

    let alarm: Value = client.post(format!("{}/api/carrier/transit-temps", base)).bearer_auth(&token)
        .json(&json!({ "waybill_no": "WB-P10", "vehicle_id": veh_id, "temp_c": 12.5, "temp_min_c": 2, "temp_max_c": 8 }))
        .send().await.unwrap().json().await.unwrap();
    let temp_id = Uuid::parse_str(alarm["id"].as_str().unwrap()).unwrap();
    assert_eq!(alarm["is_alarm"], true, "超出2~8℃必须触发冷链在途超温告警！");

    // ===== 4. 质量停售通知单自动锁定批次 + 抽样 + 重点养护同步商品标记 =====
    let ss: Value = client.post(format!("{}/api/quality/stop-sale-notices", base)).bearer_auth(&token)
        .json(&json!({ "batch_id": b_ok_id, "product_id": p1_id, "batch_no": b_ok_no, "reason": "P10质量排查", "auto_lock": true }))
        .send().await.unwrap().json().await.unwrap();
    let ss_id = Uuid::parse_str(ss["id"].as_str().unwrap()).unwrap();
    assert_eq!(ss["locked_batches"], 1);
    let b_st: (String,) = sqlx::query_as("SELECT status FROM inventory_batches WHERE id=$1").bind(b_ok_id).fetch_one(pool).await.unwrap();
    assert_eq!(b_st.0, "LOCKED");

    let smp: Value = client.post(format!("{}/api/quality/samplings", base)).bearer_auth(&token)
        .json(&json!({ "batch_id": b_ok_id, "product_id": p1_id, "batch_no": b_ok_no, "sample_qty": 1, "test_items": "外观与无菌" }))
        .send().await.unwrap().json().await.unwrap();
    let smp_id = Uuid::parse_str(smp["id"].as_str().unwrap()).unwrap();

    // ===== 5. 综合报表（经理查询、单据跟踪、流向、滞销、HeAllKu核算、期末结转与反结转） =====
    let mgr: Value = client.get(format!("{}/api/reports/manager-overview", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    assert!(mgr["inventory_qty"].is_string() || mgr["inventory_qty"].is_number());

    let bills: Vec<Value> = client.get(format!("{}/api/reports/look-bill", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    assert!(!bills.is_empty());

    let _flow = client.get(format!("{}/api/reports/device-flow", base)).bearer_auth(&token).send().await.unwrap();
    let _slow = client.get(format!("{}/api/reports/slow-moving?days=30", base)).bearer_auth(&token).send().await.unwrap();

    let rec: Value = client.post(format!("{}/api/reports/reconcile", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    assert_eq!(rec["is_consistent"], true, "批次库存与库存流水汇总必须100%一致！");

    let periods: Vec<Value> = client.get(format!("{}/api/reports/periods", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let p_2612_id = Uuid::parse_str(periods.iter().find(|p| p["period_code"] == "2026-12").unwrap()["id"].as_str().unwrap()).unwrap();

    let closed: Value = client.post(format!("{}/api/reports/periods/{}/close", base, p_2612_id)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    assert_eq!(closed["next_period"], "2027-01");

    let reopened: Value = client.post(format!("{}/api/reports/periods/{}/reopen", base, p_2612_id)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    assert_eq!(reopened["status"], "OPEN");

    // ===== Clean up all temporary test rows from demo DB =====
    let _ = sqlx::query("DELETE FROM accounting_periods WHERE period_code='2027-01'").execute(pool).await;
    let _ = sqlx::query("UPDATE accounting_periods SET snapshot_json=NULL WHERE id=$1").bind(p_2612_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM system_backup_logs").execute(pool).await;
    let _ = sqlx::query("DELETE FROM quality_stop_sale_notices WHERE id=$1").bind(ss_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM quality_sampling_records WHERE id=$1").bind(smp_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM cold_chain_transit_temps WHERE id=$1").bind(temp_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM insurance_claims WHERE id=$1").bind(claim_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM carrier_evaluations WHERE id=$1").bind(eval_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM carrier_vehicles WHERE id=$1").bind(veh_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM pos_daily_closings WHERE id=$1").bind(closing_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM pos_sales WHERE id=$1").bind(pos_sale_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM pos_vouchers WHERE id=$1").bind(vch_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM pos_members WHERE id=$1").bind(mem_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM sales_price_rebates WHERE id=$1").bind(reb_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM sales_orders WHERE id=$1").bind(so_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM sales_contracts WHERE id=$1").bind(ct_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM workflow_instances WHERE doc_id=$1").bind(ct_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM inventory_ledger WHERE batch_no LIKE 'P10-%'").execute(pool).await;
    let _ = sqlx::query("DELETE FROM inventory_batches WHERE batch_no LIKE 'P10-%'").execute(pool).await;
}
