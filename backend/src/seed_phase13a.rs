use anyhow::Result;
use chrono::{Duration, Local};
use sqlx::PgPool;

use crate::domain::auth::AccountSet;

/// Sub-Phase 13A 演示数据字段丰富化（严格仅限 demo 账套，严禁污染 prod！）
pub async fn seed_phase13a_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    if account_set != AccountSet::Demo {
        return Ok(());
    }
    let today = Local::now().date_naive();

    // 1. 丰富演示器械扩展字段（仅当 pinyin_code 为空时幂等补全）
    sqlx::query(
        r#"UPDATE products
           SET pinyin_code = COALESCE(pinyin_code, UPPER(LEFT(code, 6))),
               generic_name = COALESCE(generic_name, name),
               model = COALESCE(model, 'HC-PRO-2026'),
               pack_spec = COALESCE(pack_spec, '10' || unit || '/箱'),
               pack_unit = COALESCE(pack_unit, '箱'),
               pack_rate = CASE WHEN pack_rate = 1 THEN 10 ELSE pack_rate END,
               registrant_name = COALESCE(registrant_name, '深圳示范医疗器械有限公司'),
               mfg_license_no = COALESCE(mfg_license_no, '粤食药监械生产许20240088号'),
               mfg_license_expiry = COALESCE(mfg_license_expiry, $1),
               manage_class = CASE WHEN is_implantable THEN 'III' ELSE 'II' END,
               device_type = CASE WHEN is_implantable THEN '植入器械' WHEN is_cold_chain THEN '体外诊断' ELSE '普通器械' END,
               quality_standard = COALESCE(quality_standard, 'YZB/国 2025-0018'),
               business_scope = COALESCE(business_scope, '06/14/22 类医疗器械经营范围'),
               inner_pack_material = COALESCE(inner_pack_material, '医用透析纸/铝箔袋'),
               intended_use = COALESCE(intended_use, '用于临床诊断、监测与常规医疗操作配合使用'),
               default_zone_name = COALESCE(default_zone_name, '合格品区'),
               default_bin_code = COALESCE(default_bin_code, CASE WHEN is_cold_chain THEN 'B-01-01' ELSE 'A-01-01' END),
               reject_days = CASE WHEN reject_days = 0 THEN 90 ELSE reject_days END,
               maintain_cycle_days = CASE WHEN is_key_maintenance THEN 30 ELSE 90 END,
               maintain_warn_days = 15,
               udi_rule_code = COALESCE(udi_rule_code, 'GS1-AI'),
               pack_level = COALESCE(pack_level, 'BASE'),
               shelf_life_months = COALESCE(shelf_life_months, 36),
               default_tax_rate = 13.00,
               purchase_price = COALESCE(purchase_price, 68.00),
               sale_price = COALESCE(sale_price, 128.00),
               retail_price = CASE WHEN retail_price = 0 THEN 168.00 ELSE retail_price END
           WHERE pinyin_code IS NULL"#,
    )
    .bind(today + Duration::days(720))
    .execute(pool)
    .await?;

    // 2. 丰富演示供应商扩展字段
    sqlx::query(
        r#"UPDATE suppliers
           SET pinyin_code = COALESCE(pinyin_code, UPPER(LEFT(code, 6))),
               category_name = COALESCE(category_name, '核心战略供方'),
               company_type = COALESCE(company_type, '生产企业'),
               legal_rep = COALESCE(legal_rep, '张建国'),
               qa_director = COALESCE(qa_director, '陈静'),
               warehouse_address = COALESCE(warehouse_address, COALESCE(address, '深圳市南山区高新园仓')),
               fax = COALESCE(fax, '0755-88886600'),
               postal_code = COALESCE(postal_code, '518000'),
               credit_code_expiry = COALESCE(credit_code_expiry, $1),
               gsp_cert_no = COALESCE(gsp_cert_no, 'GSP-SUP-2025-018'),
               gsp_cert_expiry = COALESCE(gsp_cert_expiry, $1),
               quality_agreement_expiry = COALESCE(quality_agreement_expiry, $2),
               has_seal_sample = TRUE,
               has_bank_permit = TRUE,
               bank_account_name = COALESCE(bank_account_name, name),
               sales_rep_phone = COALESCE(sales_rep_phone, contact_phone),
               pay_method = COALESCE(pay_method, 'BANK')
           WHERE pinyin_code IS NULL"#,
    )
    .bind(today + Duration::days(540))
    .bind(today + Duration::days(365))
    .execute(pool)
    .await?;

    // 3. 丰富演示客户扩展字段
    sqlx::query(
        r#"UPDATE customers
           SET pinyin_code = COALESCE(pinyin_code, UPPER(LEFT(code, 6))),
               category_name = COALESCE(category_name, '重点三甲客户'),
               legal_rep = COALESCE(legal_rep, '王明远'),
               qa_director = COALESCE(qa_director, '林芳'),
               warehouse_address = COALESCE(warehouse_address, COALESCE(shipping_address, address)),
               fax = COALESCE(fax, '0755-86665500'),
               postal_code = COALESCE(postal_code, '518001'),
               credit_code_expiry = COALESCE(credit_code_expiry, $1),
               medical_inst_license_no = COALESCE(medical_inst_license_no, 'PDY-SZ-2025-001'),
               medical_inst_license_expiry = COALESCE(medical_inst_license_expiry, $1),
               buyer_name = COALESCE(buyer_name, contact_name),
               buyer_phone = COALESCE(buyer_phone, contact_phone),
               buyer_auth_expiry = COALESCE(buyer_auth_expiry, $2),
               picker_name = COALESCE(picker_name, contact_name),
               picker_phone = COALESCE(picker_phone, contact_phone),
               picker_auth_expiry = COALESCE(picker_auth_expiry, $2),
               region_name = COALESCE(region_name, '广东深圳'),
               pay_method = COALESCE(pay_method, 'BANK')
           WHERE pinyin_code IS NULL"#,
    )
    .bind(today + Duration::days(540))
    .bind(today + Duration::days(365))
    .execute(pool)
    .await?;

    // 4. 丰富演示承运商与生产厂家扩展字段
    sqlx::query(
        r#"UPDATE carriers
           SET insurance_rate = CASE WHEN insurance_rate = 0 THEN 0.0020 ELSE insurance_rate END,
               deductible_amount = CASE WHEN deductible_amount = 0 THEN 500.00 ELSE deductible_amount END,
               fax = COALESCE(fax, '0755-82221100'),
               email = COALESCE(email, 'service@cold-carrier.example'),
               reg_address = COALESCE(reg_address, '深圳市宝安区机场物流园 A 区'),
               tax_rate = 9.00,
               contract_info = COALESCE(contract_info, '年度冷链委托运输协议 CY-2026-001'),
               auth_expiry = COALESCE(auth_expiry, $1)
           WHERE reg_address IS NULL"#,
    )
    .bind(today + Duration::days(365))
    .execute(pool)
    .await?;

    sqlx::query(
        r#"UPDATE manufacturers
           SET credit_code = COALESCE(credit_code, '91440300MA5MFG001X'),
               legal_rep = COALESCE(legal_rep, '李伟'),
               filing_no = COALESCE(filing_no, '粤深械备20240012号'),
               business_scope = COALESCE(business_scope, 'I/II/III 类医疗器械研发与生产'),
               fax = COALESCE(fax, '0755-83332200'),
               email = COALESCE(email, 'qa@mfg.example')
           WHERE credit_code IS NULL"#,
    )
    .execute(pool)
    .await?;

    Ok(())
}
