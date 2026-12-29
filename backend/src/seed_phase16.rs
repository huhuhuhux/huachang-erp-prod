use anyhow::Result;
use chrono::{Duration, Local};
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::auth::AccountSet;

/// Phase 16 演示数据（严格仅限 demo 账套，严禁污染 prod！）
pub async fn seed_phase16_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    if account_set != AccountSet::Demo {
        return Ok(());
    }
    let existing: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM gsp_device_acceptances").fetch_one(pool).await?;
    if existing.0 > 0 {
        return Ok(());
    }

    let today = Local::now().date_naive();
    let user: Option<(Uuid, String)> = sqlx::query_as("SELECT id, real_name FROM users WHERE username='0012' LIMIT 1").fetch_optional(pool).await?;
    let wh: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM warehouses ORDER BY created_at LIMIT 1").fetch_optional(pool).await?;
    let prod: Option<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM products WHERE code='CP-002' LIMIT 1").fetch_optional(pool).await?;
    let cust: Option<(Uuid, String)> = sqlx::query_as("SELECT id, name FROM customers WHERE code='KH-001' LIMIT 1").fetch_optional(pool).await?;

    if let Some((uid, rname)) = user {
        sqlx::query(
            r#"INSERT INTO gsp_employee_files (id, user_id, education, major, post_cert_no, training_status, health_conclusion, on_duty_status)
               VALUES ($1,$2,'本科','药学与质量管理','ZG-2026-0012','QUALIFIED','QUALIFIED','ON_DUTY')
               ON CONFLICT (user_id) DO NOTHING"#,
        ).bind(Uuid::new_v4()).bind(uid).execute(pool).await?;

        sqlx::query(
            r#"INSERT INTO gsp_training_signins (id, plan_no, user_id, employee_name, signin_time, exam_score, exam_result)
               VALUES ($1,'PX-2026-001',$2,$3,'09:00',96.0,'PASS')"#,
        ).bind(Uuid::new_v4()).bind(uid).bind(&rname).execute(pool).await?;
    }

    sqlx::query(
        r#"INSERT INTO gsp_device_acceptances (id, accept_no, device_name, model, manufacturer, serial_no, arrival_date, install_result, conclusion, acceptor_name)
           VALUES ($1,'SBYS-DEMO-001','医用冷库温湿度监控主机','RC-4HC','江苏精创','JC2026001',$2,'通电自检与探头精度验证合格','QUALIFIED','黄铖荣')"#,
    ).bind(Uuid::new_v4()).bind(today - Duration::days(20)).execute(pool).await?;

    sqlx::query(
        r#"INSERT INTO gsp_gauge_records (id, gauge_no, gauge_name, is_mandatory, measure_range, accuracy_grade, cal_cycle_months, last_cal_date, next_cal_date, internal_error, conclusion, custodian_name)
           VALUES ($1,'JLQJ-DEMO-001','冷链记录仪探头#1',TRUE,'-30~60℃','±0.3℃',12,$2,$3,'+0.1℃','PASS','冯晓风')"#,
    ).bind(Uuid::new_v4()).bind(today - Duration::days(60)).bind(today + Duration::days(305)).execute(pool).await?;

    sqlx::query(
        r#"INSERT INTO gsp_warehouse_facility_configs (id, warehouse_id, facility_name, model, qty, location, run_status)
           VALUES ($1,$2,'货架与防鼠挡板套装','HJ-200',12,'合格品区A-D排','NORMAL')"#,
    ).bind(Uuid::new_v4()).bind(wh.map(|w| w.0)).execute(pool).await?;

    sqlx::query(
        r#"INSERT INTO gsp_doc_borrow_logs (id, borrow_no, doc_no, doc_name, borrower_name, borrow_dept, borrow_date, due_date, status)
           VALUES ($1,'WJJY-DEMO-001','QMJY-07','库存效期与养护管理制度','李春玉','质量部',$2,$3,'BORROWED')"#,
    ).bind(Uuid::new_v4()).bind(today).bind(today + Duration::days(7)).execute(pool).await?;

    let fid = Uuid::new_v4();
    sqlx::query("INSERT INTO enterprise_doc_folders (id, folder_code, folder_name, sort_order, remark) VALUES ($1,'DIR-QMS','质量体系受控文件柜',1,'演示根目录') ON CONFLICT (folder_code) DO NOTHING")
        .bind(fid).execute(pool).await?;
    sqlx::query("INSERT INTO enterprise_doc_files (id, folder_id, file_title, security_level, version, uploader_name, tags) VALUES ($1,$2,'2026年度GSP管理评审报告','INTERNAL','A/0','黄铖荣','GSP,评审')")
        .bind(Uuid::new_v4()).bind(fid).execute(pool).await?;

    if let Some((pid, pname)) = prod {
        sqlx::query(
            r#"INSERT INTO batch_inspection_reports (id, report_no, product_id, batch_no, inspect_org, inspect_date, conclusion, summary, operator_name)
               VALUES ($1,'JYBG-DEMO-001',$2,'DEMO-ZC-01','厂家质检中心',$3,'QUALIFIED','外观、无菌、理化指标全部符合标准','李春玉')"#,
        ).bind(Uuid::new_v4()).bind(pid).bind(today - Duration::days(15)).execute(pool).await?;

        sqlx::query(
            r#"INSERT INTO gsp_device_quality_archives (id, archive_no, product_id, reg_cert_no, manufacturer, quality_standard, storage_cond, risk_summary, maintainer_name)
               VALUES ($1,'ZLDA-DEMO-001',$2,'国械注准20250001','示范生产企业','YZB/国标','常温避光','近1年无不良事件','刘爽')"#,
        ).bind(Uuid::new_v4()).bind(pid).execute(pool).await?;

        sqlx::query(
            r#"INSERT INTO gsp_quality_deal_notices (id, notice_no, product_name, batch_no, qty, issue_desc, deal_measure, owner_name, status)
               VALUES ($1,'CLTZ-DEMO-001',$2,'DEMO-ZC-01',2,'外箱轻微受潮','移入待验区复检包装','刘爽','OPEN')"#,
        ).bind(Uuid::new_v4()).bind(&pname).execute(pool).await?;
    }

    sqlx::query(
        r#"INSERT INTO gsp_voucher_handovers (id, handover_no, handover_date, voucher_type, voucher_count, from_user, to_user, remark)
           VALUES ($1,'PZJJ-DEMO-001',$2,'验收单与随货同行单',15,'李春玉','陈淑娟','月度档案归档移交')"#,
    ).bind(Uuid::new_v4()).bind(today).execute(pool).await?;

    sqlx::query(
        r#"INSERT INTO gsp_customer_satisfactions (id, survey_no, customer_id, customer_name, survey_date, quality_score, delivery_score, service_score, total_score, suggestion, operator_name)
           VALUES ($1,'MYD-DEMO-001',$2,$3,$4,98,95,96,96.33,'冷链时效准时，服务响应快','王泽滔')"#,
    ).bind(Uuid::new_v4()).bind(cust.as_ref().map(|c| c.0)).bind(cust.as_ref().map(|c| c.1.as_str()).unwrap_or("示范医院")).bind(today).execute(pool).await?;

    sqlx::query(
        r#"INSERT INTO gsp_quality_service_feedbacks (id, feedback_no, customer_name, product_name, feedback_type, content, status, operator_name)
           VALUES ($1,'ZLFK-DEMO-001','示范医院','医用耗材','SERVICE','建议增加电子随货同行单二维码','OPEN','王泽滔')"#,
    ).bind(Uuid::new_v4()).execute(pool).await?;

    sqlx::query(
        r#"INSERT INTO gsp_capa_orders (id, capa_no, source_type, nonconformity, root_cause, correct_action, prevent_action, owner_name, due_date, status)
           VALUES ($1,'CAPA-DEMO-001','内审自查','个别记录填写未双签','交接班匆忙','已完成补签核对','新增系统双签校验提示','黄铖荣',$2,'OPEN')"#,
    ).bind(Uuid::new_v4()).bind(today + Duration::days(14)).execute(pool).await?;

    sqlx::query(
        r#"INSERT INTO gsp_policy_checks (id, check_no, check_type, check_year, target_item, target_value, actual_value, result, checker_name)
           VALUES ($1,'FZJC-DEMO-001','POLICY_CHECK',2026,'顾客满意度达标率','>=95%','96.33%','PASS','黄铖荣')"#,
    ).bind(Uuid::new_v4()).execute(pool).await?;

    sqlx::query(
        r#"INSERT INTO gsp_info_trans_feedbacks (id, trans_no, from_dept, to_dept, subject, content, status)
           VALUES ($1,'XXCD-DEMO-001','质量部','采购部','新版GSP培训通知','请本周五前组织全员参加培训并签到','SENT')"#,
    ).bind(Uuid::new_v4()).execute(pool).await?;

    sqlx::query(
        r#"INSERT INTO gsp_special_records (id, record_no, record_type, item_name, batch_no, qty, conclusion, operator_name)
           VALUES ($1,'ZXJL-DEMO-001','CLARITY','生理盐水冲洗液澄清度抽检','DEMO-ZC-01',3,'澄清合格','李春玉')"#,
    ).bind(Uuid::new_v4()).execute(pool).await?;

    Ok(())
}
