use anyhow::Result;
use chrono::{Duration, Local};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::auth::AccountSet;

pub async fn seed_sprint5_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    // 严格仅限 demo 账套，严禁污染 prod
    if account_set != AccountSet::Demo {
        return Ok(());
    }

    let existing: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM qms_documents")
        .fetch_one(pool)
        .await?;
    if existing.0 > 0 {
        return Ok(());
    }

    let today = Local::now().date_naive();
    let prod: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM products WHERE code = 'CP-001' LIMIT 1").fetch_optional(pool).await?;
    let cust: Option<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM customers WHERE code = 'KH-001' LIMIT 1").fetch_optional(pool).await?;
    let sup: Option<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM suppliers WHERE code = 'GF-001' LIMIT 1").fetch_optional(pool).await?;
    let users: Vec<(String, Uuid)> = sqlx::query_as("SELECT username, id FROM users WHERE username IN ('0012','0013','0014')").fetch_all(pool).await?;

    // 1. 体系文件 3 份（QR-001~005）
    let docs = vec![
        ("QMJY-05", "医疗器械采购管理程序", "SOP", "A/1", false),
        ("QMJY-07", "医疗器械仓储养护与效期管理程序", "SOP", "A/1", false),
        ("GSP-2014", "医疗器械经营质量管理规范（外来法规）", "LAW", "2024修订", true),
    ];
    for (no, name, cat, ver, ext) in docs {
        sqlx::query("INSERT INTO qms_documents (id, doc_no, doc_name, category, version, is_external, status, issue_date) VALUES ($1,$2,$3,$4,$5,$6,'ACTIVE',$7)")
            .bind(Uuid::new_v4()).bind(no).bind(name).bind(cat).bind(ver).bind(ext).bind(today - Duration::days(120))
            .execute(pool).await?;
    }

    // 2. 员工健康档案 2 条（QR-024）
    for (_, uid) in users.iter().take(2) {
        sqlx::query("INSERT INTO employee_health_records (id, user_id, check_date, hospital, result, next_date) VALUES ($1,$2,$3,'深圳市人民医院体检中心','QUALIFIED',$4)")
            .bind(Uuid::new_v4()).bind(*uid).bind(today - Duration::days(60)).bind(today + Duration::days(305))
            .execute(pool).await?;
    }

    // 3. 培训记录 1 条（QR-027）
    sqlx::query("INSERT INTO training_records (id, plan_no, title, train_date, trainer, attendees, hours, exam_result) VALUES ($1,'PX-DEMO-0001','医疗器械 GSP 效期管理与首营审批实操培训',$2,'黄铖荣','全体 9 名在册员工',2.0,'全员考核合格')")
        .bind(Uuid::new_v4()).bind(today - Duration::days(30)).execute(pool).await?;

    // 4. 设施设备台账 2 台（QR-021~023）
    sqlx::query(
        r#"INSERT INTO equipment (id, eq_no, name, model, location, last_cal_date, next_cal_date, status)
           VALUES ($1,'SB-001','高精度电子温湿度计','TH-200','001 合格仓东墙',$3,$4,'ACTIVE'),
                  ($2,'SB-002','医用冷藏箱 (2~8℃)','YC-395L','001 合格仓冷链角',$3,$4,'ACTIVE')"#,
    )
    .bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(today - Duration::days(90)).bind(today + Duration::days(275))
    .execute(pool).await?;

    // 5. 体系自查记录 1 条（QR-032）
    sqlx::query("INSERT INTO internal_audits (id, audit_no, audit_date, scope, findings, capa_status, auditor_name) VALUES ($1,'NS-DEMO-0001',$2,'仓储温湿度与效期管理专项内审','整体合规，建议补充冷链应急演练记录','CLOSED','黄铖荣')")
        .bind(Uuid::new_v4()).bind(today - Duration::days(15)).execute(pool).await?;

    // 6. 不良事件 / 召回示例（关联 CK-DEMO-0001 DEMO-ZC-01）/ 风险会商
    if let (Some((pid,)), Some((cid, cname))) = (prod, cust.clone()) {
        sqlx::query("INSERT INTO adverse_events (id, event_no, severity, customer_id, product_id, batch_no, description, report_status, reporter_name) VALUES ($1,'BLSJ-DEMO-0001','GENERAL',$2,$3,'DEMO-ZC-01','演示记录：偶发导联线接触提示音延迟，重启后恢复正常','REPORTED','刘爽')")
            .bind(Uuid::new_v4()).bind(cid).bind(pid).execute(pool).await?;

        sqlx::query("INSERT INTO product_recalls (id, recall_no, recall_level, product_id, batch_no, reason, affected_json, owner_name) VALUES ($1,'ZH-DEMO-0001','LEVEL_3',$2,'DEMO-ZC-01','演示召回反查：模拟厂家发起预防性软件升级召回',$3,'黄铖荣')")
            .bind(Uuid::new_v4()).bind(pid)
            .bind(json!([{ "customer_id": cid, "customer_name": cname, "outbound_no": "CK-DEMO-0001", "outbound_date": today.to_string(), "qty": 1 }]))
            .execute(pool).await?;
    }

    sqlx::query("INSERT INTO risk_consultations (id, consult_no, attendees, topic, assessment, decision, owner_name) VALUES ($1,'FXHS-DEMO-0001','李喆洋、黄铖荣、刘爽、冯晓风','近效期器械风险管控与空调备用方案','3 批过期库存需立即隔离销毁，3 批近效期需 FEFO 优先出库','启用系统过期出库硬拦截，完成备用空调巡检','黄铖荣')")
        .bind(Uuid::new_v4()).execute(pool).await?;

    // 7. 往来收付款与发票演示数据（2 笔收付 + 2 张发票）
    if let (Some((sid, sname)), Some((cid, cname))) = (sup, cust) {
        sqlx::query(
            r#"INSERT INTO finance_payments (id, pay_no, direction, partner_id, partner_name, ref_doc_no, amount, pay_method, pay_date, operator_name)
               VALUES ($1,'FK-DEMO-0001','PAYABLE',$3,$4,'PO-DEMO-0001',1000.00,'BANK',$5,'李欢欢'),
                      ($2,'SK-DEMO-0001','RECEIVABLE',$6,$7,'CK-DEMO-0001',10000.00,'BANK',$5,'王泽滔')"#,
        )
        .bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(sid).bind(&sname).bind(today)
        .bind(cid).bind(&cname).execute(pool).await?;

        sqlx::query(
            r#"INSERT INTO finance_invoices (id, invoice_no, direction, partner_id, partner_name, amount_taxed, tax_rate, invoice_date)
               VALUES ($1,'INV-PUR-DEMO-01','PURCHASE',$3,$4,1800.00,13.00,$5),
                      ($2,'INV-SAL-DEMO-01','SALES',$6,$7,18500.00,13.00,$5)"#,
        )
        .bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(sid).bind(&sname).bind(today)
        .bind(cid).bind(&cname).execute(pool).await?;
    }

    // Touch Decimal import cleanly
    let _ = Decimal::ZERO;
    Ok(())
}
