use anyhow::Result;
use chrono::{Duration, Local};
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::auth::AccountSet;

/// Phase 11 演示数据（严格仅限 demo 账套，严禁污染 prod！）
pub async fn seed_phase11_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    if account_set != AccountSet::Demo {
        return Ok(());
    }
    let existing: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM fin_vouchers").fetch_one(pool).await?;
    if existing.0 > 0 {
        return Ok(());
    }

    let today = Local::now().date_naive();

    // 1. 常用摘要
    for (idx, txt) in ["收到货款", "支付货款", "计提折旧", "计提本月工资", "结转本月损益", "销售确认收入"].iter().enumerate() {
        sqlx::query("INSERT INTO fin_voucher_summaries (id, text, sort_order) VALUES ($1,$2,$3) ON CONFLICT (text) DO NOTHING")
            .bind(Uuid::new_v4()).bind(*txt).bind(idx as i32).execute(pool).await?;
    }

    // 2. 示例期初余额（绝对平衡：借 银行存款 500,000 == 贷 实收资本 500,000）
    sqlx::query("UPDATE fin_accounts SET opening_balance=500000.00 WHERE code='1002'").execute(pool).await?;
    sqlx::query("UPDATE fin_accounts SET opening_balance=500000.00 WHERE code='4001'").execute(pool).await?;

    // 3. 示例已过账凭证（借 银行存款 12000 / 贷 主营业务收入 12000）
    let vid = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO fin_vouchers (id, voucher_no, period_code, voucher_type, voucher_date, total_debit, total_credit, status, maker_name, reviewer_name, poster_name, reviewed_at, posted_at)
         VALUES ($1,'PZ-202612-DEMO1','2026-12','记',$2,12000.00,12000.00,'POSTED','胡佳纬','李喆洋','李喆洋',NOW(),NOW())",
    ).bind(vid).bind(today).execute(pool).await?;
    sqlx::query(
        "INSERT INTO fin_voucher_lines (id, voucher_id, line_no, summary, account_code, debit_amount, credit_amount)
         VALUES ($1,$3,1,'演示销售收款','1002',12000.00,0.00),
                ($2,$3,2,'演示确认收入','6001',0.00,12000.00)",
    ).bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(vid).execute(pool).await?;

    // 4. 示例出纳日记账
    sqlx::query(
        "INSERT INTO fin_cashier_entries (id, entry_no, entry_date, account_code, category, summary, income_amount, expense_amount, balance_after, operator_name, linked_voucher_id)
         VALUES ($1,'CN-DEMO-001',$2,'1002','销售回款','演示医院回款',12000.00,0.00,512000.00,'胡佳纬',$3)",
    ).bind(Uuid::new_v4()).bind(today).bind(vid).execute(pool).await?;

    // 5. 示例固定资产卡片
    sqlx::query(
        "INSERT INTO fin_fixed_assets (id, asset_code, name, category, location, purchase_date, original_value, residual_rate, useful_months, accumulated_depreciation, net_value, expense_account_code)
         VALUES ($1,'FA-DEMO-001','医用冷链验证服务器','电子与冷链设备','深圳冷库', $2, 60000.00, 0.0500, 60, 0.00, 60000.00, '6602')",
    ).bind(Uuid::new_v4()).bind(today - Duration::days(30)).execute(pool).await?;

    // 6. 示例二级 BOM（若至少存在 3 个商品）
    let prods: Vec<(Uuid,)> = sqlx::query_as("SELECT id FROM products ORDER BY created_at LIMIT 3").fetch_all(pool).await?;
    if prods.len() >= 3 {
        let bom_top = Uuid::new_v4();
        let bom_sub = Uuid::new_v4();
        sqlx::query("INSERT INTO bom_headers (id, bom_code, product_id, version, base_qty, remark) VALUES ($1,'BOM-DEMO-TOP',$2,'V1.0',1,'演示一级成品套装BOM')")
            .bind(bom_top).bind(prods[0].0).execute(pool).await?;
        sqlx::query("INSERT INTO bom_items (id, bom_id, component_product_id, qty_per_base, scrap_rate) VALUES ($1,$2,$3,2.0,0.0)")
            .bind(Uuid::new_v4()).bind(bom_top).bind(prods[1].0).execute(pool).await?;

        sqlx::query("INSERT INTO bom_headers (id, bom_code, product_id, version, base_qty, remark) VALUES ($1,'BOM-DEMO-SUB',$2,'V1.0',1,'演示二级半成品组件BOM')")
            .bind(bom_sub).bind(prods[1].0).execute(pool).await?;
        sqlx::query("INSERT INTO bom_items (id, bom_id, component_product_id, qty_per_base, scrap_rate) VALUES ($1,$2,$3,$4,0.05)")
            .bind(Uuid::new_v4()).bind(bom_sub).bind(prods[2].0).bind(Decimal::from(3)).execute(pool).await?;
    }

    Ok(())
}
