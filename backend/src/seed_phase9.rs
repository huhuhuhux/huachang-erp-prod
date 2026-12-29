use anyhow::Result;
use chrono::{Duration, Local};
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::auth::AccountSet;

/// Phase 9 演示数据（严格仅限 demo 账套，严禁污染 prod！）
pub async fn seed_phase9_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    if account_set != AccountSet::Demo {
        return Ok(());
    }
    let existing: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM warehouse_bins").fetch_one(pool).await?;
    if existing.0 > 0 {
        return Ok(());
    }

    let today = Local::now().date_naive();
    let qual_zone: Option<(Uuid, Uuid)> = sqlx::query_as("SELECT warehouse_id, id FROM warehouse_zones WHERE zone_type='QUALIFIED' LIMIT 1").fetch_optional(pool).await?;
    let Some((wh_id, z_id)) = qual_zone else { return Ok(()); };

    // 1. 货位档案（YYYYY）
    let bin1 = Uuid::new_v4();
    let bin2 = Uuid::new_v4();
    let bin3 = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO warehouse_bins (id, warehouse_id, zone_id, bin_code, bin_name, aisle, shelf, level_no, max_capacity)
         VALUES ($1,$4,$5,'A-01-01','合格品主货位 A-01-01','A','01','01',500),
                ($2,$4,$5,'A-01-02','合格品备用位 A-01-02','A','01','02',500),
                ($3,$4,$5,'B-01-01','近效期优先位 B-01-01','B','01','01',300)",
    ).bind(bin1).bind(bin2).bind(bin3).bind(wh_id).bind(z_id).execute(pool).await?;

    // 把 DEMO-ZC-01 / DEMO-JXQ-01 绑定货位
    let _ = sqlx::query("UPDATE inventory_batches SET bin_id=$1, bin_code='A-01-01' WHERE batch_no='DEMO-ZC-01'").bind(bin1).execute(pool).await;
    let _ = sqlx::query("UPDATE inventory_batches SET bin_id=$1, bin_code='B-01-01' WHERE batch_no='DEMO-JXQ-01'").bind(bin3).execute(pool).await;

    // 2. 禁止拣货时段 & 员工签到
    sqlx::query("INSERT INTO picking_unallowed_times (id, rule_name, start_time, end_time, weekdays, reason) VALUES ($1,'午间盘点禁拣','12:00','13:00','1,2,3,4,5','每日午休例行核库')")
        .bind(Uuid::new_v4()).execute(pool).await?;
    sqlx::query("INSERT INTO warehouse_worker_checkins (id, worker_name, shift_type, remark) VALUES ($1,'李春玉','DAY','早班准时到岗')")
        .bind(Uuid::new_v4()).execute(pool).await?;

    // 3. 示例拣货单 & 借货单
    let cust: Option<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM customers WHERE code='KH-001' LIMIT 1").fetch_optional(pool).await?;
    let batch: Option<(Uuid, Uuid, String, chrono::NaiveDate, rust_decimal::Decimal)> = sqlx::query_as(
        "SELECT id, product_id, batch_no, expiry_date, unit_cost FROM inventory_batches WHERE batch_no='DEMO-ZC-01' LIMIT 1",
    ).fetch_optional(pool).await?;

    if let (Some((cid, cname)), Some((bid, pid, bno, ed, ucost))) = (cust, batch) {
        let pick_id = Uuid::new_v4();
        sqlx::query("INSERT INTO picking_orders (id, pick_no, customer_id, priority, picker_name, status, remark) VALUES ($1,'JHCK-DEMO-0001',$2,1,'李春玉','PENDING','演示：优先拣货波次单')")
            .bind(pick_id).bind(cid).execute(pool).await?;
        sqlx::query("INSERT INTO picking_order_items (id, pick_id, product_id, batch_id, batch_no, bin_code, plan_qty) VALUES ($1,$2,$3,$4,$5,'A-01-01',1)")
            .bind(Uuid::new_v4()).bind(pick_id).bind(pid).bind(bid).bind(&bno).execute(pool).await?;

        // 演示客户借出单 (KHJC) — 仅建演示台账不重复扣 DEMO-ZC-01 真实余量
        let br_id = Uuid::new_v4();
        sqlx::query("INSERT INTO borrowing_orders (id, borrow_no, direction, partner_id, partner_name, borrow_date, due_return_date, status, operator_name, remark) VALUES ($1,'KHJC-DEMO-0001','CUSTOMER_OUT',$2,$3,$4,$5,'OPEN','胡佳纬','演示：医院临床试用借出 1 台（逾期预警示例）')")
            .bind(br_id).bind(cid).bind(&cname).bind(today - Duration::days(35)).bind(today - Duration::days(5)).execute(pool).await?;
        sqlx::query("INSERT INTO borrowing_order_items (id, borrow_id, batch_id, product_id, batch_no, expiry_date, qty, returned_qty, unit_cost) VALUES ($1,$2,$3,$4,$5,$6,1,0,$7)")
            .bind(Uuid::new_v4()).bind(br_id).bind(bid).bind(pid).bind(&bno).bind(ed).bind(ucost).execute(pool).await?;
    }

    Ok(())
}
