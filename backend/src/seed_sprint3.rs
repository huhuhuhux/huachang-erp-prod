use anyhow::Result;
use chrono::{Duration, Local, NaiveDate};
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::auth::AccountSet;

pub async fn seed_sprint3_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    // 严格约束：Sprint 3 演示库存、超温记录与示例采购单仅写入非正式演示账套 demo，严禁污染 prod！
    if account_set != AccountSet::Demo {
        return Ok(());
    }

    let existing: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM inventory_batches")
        .fetch_one(pool)
        .await?;
    if existing.0 > 0 {
        return Ok(());
    }

    let today = Local::now().date_naive();

    let zone_row: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT warehouse_id, id FROM warehouse_zones WHERE zone_type = 'QUALIFIED' ORDER BY sort_order ASC LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;
    let Some((wh_id, qual_zone_id)) = zone_row else {
        return Ok(());
    };

    let prods: Vec<(String, Uuid)> = sqlx::query_as("SELECT code, id FROM products ORDER BY code")
        .fetch_all(pool)
        .await?;
    if prods.is_empty() {
        return Ok(());
    }
    let get_prod = |idx: usize| prods[idx % prods.len()].1;

    let sup_row: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM suppliers WHERE code = 'GF-001' LIMIT 1")
        .fetch_optional(pool)
        .await?;
    let sup_id = sup_row.map(|(id,)| id);

    let wh_keeper: Option<(Uuid, String)> =
        sqlx::query_as("SELECT id, real_name FROM users WHERE username = '0017' LIMIT 1")
            .fetch_optional(pool)
            .await?;
    let (op_id, op_name) = match wh_keeper {
        Some((id, name)) => (id, name),
        None => return Ok(()),
    };

    // 8 批清晰演示库存：3 过期（红灯）+ 3 近效期（黄灯 <= 180 天）+ 2 正常（绿灯）
    let batches: Vec<(usize, &str, NaiveDate, NaiveDate, i64, i64, &str, &str)> = vec![
        // 已过期 3 批
        (1, "DEMO-GQ-01", today - Duration::days(790), today - Duration::days(71), 20, 18, "NORMAL", "演示过期批（超期71天，出库必拦截）"),
        (2, "DEMO-GQ-02", today - Duration::days(755), today - Duration::days(25), 10, 220, "NORMAL", "演示过期批（超期25天，出库必拦截）"),
        (5, "DEMO-GQ-03", today - Duration::days(740), today - Duration::days(10), 8, 280, "NORMAL", "演示过期批（超期10天，出库必拦截）"),
        // 近效期 3 批（180天预警期内）
        (1, "DEMO-JXQ-01", today - Duration::days(700), today + Duration::days(21), 50, 18, "NORMAL", "演示近效期（剩21天，FEFO最优先）"),
        (2, "DEMO-JXQ-02", today - Duration::days(660), today + Duration::days(65), 35, 220, "NORMAL", "演示近效期（剩65天，黄灯提醒）"),
        (3, "DEMO-JXQ-03", today - Duration::days(580), today + Duration::days(141), 15, 1600, "NORMAL", "演示近效期（剩141天，黄灯提醒）"),
        // 正常效期 2 批
        (0, "DEMO-ZC-01", today - Duration::days(120), NaiveDate::from_ymd_opt(2028, 12, 31).unwrap(), 12, 12000, "NORMAL", "演示正常效期批（绿灯可售）"),
        (4, "DEMO-ZC-02", today - Duration::days(90), NaiveDate::from_ymd_opt(2029, 6, 30).unwrap(), 6, 68000, "NORMAL", "演示正常效期批（绿灯可售）"),
    ];

    for (pidx, batch_no, prod_date, exp_date, qty, cost, status, remark) in batches {
        let bid = Uuid::new_v4();
        let pid = get_prod(pidx);
        let q = Decimal::from(qty);
        let c = Decimal::from(cost);
        let udi = format!("(01)0691234567890{}(17){}(10){}", pidx, exp_date.format("%y%m%d"), batch_no);

        sqlx::query(
            r#"INSERT INTO inventory_batches
                (id, warehouse_id, zone_id, product_id, supplier_id, batch_no, serial_no, udi_code,
                 production_date, expiry_date, unit_cost, qty_on_hand, qty_reserved, status,
                 source_doc_type, source_doc_no)
               VALUES ($1,$2,$3,$4,$5,$6,'',$7,$8,$9,$10,$11,0,$12,'IN_OPENING','QC-DEMO-INIT')"#,
        )
        .bind(bid)
        .bind(wh_id)
        .bind(qual_zone_id)
        .bind(pid)
        .bind(sup_id)
        .bind(batch_no)
        .bind(&udi)
        .bind(prod_date)
        .bind(exp_date)
        .bind(c)
        .bind(q)
        .bind(status)
        .execute(pool)
        .await?;

        sqlx::query(
            r#"INSERT INTO inventory_ledger
                (id, batch_id, warehouse_id, zone_id, product_id, batch_no, biz_type, biz_doc_no,
                 change_qty, after_qty, unit_cost, remark, operator_id, operator_name)
               VALUES ($1,$2,$3,$4,$5,$6,'IN_OPENING','QC-DEMO-INIT',$7,$7,$8,$9,$10,$11)"#,
        )
        .bind(Uuid::new_v4())
        .bind(bid)
        .bind(wh_id)
        .bind(qual_zone_id)
        .bind(pid)
        .bind(batch_no)
        .bind(q)
        .bind(c)
        .bind(remark)
        .bind(op_id)
        .bind(&op_name)
        .execute(pool)
        .await?;
    }

    // 温湿度记录 4 条（3 正常 + 1 条超温 33.5℃ 异常红灯报警）
    let temp_rows = vec![
        (today - Duration::days(2), "AM", "21.5", "48.0", false, None::<&str>, None::<&str>, true),
        (today - Duration::days(2), "PM", "23.2", "51.5", false, None, None, true),
        (today - Duration::days(1), "AM", "22.0", "50.0", false, None, None, true),
        (
            today,
            "PM",
            "33.5",
            "62.0",
            true,
            Some("温度 33.5℃ 超出规定范围 (10~30℃)"),
            Some("演示异常：空调临时停机，待库管启用备用空调并记录复测"),
            false,
        ),
    ];
    for (dt, period, tc, hp, abn, note, act, resolved) in temp_rows {
        sqlx::query(
            r#"INSERT INTO temp_humidity_logs
                (id, warehouse_id, zone_id, log_date, period, temp_c, humidity_pct, is_abnormal, abnormal_note, action_taken, resolved, recorder_id, recorder_name)
               VALUES ($1,$2,$3,$4,$5,$6::NUMERIC,$7::NUMERIC,$8,$9,$10,$11,$12,$13)"#,
        )
        .bind(Uuid::new_v4())
        .bind(wh_id)
        .bind(qual_zone_id)
        .bind(dt)
        .bind(period)
        .bind(tc)
        .bind(hp)
        .bind(abn)
        .bind(note)
        .bind(act)
        .bind(resolved)
        .bind(op_id)
        .bind(&op_name)
        .execute(pool)
        .await?;
    }

    // 预置 1 张已批准采购订单（可供现场一键下推收货 → 查验入库演示）
    let buyer: Option<(Uuid, String)> =
        sqlx::query_as("SELECT id, real_name FROM users WHERE username = '0016' LIMIT 1")
            .fetch_optional(pool)
            .await?;
    if let (Some((buyer_id, buyer_name)), Some(sid)) = (buyer, sup_id) {
        let po_id = Uuid::new_v4();
        sqlx::query(
            r#"INSERT INTO purchase_orders (id, po_no, supplier_id, order_date, expected_date, total_amount, status, buyer_id, buyer_name, remark)
               VALUES ($1,'PO-DEMO-0001',$2,$3,$4,1800.00,'APPROVED',$5,$6,'演示采购订单：已批准，可直接点击下推收货')"#,
        )
        .bind(po_id)
        .bind(sid)
        .bind(today)
        .bind(today + Duration::days(3))
        .bind(buyer_id)
        .bind(&buyer_name)
        .execute(pool)
        .await?;

        sqlx::query(
            "INSERT INTO purchase_order_items (id, po_id, product_id, qty, unit_price, line_amount, remark) VALUES ($1,$2,$3,100,18.00,1800.00,'演示待收货明细')",
        )
        .bind(Uuid::new_v4())
        .bind(po_id)
        .bind(get_prod(1))
        .execute(pool)
        .await?;
    }

    Ok(())
}
