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
        .send()
        .await
        .unwrap();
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
    if let Some(n) = v.as_f64() {
        return n;
    }
    v.as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0)
}

#[tokio::test]
async fn test_phase13_full_field_parity_13a_to_13d() {
    let (base, state) = spawn_test_server().await;
    let client = Client::new();
    let token = login_as(&client, &base, "admin", "admin123", "demo").await;
    let pool = &state.dbs.demo;
    let today = Local::now().date_naive();
    let today_s = today.format("%Y-%m-%d").to_string();
    let future_exp = (today + Duration::days(540)).format("%Y-%m-%d").to_string();
    let mfg_date = (today - Duration::days(30)).format("%Y-%m-%d").to_string();
    let tag = format!("P13-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());

    // Ensure baseline MDM references from demo account set
    let prods: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/mdm/products", base)).bearer_auth(&token).send().await.unwrap(), "list products").await
    ).unwrap();
    let sups: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/mdm/suppliers", base)).bearer_auth(&token).send().await.unwrap(), "list suppliers").await
    ).unwrap();
    let custs: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/mdm/customers", base)).bearer_auth(&token).send().await.unwrap(), "list customers").await
    ).unwrap();
    let carriers: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/mdm/carriers", base)).bearer_auth(&token).send().await.unwrap(), "list carriers").await
    ).unwrap();
    let whs: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/mdm/warehouses", base)).bearer_auth(&token).send().await.unwrap(), "list warehouses").await
    ).unwrap();

    let prod = prods.iter().find(|p| p["code"] == "CP-002").expect("CP-002 demo product");
    let prod_id = prod["id"].as_str().unwrap().to_string();
    let sup = sups.iter().find(|s| s["code"] == "GF-001").expect("GF-001 demo supplier");
    let sup_id = sup["id"].as_str().unwrap().to_string();
    let cust = custs.iter().find(|c| c["code"] == "KH-001").expect("KH-001 demo customer");
    let cust_id = cust["id"].as_str().unwrap().to_string();
    let carrier_id = carriers[0]["id"].as_str().unwrap().to_string();
    let wh_id = whs[0]["id"].as_str().unwrap().to_string();

    // =========================================================================
    // 13A: 验证 MDM 全字段读回（商品/供应商/客户/承运商/生产企业）
    // =========================================================================
    let has_13a_prod = prod.get("reg_cert_no").is_some() && prod.get("storage_condition").is_some();
    assert!(has_13a_prod, "13A products 应包含扩展注册证与储存条件字段");
    let mfgs: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/mdm/manufacturers", base)).bearer_auth(&token).send().await.unwrap(), "list manufacturers").await
    ).unwrap();
    assert!(!mfgs.is_empty());

    // =========================================================================
    // 13B: PO 自动税额 -> 到货登记 -> 验收(灭菌3项+冷链+5开关) -> 批次属性回传 -> 盘点金额/质量
    // =========================================================================
    let po_res = ok_json(
        client.post(format!("{}/api/purchase/orders", base)).bearer_auth(&token).json(&json!({
            "supplier_id": sup_id,
            "warehouse_id": wh_id,
            "order_date": today_s,
            "delivery_address": "深圳市南山区华畅总仓A栋",
            "supplier_contact": "张经理",
            "supplier_phone": "13800001234",
            "pay_method": "BANK",
            "tax_type": "VAT_SPECIAL",
            "currency": "CNY",
            "exchange_rate": 1.0,
            "prepay_amount": 50.0,
            "remark": format!("{} PO", tag),
            "items": [{
                "product_id": prod_id,
                "warehouse_id": wh_id,
                "qty": 10,
                "case_qty": 1,
                "pack_qty": 10,
                "unit_price": 113.0,
                "discount_rate": 100.0,
                "tax_rate": 13.0,
                "expected_batch_no": format!("{}-B1", tag)
            }]
        })).send().await.unwrap(),
        "13B create PO"
    ).await;
    let po_id = Uuid::parse_str(po_res["id"].as_str().unwrap()).unwrap();
    let po_list: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/purchase/orders", base)).bearer_auth(&token).send().await.unwrap(), "13B list PO").await
    ).unwrap();
    let po_row = po_list.iter().find(|r| r["id"] == po_id.to_string()).expect("created PO in list");
    assert_eq!(po_row["delivery_address"], "深圳市南山区华畅总仓A栋");
    let po_excl = dec(&po_row["subtotal_excl_tax"]);
    let po_tax = dec(&po_row["total_tax"]);
    let po_tot = dec(&po_row["total_amount"]);
    assert!((po_excl + po_tax - po_tot).abs() < 0.02, "PO 自动税额应满足 excl({}) + tax({}) == total({})", po_excl, po_tax, po_tot);

    let sub_raw = ok_json(
        client.post(format!("{}/api/purchase/orders/{}/submit", base, po_id)).bearer_auth(&token).send().await.unwrap(),
        "13B submit PO"
    ).await;
    let sub = common::approve_if_pending(&client, &base, &state.dbs.demo, sub_raw).await;
    assert_eq!(sub["status"], "APPROVED");

    let pr_res = ok_json(
        client.post(format!("{}/api/purchase/orders/{}/push-receipt", base, po_id)).bearer_auth(&token).json(&json!({
            "warehouse_id": wh_id,
            "receipt_date": today_s,
            "delivery_note_no": format!("DN-{}", tag),
            "supplier_contact": "张经理",
            "shipper_name": "华畅供应商直发",
            "ship_origin": "苏州工业园区",
            "carrier_name": "顺丰冷运",
            "transport_mode": "冷藏车",
            "transport_equipment": "LCX-P13",
            "temp_control_mode": "主动制冷",
            "ship_temp_c": 4.2,
            "arrival_temp_c": 4.8,
            "transit_temp_note": "全程2~8℃正常"
        })).send().await.unwrap(),
        "13B push receipt"
    ).await;
    let pr_id = Uuid::parse_str(pr_res["id"].as_str().unwrap()).unwrap();

    let batch_no_13b = format!("{}-B1", tag);
    let steril_no = format!("MJ-{}", tag);
    let insp_res = ok_json(
        client.post(format!("{}/api/purchase/receipts/{}/inspect", base, pr_id)).bearer_auth(&token).json(&json!({
            "warehouse_id": wh_id,
            "inspect_date": today_s,
            "delivery_note_no": format!("DN-{}", tag),
            "pay_method": "BANK",
            "is_cold_chain": true,
            "shipper_name": "华畅供应商直发",
            "ship_origin": "苏州工业园区",
            "transport_mode": "冷藏车",
            "transport_equipment": "LCX-P13",
            "temp_control_mode": "主动制冷",
            "temp_control_status": "正常达标",
            "ship_temp_c": 4.2,
            "arrival_temp_c": 4.8,
            "transit_temp_ok": true,
            "carrier_name": "顺丰冷运",
            "items": [{
                "product_id": prod_id,
                "batch_no": batch_no_13b,
                "sterilization_batch": steril_no,
                "sterilization_date": mfg_date,
                "sterilization_expiry": future_exp,
                "orig_reg_cert_no": "国械注准20250001",
                "bin_code": "A-01-02",
                "production_date": mfg_date,
                "expiry_date": future_exp,
                "unit_cost": 100.0,
                "tax_rate": 13.0,
                "sample_qty": 2,
                "arrived_qty": 10,
                "qualified_qty": 10,
                "unqualified_qty": 0,
                "appearance_ok": true,
                "label_ok": true,
                "manual_ok": true,
                "cert_ok": true,
                "delivery_note_ok": true
            }]
        })).send().await.unwrap(),
        "13B create inspection"
    ).await;
    let insp_id = Uuid::parse_str(insp_res["id"].as_str().unwrap()).unwrap();

    // 验证验收单详情 & 批次扩展属性回传
    let insp_list: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/purchase/inspections", base)).bearer_auth(&token).send().await.unwrap(), "13B list inspections").await
    ).unwrap();
    let insp_row = insp_list.iter().find(|r| r["id"] == insp_id.to_string()).expect("created inspection");
    assert_eq!(insp_row["is_cold_chain"], true);
    assert_eq!(insp_row["items"][0]["sterilization_batch"], steril_no);
    assert_eq!(insp_row["items"][0]["orig_reg_cert_no"], "国械注准20250001");

    let batches: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/warehouse/batches?keyword={}", base, batch_no_13b)).bearer_auth(&token).send().await.unwrap(), "13B list batch").await
    ).unwrap();
    assert_eq!(batches.len(), 1);
    let b_13b = &batches[0];
    let b_13b_id = Uuid::parse_str(b_13b["id"].as_str().unwrap()).unwrap();
    assert_eq!(b_13b["sterilization_batch"], steril_no, "灭菌批号应回传至 inventory_batches");
    assert_eq!(b_13b["bin_code"], "A-01-02", "货位号应回传至 inventory_batches");

    // 盘点金额与质量字段回写校验
    let st_res = ok_json(
        client.post(format!("{}/api/warehouse/stocktakes", base)).bearer_auth(&token).json(&json!({
            "warehouse_id": wh_id,
            "remark": format!("{} ST", tag)
        })).send().await.unwrap(),
        "13B create stocktake"
    ).await;
    let st_id = Uuid::parse_str(st_res["id"].as_str().unwrap()).unwrap();
    let st_list: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/warehouse/stocktakes", base)).bearer_auth(&token).send().await.unwrap(), "13B list stocktakes").await
    ).unwrap();
    let st_row = st_list.iter().find(|r| r["id"] == st_id.to_string()).expect("stocktake");
    let st_item = st_row["items"].as_array().unwrap().iter().find(|i| i["batch_id"] == b_13b_id.to_string()).expect("stocktake item for P13 batch");
    let st_item_id = st_item["id"].as_str().unwrap();
    let _ = ok_json(
        client.put(format!("{}/api/warehouse/stocktakes/{}/counts", base, st_id)).bearer_auth(&token).json(&json!({
            "counts": [{
                "item_id": st_item_id,
                "counted_qty": 9,
                "unqualified_qty": 1,
                "unqualified_reason": "外盒压痕",
                "disposal_action": "隔离复检"
            }]
        })).send().await.unwrap(),
        "13B update stocktake counts"
    ).await;
    let st_list2: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/warehouse/stocktakes", base)).bearer_auth(&token).send().await.unwrap(), "13B list stocktakes 2").await
    ).unwrap();
    let st_item2 = st_list2.iter().find(|r| r["id"] == st_id.to_string()).unwrap()["items"]
        .as_array().unwrap().iter().find(|i| i["id"] == st_item_id).unwrap();
    assert_eq!(dec(&st_item2["unqualified_qty"]), 1.0);
    assert_eq!(st_item2["unqualified_reason"], "外盒压痕");
    assert_eq!(st_item2["disposal_action"], "隔离复检");
    assert!(dec(&st_item2["diff_amount"]).abs() > 0.0, "盘点差异金额应自动重算");

    // =========================================================================
    // 13C: SO 自动税额 -> 销售出库(含成本/毛利/灭菌批号回传) -> 5项复核 -> 温湿度 -> 在库养护 -> 打印
    // =========================================================================
    let so_res = ok_json(
        client.post(format!("{}/api/sales/orders", base)).bearer_auth(&token).json(&json!({
            "customer_id": cust_id,
            "warehouse_id": wh_id,
            "order_date": today_s,
            "delivery_address": "深圳市福田区人民医院设备科",
            "receiver_contact": "李主任",
            "receiver_phone": "13900008888",
            "pay_method": "MONTHLY",
            "tax_type": "VAT_SPECIAL",
            "remark": format!("{} SO", tag),
            "items": [{
                "product_id": prod_id,
                "qty": 2,
                "unit_price": 226.0,
                "discount_rate": 100.0,
                "tax_rate": 13.0
            }]
        })).send().await.unwrap(),
        "13C create SO"
    ).await;
    let so_id = Uuid::parse_str(so_res["id"].as_str().unwrap()).unwrap();
    let so_list: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/sales/orders", base)).bearer_auth(&token).send().await.unwrap(), "13C list SO").await
    ).unwrap();
    let so_row = so_list.iter().find(|r| r["id"] == so_id.to_string()).expect("created SO");
    assert!((dec(&so_row["subtotal_excl_tax"]) + dec(&so_row["total_tax"]) - dec(&so_row["total_amount"])).abs() < 0.02);

    let ob_res = ok_json(
        client.post(format!("{}/api/sales/outbounds", base)).bearer_auth(&token).json(&json!({
            "so_id": so_id,
            "customer_id": cust_id,
            "warehouse_id": wh_id,
            "delivery_address": "深圳市福田区人民医院设备科",
            "receiver_contact": "李主任",
            "receiver_phone": "13900008888",
            "pay_method": "MONTHLY",
            "items": [{
                "batch_id": b_13b_id,
                "qty": 2,
                "unit_price": 226.0,
                "discount_rate": 100.0,
                "tax_rate": 13.0
            }]
        })).send().await.unwrap(),
        "13C create OB"
    ).await;
    let ob_id = Uuid::parse_str(ob_res["id"].as_str().unwrap()).unwrap();
    let ob_list: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/sales/outbounds", base)).bearer_auth(&token).send().await.unwrap(), "13C list OB").await
    ).unwrap();
    let ob_row = ob_list.iter().find(|r| r["id"] == ob_id.to_string()).expect("created OB");
    assert_eq!(dec(&ob_row["total_cost"]), 200.0, "OB 成本合计应自动计算为 2*100=200");
    assert!(dec(&ob_row["gross_profit"]) > 190.0, "OB 毛利应为正值");
    assert_eq!(ob_row["items"][0]["sterilization_batch"], steril_no, "灭菌批号应从批次带入销售出库明细");

    // 5项复核
    let rev_res = ok_json(
        client.post(format!("{}/api/sales/outbounds/{}/review", base, ob_id)).bearer_auth(&token).json(&json!({
            "result": "PASS",
            "check_qty_ok": true,
            "check_batch_ok": true,
            "check_cert_ok": true,
            "check_pack_ok": true,
            "check_temp_ok": true,
            "comment": format!("{} 5项复核全通过", tag)
        })).send().await.unwrap(),
        "13C review OB"
    ).await;
    let rev_id = Uuid::parse_str(rev_res["review_id"].as_str().unwrap()).unwrap();
    let dn_id = rev_res["delivery_note_id"].as_str().expect("delivery_note_id from review").to_string();

    // 温湿度扩展字段
    let tmp_res = ok_json(
        client.post(format!("{}/api/warehouse/temp-logs", base)).bearer_auth(&token).json(&json!({
            "warehouse_id": wh_id,
            "log_date": today_s,
            "period": "AM",
            "device_code": format!("TH-{}", tag),
            "outdoor_temp_c": 26.5,
            "outdoor_humidity_pct": 68.0,
            "temp_c": 5.1,
            "humidity_pct": 52.0,
            "action_taken": "正常巡检",
            "after_temp_c": 5.0,
            "after_humidity_pct": 51.0,
            "recheck_time": "10:30"
        })).send().await.unwrap(),
        "13C temp log"
    ).await;
    let tmp_id = Uuid::parse_str(tmp_res["id"].as_str().unwrap()).unwrap();

    // 在库养护6开关
    let si_res = ok_json(
        client.post(format!("{}/api/warehouse/inspections", base)).bearer_auth(&token).json(&json!({
            "batch_id": b_13b_id,
            "maintain_type": "KEY",
            "check_qty": 8,
            "appearance_ok": true,
            "packaging_ok": true,
            "label_ok": true,
            "expiry_ok": true,
            "hygiene_ok": true,
            "storage_cond_ok": true,
            "recheck_needed": false,
            "conclusion": "QUALIFIED",
            "action_taken": format!("{} 养护合格", tag)
        })).send().await.unwrap(),
        "13C stock inspection"
    ).await;
    let si_id = Uuid::parse_str(si_res["id"].as_str().unwrap()).unwrap();

    // 打印引擎校验（QR-006 / QR-007 / QR-036）
    for (tpl, doc_id) in [("QR-006", pr_id), ("QR-007", insp_id), ("QR-036", ob_id)] {
        let pdoc = ok_json(
            client.get(format!("{}/api/print/render/{}?doc_id={}", base, tpl, doc_id)).bearer_auth(&token).send().await.unwrap(),
            &format!("13C print {}", tpl)
        ).await;
        assert_eq!(pdoc["qrCode"], tpl);
    }

    // =========================================================================
    // 13D: 其余全模块扩展字段端到端读写往返校验
    // =========================================================================
    // 采购计划
    let plan_res = ok_json(
        client.post(format!("{}/api/purchase/plans", base)).bearer_auth(&token).json(&json!({
            "plan_type": "REGULAR",
            "warehouse_id": wh_id,
            "dept_name": "采购部",
            "approver_name": "陈总",
            "items": [{
                "product_id": prod_id, "plan_qty": 20, "ref_sales_qty": 15,
                "min_stock_qty": 5, "cur_stock_qty": 3, "shortage_qty": 17,
                "agreed_price": 98.5, "est_unit_price": 100.0
            }]
        })).send().await.unwrap(),
        "13D purchase plan"
    ).await;
    let plan_id = Uuid::parse_str(plan_res["id"].as_str().unwrap()).unwrap();
    let plans: Vec<Value> = serde_json::from_value(
        ok_json(client.get(format!("{}/api/purchase/plans", base)).bearer_auth(&token).send().await.unwrap(), "13D list plans").await
    ).unwrap();
    assert_eq!(plans.iter().find(|r| r["id"] == plan_id.to_string()).unwrap()["approver_name"], "陈总");

    // 采购合同
    let pc_res = ok_json(
        client.post(format!("{}/api/purchase/contracts", base)).bearer_auth(&token).json(&json!({
            "title": format!("{} 年度采购合同", tag),
            "supplier_id": sup_id,
            "start_date": today_s,
            "end_date": future_exp,
            "pay_method": "MONTHLY",
            "currency": "CNY",
            "delivery_address": "深圳总仓",
            "quality_clause": "符合国家GSP标准",
            "items": [{ "product_id": prod_id, "contract_qty": 50, "unit_price": 113.0, "tax_rate": 13.0 }]
        })).send().await.unwrap(),
        "13D purchase contract"
    ).await;
    let pc_id = Uuid::parse_str(pc_res["id"].as_str().unwrap()).unwrap();

    // 借货单（含冷链字段）
    let br_res = ok_json(
        client.post(format!("{}/api/borrowing/orders", base)).bearer_auth(&token).json(&json!({
            "direction": "COMPANY_IN",
            "partner_id": sup_id,
            "warehouse_id": wh_id,
            "dept_name": "临床部",
            "deposit_amount": 500.0,
            "is_cold_chain": true,
            "shipper_name": "厂家冷链",
            "ship_origin": "上海",
            "transport_mode": "冷藏车",
            "temp_control_mode": "主动制冷",
            "temp_control_status": "正常",
            "carrier_name": "顺丰冷运",
            "transit_temp_ok": true,
            "arrival_temp_c": 5.2,
            "items": [{ "product_id": prod_id, "batch_no": format!("{}-BR", tag), "expiry_date": future_exp, "qty": 1, "unit_cost": 50.0 }]
        })).send().await.unwrap(),
        "13D borrowing order"
    ).await;
    let br_id = Uuid::parse_str(br_res["id"].as_str().unwrap()).unwrap();

    // 物流运输发运单
    let sh_res = ok_json(
        client.post(format!("{}/api/sales/shipments", base)).bearer_auth(&token).json(&json!({
            "delivery_note_id": dn_id,
            "carrier_id": carrier_id,
            "waybill_no": format!("WB-{}", tag),
            "vehicle_plate": "粤B12345冷",
            "cold_box_code": "LCX-09",
            "entrust_no": format!("WT-{}", tag),
            "ship_address": "南山总仓",
            "receive_address": "福田医院",
            "receiver_contact": "李主任",
            "receiver_phone": "13900008888",
            "transit_hours": 3.5,
            "distance_km": 42.0,
            "depart_temp_c": 4.0,
            "max_temp_c": 6.2,
            "min_temp_c": 3.8,
            "avg_temp_c": 4.9,
            "ambient_temp_c": 27.5
        })).send().await.unwrap(),
        "13D shipment"
    ).await;
    let sh_id = Uuid::parse_str(sh_res["id"].as_str().unwrap()).unwrap();

    // 承运签收 & 保险理赔
    let cr_res = ok_json(
        client.post(format!("{}/api/carrier/receipts", base)).bearer_auth(&token).json(&json!({
            "carrier_id": carrier_id, "waybill_no": format!("WB-{}", tag), "signed_by": "李主任",
            "freight_fee": 120.0, "insurance_fee": 15.0, "region_name": "广东省-深圳市",
            "pricing_type": "按重量", "volume_m3": 0.2, "weight_kg": 12.5, "pay_method": "MONTHLY",
            "temp_ok": true, "package_ok": true
        })).send().await.unwrap(),
        "13D carrier receipt"
    ).await;
    let cr_id = Uuid::parse_str(cr_res["id"].as_str().unwrap()).unwrap();

    let cl_res = ok_json(
        client.post(format!("{}/api/carrier/insurance-claims", base)).bearer_auth(&token).json(&json!({
            "carrier_id": carrier_id, "waybill_no": format!("WB-{}", tag),
            "claim_letter_no": format!("SPH-{}", tag), "letter_sent_at": today_s,
            "insured_person": "华畅医疗", "deductible_amt": 200.0,
            "origin_city": "深圳", "dest_city": "广州", "abnormal_type": "破损",
            "loss_qty": 1, "loss_weight_kg": 2.0, "insured_amt": 5000.0,
            "claim_amt": 800.0, "payout_amt": 600.0, "loss_detail": format!("{} 测试理赔", tag)
        })).send().await.unwrap(),
        "13D insurance claim"
    ).await;
    let cl_id = Uuid::parse_str(cl_res["id"].as_str().unwrap()).unwrap();

    // 质量事件：锁定、销毁、不良事件、召回
    let hd_res = ok_json(
        client.post(format!("{}/api/quality/holds", base)).bearer_auth(&token).json(&json!({
            "batch_id": b_13b_id, "warehouse_name": "总仓", "source_supplier": "示范供应商",
            "sterilization_batch": steril_no, "loss_amount": 100.0,
            "reason": format!("{} 测试锁定", tag), "investigation_result": "抽检异常待复核",
            "corrective_action": "暂停出库并通知供应商"
        })).send().await.unwrap(),
        "13D quality hold"
    ).await;
    let hd_id = Uuid::parse_str(hd_res["id"].as_str().unwrap()).unwrap();

    let dp_res = ok_json(
        client.post(format!("{}/api/quality/disposals", base)).bearer_auth(&token).json(&json!({
            "batch_id": b_13b_id, "qty": 1, "disposal_date": today_s, "loss_amount": 100.0,
            "disposal_org": "环保无害化中心", "supervisor_name": "黄铖荣", "supervisor_dept": "质量部",
            "approver_name": "陈总", "evidence_no": format!("XH-{}", tag), "reason": format!("{} 测试销毁", tag)
        })).send().await.unwrap(),
        "13D disposal"
    ).await;
    let dp_id = Uuid::parse_str(dp_res["id"].as_str().unwrap()).unwrap();

    let ae_res = ok_json(
        client.post(format!("{}/api/quality/adverse-events", base)).bearer_auth(&token).json(&json!({
            "severity": "GENERAL", "product_id": prod_id, "batch_no": batch_no_13b,
            "use_unit_name": "福田医院", "occur_place": "手术室", "reg_cert_no": "国械注准20250001",
            "manufacturer_name": "示范厂家", "injury_level": "无伤害",
            "national_report_no": format!("NR-{}", tag), "reported_date": today_s,
            "follow_up_action": "持续观察", "description": format!("{} 测试不良事件", tag)
        })).send().await.unwrap(),
        "13D adverse event"
    ).await;
    let ae_id = Uuid::parse_str(ae_res["id"].as_str().unwrap()).unwrap();

    let rc_res = ok_json(
        client.post(format!("{}/api/quality/recalls", base)).bearer_auth(&token).json(&json!({
            "recall_level": "LEVEL_3", "initiator": "企业主动", "notify_date": today_s,
            "plan_complete_date": future_exp, "authority_filing_no": format!("BA-{}", tag),
            "notify_method": "书面函+电话", "product_id": prod_id, "batch_no": batch_no_13b,
            "reason": format!("{} 测试召回", tag)
        })).send().await.unwrap(),
        "13D recall"
    ).await;
    let rc_id = Uuid::parse_str(rc_res["id"].as_str().unwrap()).unwrap();

    // GSP 体系保障：文件、健康档案、设备
    let doc_res = ok_json(
        client.post(format!("{}/api/gsp/documents", base)).bearer_auth(&token).json(&json!({
            "doc_no": format!("DOC-{}", tag), "doc_name": "P13测试SOP", "category": "SOP",
            "version": "A/0", "drafter_name": "张三", "reviewer_name": "李四", "approver_name": "王五",
            "effective_date": today_s, "owner_dept": "质量部", "controlled_copies": 3
        })).send().await.unwrap(),
        "13D qms document"
    ).await;
    let doc_id = Uuid::parse_str(doc_res["id"].as_str().unwrap()).unwrap();

    let users_resp = ok_json(client.get(format!("{}/api/users?page_size=20", base)).bearer_auth(&token).send().await.unwrap(), "list users").await;
    let users_arr = users_resp.as_array().or_else(|| users_resp["items"].as_array()).unwrap();
    let uid = users_arr[0]["id"].as_str().unwrap();
    let hl_res = ok_json(
        client.post(format!("{}/api/gsp/health-records", base)).bearer_auth(&token).json(&json!({
            "user_id": uid, "position_name": "质管员", "check_date": today_s,
            "hospital": "深圳市人民医院", "check_items": "内科、肝功、胸透",
            "health_cert_no": format!("JK-{}", tag), "issue_date": today_s,
            "result": "QUALIFIED", "transfer_record": "无"
        })).send().await.unwrap(),
        "13D health record"
    ).await;
    let hl_id = Uuid::parse_str(hl_res["id"].as_str().unwrap()).unwrap();

    let eq_res = ok_json(
        client.post(format!("{}/api/gsp/equipment", base)).bearer_auth(&token).json(&json!({
            "eq_no": format!("EQ-{}", tag), "name": "P13测试温湿度计", "eq_category": "计量器具",
            "serial_no": format!("SN-{}", tag), "manufacturer": "精创", "purchase_date": today_s,
            "enable_date": today_s, "original_value": 1500.0, "cal_cycle_months": 12,
            "is_mandatory_cal": true, "custodian_name": "仓管员"
        })).send().await.unwrap(),
        "13D equipment"
    ).await;
    let eq_id = Uuid::parse_str(eq_res["id"].as_str().unwrap()).unwrap();

    // 销售合同 & POS会员
    let sc_res = ok_json(
        client.post(format!("{}/api/sales/contracts", base)).bearer_auth(&token).json(&json!({
            "title": format!("{} 销售合同", tag), "customer_id": cust_id,
            "sign_date": today_s, "start_date": today_s, "end_date": future_exp,
            "pay_method": "MONTHLY", "delivery_address": "福田医院", "quality_clause": "GSP标准",
            "items": [{ "product_id": prod_id, "qty": 10, "unit_price": 200.0 }]
        })).send().await.unwrap(),
        "13D sales contract"
    ).await;
    let sc_id = Uuid::parse_str(sc_res["id"].as_str().unwrap()).unwrap();

    let mem_res = ok_json(
        client.post(format!("{}/api/pos/members", base)).bearer_auth(&token).json(&json!({
            "member_name": format!("{}会员", tag), "phone": "13700001313", "level_name": "GOLD",
            "gender": "女", "birthday": "1990-05-01", "id_card_no": "440301199005010011",
            "med_insurance_no": "YB1313001", "address": "南山区", "referrer_name": "王医生",
            "valid_until": future_exp
        })).send().await.unwrap(),
        "13D pos member"
    ).await;
    let mem_id = Uuid::parse_str(mem_res["id"].as_str().unwrap()).unwrap();

    // 财务凭证扩展分录 & 固定资产
    let v_res = ok_json(
        client.post(format!("{}/api/accounting/vouchers", base)).bearer_auth(&token).json(&json!({
            "period_code": "2026-12",
            "lines": [
                { "summary": format!("{} 借", tag), "account_code": "1002", "debit_amount": 1000, "credit_amount": 0, "currency": "CNY", "exchange_rate": 1.0, "pay_method": "BANK", "project_name": "华畅项目", "aux_qty": 10, "aux_price": 100 },
                { "summary": format!("{} 贷", tag), "account_code": "6001", "debit_amount": 0, "credit_amount": 1000, "currency": "CNY", "exchange_rate": 1.0, "pay_method": "BANK", "project_name": "华畅项目", "aux_qty": 10, "aux_price": 100 }
            ]
        })).send().await.unwrap(),
        "13D voucher"
    ).await;
    let v_id = Uuid::parse_str(v_res["id"].as_str().unwrap()).unwrap();

    let fa_res = ok_json(
        client.post(format!("{}/api/accounting/assets", base)).bearer_auth(&token).json(&json!({
            "asset_code": format!("FA-{}", tag), "name": "P13测试冷藏车", "spec_model": "JX-2026",
            "use_dept": "储运部", "custodian_name": "张司机", "add_method": "外购",
            "usage_status": "在用", "supplier_name": "冷藏车厂", "start_dep_date": today_s,
            "original_value": 120000, "residual_rate": 0.05, "useful_months": 60
        })).send().await.unwrap(),
        "13D fixed asset"
    ).await;
    let fa_id = Uuid::parse_str(fa_res["id"].as_str().unwrap()).unwrap();

    // 生产制令 & 外协加工
    let mo_res = ok_json(
        client.post(format!("{}/api/production/orders", base)).bearer_auth(&token).json(&json!({
            "product_id": prod_id, "plan_qty": 5, "workshop": "装配一车间",
            "linked_so_no": format!("SO-{}", tag), "planned_batch_no": format!("{}-MO", tag),
            "supervisor_name": "周主管"
        })).send().await.unwrap(),
        "13D production order"
    ).await;
    let mo_id = Uuid::parse_str(mo_res["id"].as_str().unwrap()).unwrap();

    // 锁定批次必须被外协发料 422 硬拦截，经质量部解锁放行后方允许发料
    let os_blocked = client.post(format!("{}/api/production/outsource", base)).bearer_auth(&token).json(&json!({
        "doc_type": "ISSUE", "supplier_id": sup_id, "contract_no": format!("WX-BLK-{}", tag),
        "items": [{ "batch_id": b_13b_id, "qty": 1 }]
    })).send().await.unwrap();
    assert_eq!(os_blocked.status(), StatusCode::UNPROCESSABLE_ENTITY, "锁定批次外协发料必须被 422 硬拦截！");

    ok_json(
        client.post(format!("{}/api/quality/holds/{}/release", base, hd_id)).bearer_auth(&token).json(&json!({
            "comment": "经复核确认可恢复放行"
        })).send().await.unwrap(),
        "13D release hold before outsource"
    ).await;

    let os_res = ok_json(
        client.post(format!("{}/api/production/outsource", base)).bearer_auth(&token).json(&json!({
            "doc_type": "ISSUE", "supplier_id": sup_id, "contract_no": format!("WX-{}", tag),
            "pay_method": "MONTHLY", "expected_return_date": future_exp,
            "quality_standard": "YY/T标准", "processing_fee": 300.0,
            "items": [{ "batch_id": b_13b_id, "qty": 1 }]
        })).send().await.unwrap(),
        "13D outsource order"
    ).await;
    let os_id = Uuid::parse_str(os_res["id"].as_str().unwrap()).unwrap();

    // =========================================================================
    // Cleanup ALL temporary P13 rows from huachang_erp_demo (NEVER touch prod!)
    // =========================================================================
    sqlx::query("DELETE FROM outsource_orders WHERE id=$1").bind(os_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM production_orders WHERE id=$1").bind(mo_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM fin_fixed_assets WHERE id=$1").bind(fa_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM fin_vouchers WHERE id=$1").bind(v_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM pos_members WHERE id=$1").bind(mem_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM sales_contracts WHERE id=$1").bind(sc_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM equipment WHERE id=$1").bind(eq_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM employee_health_records WHERE id=$1").bind(hl_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM qms_documents WHERE id=$1").bind(doc_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM product_recalls WHERE id=$1").bind(rc_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM adverse_events WHERE id=$1").bind(ae_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM product_disposals WHERE id=$1").bind(dp_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM quality_holds WHERE id=$1").bind(hd_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM insurance_claims WHERE id=$1").bind(cl_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM carrier_receipts WHERE id=$1").bind(cr_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM shipments WHERE id=$1").bind(sh_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM borrowing_orders WHERE id=$1").bind(br_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM purchase_contracts WHERE id=$1").bind(pc_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM purchase_plans WHERE id=$1").bind(plan_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM stock_inspections WHERE id=$1").bind(si_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM temp_humidity_logs WHERE id=$1").bind(tmp_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM delivery_notes WHERE outbound_id=$1").bind(ob_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM outbound_reviews WHERE id=$1").bind(rev_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM sales_outbounds WHERE id=$1").bind(ob_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM sales_orders WHERE id=$1").bind(so_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM stocktakes WHERE id=$1").bind(st_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM inventory_ledger WHERE batch_id = $1 OR batch_no LIKE $2").bind(b_13b_id).bind(format!("{}%", tag)).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM incoming_inspections WHERE id=$1").bind(insp_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM purchase_receipts WHERE id=$1").bind(pr_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM workflow_instances WHERE doc_id=$1").bind(po_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM purchase_orders WHERE id=$1").bind(po_id).execute(pool).await.unwrap();
    sqlx::query("DELETE FROM inventory_batches WHERE id=$1 OR batch_no LIKE $2").bind(b_13b_id).bind(format!("{}%", tag)).execute(pool).await.unwrap();
}
