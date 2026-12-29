use axum::http::StatusCode;
use huachang_erp_backend::{
    config::AppConfig,
    db::DbPools,
    domain::{
        auth::{decode_jwt, hash_password, issue_jwt, verify_password, AccountSet},
        rbac::{has_permission, validate_role_manage_remains},
    },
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

async fn login_as(client: &Client, base: &str, username: &str, password: &str, account_set: &str) -> (StatusCode, Value) {
    let res = client
        .post(format!("{}/api/auth/login", base))
        .json(&json!({
            "username": username,
            "password": password,
            "account_set": account_set
        }))
        .send()
        .await
        .unwrap();
    let status = res.status();
    let body: Value = res.json().await.unwrap();
    (status, body)
}

#[test]
fn test_argon2_password_verify() {
    let hash = hash_password("admin123").expect("hash failed");
    assert!(verify_password("admin123", &hash));
    assert!(!verify_password("123456", &hash));
    assert!(!verify_password("", &hash));

    let emp_hash = hash_password("123456").expect("hash failed");
    assert!(verify_password("123456", &emp_hash));
    assert!(!verify_password("wrongpass", &emp_hash));
}

#[test]
fn test_account_set_and_jwt_binding() {
    assert_eq!(AccountSet::parse_strict("prod").unwrap(), AccountSet::Prod);
    assert_eq!(AccountSet::parse_strict("demo").unwrap(), AccountSet::Demo);
    assert!(AccountSet::parse_strict("other").is_err());

    let uid = Uuid::new_v4();
    let (token, claims) = issue_jwt("test-secret", 2, uid, "0015", "胡佳纬", AccountSet::Demo).unwrap();
    let decoded = decode_jwt("test-secret", &token).unwrap();
    assert_eq!(decoded.sub, uid);
    assert_eq!(decoded.jti, claims.jti);
    assert_eq!(decoded.account_set, AccountSet::Demo);
    assert!(decode_jwt("wrong-secret", &token).is_err());
}

#[test]
fn test_whitelist_rbac_and_self_lock_rules() {
    let perms = vec!["dashboard:view".to_string(), "system:user:view".to_string()];
    assert!(has_permission(&perms, "dashboard:view"));
    assert!(!has_permission(&perms, "system:role:manage"));
    assert!(!has_permission(&[], "dashboard:view"));

    assert!(validate_role_manage_remains(1).is_ok());
    assert!(validate_role_manage_remains(2).is_ok());
    assert!(validate_role_manage_remains(0).is_err());
}

#[tokio::test]
async fn test_sprint1_full_integration() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();

    // 1. Health check
    let health: Value = client
        .get(format!("{}/api/health", base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["status"], "ok");
    assert_eq!(health["checks"]["postgres_prod"], true);
    assert_eq!(health["checks"]["postgres_demo"], true);
    assert_eq!(health["checks"]["redis"], true);

    // 2. Verify exact 9 employees & company name in login-users
    let login_users: Vec<Value> = client
        .get(format!("{}/api/auth/login-users?account_set=prod", base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let expected_names = vec![
        ("0011", "李喆洋"),
        ("0012", "黄铖荣"),
        ("0013", "刘爽"),
        ("0014", "李春玉"),
        ("0015", "胡佳纬"),
        ("0016", "李欢欢"),
        ("0017", "冯晓风"),
        ("0018", "王泽滔"),
        ("0019", "陈淑娟"),
    ];
    for (no, name) in expected_names {
        let found = login_users
            .iter()
            .any(|u| u["employee_no"] == no && u["real_name"] == name);
        assert!(found, "缺少或写错员工: {} {}", no, name);
    }

    // 3. Login admin (demo) & admin (prod)
    let (st_demo, demo_login) = login_as(&client, &base, "admin", "admin123", "demo").await;
    assert_eq!(st_demo, StatusCode::OK);
    let demo_token = demo_login["token"].as_str().unwrap().to_string();
    let demo_admin_id = demo_login["user"]["id"].as_str().unwrap().to_string();
    assert_eq!(demo_login["account_set"], "demo");

    let (st_prod, prod_login) = login_as(&client, &base, "admin", "admin123", "prod").await;
    assert_eq!(st_prod, StatusCode::OK);
    let prod_token = prod_login["token"].as_str().unwrap().to_string();
    assert_eq!(prod_login["account_set"], "prod");

    // 4. Cross-account-set mismatch header must be rejected with 403
    let cross_res = client
        .get(format!("{}/api/departments", base))
        .bearer_auth(&demo_token)
        .header("X-Account-Set", "prod")
        .send()
        .await
        .unwrap();
    assert_eq!(cross_res.status(), StatusCode::FORBIDDEN);

    // 5. Dual account-set data isolation: create dept in demo -> invisible in prod
    let tmp_code = format!("DEPT-TEST-{}", &Uuid::new_v4().to_string()[..6]);
    let create_res = client
        .post(format!("{}/api/departments", base))
        .bearer_auth(&demo_token)
        .header("X-Account-Set", "demo")
        .json(&json!({
            "code": tmp_code,
            "name": "演示临时隔离测试部",
            "sort_order": 999
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(create_res.status(), StatusCode::OK);
    let create_body: Value = create_res.json().await.unwrap();
    let tmp_dept_id = create_body["id"].as_str().unwrap().to_string();

    let demo_depts: Vec<Value> = client
        .get(format!("{}/api/departments", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(demo_depts.iter().any(|d| d["code"] == tmp_code));

    let prod_depts: Vec<Value> = client
        .get(format!("{}/api/departments", base))
        .bearer_auth(&prod_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(
        !prod_depts.iter().any(|d| d["code"] == tmp_code),
        "演示账套写入的数据绝不能泄漏到正式账套！"
    );

    // Clean up temp dept in demo
    let del_dept = client
        .delete(format!("{}/api/departments/{}", base, tmp_dept_id))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap();
    assert_eq!(del_dept.status(), StatusCode::OK);

    // 6. RBAC whitelist contrast: 陈淑娟 (0019) vs admin
    let (st_hr, hr_login) = login_as(&client, &base, "0019", "123456", "demo").await;
    assert_eq!(st_hr, StatusCode::OK);
    let hr_token = hr_login["token"].as_str().unwrap().to_string();
    assert_eq!(hr_login["user"]["real_name"], "陈淑娟");
    assert_eq!(hr_login["user"]["company_name"], "深圳市华畅医疗创新有限公司");

    // 陈淑娟 can view users
    let hr_users_res = client
        .get(format!("{}/api/users", base))
        .bearer_auth(&hr_token)
        .send()
        .await
        .unwrap();
    assert_eq!(hr_users_res.status(), StatusCode::OK);

    // 陈淑娟 MUST be blocked from settings, audit logs, and role permissions
    let hr_settings_res = client
        .get(format!("{}/api/settings", base))
        .bearer_auth(&hr_token)
        .send()
        .await
        .unwrap();
    assert_eq!(hr_settings_res.status(), StatusCode::FORBIDDEN);

    let hr_audit_res = client
        .get(format!("{}/api/audit-logs", base))
        .bearer_auth(&hr_token)
        .send()
        .await
        .unwrap();
    assert_eq!(hr_audit_res.status(), StatusCode::FORBIDDEN);

    let hr_roles_res = client
        .post(format!("{}/api/roles", base))
        .bearer_auth(&hr_token)
        .json(&json!({ "code": "hack", "name": "越权角色" }))
        .send()
        .await
        .unwrap();
    assert_eq!(hr_roles_res.status(), StatusCode::FORBIDDEN);

    // 7. Anti-self-lock: admin cannot delete or disable self
    let self_del = client
        .delete(format!("{}/api/users/{}", base, demo_admin_id))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap();
    assert_eq!(self_del.status(), StatusCode::CONFLICT);

    let self_disable = client
        .put(format!("{}/api/users/{}", base, demo_admin_id))
        .bearer_auth(&demo_token)
        .json(&json!({ "is_active": false }))
        .send()
        .await
        .unwrap();
    assert_eq!(self_disable.status(), StatusCode::CONFLICT);

    // 8. Redis permission cache populated & invalidated properly
    let hr_uid = Uuid::parse_str(hr_login["user"]["id"].as_str().unwrap()).unwrap();
    let cached_perms = state
        .redis
        .get_user_permissions(AccountSet::Demo, hr_uid)
        .await
        .unwrap();
    assert!(cached_perms.is_some(), "登录后 Redis 应缓存用户权限");
    state
        .redis
        .invalidate_user_permissions(AccountSet::Demo, hr_uid)
        .await
        .unwrap();
    let after_inv = state
        .redis
        .get_user_permissions(AccountSet::Demo, hr_uid)
        .await
        .unwrap();
    assert!(after_inv.is_none(), "失效后 Redis 缓存应为空");

    // 9. Update employee writes audit log with before/after diff
    let update_res = client
        .put(format!("{}/api/users/{}", base, hr_uid))
        .bearer_auth(&demo_token)
        .json(&json!({ "remark": "集成测试审计记录校验" }))
        .send()
        .await
        .unwrap();
    assert_eq!(update_res.status(), StatusCode::OK);

    let audit_body: Value = client
        .get(format!("{}/api/audit-logs?action=UPDATE&resource=user&page_size=5", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let items = audit_body["items"].as_array().unwrap();
    assert!(
        items.iter().any(|l| l["after_json"]["remark"] == "集成测试审计记录校验"),
        "修改员工信息应写入带 before/after 的审计日志"
    );

    // Restore remark
    let _ = client
        .put(format!("{}/api/users/{}", base, hr_uid))
        .bearer_auth(&demo_token)
        .json(&json!({ "remark": "" }))
        .send()
        .await
        .unwrap();

    // 10. Logout blacklist: revoked token must return 401
    let logout_res = client
        .post(format!("{}/api/auth/logout", base))
        .bearer_auth(&hr_token)
        .send()
        .await
        .unwrap();
    assert_eq!(logout_res.status(), StatusCode::OK);

    let after_logout_res = client
        .get(format!("{}/api/auth/me", base))
        .bearer_auth(&hr_token)
        .send()
        .await
        .unwrap();
    assert_eq!(
        after_logout_res.status(),
        StatusCode::UNAUTHORIZED,
        "登出后原 JWT 必须被 Redis 黑名单拦截返回 401"
    );
}
