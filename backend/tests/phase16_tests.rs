use axum::http::StatusCode;
use huachang_erp_backend::{
    config::AppConfig, db::DbPools, redis_client::RedisStore, routes::build_router, seed::seed_all, state::AppState,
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
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap(); });
    (format!("http://{}", addr), state)
}

async fn ok_json(resp: Response, ctx: &str) -> Value {
    let st = resp.status(); let text = resp.text().await.unwrap_or_default();
    assert_eq!(st, StatusCode::OK, "[{}] expected 200, got {}: {}", ctx, st, text);
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

#[tokio::test]
async fn test_phase16_gsp_full_archives_and_doc_cabinet() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();
    let token = client.post(format!("{}/api/auth/login", base))
        .json(&json!({ "username": "admin", "password": "admin123", "account_set": "demo" }))
        .send().await.unwrap().json::<Value>().await.unwrap()["token"].as_str().unwrap().to_string();
    let pool = &state.dbs.demo;
    let tag = format!("P16-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());

    let prods: Vec<Value> = serde_json::from_value(ok_json(client.get(format!("{}/api/mdm/products", base)).bearer_auth(&token).send().await.unwrap(), "products").await).unwrap();
    let pid = prods[0]["id"].as_str().unwrap().to_string();

    // 1. 文件借阅 -> 归还
    let brw = ok_json(client.post(format!("{}/api/gsp-archives/doc-borrows", base)).bearer_auth(&token)
        .json(&json!({ "doc_no": format!("DOC-{}", tag), "doc_name": "测试文件", "borrower_name": "李春玉" })).send().await.unwrap(), "doc borrow").await;
    let brw_id = Uuid::parse_str(brw["id"].as_str().unwrap()).unwrap();
    let ret = ok_json(client.post(format!("{}/api/gsp-archives/doc-borrows/{}/return", base, brw_id)).bearer_auth(&token).send().await.unwrap(), "doc return").await;
    assert_eq!(ret["status"], "RETURNED");

    // 2. 企业树形文档柜 & 批号检验报告 GOODJYBG
    let fld = ok_json(client.post(format!("{}/api/gsp-archives/folders", base)).bearer_auth(&token)
        .json(&json!({ "folder_code": format!("FD-{}", tag), "folder_name": "P16测试目录" })).send().await.unwrap(), "folder").await;
    let fld_id = Uuid::parse_str(fld["id"].as_str().unwrap()).unwrap();
    let _fil = ok_json(client.post(format!("{}/api/gsp-archives/files", base)).bearer_auth(&token)
        .json(&json!({ "folder_id": fld_id, "file_title": format!("{}文档", tag) })).send().await.unwrap(), "file").await;
    let rep = ok_json(client.post(format!("{}/api/gsp-archives/batch-reports", base)).bearer_auth(&token)
        .json(&json!({ "report_no": format!("JY-{}", tag), "product_id": pid, "batch_no": tag, "inspect_org": "厂家质检" })).send().await.unwrap(), "batch report").await;
    let rep_id = Uuid::parse_str(rep["id"].as_str().unwrap()).unwrap();

    // 3. CAPA 整改闭环
    let capa = ok_json(client.post(format!("{}/api/gsp-archives/capa", base)).bearer_auth(&token)
        .json(&json!({ "nonconformity": format!("{}不符合项", tag), "owner_name": "黄铖荣" })).send().await.unwrap(), "capa").await;
    let capa_id = Uuid::parse_str(capa["id"].as_str().unwrap()).unwrap();
    let capa2 = ok_json(client.put(format!("{}/api/gsp-archives/capa/{}", base, capa_id)).bearer_auth(&token)
        .json(&json!({ "nonconformity": format!("{}不符合项", tag), "owner_name": "黄铖荣", "verify_result": "验证通过", "status": "CLOSED" })).send().await.unwrap(), "capa close").await;
    assert_eq!(capa2["status"], "CLOSED");

    // 4. 顾客满意度自动算综合分
    let sat = ok_json(client.post(format!("{}/api/gsp-archives/satisfactions", base)).bearer_auth(&token)
        .json(&json!({ "customer_name": format!("{}客户", tag), "quality_score": 90, "delivery_score": 96, "service_score": 99 })).send().await.unwrap(), "sat").await;
    let score = sat["total_score"].as_f64().or_else(|| sat["total_score"].as_str().and_then(|s| s.parse().ok())).unwrap();
    assert!((score - 95.0).abs() < 0.01);
    let sat_id = Uuid::parse_str(sat["id"].as_str().unwrap()).unwrap();

    // Cleanup ALL P16 temp rows strictly from demo
    sqlx::query("DELETE FROM gsp_customer_satisfactions WHERE id=$1").bind(sat_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM gsp_capa_orders WHERE id=$1").bind(capa_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM batch_inspection_reports WHERE id=$1").bind(rep_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM enterprise_doc_folders WHERE id=$1").bind(fld_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM gsp_doc_borrow_logs WHERE id=$1").bind(brw_id).execute(pool).await.unwrap();
}
