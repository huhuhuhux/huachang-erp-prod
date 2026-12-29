use anyhow::Result;
use chrono::{Duration, Local};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::auth::AccountSet;

/// Phase 7 演示数据补厚（严格仅限 demo 账套，严禁污染 prod！）
pub async fn seed_phase7_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    if account_set != AccountSet::Demo {
        return Ok(());
    }

    let today = Local::now().date_naive();

    // 1. 文件发放/回收记录（QR-003）
    let dist_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM qms_document_distributions").fetch_one(pool).await?;
    if dist_cnt.0 == 0 {
        let doc: Option<(Uuid, String, String)> = sqlx::query_as("SELECT id, doc_no, doc_name FROM qms_documents WHERE doc_no = 'QMJY-05' LIMIT 1").fetch_optional(pool).await?;
        if let Some((doc_id, doc_no, doc_name)) = doc {
            sqlx::query(
                "INSERT INTO qms_document_distributions (id, document_id, action_type, recipient_dept, recipient_name, copy_no, qty, action_date, operator_name, remark)
                 VALUES ($1,$2,'ISSUE','采购部','李欢欢','受控-01',1,$3,'黄铖荣','采购部现行有效版本发放'),
                        ($4,$2,'ISSUE','质量部','刘爽','受控-02',1,$5,'黄铖荣','质量部留存受控副本')",
            )
            .bind(Uuid::new_v4()).bind(doc_id).bind(today - Duration::days(60))
            .bind(Uuid::new_v4()).bind(today - Duration::days(58))
            .execute(pool).await?;

            // 文件编制更改申请示例（QR-004）
            sqlx::query(
                "INSERT INTO qms_document_change_requests (id, request_no, document_id, doc_no, doc_name, change_type, old_version, new_version, reason, change_content, status, applicant_name)
                 VALUES ($1,'WJBG-DEMO-0001',$2,$3,$4,'REVISE','A/1','A/2','配合冷链验收字段升级','补充到货温度、启运时间、温控方式核查步骤','DRAFT','刘爽')",
            )
            .bind(Uuid::new_v4()).bind(doc_id).bind(&doc_no).bind(&doc_name)
            .execute(pool).await?;
        }
    }

    // 2. 培训计划 (QR-025) & 培训申请 (QR-027)
    let plan_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM training_records WHERE record_type <> 'RECORD'").fetch_one(pool).await?;
    if plan_cnt.0 == 0 {
        sqlx::query(
            "INSERT INTO training_records (id, plan_no, title, train_date, trainer, attendees, hours, exam_result, record_type, plan_year, department_name, location, content, status)
             VALUES ($1,'PXJH-DEMO-2026','2026 年度医疗器械经营 GSP 法规与冷链专项培训计划',$2,'黄铖荣','全体员工',8.0,'待实施','PLAN',2026,'质量部','公司大会议室','覆盖效期管理、首营准入、冷链应急演练与不良事件上报','PLANNED'),
                    ($3,'PXSQ-DEMO-0001','UDI 唯一标识扫码追溯专项内训申请',$4,'胡佳纬','仓库与销售部',2.0,'待审核','REQUEST',2026,'销售部','2号会议室','学习 UDI/批号全链路正反向追溯实操','PENDING')",
        )
        .bind(Uuid::new_v4()).bind(today + Duration::days(30))
        .bind(Uuid::new_v4()).bind(today + Duration::days(10))
        .execute(pool).await?;
    }

    // 3. 设备校准计划/记录 (QR-022) & 维护保养记录 (QR-023)
    let cal_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM equipment_calibrations").fetch_one(pool).await?;
    if cal_cnt.0 == 0 {
        let eqs: Vec<(Uuid, String)> = sqlx::query_as("SELECT id, eq_no FROM equipment ORDER BY eq_no LIMIT 2").fetch_all(pool).await?;
        for (eq_id, eq_no) in eqs {
            sqlx::query(
                "INSERT INTO equipment_calibrations (id, equipment_id, plan_date, actual_date, cal_org, cert_no, result, next_due_date, operator_name, remark)
                 VALUES ($1,$2,$3,$3,'深圳市计量质量检测研究院',$4,'PASS',$5,'黄铖荣','年度周期校准合格')",
            )
            .bind(Uuid::new_v4()).bind(eq_id).bind(today - Duration::days(90))
            .bind(format!("SZCAL-2026-{}", eq_no)).bind(today + Duration::days(275))
            .execute(pool).await?;

            sqlx::query(
                "INSERT INTO equipment_maintenances (id, equipment_id, maintain_date, maintain_type, content, result, operator_name, remark)
                 VALUES ($1,$2,$3,'ROUTINE','清洁探头/密封圈检查/电源及报警声光自检','正常','李春玉','例行月度保养')",
            )
            .bind(Uuid::new_v4()).bind(eq_id).bind(today - Duration::days(20))
            .execute(pool).await?;
        }
    }

    // 4. 内审策划 (QR-030) & 计划 (QR-032)
    let aud_plan_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM internal_audits WHERE audit_stage <> 'RECORD'").fetch_one(pool).await?;
    if aud_plan_cnt.0 == 0 {
        sqlx::query(
            "INSERT INTO internal_audits (id, audit_no, audit_date, scope, findings, capa_status, auditor_name, audit_stage, audit_year, dept_scope, clause_ref, capa_plan)
             VALUES ($1,'NSCH-DEMO-2026',$2,'2026 年度全公司医疗器械 GSP 体系内审策划','覆盖采购、验收、储存养护、销售复核与不良事件全条款','OPEN','黄铖荣','PLANNING',2026,'全公司各部门','GSP 2014 全条款','按季度开展重点抽查并闭环验证'),
                    ($3,'NSJH-DEMO-2026',$4,'上半年冷链与退换货合规专项自查计划','重点核查冷链验收记录及退货清洁消毒记录','OPEN','黄铖荣','PLAN',2026,'质量部、采购部、仓储部','第三十六条~第六十条','现场抽查 5 笔冷链验收单与退货单')",
        )
        .bind(Uuid::new_v4()).bind(today - Duration::days(45))
        .bind(Uuid::new_v4()).bind(today + Duration::days(15))
        .execute(pool).await?;
    }

    // 5. 质量事故调查 (QR-029) & 召回实施报告完善 (QR-040)
    let acc_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM quality_accidents").fetch_one(pool).await?;
    if acc_cnt.0 == 0 {
        sqlx::query(
            "INSERT INTO quality_accidents (id, accident_no, occur_date, title, description, root_cause, capa_plan, status, owner_name)
             VALUES ($1,'ZLSG-DEMO-0001',$2,'演示：夏季库房空调跳闸短暂超温预警事件','下午 14:20 东区温湿度计报警达 30.8℃，15 分钟内切换备用空调恢复至 24.5℃','电源空开老化跳闸，备用电路切换为手动','更换工业级空开并增设自动双电源切换与微信告警','CLOSED','黄铖荣')",
        )
        .bind(Uuid::new_v4()).bind(today - Duration::days(12))
        .execute(pool).await?;
    }
    let _ = sqlx::query(
        "UPDATE product_recalls SET plan_summary = COALESCE(plan_summary, '已通过电话与书面函件通知全部受影响医疗机构核查序列号并安排软件远程升级'),
         notify_count = CASE WHEN notify_count = 0 THEN 1 ELSE notify_count END,
         disposal_method = COALESCE(disposal_method, '厂家工程师现场/远程升级验证')
         WHERE recall_no = 'ZH-DEMO-0001'",
    )
    .execute(pool).await?;

    // 6. 财务预付/期初演示记录
    let prepay_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM finance_payments WHERE pay_kind <> 'SETTLE'").fetch_one(pool).await?;
    if prepay_cnt.0 == 0 {
        let sup: Option<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM suppliers WHERE code = 'GF-001' LIMIT 1").fetch_optional(pool).await?;
        let cust: Option<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM customers WHERE code = 'KH-001' LIMIT 1").fetch_optional(pool).await?;
        if let Some((sid, sname)) = sup {
            sqlx::query(
                "INSERT INTO finance_payments (id, pay_no, direction, partner_id, partner_name, ref_doc_no, amount, pay_method, pay_date, pay_kind, remark, operator_name)
                 VALUES ($1,'YF-DEMO-0001','PAYABLE',$2,$3,'QC-AP-2026',500.00,'BANK',$4,'OPENING','演示期初应付余额','李欢欢')",
            )
            .bind(Uuid::new_v4()).bind(sid).bind(sname).bind(today - Duration::days(30))
            .execute(pool).await?;
        }
        if let Some((cid, cname)) = cust {
            sqlx::query(
                "INSERT INTO finance_payments (id, pay_no, direction, partner_id, partner_name, ref_doc_no, amount, pay_method, pay_date, pay_kind, remark, operator_name)
                 VALUES ($1,'YS-DEMO-0001','RECEIVABLE',$2,$3,'QC-AR-2026',2000.00,'BANK',$4,'PREPAY','演示客户预收货款','王泽滔')",
            )
            .bind(Uuid::new_v4()).bind(cid).bind(cname).bind(today - Duration::days(10))
            .execute(pool).await?;
        }
    }

    // 7. 辅助管控演示数据（1 条单据修改申请 XGQS）
    let xg_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM doc_change_requests").fetch_one(pool).await?;
    if xg_cnt.0 == 0 {
        sqlx::query(
            "INSERT INTO doc_change_requests (id, request_no, target_doc_type, target_doc_no, field_changes_json, reason, status, applicant_name)
             VALUES ($1,'XGQS-DEMO-0001','PURCHASE_ORDER','PO-DEMO-0001',$2,'供应商调整交货日期备注','DRAFT','李欢欢')",
        )
        .bind(Uuid::new_v4())
        .bind(json!([{ "field": "expected_date", "label": "预计到货日", "before": "原计划", "after": (today + Duration::days(3)).to_string() }]))
        .execute(pool).await?;
    }

    let _ = Decimal::ZERO;
    Ok(())
}
