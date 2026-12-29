use anyhow::Result;
use chrono::{Duration, Local};
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::auth::AccountSet;

/// Phase 10 演示数据（严格仅限 demo 账套，严禁污染 prod！）
pub async fn seed_phase10_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    if account_set != AccountSet::Demo {
        return Ok(());
    }
    let existing: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM pos_members").fetch_one(pool).await?;
    if existing.0 > 0 {
        return Ok(());
    }

    let today = Local::now().date_naive();
    let cust: Option<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM customers ORDER BY created_at LIMIT 1").fetch_optional(pool).await?;
    let prod: Option<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM products ORDER BY created_at LIMIT 1").fetch_optional(pool).await?;
    let carrier: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM carriers ORDER BY created_at LIMIT 1").fetch_optional(pool).await?;

    // 1. 示例会员与现金券
    let mem_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO pos_members (id, card_no, member_name, phone, level_name, discount_rate, points, total_spent)
         VALUES ($1,'HY-DEMO-001','张敏','13800138000','GOLD',0.9000,520,5200)",
    )
    .bind(mem_id).execute(pool).await?;
    sqlx::query(
        "INSERT INTO pos_vouchers (id, voucher_code, member_id, face_value, min_spend, expiry_date, status)
         VALUES ($1,'VCH-DEMO-20',$2,20.00,100.00,$3,'UNUSED')",
    )
    .bind(Uuid::new_v4()).bind(mem_id).bind(today + Duration::days(90)).execute(pool).await?;

    // 2. 示例促销、客户价格记忆、销售合同
    if let (Some((cid, _)), Some((pid, _))) = (cust, prod) {
        sqlx::query(
            "INSERT INTO promotions (id, promo_code, promo_name, channel, promo_type, product_id, threshold_amt, reduce_amt, discount_rate, start_date, end_date, remark)
             VALUES ($1,'CX-DEMO-01','年底医疗器械满500减50','ALL','FULL_REDUCE',$2,500,50,1.0,$3,$4,'演示促销活动')",
        )
        .bind(Uuid::new_v4()).bind(pid).bind(today - Duration::days(10)).bind(today + Duration::days(60)).execute(pool).await?;

        sqlx::query(
            "INSERT INTO customer_price_memories (id, customer_id, product_id, agreed_price, last_price, lowest_price, highest_price, avg_price, last_so_no, last_date)
             VALUES ($1,$2,$3,128.00,128.00,120.00,135.00,127.67,'XS-DEMO-REF',$4)
             ON CONFLICT (customer_id, product_id) DO NOTHING",
        )
        .bind(Uuid::new_v4()).bind(cid).bind(pid).bind(today).execute(pool).await?;

        let ct_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO sales_contracts (id, contract_no, customer_id, start_date, end_date, total_amount, status, sales_rep_name, remark)
             VALUES ($1,'XSHT-DEMO-0001',$2,$3,$4,1280.00,'ACTIVE','王泽滔','演示年度框架合同')",
        )
        .bind(ct_id).bind(cid).bind(today - Duration::days(15)).bind(today + Duration::days(180)).execute(pool).await?;
        sqlx::query(
            "INSERT INTO sales_contract_items (id, contract_id, product_id, qty, ordered_qty, unit_price, line_amount)
             VALUES ($1,$2,$3,10,0,128.00,1280.00)",
        )
        .bind(Uuid::new_v4()).bind(ct_id).bind(pid).execute(pool).await?;

        // 3. 示例重点养护品种目录
        sqlx::query(
            "INSERT INTO key_maintenance_catalog (id, product_id, basis_reason, cycle_days, owner_name)
             VALUES ($1,$2,'GSP高风险/冷链重点监控品种',30,'刘爽') ON CONFLICT (product_id) DO NOTHING",
        )
        .bind(Uuid::new_v4()).bind(pid).execute(pool).await?;
        sqlx::query("UPDATE products SET is_key_maintenance=TRUE WHERE id=$1").bind(pid).execute(pool).await?;
    }

    // 4. 示例冷藏车、冷藏箱、送货路线、冷链在途记录
    let veh_id = Uuid::new_v4();
    let box_id = Uuid::new_v4();
    let car_id = carrier.map(|(c,)| c);
    sqlx::query(
        "INSERT INTO carrier_vehicles (id, plate_no, carrier_id, vehicle_type, is_refrigerated, temp_range, inspection_expiry)
         VALUES ($1,'粤B·CL001',$2,'冷藏厢式货车',TRUE,'2~8℃',$3)",
    )
    .bind(veh_id).bind(car_id).bind(today + Duration::days(200)).execute(pool).await?;
    sqlx::query(
        "INSERT INTO cold_boxes (id, box_code, box_name, volume_l, temp_range, validation_expiry)
         VALUES ($1,'LCX-DEMO-01','医用蓄冷保温箱 50L',50.00,'2~8℃',$2)",
    )
    .bind(box_id).bind(today + Duration::days(180)).execute(pool).await?;
    sqlx::query(
        "INSERT INTO transport_routes (id, route_code, route_name, origin_city, dest_city, carrier_id, transit_hours, standard_fee, temp_req)
         VALUES ($1,'RT-SZ-GZ','深圳→广州冷链专线','深圳市','广州市',$2,6,180.00,'2~8℃')",
    )
    .bind(Uuid::new_v4()).bind(car_id).execute(pool).await?;
    sqlx::query(
        "INSERT INTO cold_chain_transit_temps (id, waybill_no, vehicle_id, cold_box_id, temp_c, humidity_pct, temp_min_c, temp_max_c, is_alarm, remark)
         VALUES ($1,'WB-DEMO-001',$2,$3,$4,$5,2.00,8.00,FALSE,'广深高速段冷链正常')",
    )
    .bind(Uuid::new_v4()).bind(veh_id).bind(box_id).bind(Decimal::new(52, 1)).bind(Decimal::new(480, 1))
    .execute(pool).await?;

    // 5. 示例年度管理评审
    sqlx::query(
        "INSERT INTO annual_quality_reviews (id, review_no, review_year, topic, input_summary, action_items, conclusion, approver_name)
         VALUES ($1,'AQR-DEMO-2026',2026,'2026年度医疗器械GSP管理评审','涵盖首营、验收、冷链、追溯与内审汇总','持续强化冷链在途监测','体系运行适宜、充分、有效','李喆洋')",
    )
    .bind(Uuid::new_v4()).execute(pool).await?;

    Ok(())
}
