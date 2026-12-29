use axum::http::StatusCode;
use chrono::{Duration, Local};
use huachang_erp_backend::{
    config::AppConfig,
    db::DbPools,
    domain::{
        auth::AccountSet,
        license::evaluate_expiry,
    },
    redis_client::RedisStore,
    routes::{
        attachments::{resolve_upload_path, safe_relative_filename},
        build_router,
    },
    seed::seed_all,
    state::AppState,
};
use reqwest::{multipart, Client};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use uuid::Uuid;

async fn spawn_test_server() -> (String, AppState) {
    let config = AppConfig::from_env();
    let dbs = DbPools::init(&config).await.expect("PG init failed");
    seed_all(&dbs.prod, &dbs.demo).await.expect("Seed failed");
    let redis = RedisStore::init(&config.redis_url).await.expect("Redis init failed");
    let state = AppState {
        config,
        dbs,
        redis,
    };
    let app = build_router(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (format!("http://{}", addr), state)
}

async fn login_as(client: &Client, base: &str, username: &str, password: &str, account_set: &str) -> Value {
    let res = client
        .post(format!("{}/api/auth/login", base))
        .json(&json!({ "username": username, "password": password, "account_set": account_set }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK, "login failed for {}", username);
    res.json().await.unwrap()
}

#[test]
fn test_license_expiry_evaluation_pure() {
    let today = Local::now().date_naive();
    let id = Uuid::new_v4();

    // Expired => BLOCKER
    let expired = evaluate_expiry(
        today,
        "manufacturer",
        id,
        "测试厂",
        "生产许可证",
        Some("CERT-1"),
        Some(today - Duration::days(10)),
        90,
        "/mdm/manufacturers",
    )
    .expect("should flag expired");
    assert_eq!(expired.severity, "BLOCKER");
    assert_eq!(expired.days_remaining, -10);
    assert!(expired.message.contains("过期"));

    // Near expiry => WARNING
    let near = evaluate_expiry(
        today,
        "product",
        id,
        "测试器械",
        "注册证",
        Some("REG-1"),
        Some(today + Duration::days(30)),
        90,
        "/mdm/products",
    )
    .expect("should flag near expiry");
    assert_eq!(near.severity, "WARNING");
    assert_eq!(near.days_remaining, 30);

    // Valid far future => None
    let valid = evaluate_expiry(
        today,
        "product",
        id,
        "正常器械",
        "注册证",
        Some("REG-2"),
        Some(today + Duration::days(365)),
        90,
        "/mdm/products",
    );
    assert!(valid.is_none());
}

#[test]
fn test_attachment_path_traversal_blocked() {
    assert!(safe_relative_filename("..\\..\\windows\\system32\\cmd.exe").is_err());
    assert!(safe_relative_filename("../secret.txt").is_err());
    assert!(safe_relative_filename("C:\\Windows\\win.ini").is_err());
    assert!(safe_relative_filename("foo\0bar.pdf").is_err());
    assert!(resolve_upload_path(AccountSet::Demo, "../prod/secret.pdf").is_err());
    assert!(resolve_upload_path(AccountSet::Demo, "abc-123.pdf").is_ok());
}

#[tokio::test]
async fn test_sprint2_full_integration() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();

    // 1. Strict Redis session test (orphan JWT must return 401!)
    let orphan_login = login_as(&client, &base, "0015", "123456", "demo").await;
    let orphan_token = orphan_login["token"].as_str().unwrap().to_string();
    let claims = huachang_erp_backend::domain::auth::decode_jwt(&state.config.jwt_secret, &orphan_token).unwrap();
    state.redis.delete_session(&claims.jti).await.unwrap();
    let orphan_res = client
        .get(format!("{}/api/auth/me", base))
        .bearer_auth(&orphan_token)
        .send()
        .await
        .unwrap();
    assert_eq!(
        orphan_res.status(),
        StatusCode::UNAUTHORIZED,
        "Redis 中 session 不存在时，孤儿 JWT 必须被拒绝返回 401！"
    );

    // 2. Demo alerts contain real license warnings/blockers while prod stays clean
    let admin_demo = login_as(&client, &base, "admin", "admin123", "demo").await;
    let demo_token = admin_demo["token"].as_str().unwrap().to_string();
    let admin_prod = login_as(&client, &base, "admin", "admin123", "prod").await;
    let prod_token = admin_prod["token"].as_str().unwrap().to_string();

    let demo_alerts: Value = client
        .get(format!("{}/api/alerts/summary", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(
        demo_alerts["license_blocker_count"].as_i64().unwrap() >= 1,
        "demo 账套应预置至少 1 条过期证照阻断"
    );
    assert!(
        demo_alerts["license_warning_count"].as_i64().unwrap() >= 1,
        "demo 账套应预置至少 1 条临期证照预警"
    );

    let prod_prods: Vec<Value> = client
        .get(format!("{}/api/mdm/products", base))
        .bearer_auth(&prod_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    // prod 账套已合法导入金博真实基础主数据 (HC*)，但绝不能混入 demo 演示器械 (CP-*) 或业务单据
    let prod_demo_prods: Vec<Value> = prod_prods
        .into_iter()
        .filter(|p| p["code"].as_str().unwrap_or("").starts_with("CP-"))
        .collect();
    assert!(prod_demo_prods.is_empty(), "prod 账套绝不能混入 demo 演示器械 (CP-*)！");
    let prod_po_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM purchase_orders")
        .fetch_one(&state.dbs.prod)
        .await
        .unwrap();
    assert_eq!(prod_po_cnt.0, 0, "prod 账套绝不能混入业务采购订单！");

    // 3. Explicit null clearing in update_user (Sprint 1 optional enhancement)
    let hr_login = login_as(&client, &base, "0019", "123456", "demo").await;
    let hr_id = hr_login["user"]["id"].as_str().unwrap().to_string();
    client
        .put(format!("{}/api/users/{}", base, hr_id))
        .bearer_auth(&demo_token)
        .json(&json!({ "remark": "temp-remark" }))
        .send()
        .await
        .unwrap();
    client
        .put(format!("{}/api/users/{}", base, hr_id))
        .bearer_auth(&demo_token)
        .json(&json!({ "remark": Value::Null }))
        .send()
        .await
        .unwrap();
    let hr_after: Value = client
        .get(format!("{}/api/users/{}", base, hr_id))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(hr_after["remark"].is_null(), "显式传 null 应能清空 remark");

    // 4. First-business product multi-level approval closure:
    //    李欢欢(0016) 发起 -> 刘爽(0013) 同意 -> 黄铖荣(0012) 同意 -> 李喆洋(0011) 最终批准 -> 自动写入 products 表!
    let buyer_token = login_as(&client, &base, "0016", "123456", "demo").await["token"]
        .as_str()
        .unwrap()
        .to_string();
    let qm_token = login_as(&client, &base, "0013", "123456", "demo").await["token"]
        .as_str()
        .unwrap()
        .to_string();
    let qd_token = login_as(&client, &base, "0012", "123456", "demo").await["token"]
        .as_str()
        .unwrap()
        .to_string();
    let gm_token = login_as(&client, &base, "0011", "123456", "demo").await["token"]
        .as_str()
        .unwrap()
        .to_string();

    let prod_code = format!("CP-WF-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());
    let create_app: Value = client
        .post(format!("{}/api/first-business/applications", base))
        .bearer_auth(&buyer_token)
        .json(&json!({
            "app_type": "PRODUCT",
            "title": format!("测试首营闭环产品 {}", prod_code),
            "payload_json": {
                "code": prod_code,
                "name": "集成测试心电图机",
                "spec": "ECG-1200",
                "unit": "台",
                "reg_cert_no": "粤械注准20262078888",
                "reg_cert_expiry": (Local::now().date_naive() + Duration::days(700)).to_string(),
                "storage_condition": "NORMAL",
                "expiry_near_days": 180
            }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let app_id = create_app["id"].as_str().unwrap().to_string();

    let submit_app: Value = client
        .post(format!("{}/api/first-business/applications/{}/submit", base, app_id))
        .bearer_auth(&buyer_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(submit_app["status"], "IN_APPROVAL");
    let inst_id = submit_app["workflow_instance_id"].as_str().unwrap().to_string();

    // 刘爽 approve (step 1)
    let r1 = client
        .post(format!("{}/api/workflow/instances/{}/action", base, inst_id))
        .bearer_auth(&qm_token)
        .json(&json!({ "action": "approve", "comment": "资料齐全，质量管理员初审通过" }))
        .send()
        .await
        .unwrap();
    assert_eq!(r1.status(), StatusCode::OK);

    // 黄铖荣 approve (step 2) — 金博真实 FIRST_PRODUCT 流程为 2 级（刘爽 -> 黄铖荣），若配置了第 3 级则继续李喆洋终审
    let r2 = client
        .post(format!("{}/api/workflow/instances/{}/action", base, inst_id))
        .bearer_auth(&qd_token)
        .json(&json!({ "action": "approve", "comment": "符合 GSP 首营要求" }))
        .send()
        .await
        .unwrap();
    assert_eq!(r2.status(), StatusCode::OK);
    let r2_body: Value = r2.json().await.unwrap();

    let final_body: Value = if r2_body["status"] == "IN_APPROVAL" {
        // 李喆洋 final approve (step 3)
        let r3 = client
            .post(format!("{}/api/workflow/instances/{}/action", base, inst_id))
            .bearer_auth(&gm_token)
            .json(&json!({ "action": "approve", "comment": "批准准入" }))
            .send()
            .await
            .unwrap();
        assert_eq!(r3.status(), StatusCode::OK);
        r3.json().await.unwrap()
    } else {
        r2_body
    };
    assert_eq!(final_body["status"], "APPROVED");
    let created_prod_id = final_body["linked_entity_id"].as_str().unwrap().to_string();

    // Verify product now exists in official demo products table!
    let prods: Vec<Value> = client
        .get(format!("{}/api/mdm/products?keyword={}", base, prod_code))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(
        prods.iter().any(|p| p["id"] == created_prod_id && p["code"] == prod_code),
        "末级审批通过后必须同事务自动写入 products 表！"
    );

    // 5. Missing-approver node must return clear Chinese 422 error!
    let defs: Vec<Value> = client
        .get(format!("{}/api/workflow/definitions", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let carrier_def_id = defs
        .iter()
        .find(|d| d["doc_type"] == "FIRST_CARRIER")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Save node with non-existent user UUID
    let fake_user_id = Uuid::new_v4();
    let _ = client
        .put(format!("{}/api/workflow/definitions/{}/nodes", base, carrier_def_id))
        .bearer_auth(&demo_token)
        .json(&json!({
            "nodes": [{
                "step_order": 1,
                "node_name": "空审批人测试节点",
                "approver_type": "USER",
                "approver_id": fake_user_id
            }]
        }))
        .send()
        .await
        .unwrap();

    let carrier_app: Value = client
        .post(format!("{}/api/first-business/applications", base))
        .bearer_auth(&buyer_token)
        .json(&json!({
            "app_type": "CARRIER",
            "title": "缺审批人拦截测试承运商",
            "payload_json": {
                "code": format!("CY-MISS-{}", &Uuid::new_v4().to_string()[..4]),
                "name": "测试缺审批人承运商",
                "biz_license_no": "BL-1",
                "transport_license_no": "TL-1"
            }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let carrier_app_id = carrier_app["id"].as_str().unwrap().to_string();

    let miss_submit = client
        .post(format!("{}/api/first-business/applications/{}/submit", base, carrier_app_id))
        .bearer_auth(&buyer_token)
        .send()
        .await
        .unwrap();
    assert_eq!(
        miss_submit.status(),
        StatusCode::UNPROCESSABLE_ENTITY,
        "节点无启用审批人时必须返回 HTTP 422 清晰中文提示"
    );

    // 6. Empty-workflow auto-pass test! Clear nodes -> submit -> immediately APPROVED (auto_passed = true)!
    client
        .put(format!("{}/api/workflow/definitions/{}/nodes", base, carrier_def_id))
        .bearer_auth(&demo_token)
        .json(&json!({ "nodes": [] }))
        .send()
        .await
        .unwrap();

    let auto_submit: Value = client
        .post(format!("{}/api/first-business/applications/{}/submit", base, carrier_app_id))
        .bearer_auth(&buyer_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(auto_submit["status"], "APPROVED");
    assert_eq!(auto_submit["auto_passed"], true);
    let auto_carrier_id = auto_submit["linked_entity_id"].as_str().unwrap().to_string();

    // Restore FIRST_CARRIER default nodes (POS-QM -> POS-QD)
    let positions: Vec<Value> = client
        .get(format!("{}/api/positions", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let qm_pos = positions.iter().find(|p| p["code"] == "POS-QM").unwrap()["id"].as_str().unwrap();
    let qd_pos = positions.iter().find(|p| p["code"] == "POS-QD").unwrap()["id"].as_str().unwrap();
    client
        .put(format!("{}/api/workflow/definitions/{}/nodes", base, carrier_def_id))
        .bearer_auth(&demo_token)
        .json(&json!({
            "nodes": [
                { "step_order": 1, "node_name": "质量管理员审核", "approver_type": "POSITION", "approver_id": qm_pos },
                { "step_order": 2, "node_name": "质量负责人批准", "approver_type": "POSITION", "approver_id": qd_pos }
            ]
        }))
        .send()
        .await
        .unwrap();

    // 7. Attachment real upload -> download -> delete
    let form = multipart::Form::new()
        .text("entity_type", "product")
        .text("entity_id", created_prod_id.clone())
        .text("attach_type_code", "REG_CERT")
        .part(
            "file",
            multipart::Part::bytes(b"huachang-gsp-test-pdf-content".to_vec())
                .file_name("reg_cert_test.txt")
                .mime_str("text/plain")
                .unwrap(),
        );
    let up_res = client
        .post(format!("{}/api/attachments", base))
        .bearer_auth(&demo_token)
        .multipart(form)
        .send()
        .await
        .unwrap();
    assert_eq!(up_res.status(), StatusCode::OK);
    let up_body: Value = up_res.json().await.unwrap();
    let att_id = up_body["id"].as_str().unwrap().to_string();

    let dl_res = client
        .get(format!("{}/api/attachments/{}/download", base, att_id))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap();
    assert_eq!(dl_res.status(), StatusCode::OK);
    assert_eq!(dl_res.text().await.unwrap(), "huachang-gsp-test-pdf-content");

    // Clean up test records
    let _ = client.delete(format!("{}/api/attachments/{}", base, att_id)).bearer_auth(&demo_token).send().await;
    let _ = client.delete(format!("{}/api/mdm/products/{}", base, created_prod_id)).bearer_auth(&demo_token).send().await;
    let _ = client.delete(format!("{}/api/mdm/carriers/{}", base, auto_carrier_id)).bearer_auth(&demo_token).send().await;
    let _ = sqlx::query("DELETE FROM first_business_applications WHERE id = ANY($1)")
        .bind(vec![Uuid::parse_str(&app_id).unwrap(), Uuid::parse_str(&carrier_app_id).unwrap()])
        .execute(&state.dbs.demo)
        .await;
}
