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

#[tokio::test]
async fn test_phase7_workflows_fefo_stocktake_perm_and_print() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();
    let demo_token = login_as(&client, &base, "admin", "admin123", "demo").await["token"]
        .as_str()
        .unwrap()
        .to_string();

    // 1. Verify ALL 46 QR-* print templates + real DB rendering + batch render
    let tpls: Vec<Value> = client
        .get(format!("{}/api/print/templates", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(tpls.len() >= 46, "必须预置全部 46 份 QR-001~046 打印模板，实际 {}", tpls.len());

    let pos: Vec<Value> = client
        .get(format!("{}/api/purchase/orders", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let po_id = pos[0]["id"].as_str().unwrap();
    let rendered_po: Value = client
        .get(format!("{}/api/print/render/QR-036?doc_id={}", base, po_id))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(rendered_po["qrCode"], "QR-036");
    assert_eq!(rendered_po["docNo"], pos[0]["po_no"]);
    assert!(!rendered_po["rows"].as_array().unwrap().is_empty(), "QR-036 必须渲染真实采购明细行！");

    let batch_res: Vec<Value> = client
        .post(format!("{}/api/print/batch-render", base))
        .bearer_auth(&demo_token)
        .json(&json!({ "template_code": "QR-036", "doc_ids": [po_id] }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(batch_res.len(), 1);

    // 2. Disposal workflow: DRAFT does NOT deduct stock -> submit (auto-pass) deducts stock!
    let prods: Vec<Value> = client
        .get(format!("{}/api/mdm/products", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let cp2_id = prods.iter().find(|p| p["code"] == "CP-002").unwrap()["id"].as_str().unwrap();
    let tag = format!("P7-DISP-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());
    let op: Value = client
        .post(format!("{}/api/warehouse/opening-stock", base))
        .bearer_auth(&demo_token)
        .json(&json!({
            "product_id": cp2_id,
            "batch_no": tag,
            "expiry_date": (Local::now().date_naive() + Duration::days(365)).to_string(),
            "qty": 5,
            "unit_cost": 10
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let bid = Uuid::parse_str(op["batch_id"].as_str().unwrap()).unwrap();

    let disp_draft: Value = client
        .post(format!("{}/api/quality/disposals", base))
        .bearer_auth(&demo_token)
        .json(&json!({
            "batch_id": bid,
            "qty": 5,
            "reason": "Phase7 审批流销毁测试",
            "supervisor_name": "黄铖荣"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(disp_draft["status"], "DRAFT");
    let disp_id = Uuid::parse_str(disp_draft["id"].as_str().unwrap()).unwrap();

    let qty_before_submit: (Decimal,) = sqlx::query_as("SELECT qty_on_hand FROM inventory_batches WHERE id = $1")
        .bind(bid)
        .fetch_one(&state.dbs.demo)
        .await
        .unwrap();
    assert_eq!(qty_before_submit.0, Decimal::from(5), "销毁单草稿阶段严禁提前扣减库存！");

    let disp_sub_raw: Value = client
        .post(format!("{}/api/quality/disposals/{}/submit", base, disp_id))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let disp_sub = common::approve_if_pending(&client, &base, &state.dbs.demo, disp_sub_raw).await;
    assert_eq!(disp_sub["status"], "APPROVED");

    let qty_after_submit: (Decimal,) = sqlx::query_as("SELECT qty_on_hand FROM inventory_batches WHERE id = $1")
        .bind(bid)
        .fetch_one(&state.dbs.demo)
        .await
        .unwrap();
    assert_eq!(qty_after_submit.0, Decimal::ZERO, "销毁单审批通过回调后必须原子扣减库存为 0！");

    // 3. Multi-line Sales Order -> submit -> one-click push-outbound FEFO
    let custs: Vec<Value> = client
        .get(format!("{}/api/mdm/customers", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let cust_id = custs
        .iter()
        .find(|c| c["code"] == "KH-001")
        .or_else(|| custs.iter().find(|c| c["code"] == "KH-002"))
        .unwrap_or(&custs[0])["id"]
        .as_str()
        .unwrap();

    let fefo_tag = format!("P7-FEFO-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());
    let op2: Value = client
        .post(format!("{}/api/warehouse/opening-stock", base))
        .bearer_auth(&demo_token)
        .json(&json!({
            "product_id": cp2_id,
            "batch_no": fefo_tag,
            "expiry_date": (Local::now().date_naive() + Duration::days(30)).to_string(),
            "qty": 4,
            "unit_cost": 10
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let bid2 = Uuid::parse_str(op2["batch_id"].as_str().unwrap()).unwrap();

    let so_create: Value = client
        .post(format!("{}/api/sales/orders", base))
        .bearer_auth(&demo_token)
        .json(&json!({
            "customer_id": cust_id,
            "items": [{ "product_id": cp2_id, "qty": 2, "unit_price": 25 }]
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let so_id = Uuid::parse_str(so_create["id"].as_str().unwrap()).unwrap();

    let so_sub_raw: Value = client
        .post(format!("{}/api/sales/orders/{}/submit", base, so_id))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let so_sub = common::approve_if_pending(&client, &base, &state.dbs.demo, so_sub_raw).await;
    assert_eq!(so_sub["status"], "APPROVED");

    let push_res = client
        .post(format!("{}/api/sales/orders/{}/push-outbound", base, so_id))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap();
    assert_eq!(push_res.status(), StatusCode::OK, "销售订单一键下推 FEFO 出库必须成功！");
    let push_body: Value = push_res.json().await.unwrap();
    let ob_id = Uuid::parse_str(push_body["id"].as_str().unwrap()).unwrap();

    // 4. Sales Return Apply workflow (DRAFT -> SUBMIT -> DISINFECT -> INSPECT)
    let ob_detail: Vec<Value> = client
        .get(format!("{}/api/sales/outbounds", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let new_ob = ob_detail.iter().find(|o| o["id"] == ob_id.to_string()).unwrap();
    let ob_item_id = new_ob["items"][0]["id"].as_str().unwrap();

    let ret_create: Value = client
        .post(format!("{}/api/quality/return-applies", base))
        .bearer_auth(&demo_token)
        .json(&json!({
            "outbound_id": ob_id,
            "outbound_item_id": ob_item_id,
            "return_qty": 1,
            "reason": "Phase7 退货审批闭环测试"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(ret_create["status"], "DRAFT");
    let ret_id = Uuid::parse_str(ret_create["id"].as_str().unwrap()).unwrap();

    // Inspecting a DRAFT return must fail with 422
    let insp_early = client
        .post(format!("{}/api/quality/return-applies/{}/inspect", base, ret_id))
        .bearer_auth(&demo_token)
        .json(&json!({ "qualified_qty": 1, "unqualified_qty": 0 }))
        .send()
        .await
        .unwrap();
    assert_eq!(insp_early.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let ret_sub_raw: Value = client
        .post(format!("{}/api/quality/return-applies/{}/submit", base, ret_id))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let ret_sub = common::approve_if_pending(&client, &base, &state.dbs.demo, ret_sub_raw).await;
    assert_eq!(ret_sub["status"], "APPROVED");

    let dis_res = client
        .post(format!("{}/api/quality/return-applies/{}/disinfect", base, ret_id))
        .bearer_auth(&demo_token)
        .json(&json!({ "method": "75%酒精擦拭", "area_name": "退货消毒区" }))
        .send()
        .await
        .unwrap();
    assert_eq!(dis_res.status(), StatusCode::OK);

    let insp_ok = client
        .post(format!("{}/api/quality/return-applies/{}/inspect", base, ret_id))
        .bearer_auth(&demo_token)
        .json(&json!({ "qualified_qty": 1, "unqualified_qty": 0 }))
        .send()
        .await
        .unwrap();
    assert_eq!(insp_ok.status(), StatusCode::OK);

    // 5. Stocktake actual count variance -> post adjusts inventory
    let whs: Vec<Value> = client
        .get(format!("{}/api/mdm/warehouses", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let wh_id = whs[0]["id"].as_str().unwrap();
    let st_create: Value = client
        .post(format!("{}/api/warehouse/stocktakes", base))
        .bearer_auth(&demo_token)
        .json(&json!({ "warehouse_id": wh_id, "remark": "Phase7 盘点差异测试" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let st_id = Uuid::parse_str(st_create["id"].as_str().unwrap()).unwrap();
    let sts: Vec<Value> = client
        .get(format!("{}/api/warehouse/stocktakes", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let my_st = sts.iter().find(|s| s["id"] == st_id.to_string()).unwrap();
    let st_item = my_st["items"].as_array().unwrap().iter().find(|i| i["batch_id"] == bid2.to_string()).unwrap();
    let st_item_id = st_item["id"].as_str().unwrap();
    let old_book_qty: Decimal = st_item["book_qty"].as_str().unwrap().parse().unwrap();
    let new_actual_qty = old_book_qty + Decimal::from(2);

    let upd_cnt = client
        .put(format!("{}/api/warehouse/stocktakes/{}/counts", base, st_id))
        .bearer_auth(&demo_token)
        .json(&json!({ "counts": [{ "item_id": st_item_id, "counted_qty": new_actual_qty }] }))
        .send()
        .await
        .unwrap();
    assert_eq!(upd_cnt.status(), StatusCode::OK);

    let post_st = client
        .post(format!("{}/api/warehouse/stocktakes/{}/post", base, st_id))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap();
    assert_eq!(post_st.status(), StatusCode::OK);

    let after_st_qty: (Decimal,) = sqlx::query_as("SELECT qty_on_hand FROM inventory_batches WHERE id = $1")
        .bind(bid2)
        .fetch_one(&state.dbs.demo)
        .await
        .unwrap();
    assert_eq!(after_st_qty.0, new_actual_qty, "盘点过账后库存必须按实盘差异更新！");

    // 6. PARAXGSQ permission change request workflow (restores original role afterwards!)
    let users_resp: Value = client
        .get(format!("{}/api/users?page_size=100", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let users = users_resp["items"].as_array().unwrap();
    let target_u = users.iter().find(|u| u["username"] == "0018").unwrap();
    let target_uid = Uuid::parse_str(target_u["id"].as_str().unwrap()).unwrap();
    let orig_roles: Vec<Uuid> = sqlx::query_scalar("SELECT role_id FROM user_roles WHERE user_id = $1")
        .bind(target_uid)
        .fetch_all(&state.dbs.demo)
        .await
        .unwrap();

    let roles: Vec<Value> = client
        .get(format!("{}/api/roles", base))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let test_role_id = Uuid::parse_str(roles[1]["id"].as_str().unwrap()).unwrap();

    let pr_create: Value = client
        .post(format!("{}/api/aux/perm-change-requests", base))
        .bearer_auth(&demo_token)
        .json(&json!({
            "target_user_id": target_uid,
            "requested_role_ids": [test_role_id],
            "reason": "Phase7 PARAXGSQ 自动赋权测试"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let pr_id = Uuid::parse_str(pr_create["id"].as_str().unwrap()).unwrap();

    let pr_sub_raw: Value = client
        .post(format!("{}/api/aux/perm-change-requests/{}/submit", base, pr_id))
        .bearer_auth(&demo_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let pr_sub = common::approve_if_pending(&client, &base, &state.dbs.demo, pr_sub_raw).await;
    assert_eq!(pr_sub["status"], "APPROVED");

    let new_roles: Vec<Uuid> = sqlx::query_scalar("SELECT role_id FROM user_roles WHERE user_id = $1")
        .bind(target_uid)
        .fetch_all(&state.dbs.demo)
        .await
        .unwrap();
    assert_eq!(new_roles, vec![test_role_id], "权限修改申请审批通过后必须自动替换角色！");

    // Cleanup all test artifacts so demo DB remains clean!
    let _ = sqlx::query("DELETE FROM user_roles WHERE user_id = $1").bind(target_uid).execute(&state.dbs.demo).await;
    for r in orig_roles {
        let _ = sqlx::query("INSERT INTO user_roles (user_id, role_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(target_uid).bind(r).execute(&state.dbs.demo).await;
    }
    let _ = state.redis.invalidate_user_permissions(AccountSet::Demo, target_uid).await;
    let _ = sqlx::query("DELETE FROM permission_change_requests WHERE id = $1").bind(pr_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM stocktake_items WHERE stocktake_id = $1").bind(st_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM stocktakes WHERE id = $1").bind(st_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM return_disinfection_logs WHERE return_apply_id = $1").bind(ret_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM sales_return_apply_items WHERE return_apply_id = $1").bind(ret_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM sales_return_applies WHERE id = $1").bind(ret_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM sales_outbound_items WHERE outbound_id = $1").bind(ob_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM sales_outbounds WHERE id = $1").bind(ob_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM sales_order_items WHERE so_id = $1").bind(so_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM sales_orders WHERE id = $1").bind(so_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM product_disposals WHERE id = $1").bind(disp_id).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM inventory_ledger WHERE batch_id = ANY($1)").bind(vec![bid, bid2]).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM inventory_batches WHERE id = ANY($1)").bind(vec![bid, bid2]).execute(&state.dbs.demo).await;
    let _ = sqlx::query("DELETE FROM workflow_instances WHERE doc_id = ANY($1)").bind(vec![disp_id, so_id, ret_id, pr_id]).execute(&state.dbs.demo).await;
    let _ = state.redis.invalidate_alerts(AccountSet::Demo).await;
}
