use anyhow::Result;
use chrono::{Duration, Local};
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::auth::AccountSet;

/// Phase 14 演示数据：多门店连锁配送 + 委托/受托代销（严格仅限 demo 账套，严禁污染 prod！）
pub async fn seed_phase14_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    if account_set != AccountSet::Demo {
        return Ok(());
    }
    let existing: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM retail_stores").fetch_one(pool).await?;
    if existing.0 > 0 {
        return Ok(());
    }

    let today = Local::now().date_naive();
    let wh: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM warehouses ORDER BY created_at LIMIT 1").fetch_optional(pool).await?;
    let wh_id = wh.map(|r| r.0);

    let prod: Option<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM products WHERE code='CP-002' LIMIT 1").fetch_optional(pool).await?;
    let sup: Option<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM suppliers WHERE code='GF-001' LIMIT 1").fetch_optional(pool).await?;
    let cust: Option<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM customers WHERE code='KH-001' LIMIT 1").fetch_optional(pool).await?;

    // 1. 两家演示门店
    let s1 = Uuid::new_v4();
    let s2 = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO retail_stores
            (id, store_code, store_name, store_type, region_name, address, manager_name, phone, warehouse_id, price_tier, credit_limit, remark)
           VALUES
            ($1,'MD-SZ-001','华畅福田旗舰店','DIRECT','广东省-深圳市','深圳市福田区中心一路18号','王店长','13800138101',$3,'RETAIL',100000.00,'直营旗舰演示门店'),
            ($2,'MD-SZ-002','华畅南山健康生活馆','FRANCHISE','广东省-深圳市','深圳市南山区科苑路66号','李店长','13800138102',$3,'MEMBER',60000.00,'加盟示范演示门店')"#,
    )
    .bind(s1).bind(s2).bind(wh_id)
    .execute(pool).await?;

    if let Some((pid, _pname)) = prod {
        // 门店执行价
        sqlx::query(
            r#"INSERT INTO store_prices (id, store_id, product_id, retail_price, member_price, min_price)
               VALUES ($1,$3,$5,48.00,42.00,35.00), ($2,$4,$5,46.00,40.00,35.00)
               ON CONFLICT (store_id, product_id) DO NOTHING"#,
        )
        .bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(s1).bind(s2).bind(pid)
        .execute(pool).await?;

        // 门店演示库存
        sqlx::query(
            r#"INSERT INTO store_inventory (id, store_id, product_id, batch_no, expiry_date, qty_on_hand, unit_cost)
               VALUES ($1,$2,$3,'MD-DEMO-01',$4,20,25.00)
               ON CONFLICT (store_id, product_id, batch_no) DO NOTHING"#,
        )
        .bind(Uuid::new_v4()).bind(s1).bind(pid).bind(today + Duration::days(360))
        .execute(pool).await?;

        // 门店演示请货单
        let req_id = Uuid::new_v4();
        sqlx::query(
            r#"INSERT INTO store_requisitions (id, req_no, store_id, req_date, expected_date, status, total_qty, total_amount, applicant_name, remark)
               VALUES ($1,'LSQH-DEMO-001',$2,$3,$4,'DRAFT',10,480.00,'王店长','周末活动补货演示单')"#,
        )
        .bind(req_id).bind(s1).bind(today).bind(today + Duration::days(3))
        .execute(pool).await?;
        sqlx::query(
            r#"INSERT INTO store_requisition_items (id, req_id, product_id, req_qty, approved_qty, unit_price, line_amount)
               VALUES ($1,$2,$3,10,10,48.00,480.00)"#,
        )
        .bind(Uuid::new_v4()).bind(req_id).bind(pid)
        .execute(pool).await?;

        // 门店演示缴款单
        sqlx::query(
            r#"INSERT INTO store_remittances
                (id, remit_no, store_id, remit_date, pay_method, amount, fee_amount, net_amount, adjusted_amount, final_amount, bank_ref_no, reconcile_status, operator_name, remark)
               VALUES ($1,'MDJK-DEMO-001',$2,$3,'BANK',5000.00,5.00,4995.00,0.00,4995.00,'BK-202612-001','MATCHED','王店长','本周营业额汇缴')"#,
        )
        .bind(Uuid::new_v4()).bind(s1).bind(today)
        .execute(pool).await?;

        // 受托代销演示库存 & 单据
        if let Some((sup_id, sup_name)) = sup {
            sqlx::query(
                r#"INSERT INTO consignment_stocks
                    (id, consign_type, partner_id, partner_name, product_id, batch_no, expiry_date, qty_on_hand, settled_qty, unit_price, tax_rate)
                   VALUES ($1,'ENTRUSTED_IN',$2,$3,$4,'ST-DEMO-01',$5,30,0,22.00,13.00)
                   ON CONFLICT (consign_type, partner_id, product_id, batch_no) DO NOTHING"#,
            )
            .bind(Uuid::new_v4()).bind(sup_id).bind(&sup_name).bind(pid).bind(today + Duration::days(400))
            .execute(pool).await?;

            let st_doc = Uuid::new_v4();
            sqlx::query(
                r#"INSERT INTO consignment_docs
                    (id, doc_no, doc_type, consign_type, partner_id, partner_name, warehouse_id, doc_date, total_qty, total_amount, status, operator_name, remark)
                   VALUES ($1,'STSH-DEMO-001','STSH','ENTRUSTED_IN',$2,$3,$4,$5,30,660.00,'POSTED','系统管理员','演示受托代销收货单')"#,
            )
            .bind(st_doc).bind(sup_id).bind(&sup_name).bind(wh_id).bind(today)
            .execute(pool).await?;
            sqlx::query(
                r#"INSERT INTO consignment_doc_items
                    (id, doc_id, product_id, batch_no, expiry_date, qty, unit_price, tax_rate, line_amount)
                   VALUES ($1,$2,$3,'ST-DEMO-01',$4,$5,22.00,13.00,660.00)"#,
            )
            .bind(Uuid::new_v4()).bind(st_doc).bind(pid).bind(today + Duration::days(400)).bind(Decimal::from(30))
            .execute(pool).await?;
        }

        // 委托代销演示库存 & 单据
        if let Some((cust_id, cust_name)) = cust {
            sqlx::query(
                r#"INSERT INTO consignment_stocks
                    (id, consign_type, partner_id, partner_name, product_id, batch_no, expiry_date, qty_on_hand, settled_qty, unit_price, tax_rate)
                   VALUES ($1,'CONSIGNED_OUT',$2,$3,$4,'WT-DEMO-01',$5,15,0,42.00,13.00)
                   ON CONFLICT (consign_type, partner_id, product_id, batch_no) DO NOTHING"#,
            )
            .bind(Uuid::new_v4()).bind(cust_id).bind(&cust_name).bind(pid).bind(today + Duration::days(380))
            .execute(pool).await?;

            let wt_doc = Uuid::new_v4();
            sqlx::query(
                r#"INSERT INTO consignment_docs
                    (id, doc_no, doc_type, consign_type, partner_id, partner_name, warehouse_id, doc_date, total_qty, total_amount, status, operator_name, remark)
                   VALUES ($1,'WTFH-DEMO-001','WTFH','CONSIGNED_OUT',$2,$3,$4,$5,15,630.00,'POSTED','系统管理员','演示委托代销发货单')"#,
            )
            .bind(wt_doc).bind(cust_id).bind(&cust_name).bind(wh_id).bind(today)
            .execute(pool).await?;
            sqlx::query(
                r#"INSERT INTO consignment_doc_items
                    (id, doc_id, product_id, batch_no, expiry_date, qty, unit_price, tax_rate, line_amount)
                   VALUES ($1,$2,$3,'WT-DEMO-01',$4,$5,42.00,13.00,630.00)"#,
            )
            .bind(Uuid::new_v4()).bind(wt_doc).bind(pid).bind(today + Duration::days(380)).bind(Decimal::from(15))
            .execute(pool).await?;
        }
    }

    Ok(())
}
