use anyhow::Result;
use chrono::Local;
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::auth::AccountSet;

pub async fn seed_sprint4_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    // 严格仅限 demo 账套，严禁污染 prod
    if account_set != AccountSet::Demo {
        return Ok(());
    }

    let existing: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sales_orders")
        .fetch_one(pool)
        .await?;
    if existing.0 > 0 {
        return Ok(());
    }

    let today = Local::now().date_naive();
    let cust: Option<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM customers WHERE code = 'KH-001' LIMIT 1")
        .fetch_optional(pool).await?;
    let carrier: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM carriers WHERE code = 'CY-002' LIMIT 1")
        .fetch_optional(pool).await?;
    let sales: Option<(Uuid, String)> = sqlx::query_as("SELECT id, real_name FROM users WHERE username = '0018' LIMIT 1")
        .fetch_optional(pool).await?;
    let reviewer: Option<(Uuid, String)> = sqlx::query_as("SELECT id, real_name FROM users WHERE username = '0014' LIMIT 1")
        .fetch_optional(pool).await?;
    let batch_zc: Option<(Uuid, Uuid, Decimal, chrono::NaiveDate)> = sqlx::query_as(
        "SELECT id, product_id, unit_cost, expiry_date FROM inventory_batches WHERE batch_no = 'DEMO-ZC-01' LIMIT 1",
    )
    .fetch_optional(pool).await?;

    let (Some((cid, _cname)), Some((sales_id, sales_name)), Some((rev_id, rev_name)), Some((bid, pid, ucost, exp_date))) =
        (cust, sales, reviewer, batch_zc) else {
        return Ok(());
    };

    // 1. 已批准并已出库的销售订单（只扣减 1 件 DEMO-ZC-01，保留 11 件供现场继续演示！）
    let so_id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO sales_orders (id, so_no, customer_id, order_date, total_amount, status, sales_rep_id, sales_rep_name, remark)
           VALUES ($1,'XS-DEMO-0001',$2,$3,18500.00,'SHIPPED',$4,$5,'演示销售订单（已出库复核并生成随货同行单）')"#,
    )
    .bind(so_id).bind(cid).bind(today).bind(sales_id).bind(&sales_name)
    .execute(pool).await?;

    let so_item_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO sales_order_items (id, so_id, product_id, qty, shipped_qty, unit_price, line_amount) VALUES ($1,$2,$3,1,1,18500.00,18500.00)",
    )
    .bind(so_item_id).bind(so_id).bind(pid)
    .execute(pool).await?;

    // 2. 销售出库单（QR-009）
    let ob_id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO sales_outbounds (id, outbound_no, so_id, so_no, customer_id, outbound_date, total_amount, status, review_status, has_near_expiry, operator_id, operator_name, remark)
           VALUES ($1,'CK-DEMO-0001',$2,'XS-DEMO-0001',$3,$4,18500.00,'REVIEWED','PASS',FALSE,$5,$6,'演示出库单（可一键打印随货同行单 QR-006）')"#,
    )
    .bind(ob_id).bind(so_id).bind(cid).bind(today).bind(sales_id).bind(&sales_name)
    .execute(pool).await?;

    sqlx::query(
        r#"INSERT INTO sales_outbound_items (id, outbound_id, so_item_id, batch_id, product_id, batch_no, expiry_date, qty, unit_price, unit_cost, line_amount, is_near_expiry)
           VALUES ($1,$2,$3,$4,$5,'DEMO-ZC-01',$6,1,18500.00,$7,18500.00,FALSE)"#,
    )
    .bind(Uuid::new_v4()).bind(ob_id).bind(so_item_id).bind(bid).bind(pid).bind(exp_date).bind(ucost)
    .execute(pool).await?;

    // 3. 出库复核（QR-012）
    let rv_id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO outbound_reviews (id, review_no, outbound_id, outbound_no, review_date, result, reviewer_id, reviewer_name, same_as_maker, comment)
           VALUES ($1,'FH-DEMO-0001',$2,'CK-DEMO-0001',$3,'PASS',$4,$5,FALSE,'核对批号、效期、外包装与注册证一致，准予出库')"#,
    )
    .bind(rv_id).bind(ob_id).bind(today).bind(rev_id).bind(&rev_name)
    .execute(pool).await?;

    // 4. 随货同行单（QR-006）
    let dn_id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO delivery_notes (id, note_no, outbound_id, outbound_no, review_id, customer_id, ship_date, shipping_address, contact_name, contact_phone, company_name, maker_name, reviewer_name)
           VALUES ($1,'TX-DEMO-0001',$2,'CK-DEMO-0001',$3,$4,$5,'深圳市演示人民医院设备科库房','医工科李主任','0755-22221111','深圳市华畅医疗创新有限公司',$6,$7)"#,
    )
    .bind(dn_id).bind(ob_id).bind(rv_id).bind(cid).bind(today).bind(&sales_name).bind(&rev_name)
    .execute(pool).await?;

    // 5. 运输承运单
    if let Some((car_id,)) = carrier {
        sqlx::query(
            r#"INSERT INTO shipments (id, shipment_no, delivery_note_id, delivery_note_no, carrier_id, tracking_no, transport_mode, shipped_at, status, signer_name, signed_at)
               VALUES ($1,'YS-DEMO-0001',$2,'TX-DEMO-0001',$3,'DB1234567890','NORMAL',NOW() - INTERVAL '1 day','SIGNED','医工科李主任',NOW())"#,
        )
        .bind(Uuid::new_v4()).bind(dn_id).bind(car_id)
        .execute(pool).await?;
    }

    // 6. 售后记录（QR-018） & 客户投诉（QR-016）
    sqlx::query(
        r#"INSERT INTO after_sales_records (id, service_no, customer_id, product_id, outbound_id, batch_no, service_type, description, action_taken, result, status, handler_name)
           VALUES ($1,'SHFW-DEMO-0001',$2,$3,$4,'DEMO-ZC-01','INSTALL','多参数监护仪装机与科室护士培训','现场完成开机自检与报警阈值教学','运行正常，客户满意','CLOSED',$5)"#,
    )
    .bind(Uuid::new_v4()).bind(cid).bind(pid).bind(ob_id).bind(&sales_name)
    .execute(pool).await?;

    sqlx::query(
        r#"INSERT INTO customer_complaints (id, complaint_no, customer_id, product_id, batch_no, severity, content, corrective_plan, need_qa, status, handler_name)
           VALUES ($1,'TS-DEMO-0001',$2,$3,'DEMO-JXQ-01','MEDIUM','客户反馈外箱封口轻微压痕（未影响内包装无菌）','已拍照记录并通知物流部加强装箱缓冲',FALSE,'OPEN',$4)"#,
    )
    .bind(Uuid::new_v4()).bind(cid).bind(pid).bind(&sales_name)
    .execute(pool).await?;

    Ok(())
}
