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
async fn test_phase9_full_picking_warehouse_ext_and_borrowing() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();
    let token = login_as(&client, &base, "admin", "admin123", "demo").await;
    let today = Local::now().date_naive();
    let pool = &state.dbs.demo;

    let whs: Vec<Value> = client.get(format!("{}/api/mdm/warehouses", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let wh_id = Uuid::parse_str(whs[0]["id"].as_str().unwrap()).unwrap();
    let zones = whs[0]["zones"].as_array().unwrap();
    let qual_zone_id = Uuid::parse_str(
        zones.iter().find(|z| z["zone_type"] == "QUALIFIED").unwrap()["id"].as_str().unwrap(),
    ).unwrap();
    let unq_zone = whs.iter().flat_map(|w| w["zones"].as_array().unwrap().iter().map(move |z| (w["id"].as_str().unwrap(), z)))
        .find(|(_, z)| z["zone_type"] == "UNQUALIFIED").unwrap();
    let unq_wh_id = Uuid::parse_str(unq_zone.0).unwrap();
    let unq_zone_id = Uuid::parse_str(unq_zone.1["id"].as_str().unwrap()).unwrap();

    let prods: Vec<Value> = client.get(format!("{}/api/mdm/products", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let custs: Vec<Value> = client.get(format!("{}/api/mdm/customers", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let sups: Vec<Value> = client.get(format!("{}/api/mdm/suppliers", base)).bearer_auth(&token).send().await.unwrap().json().await.unwrap();
    let p1_id = Uuid::parse_str(prods[0]["id"].as_str().unwrap()).unwrap();
    let p2_id = Uuid::parse_str(prods[1]["id"].as_str().unwrap()).unwrap();
    let cust_id = Uuid::parse_str(custs[0]["id"].as_str().unwrap()).unwrap();
    let sup_id = Uuid::parse_str(sups[0]["id"].as_str().unwrap()).unwrap();

    // Pre-create dedicated test batches with unique tags so reruns never collide
    let rtag = &Uuid::new_v4().to_string()[..6].to_uppercase();
    let b_ok_no = format!("P9-OK-{}", rtag);
    let b_bad_no = format!("P9-EXP-{}", rtag);
    let bin_code = format!("P9-Z-{}", rtag);
    let kit_no = format!("P9-KIT-{}", rtag);
    let exp_ok = (today + Duration::days(365)).format("%Y-%m-%d").to_string();
    let exp_bad = (today - Duration::days(10)).format("%Y-%m-%d").to_string();

    let b_ok_res: Value = client.post(format!("{}/api/warehouse/opening-stock", base)).bearer_auth(&token)
        .json(&json!({ "product_id": p1_id, "batch_no": b_ok_no, "expiry_date": exp_ok, "qty": 20, "unit_cost": 10 }))
        .send().await.unwrap().json().await.unwrap();
    let b_ok_id = Uuid::parse_str(b_ok_res["batch_id"].as_str().unwrap()).unwrap();

    let b_bad_res: Value = client.post(format!("{}/api/warehouse/opening-stock", base)).bearer_auth(&token)
        .json(&json!({ "product_id": p1_id, "batch_no": b_bad_no, "expiry_date": exp_bad, "qty": 5, "unit_cost": 10 }))
        .send().await.unwrap().json().await.unwrap();
    let b_bad_id = Uuid::parse_str(b_bad_res["batch_id"].as_str().unwrap()).unwrap();

    // ===== 1. 货位 + 货位库存报表 + 拣货单 -> 优先置顶 -> 完成 -> 复核异常 FHYC -> 闭环 -> 装箱 -> 送货 -> 结算自动生收款 =====
    let bin_res: Value = client.post(format!("{}/api/warehouse/bins", base)).bearer_auth(&token)
        .json(&json!({ "warehouse_id": wh_id, "zone_id": qual_zone_id, "bin_code": bin_code, "bin_name": "测试货位" }))
        .send().await.unwrap().json().await.unwrap();
    let bin_id = Uuid::parse_str(bin_res["id"].as_str().unwrap()).unwrap();

    let bin_inv: Vec<Value> = client.get(format!("{}/api/warehouse/bin-inventory", base)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    assert!(!bin_inv.is_empty());

    let pick: Value = client.post(format!("{}/api/picking/orders", base)).bearer_auth(&token)
        .json(&json!({
            "customer_id": cust_id,
            "items": [{ "product_id": p1_id, "batch_id": b_ok_id, "batch_no": b_ok_no, "bin_code": bin_code, "plan_qty": 4 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let pick_id = Uuid::parse_str(pick["id"].as_str().unwrap()).unwrap();

    let prio: Value = client.post(format!("{}/api/picking/orders/{}/prioritize", base, pick_id)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    assert!(prio["priority"].as_i64().unwrap() > 0);

    let fin: Value = client.post(format!("{}/api/picking/orders/{}/finish", base, pick_id)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(fin["status"], "PICKED");

    let pick_list: Vec<Value> = client.get(format!("{}/api/picking/orders", base)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    let pick_item_id = pick_list.iter().find(|x| x["id"] == pick_id.to_string()).unwrap()["items"][0]["id"].as_str().unwrap().to_string();

    // Intentionally report reviewed_qty = 3 (plan_qty = 4) -> auto-generate FHYC!
    let rev: Value = client.post(format!("{}/api/picking/orders/{}/review", base, pick_id)).bearer_auth(&token)
        .json(&json!({ "items": [{ "item_id": pick_item_id, "reviewed_qty": 3, "action_note": "短少1盒" }] }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(rev["status"], "EXCEPTION");
    let exc_id = Uuid::parse_str(rev["exception_id"].as_str().unwrap()).unwrap();

    let resolved: Value = client.post(format!("{}/api/picking/exceptions/{}/resolve", base, exc_id)).bearer_auth(&token)
        .json(&json!({ "resolution": "补拣完成并复核一致" }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(resolved["status"], "RESOLVED");

    let pack: Value = client.post(format!("{}/api/shipping/packings", base)).bearer_auth(&token)
        .json(&json!({
            "pick_id": pick_id, "customer_id": cust_id, "box_count": 2,
            "items": [{ "box_no": "P9-BOX-01", "product_id": p1_id, "batch_no": b_ok_no, "qty": 4 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let pack_id = Uuid::parse_str(pack["id"].as_str().unwrap()).unwrap();

    let disp: Value = client.post(format!("{}/api/shipping/dispatches", base)).bearer_auth(&token)
        .json(&json!({
            "route_name": "测试专线", "vehicle_no": "鄂AP9999", "driver_name": "测试司机",
            "items": [{ "pack_id": pack_id, "customer_id": cust_id, "receivable_amount": 888.00 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let disp_id = Uuid::parse_str(disp["id"].as_str().unwrap()).unwrap();

    let settle: Value = client.post(format!("{}/api/shipping/settlements", base)).bearer_auth(&token)
        .json(&json!({
            "dispatch_id": disp_id, "pay_method": "BANK",
            "items": [{ "customer_id": cust_id, "amount": 888.00 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let settle_id = Uuid::parse_str(settle["id"].as_str().unwrap()).unwrap();
    let pay_ids = settle["payment_ids"].as_array().unwrap();
    assert_eq!(pay_ids.len(), 1);
    let pay_id = Uuid::parse_str(pay_ids[0].as_str().unwrap()).unwrap();

    // ===== 2. 调拨申请 (DBSQ) 审批 -> 原子跨区调拨 =====
    let tr: Value = client.post(format!("{}/api/warehouse/transfer-applies", base)).bearer_auth(&token)
        .json(&json!({
            "to_warehouse_id": unq_wh_id, "to_zone_id": unq_zone_id, "reason": "P9 调拨测试",
            "items": [{ "batch_id": b_ok_id, "qty": 2 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let tr_id = Uuid::parse_str(tr["id"].as_str().unwrap()).unwrap();

    let tr_sub_raw: Value = client.post(format!("{}/api/warehouse/transfer-applies/{}/submit", base, tr_id)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    let tr_sub = common::approve_if_pending(&client, &base, &state.dbs.demo, tr_sub_raw).await;
    assert_eq!(tr_sub["status"], "APPROVED");

    let tr_exec: Value = client.post(format!("{}/api/warehouse/transfer-applies/{}/execute", base, tr_id)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(tr_exec["status"], "EXECUTED");

    // ===== 3. 库存组装 (KCZZ) & 库存拆散 (KCCS) =====
    let asm: Value = client.post(format!("{}/api/warehouse/assemblies", base)).bearer_auth(&token)
        .json(&json!({
            "doc_type": "ASSEMBLE", "parent_product_id": p2_id, "parent_batch_no": kit_no,
            "parent_expiry": exp_ok, "parent_qty": 2,
            "children": [{ "child_batch_id": b_ok_id, "product_id": p1_id, "qty": 4 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let asm_id = Uuid::parse_str(asm["id"].as_str().unwrap()).unwrap();
    let parent_bid = Uuid::parse_str(asm["parent_batch_id"].as_str().unwrap()).unwrap();

    let disasm: Value = client.post(format!("{}/api/warehouse/assemblies", base)).bearer_auth(&token)
        .json(&json!({
            "doc_type": "DISASSEMBLE", "parent_product_id": p2_id, "parent_batch_id": parent_bid,
            "parent_batch_no": kit_no, "parent_expiry": exp_ok, "parent_qty": 1,
            "children": [{ "product_id": p1_id, "batch_no": b_ok_no, "qty": 2, "unit_cost": 10 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let disasm_id = Uuid::parse_str(disasm["id"].as_str().unwrap()).unwrap();

    // ===== 4. 库存调价 (KCTJ) + 批号停用/启用 (PHTY) + 批号修改 (PHXG) =====
    let adj: Value = client.post(format!("{}/api/warehouse/cost-adjustments", base)).bearer_auth(&token)
        .json(&json!({ "reason": "P9 调价测试", "items": [{ "batch_id": b_ok_id, "new_cost": 15.5 }] }))
        .send().await.unwrap().json().await.unwrap();
    let adj_id = Uuid::parse_str(adj["id"].as_str().unwrap()).unwrap();

    let dis: Value = client.post(format!("{}/api/warehouse/batch-disables", base)).bearer_auth(&token)
        .json(&json!({ "batch_id": b_ok_id, "action_type": "DISABLE", "reason": "近效期核查停用" }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(dis["batch_status"], "LOCKED");
    let dis_id = Uuid::parse_str(dis["id"].as_str().unwrap()).unwrap();

    let en: Value = client.post(format!("{}/api/warehouse/batch-disables", base)).bearer_auth(&token)
        .json(&json!({ "batch_id": b_ok_id, "action_type": "ENABLE", "reason": "核查无误启用" }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(en["batch_status"], "NORMAL");
    let en_id = Uuid::parse_str(en["id"].as_str().unwrap()).unwrap();

    let bmod: Value = client.post(format!("{}/api/warehouse/batch-modifies", base)).bearer_auth(&token)
        .json(&json!({ "batch_id": b_ok_id, "sterilization_batch": "STER-P9", "bin_code": bin_code, "reason": "补录灭菌批号" }))
        .send().await.unwrap().json().await.unwrap();
    let bmod_id = Uuid::parse_str(bmod["id"].as_str().unwrap()).unwrap();
    assert_eq!(bmod["after"]["sterilization_batch"], "STER-P9");

    // ===== 5. 点仓单 (TKPD) 与漏盘统计 (LpTj) =====
    let sc: Value = client.post(format!("{}/api/warehouse/spot-checks", base)).bearer_auth(&token)
        .json(&json!({ "sheet_type": "WAREHOUSE", "warehouse_id": wh_id, "items": [{ "batch_id": b_ok_id, "counted_qty": 16 }] }))
        .send().await.unwrap().json().await.unwrap();
    let sc_id = Uuid::parse_str(sc["id"].as_str().unwrap()).unwrap();

    let missed: Value = client.get(format!("{}/api/warehouse/stocktakes/{}/missed", base, sc_id)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    assert!(missed["missed_count"].as_i64().unwrap() >= 1, "漏盘统计必须检出未点仓批次！");

    // ===== 6. 借货全闭环：客户借出（过期422硬拦截 + 正常扣库）-> 归还（防超还）& 公司借入 -> 归还 + 4 张报表 =====
    let exp_borrow = client.post(format!("{}/api/borrowing/orders", base)).bearer_auth(&token)
        .json(&json!({
            "direction": "CUSTOMER_OUT", "partner_id": cust_id,
            "items": [{ "batch_id": b_bad_id, "qty": 1 }]
        }))
        .send().await.unwrap();
    assert_eq!(exp_borrow.status(), StatusCode::UNPROCESSABLE_ENTITY, "过期批次借出必须触发 422 硬拦截！");

    let br_out: Value = client.post(format!("{}/api/borrowing/orders", base)).bearer_auth(&token)
        .json(&json!({
            "direction": "CUSTOMER_OUT", "partner_id": cust_id,
            "due_return_date": (today + Duration::days(7)).format("%Y-%m-%d").to_string(),
            "items": [{ "batch_id": b_ok_id, "qty": 3 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let br_out_id = Uuid::parse_str(br_out["id"].as_str().unwrap()).unwrap();

    let br_orders: Vec<Value> = client.get(format!("{}/api/borrowing/orders?direction=CUSTOMER_OUT", base)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    let br_out_item_id = Uuid::parse_str(
        br_orders.iter().find(|x| x["id"] == br_out_id.to_string()).unwrap()["items"][0]["id"].as_str().unwrap(),
    ).unwrap();

    // Over-return must be rejected with 422!
    let over_ret = client.post(format!("{}/api/borrowing/returns", base)).bearer_auth(&token)
        .json(&json!({ "borrow_id": br_out_id, "items": [{ "borrow_item_id": br_out_item_id, "qty": 10 }] }))
        .send().await.unwrap();
    assert_eq!(over_ret.status(), StatusCode::UNPROCESSABLE_ENTITY, "超量归还必须被拦截！");

    let ok_ret: Value = client.post(format!("{}/api/borrowing/returns", base)).bearer_auth(&token)
        .json(&json!({ "borrow_id": br_out_id, "items": [{ "borrow_item_id": br_out_item_id, "qty": 3 }] }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(ok_ret["order_status"], "CLOSED");
    let ret_out_id = Uuid::parse_str(ok_ret["id"].as_str().unwrap()).unwrap();

    // Company borrow-in -> return
    let br_in: Value = client.post(format!("{}/api/borrowing/orders", base)).bearer_auth(&token)
        .json(&json!({
            "direction": "COMPANY_IN", "partner_id": sup_id, "is_cold_chain": true, "arrival_temp_c": 4.2,
            "items": [{ "product_id": p1_id, "batch_no": "P9-GSJR-01", "expiry_date": exp_ok, "qty": 2, "unit_cost": 12 }]
        }))
        .send().await.unwrap().json().await.unwrap();
    let br_in_id = Uuid::parse_str(br_in["id"].as_str().unwrap()).unwrap();
    let br_in_orders: Vec<Value> = client.get(format!("{}/api/borrowing/orders?direction=COMPANY_IN", base)).bearer_auth(&token)
        .send().await.unwrap().json().await.unwrap();
    let br_in_item_id = Uuid::parse_str(
        br_in_orders.iter().find(|x| x["id"] == br_in_id.to_string()).unwrap()["items"][0]["id"].as_str().unwrap(),
    ).unwrap();
    let ret_in: Value = client.post(format!("{}/api/borrowing/returns", base)).bearer_auth(&token)
        .json(&json!({ "borrow_id": br_in_id, "items": [{ "borrow_item_id": br_in_item_id, "qty": 2 }] }))
        .send().await.unwrap().json().await.unwrap();
    assert_eq!(ret_in["order_status"], "CLOSED");
    let ret_in_id = Uuid::parse_str(ret_in["id"].as_str().unwrap()).unwrap();

    // Verify all 4 borrowing reports
    for rt in ["CUSTOMER_OUT", "CUSTOMER_RETURN", "COMPANY_IN", "COMPANY_RETURN"] {
        let rpt: Value = client.get(format!("{}/api/borrowing/reports?report_type={}", base, rt)).bearer_auth(&token)
            .send().await.unwrap().json().await.unwrap();
        assert!(!rpt["rows"].as_array().unwrap().is_empty(), "报表 {} 不能为空", rt);
    }

    // Verify cost adjustment stored decimal accurately
    let unit_cost: (Decimal,) = sqlx::query_as("SELECT unit_cost FROM inventory_batches WHERE id=$1")
        .bind(b_ok_id).fetch_one(pool).await.unwrap();
    assert_eq!(unit_cost.0, Decimal::new(155, 1));

    // ===== Clean up all temporary test rows from demo DB =====
    let _ = sqlx::query("DELETE FROM shipping_settlements WHERE id=$1").bind(settle_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM finance_payments WHERE id=$1").bind(pay_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM shipping_dispatches WHERE id=$1").bind(disp_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM shipping_packings WHERE id=$1").bind(pack_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM review_exceptions WHERE id=$1").bind(exc_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM picking_orders WHERE id=$1").bind(pick_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM transfer_applies WHERE id=$1").bind(tr_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM workflow_instances WHERE doc_id=$1").bind(tr_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM inventory_assemblies WHERE id IN ($1,$2)").bind(asm_id).bind(disasm_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM inventory_cost_adjustments WHERE id=$1").bind(adj_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM batch_disable_orders WHERE id IN ($1,$2)").bind(dis_id).bind(en_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM batch_modify_orders WHERE id=$1").bind(bmod_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM spot_check_sheets WHERE id=$1").bind(sc_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM borrowing_returns WHERE id IN ($1,$2)").bind(ret_out_id).bind(ret_in_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM borrowing_orders WHERE id IN ($1,$2)").bind(br_out_id).bind(br_in_id).execute(pool).await;
    let _ = sqlx::query("DELETE FROM inventory_ledger WHERE batch_id IN (SELECT id FROM inventory_batches WHERE batch_no IN ($1,$2,$3))")
        .bind(&b_ok_no).bind(&b_bad_no).bind(&kit_no).execute(pool).await;
    let _ = sqlx::query("DELETE FROM inventory_ledger WHERE batch_no = 'P9-GSJR-01'").execute(pool).await;
    let _ = sqlx::query("DELETE FROM inventory_batches WHERE batch_no IN ($1,$2,$3,'P9-GSJR-01')")
        .bind(&b_ok_no).bind(&b_bad_no).bind(&kit_no).execute(pool).await;
    let _ = sqlx::query("DELETE FROM warehouse_bins WHERE id=$1").bind(bin_id).execute(pool).await;
}
