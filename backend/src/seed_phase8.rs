use anyhow::Result;
use chrono::{Duration, Local};
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::auth::AccountSet;

/// Phase 8 演示数据（严格仅限 demo 账套，严禁污染 prod！）
pub async fn seed_phase8_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    if account_set != AccountSet::Demo {
        return Ok(());
    }
    let existing: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM purchase_plans").fetch_one(pool).await?;
    if existing.0 > 0 {
        return Ok(());
    }

    let today = Local::now().date_naive();
    let sup: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM suppliers WHERE code = 'GF-001' LIMIT 1").fetch_optional(pool).await?;
    let cust: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM customers WHERE code = 'KH-001' LIMIT 1").fetch_optional(pool).await?;
    let prods: Vec<(Uuid, String)> = sqlx::query_as("SELECT id, code FROM products ORDER BY code LIMIT 3").fetch_all(pool).await?;
    let wh: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM warehouses ORDER BY code LIMIT 1").fetch_optional(pool).await?;

    let (Some((sup_id,)), Some((cust_id,)), Some((wh_id,))) = (sup, cust, wh) else {
        return Ok(());
    };
    if prods.is_empty() {
        return Ok(());
    }
    let p1 = prods[0].0;
    let p2 = prods.get(1).map(|x| x.0).unwrap_or(p1);

    // 1. 采购计划 (JHJH)
    let plan_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO purchase_plans (id, plan_no, plan_type, plan_date, dept_name, planner_name, status, remark)
         VALUES ($1,'JHJH-DEMO-0001','REGULAR',$2,'采购部','李欢欢','APPROVED','演示：月度常规补货计划')",
    ).bind(plan_id).bind(today - Duration::days(7)).execute(pool).await?;
    sqlx::query(
        "INSERT INTO purchase_plan_items (id, plan_id, product_id, suggested_supplier_id, plan_qty, est_unit_price, required_date)
         VALUES ($1,$2,$3,$4,20,18.00,$5)",
    ).bind(Uuid::new_v4()).bind(plan_id).bind(p2).bind(sup_id).bind(today + Duration::days(10)).execute(pool).await?;

    // 2. 采购询价 (JHXJ)
    let inq_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO purchase_inquiries (id, inquiry_no, plan_id, supplier_id, inquiry_date, valid_until, status, buyer_name, remark)
         VALUES ($1,'JHXJ-DEMO-0001',$2,$3,$4,$5,'QUOTED','李欢欢','演示：供方报价已回传')",
    ).bind(inq_id).bind(plan_id).bind(sup_id).bind(today - Duration::days(5)).bind(today + Duration::days(25)).execute(pool).await?;
    sqlx::query(
        "INSERT INTO purchase_inquiry_items (id, inquiry_id, product_id, qty, quoted_price, tax_rate, delivery_days)
         VALUES ($1,$2,$3,20,17.50,13.00,5)",
    ).bind(Uuid::new_v4()).bind(inq_id).bind(p2).execute(pool).await?;

    // 3. 采购合同 (JHHT)
    let ct_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO purchase_contracts (id, contract_no, title, supplier_id, sign_date, start_date, end_date, total_amount, payment_terms, status, owner_name, remark)
         VALUES ($1,'JHHT-DEMO-0001','2026 年度耗材与监护设备框架采购合同',$2,$3,$3,$4,180000.00,'月结 30 天','ACTIVE','李欢欢','演示生效框架合同')",
    ).bind(ct_id).bind(sup_id).bind(today - Duration::days(30)).bind(today + Duration::days(335)).execute(pool).await?;
    sqlx::query(
        "INSERT INTO purchase_contract_items (id, contract_id, product_id, contract_qty, ordered_qty, unit_price, tax_rate)
         VALUES ($1,$2,$3,100,10,18.00,13.00), ($4,$2,$5,10,1,8500.00,13.00)",
    ).bind(Uuid::new_v4()).bind(ct_id).bind(p2).bind(Uuid::new_v4()).bind(p1).execute(pool).await?;

    // 4. 采购拒收 (JSLJ)
    let rej_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO purchase_rejections (id, reject_no, supplier_id, reject_date, reason, handler_name, status)
         VALUES ($1,'JSLJ-DEMO-0001',$2,$3,'外箱受潮且缺少中文说明书','李春玉','CONFIRMED')",
    ).bind(rej_id).bind(sup_id).bind(today - Duration::days(4)).execute(pool).await?;
    sqlx::query(
        "INSERT INTO purchase_rejection_items (id, rejection_id, product_id, batch_no, expiry_date, reject_qty, unit_price, reject_reason)
         VALUES ($1,$2,$3,'REJ-LOT-01',$4,3,18.00,'外箱受潮破损')",
    ).bind(Uuid::new_v4()).bind(rej_id).bind(p2).bind(today + Duration::days(300)).execute(pool).await?;

    // 5. 采购退补 (JHBT — 返利退差 200 元)
    let adj_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO purchase_price_adjustments (id, adj_no, supplier_id, adj_type, adj_date, total_diff_amount, status, operator_name, remark)
         VALUES ($1,'JHBT-DEMO-0001',$2,'REBATE',$3,200.00,'POSTED','李欢欢','演示：季度返利价格退差')",
    ).bind(adj_id).bind(sup_id).bind(today - Duration::days(2)).execute(pool).await?;
    sqlx::query(
        "INSERT INTO purchase_price_adjustment_items (id, adj_id, product_id, ref_po_no, qty, diff_price, diff_amount, remark)
         VALUES ($1,$2,$3,'PO-DEMO-0001',10,20.00,200.00,'阶梯返利')",
    ).bind(Uuid::new_v4()).bind(adj_id).bind(p2).execute(pool).await?;

    // 6. 直调采购与查验 (GSPJL209 / GSPJL210)
    sqlx::query(
        "INSERT INTO direct_ship_purchases (id, direct_no, supplier_id, customer_id, product_id, batch_no, prod_date, expiry_date, udi_code, qty, purchase_price, sales_price, inspector_name, inspect_result, inspect_date, carrier_name, arrival_temp_c, remark)
         VALUES ($1,'ZD-DEMO-0001',$2,$3,$4,'ZD-LOT-202601',$5,$6,'(01)06901234567890(17)281231(10)ZD-LOT-202601',2,8200.00,11800.00,'李春玉','QUALIFIED',$7,'顺丰冷运',21.5,'演示：厂家直发医院直调查验记录')",
    ).bind(Uuid::new_v4()).bind(sup_id).bind(cust_id).bind(p1)
     .bind(today - Duration::days(40)).bind(today + Duration::days(700)).bind(today - Duration::days(1))
     .execute(pool).await?;

    // 7. 供商业务员授权 (GXRY)、委托品种 (SUWT)、价格记忆 (iiukws)
    let sp_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO supplier_salespersons (id, supplier_id, code, name, id_card_no, phone, auth_region, auth_scope, auth_start_date, auth_expiry_date, work_cert_no, is_active)
         VALUES ($1,$2,'YWY-01','张伟','440301199001011234','13800138001','广东省深圳市','II/III类医疗器械',$3,$4,'AUTH-2026-001',TRUE)",
    ).bind(sp_id).bind(sup_id).bind(today - Duration::days(90)).bind(today + Duration::days(275))
     .execute(pool).await?;
    sqlx::query(
        "INSERT INTO supplier_authorized_products (id, supplier_id, salesperson_id, product_id, auth_no, valid_until)
         VALUES ($1,$2,$3,$4,'WT-2026-001',$5)",
    ).bind(Uuid::new_v4()).bind(sup_id).bind(sp_id).bind(p1).bind(today + Duration::days(275)).execute(pool).await?;
    sqlx::query(
        "INSERT INTO supplier_price_memories (id, supplier_id, product_id, last_price, lowest_price, highest_price, avg_price, last_po_no, last_date)
         VALUES ($1,$2,$3,18.00,17.50,19.00,18.17,'PO-DEMO-0001',$4)",
    ).bind(Uuid::new_v4()).bind(sup_id).bind(p2).bind(today).execute(pool).await?;

    // 8. 库存上下限量 (ASDFASDF)
    sqlx::query(
        "INSERT INTO inventory_stock_limits (id, warehouse_id, product_id, min_qty, max_qty, reorder_qty, remark)
         VALUES ($1,$2,$3,30,200,50,'演示：设定安全库存下限 30 触发缺货补货提示')",
    ).bind(Uuid::new_v4()).bind(wh_id).bind(p2).execute(pool).await?;

    // 9. UDI 包装层级表 & 核销记录
    sqlx::query(
        "INSERT INTO udi_hierarchies (id, product_id, di_code, pack_level, next_level_di, contains_qty, remark)
         VALUES ($1,$2,'06901234567890','BASE',NULL,1,'最小销售单元'),
                ($3,$2,'16901234567897','BOX','06901234567890',10,'中包装 10 件/盒')",
    ).bind(Uuid::new_v4()).bind(p1).bind(Uuid::new_v4()).execute(pool).await?;
    sqlx::query(
        "INSERT INTO udi_verifications (id, verify_type, code_value, di_code, batch_no, serial_no, expiry_date, product_id, direction, ref_doc_type, ref_doc_no, status, operator_name)
         VALUES ($1,'UDI','(01)06901234567890(11)250101(17)281231(10)DEMO-ZC-01(21)SN0001','06901234567890','DEMO-ZC-01','SN0001','2028-12-31',$2,'OUT','SALES_OUTBOUND','CK-DEMO-0001','VERIFIED','胡佳纬')",
    ).bind(Uuid::new_v4()).bind(p1).execute(pool).await?;

    let _ = Decimal::ZERO;
    Ok(())
}
