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
async fn test_phase11_accounting_and_production_full() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();
    let token = login_as(&client, &base, "admin", "admin123", "demo").await;
    let today = Local::now().date_naive();
    let pool = &state.dbs.demo;

    // ===== 1. 借贷不平 422 拦截 + 平衡凭证审过账 + 试算平衡 & 资产负债表绝对平衡 & 利润表 =====
    let unbal = client.post(format!("{}/api/accounting/vouchers", base)).bearer_auth(&token)
        .json(&json!({
            "period_code": "2026-12",
            "lines": [
                { "summary": "借方", "account_code": "1002", "debit_amount": 1000, "credit_amount": 0 },
                { "summary": "贷方不平", "account_code": "6001", "debit_amount": 0, "credit_amount": 900 }
            ]
        })).send().await.unwrap();
    assert_eq!(unbal.status(), StatusCode::UNPROCESSABLE_ENTITY, "借贷不平凭证必须被 HTTP 422 拦截！");

    let v1: Value = client.post(format!("{}/api/accounting/vouchers", base)).bearer_auth(&token)
        .json(&json!({
            "period_code": "2026-12",
            "lines": [
                { "summary": "收到销售款", "account_code": "1002", "debit_amount": 5000, "credit_amount": 0 },
                { "summary": "确认收入", "account_code": "6001", "debit_amount": 0, "credit_amount": 5000 }
            ]
        })).send().await.unwrap().json().await.unwrap();
    let v1_id = Uuid::parse_str(v1["id"].as_str().unwrap()).unwrap();

    let rv: Value = client.post(format!("{}/api/accounting/vouchers/{}/review", base, v1_id)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    assert_eq!(rv["status"], "REVIEWED");

    let unrv: Value = client.post(format!("{}/api/accounting/vouchers/{}/unreview", base, v1_id)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    assert_eq!(unrv["status"], "DRAFT");

    let _ = client.post(format!("{}/api/accounting/vouchers/{}/review", base, v1_id)).bearer_auth(&token).send().await.unwrap();
    let pst: Value = client.post(format!("{}/api/accounting/vouchers/{}/post", base, v1_id)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    assert_eq!(pst["status"], "POSTED");

    let tb: Value = client.get(format!("{}/api/accounting/trial-balance", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    assert_eq!(tb["is_balanced"], true, "试算平衡表借贷必须绝对相等！");

    let bs: Value = client.get(format!("{}/api/accounting/statements/balance-sheet", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    assert_eq!(bs["is_balanced"], true, "资产负债表必须满足 资产 == 负债 + 所有者权益！");

    let inc: Value = client.get(format!("{}/api/accounting/statements/income", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    assert!(inc["net_profit"].to_string().trim_matches('"').parse::<f64>().unwrap() >= 5000.0);

    // ===== 2. 结转损益 =====
    let pl: Value = client.post(format!("{}/api/accounting/close-profit-loss", base)).bearer_auth(&token)
        .json(&json!({ "period_code": "2026-12" })).send().await.unwrap().json().await.unwrap();
    let pl_vid = Uuid::parse_str(pl["id"].as_str().unwrap()).unwrap();

    // ===== 3. 出纳日记账 + 固定资产折旧转凭证 + 工资表转凭证 =====
    let cn: Value = client.post(format!("{}/api/accounting/cashier", base)).bearer_auth(&token)
        .json(&json!({ "account_code": "1002", "summary": "P11出纳测试收入", "income_amount": 1000, "expense_amount": 0 }))
        .send().await.unwrap().json().await.unwrap();
    let cn_id = Uuid::parse_str(cn["id"].as_str().unwrap()).unwrap();
    let cn_v: Value = client.post(format!("{}/api/accounting/cashier/{}/to-voucher", base, cn_id)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let cn_vid = Uuid::parse_str(cn_v["voucher_id"].as_str().unwrap()).unwrap();

    let fa: Value = client.post(format!("{}/api/accounting/assets", base)).bearer_auth(&token)
        .json(&json!({ "asset_code": "FA-P11-01", "name": "P11测试设备", "original_value": 12000, "residual_rate": 0.0, "useful_months": 12 }))
        .send().await.unwrap().json().await.unwrap();
    let fa_id = Uuid::parse_str(fa["id"].as_str().unwrap()).unwrap();
    let dep: Value = client.post(format!("{}/api/accounting/assets/{}/depreciate", base, fa_id)).bearer_auth(&token).json(&json!({})).send().await.unwrap().json().await.unwrap();
    assert_eq!(dep["amount"].to_string().trim_matches('"'), "1000.00");
    let dep_vid = Uuid::parse_str(dep["voucher_id"].as_str().unwrap()).unwrap();

    let gz: Value = client.post(format!("{}/api/accounting/payroll", base)).bearer_auth(&token)
        .json(&json!({ "period_code": "2026-12", "default_base": 5000, "default_piece": 200 }))
        .send().await.unwrap().json().await.unwrap();
    let gz_id = Uuid::parse_str(gz["id"].as_str().unwrap()).unwrap();
    let gz_v: Value = client.post(format!("{}/api/accounting/payroll/{}/to-voucher", base, gz_id)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let gz_vid = Uuid::parse_str(gz_v["voucher_id"].as_str().unwrap()).unwrap();

    // ===== 4. 多级 BOM 递归展开 + 齐套缺料分析 + 制令 -> 领料 -> 验收完工入库 =====
    let boms: Vec<Value> = client.get(format!("{}/api/production/boms", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let top_bom = boms.iter().find(|b| b["bom_code"] == "BOM-DEMO-TOP").unwrap();
    let top_bom_id = Uuid::parse_str(top_bom["id"].as_str().unwrap()).unwrap();
    let top_prod_id = Uuid::parse_str(top_bom["product_id"].as_str().unwrap()).unwrap();

    let exp: Value = client.get(format!("{}/api/production/boms/{}/explode?qty=2", base, top_bom_id)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let nodes = exp["nodes"].as_array().unwrap();
    assert!(nodes.iter().any(|n| n["level_no"] == 1));
    assert!(nodes.iter().any(|n| n["level_no"] == 2), "多级 BOM 必须通过 WITH RECURSIVE 展开到第 2 层！");

    let mrp: Value = client.post(format!("{}/api/production/mrp-analyze", base)).bearer_auth(&token)
        .json(&json!({ "bom_id": top_bom_id, "plan_qty": 100 })).send().await.unwrap().json().await.unwrap();
    assert!(!mrp["items"].as_array().unwrap().is_empty());

    let prods: Vec<Value> = client.get(format!("{}/api/mdm/products", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let sups: Vec<Value> = client.get(format!("{}/api/mdm/suppliers", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let p_raw_id = Uuid::parse_str(prods[0]["id"].as_str().unwrap()).unwrap();
    let sup_id = Uuid::parse_str(sups[0]["id"].as_str().unwrap()).unwrap();
    let exp_ok = (today + Duration::days(365)).format("%Y-%m-%d").to_string();

    let b_raw: Value = client.post(format!("{}/api/warehouse/opening-stock", base)).bearer_auth(&token)
        .json(&json!({ "product_id": p_raw_id, "batch_no": "P11-RAW-01", "expiry_date": exp_ok, "qty": 10, "unit_cost": 5 }))
        .send().await.unwrap().json().await.unwrap();
    let b_raw_id = Uuid::parse_str(b_raw["batch_id"].as_str().unwrap()).unwrap();

    let sczl: Value = client.post(format!("{}/api/production/orders", base)).bearer_auth(&token)
        .json(&json!({ "product_id": top_prod_id, "bom_id": top_bom_id, "plan_qty": 2 }))
        .send().await.unwrap().json().await.unwrap();
    let sczl_id = Uuid::parse_str(sczl["id"].as_str().unwrap()).unwrap();

    let _ = client.post(format!("{}/api/production/orders/{}/decompose", base, sczl_id)).bearer_auth(&token).send().await.unwrap();

    let iss: Value = client.post(format!("{}/api/production/issues", base)).bearer_auth(&token)
        .json(&json!({ "order_id": sczl_id, "items": [{ "batch_id": b_raw_id, "qty": 2 }] }))
        .send().await.unwrap().json().await.unwrap();
    let iss_id = Uuid::parse_str(iss["id"].as_str().unwrap()).unwrap();

    let rec: Value = client.post(format!("{}/api/production/receipts", base)).bearer_auth(&token)
        .json(&json!({ "order_id": sczl_id, "batch_no": "P11-FG-01", "expiry_date": exp_ok, "qty": 2, "unit_cost": 20, "inspect_result": "QUALIFIED" }))
        .send().await.unwrap().json().await.unwrap();
    let rec_id = Uuid::parse_str(rec["id"].as_str().unwrap()).unwrap();

    // ===== 5. 外协出库发料 -> 外协入库成品 -> 外协退货 =====
    let os_iss: Value = client.post(format!("{}/api/production/outsource", base)).bearer_auth(&token)
        .json(&json!({ "doc_type": "ISSUE", "supplier_id": sup_id, "items": [{ "batch_id": b_raw_id, "qty": 2 }] }))
        .send().await.unwrap().json().await.unwrap();
    let os_iss_id = Uuid::parse_str(os_iss["id"].as_str().unwrap()).unwrap();

    let os_rec: Value = client.post(format!("{}/api/production/outsource", base)).bearer_auth(&token)
        .json(&json!({ "doc_type": "RECEIPT", "supplier_id": sup_id, "processing_fee": 200, "items": [{ "product_id": p_raw_id, "batch_no": "P11-OS-01", "expiry_date": exp_ok, "qty": 2, "unit_cost": 15 }] }))
        .send().await.unwrap().json().await.unwrap();
    let os_rec_id = Uuid::parse_str(os_rec["id"].as_str().unwrap()).unwrap();

    let os_ret: Value = client.post(format!("{}/api/production/outsource", base)).bearer_auth(&token)
        .json(&json!({ "doc_type": "RETURN", "supplier_id": sup_id, "items": [{ "batch_id": b_raw_id, "qty": 1 }] }))
        .send().await.unwrap().json().await.unwrap();
    let os_ret_id = Uuid::parse_str(os_ret["id"].as_str().unwrap()).unwrap();

    // ===== Clean up all temporary test rows =====
    let _ = sqlx::query("DELETE FROM outsource_orders WHERE id IN ($1,$2,$3)").bind(os_iss_id).bind(os_rec_id).bind(os_ret_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM production_receipts WHERE id=$1").bind(rec_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM production_material_issues WHERE id=$1").bind(iss_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM production_orders WHERE id=$1").bind(sczl_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM inventory_ledger WHERE batch_no LIKE 'P11-%'").execute(pool).await;
    let _ = sqlx::query("DELETE FROM inventory_batches WHERE batch_no LIKE 'P11-%'").execute(pool).await;
    let _ = sqlx::query("DELETE FROM fin_payroll_sheets WHERE id=$1").bind(gz_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM fin_fixed_assets WHERE id=$1").bind(fa_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM fin_cashier_entries WHERE id=$1").bind(cn_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM fin_vouchers WHERE id IN ($1,$2,$3,$4,$5)").bind(v1_id).bind(pl_vid).bind(cn_vid).bind(dep_vid).bind(gz_vid).execute(pool).await;
}
