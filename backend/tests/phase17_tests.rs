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
async fn test_phase17_ops_nonop_fda_and_692_mappings() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();
    let token = client.post(format!("{}/api/auth/login", base))
        .json(&json!({ "username": "admin", "password": "admin123", "account_set": "demo" }))
        .send().await.unwrap().json::<Value>().await.unwrap()["token"].as_str().unwrap().to_string();
    let pool = &state.dbs.demo;
    let tag = format!("P17-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());

    // 1. 营业外收支 + 一键转凭证 + 资金流水聚合
    let no_res = ok_json(client.post(format!("{}/api/extra/non-operating", base)).bearer_auth(&token)
        .json(&json!({ "entry_type": "YYSR", "category_name": format!("{}测试补贴", tag), "amount": 888.0 })).send().await.unwrap(), "nonop create").await;
    let no_id = Uuid::parse_str(no_res["id"].as_str().unwrap()).unwrap();
    let v_res = ok_json(client.post(format!("{}/api/extra/non-operating/{}/to-voucher", base, no_id)).bearer_auth(&token).send().await.unwrap(), "nonop voucher").await;
    let vid = Uuid::parse_str(v_res["voucher_id"].as_str().unwrap()).unwrap();

    let fund = ok_json(client.get(format!("{}/api/extra/fund-ledger", base)).bearer_auth(&token).send().await.unwrap(), "fund ledger").await;
    assert!(!fund["items"].as_array().unwrap().is_empty());

    // 2. 销售排行 + 标签打印 + 站内公告已读
    let _rk = ok_json(client.get(format!("{}/api/extra/sales-ranking?sort_by=amount", base)).bearer_auth(&token).send().await.unwrap(), "ranking").await;
    let lb = ok_json(client.post(format!("{}/api/extra/labels", base)).bearer_auth(&token)
        .json(&json!({ "label_type": "UDI_LABEL", "product_name": format!("{}标签", tag), "copies": 2 })).send().await.unwrap(), "label job").await;
    let lb_id = Uuid::parse_str(lb["id"].as_str().unwrap()).unwrap();
    let msg = ok_json(client.post(format!("{}/api/extra/messages", base)).bearer_auth(&token)
        .json(&json!({ "title": format!("{}公告", tag), "content": "测试公告内容" })).send().await.unwrap(), "msg create").await;
    let msg_id = Uuid::parse_str(msg["id"].as_str().unwrap()).unwrap();
    let rd = ok_json(client.post(format!("{}/api/extra/messages/{}/read", base, msg_id)).bearer_auth(&token).send().await.unwrap(), "msg read").await;
    assert_eq!(rd["is_read"], true);

    // 3. 初始化向导 / 订单重算 / 省药监上报包生成
    let wiz = ok_json(client.get(format!("{}/api/system-ops/init-wizard-status", base)).bearer_auth(&token).send().await.unwrap(), "wizard").await;
    assert_eq!(wiz["steps"].as_array().unwrap().len(), 6);
    let _rc = ok_json(client.post(format!("{}/api/system-ops/recount-orders", base)).bearer_auth(&token).send().await.unwrap(), "recount").await;
    let fda = ok_json(client.post(format!("{}/api/system-ops/fda-reports/generate", base)).bearer_auth(&token)
        .json(&json!({ "report_type": "PURCHASE_SALES_TRACE" })).send().await.unwrap(), "fda gen").await;
    let fda_id = Uuid::parse_str(fda["id"].as_str().unwrap()).unwrap();
    assert!(fda["xml_payload"].as_str().unwrap().contains("<JXFdaReport"));

    // 4. 金博 692 表 100% 精确映射断言 (一个不落!)
    let maps = ok_json(client.get(format!("{}/api/system-ops/jinbo-mappings", base)).bearer_auth(&token).send().await.unwrap(), "jinbo mappings").await;
    assert_eq!(maps["summary"]["total"], 692, "金博 6.6 全量 692 张表必须一张不落全部入库映射！");
    let prod_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM jinbo_table_mappings").fetch_one(&state.dbs.prod).await.unwrap();
    assert_eq!(prod_cnt.0, 692, "prod 账套也必须包含全部 692 张表纯元数据映射！");

    // Cleanup ALL P17 temporary business rows strictly from demo
    sqlx::query("DELETE FROM fda_report_records WHERE id=$1").bind(fda_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM internal_messages WHERE id=$1").bind(msg_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM label_print_jobs WHERE id=$1").bind(lb_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM non_operating_entries WHERE id=$1").bind(no_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM fin_vouchers WHERE id=$1").bind(vid).execute(pool).await.unwrap();
}
