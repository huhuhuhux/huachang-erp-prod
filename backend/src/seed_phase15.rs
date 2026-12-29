use anyhow::Result;
use chrono::{Duration, Local};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::auth::AccountSet;

/// Phase 15 演示数据（严格仅限 demo 账套，严禁污染 prod！）
pub async fn seed_phase15_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    if account_set != AccountSet::Demo {
        return Ok(());
    }
    let existing: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM hr_employee_profiles").fetch_one(pool).await?;
    if existing.0 > 0 {
        return Ok(());
    }

    let today = Local::now().date_naive();
    let users: Vec<(Uuid, String, String)> = sqlx::query_as(
        "SELECT id, username, real_name FROM users WHERE username <> 'admin' ORDER BY employee_no LIMIT 5",
    ).fetch_all(pool).await?;

    for (idx, (uid, _uname, rname)) in users.iter().enumerate() {
        sqlx::query(
            r#"INSERT INTO hr_employee_profiles
                (id, user_id, native_place, ethnicity, marital_status, political_status, education, major, school,
                 job_title, contract_type, contract_start, contract_end, employment_status, remark)
               VALUES ($1,$2,'广东省深圳市','汉族','已婚','群众','本科','生物医学工程','深圳大学',
                       '医疗器械专业岗','劳动合同',$3,$4,'ACTIVE',$5)
               ON CONFLICT (user_id) DO NOTHING"#,
        )
        .bind(Uuid::new_v4()).bind(uid)
        .bind(today - Duration::days(365))
        .bind(today + Duration::days(730))
        .bind(format!("{} 演示人事完整档案", rname))
        .execute(pool).await?;

        sqlx::query(
            r#"INSERT INTO hr_employee_records (id, user_id, record_category, title, org_or_relation, role_or_result, start_date, end_date, score_or_amount, detail)
               VALUES ($1,$2,'EDUCATION','工学学士学位','深圳大学','毕业',$3,$4,NULL,'生物医学工程专业全日制本科')"#,
        )
        .bind(Uuid::new_v4()).bind(uid)
        .bind(today - Duration::days(2400)).bind(today - Duration::days(1000))
        .execute(pool).await?;

        sqlx::query(
            r#"INSERT INTO hr_attendance_logs (id, user_id, work_date, clock_in, clock_out, late_minutes, overtime_hours, attendance_status, approver_name)
               VALUES ($1,$2,$3,'08:55','18:10',0,$4,$5,'李喆洋')
               ON CONFLICT (user_id, work_date) DO NOTHING"#,
        )
        .bind(Uuid::new_v4()).bind(uid).bind(today)
        .bind(if idx == 0 { 2.0 } else { 0.0 })
        .bind(if idx == 0 { "OVERTIME" } else { "NORMAL" })
        .execute(pool).await?;
    }

    // CRM 演示数据
    if let Some((cid, _)) = sqlx::query_as::<_, (Uuid, String)>("SELECT id, name FROM customers WHERE code='KH-001' LIMIT 1").fetch_optional(pool).await? {
        sqlx::query(
            r#"INSERT INTO crm_contacts (id, customer_id, contact_name, title, decision_role, phone, wechat, is_primary)
               VALUES ($1,$2,'王主任','设备科主任','关键决策人','13900008801','wx_wangzhuren',TRUE)"#,
        ).bind(Uuid::new_v4()).bind(cid).execute(pool).await?;

        let oid = Uuid::new_v4();
        sqlx::query(
            r#"INSERT INTO crm_opportunities (id, opp_no, opp_name, customer_id, expected_amount, stage, win_prob_pct, expected_close_on, owner_name, next_step)
               VALUES ($1,'OPP-DEMO-001','福田医院年度耗材集采增购',$2,280000.00,'PROPOSAL',65,$3,'王泽滔','下周提交报价与注册证清单')"#,
        ).bind(oid).bind(cid).bind(today + Duration::days(30)).execute(pool).await?;

        sqlx::query(
            r#"INSERT INTO crm_followups (id, customer_id, opp_id, customer_grade, follow_method, follow_date, summary, next_plan, next_date, operator_name)
               VALUES ($1,$2,$3,'A','VISIT',$4,'拜访设备科沟通冷链配送时效与售后方案','发送正式报价函',$5,'王泽滔')"#,
        ).bind(Uuid::new_v4()).bind(cid).bind(oid).bind(today).bind(today + Duration::days(5)).execute(pool).await?;
    }

    // 8 类促销规则演示数据
    let promos = [
        ("MZCX-DEMO-01", "AB买赠演示（买2赠1）", "MZCX", json!({"buy_qty": 2, "gift_qty": 1})),
        ("PSCX-DEMO-01", "门店满减演示", "PSCX", json!({"threshold": 300, "reduce": 30})),
        ("LDCY-DEMO-01", "量大从优阶梯价演示", "LDCY", json!({"tiers": [{"qty": 10, "discount": 0.95}, {"qty": 50, "discount": 0.88}]})),
        ("ZHCX-DEMO-01", "家庭护理组合包促销", "ZHCX", json!({"bundle_price": 199})),
    ];
    for (code, name, cat, rj) in promos {
        sqlx::query(
            r#"INSERT INTO promo_rules_ext (id, rule_code, rule_name, promo_category, member_day, time_window, start_date, end_date, rule_json, is_active)
               VALUES ($1,$2,$3,$4,'每月18日','09:00-21:00',$5,$6,$7,TRUE)
               ON CONFLICT (rule_code) DO NOTHING"#,
        )
        .bind(Uuid::new_v4()).bind(code).bind(name).bind(cat).bind(today).bind(today + Duration::days(180)).bind(rj)
        .execute(pool).await?;
    }

    // 会员积分配置
    sqlx::query(
        r#"INSERT INTO member_point_configs (id, config_type, code, name, ratio_value, points_cost, time_range, is_active)
           VALUES
            ($1,'POINT_RULE','HYJF-BASE','消费1元积1分',1.0,0,NULL,TRUE),
            ($2,'LEVEL_DISCOUNT','HYDJ-GOLD','金卡会员9折',0.90,0,NULL,TRUE),
            ($3,'REDEEM_ITEM','HYDH-MASK','500积分兑换医用口罩1盒',1.0,500,NULL,TRUE),
            ($4,'DOUBLE_PERIOD','HYJB-WEEKEND','周末双倍积分',2.0,0,'周六-周日',TRUE)
           ON CONFLICT (code) DO NOTHING"#,
    )
    .bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4())
    .execute(pool).await?;

    // 演示储值卡
    let mem: Option<(Uuid, String)> = sqlx::query_as("SELECT id, member_name FROM pos_members LIMIT 1").fetch_optional(pool).await?;
    let card_id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO member_stored_cards (id, card_no, member_id, holder_name, phone, balance, total_loaded, total_spent, status, expiry_date)
           VALUES ($1,'SVC-DEMO-001',$2,$3,'13800138999',1000.00,1000.00,0.00,'ACTIVE',$4)
           ON CONFLICT (card_no) DO NOTHING"#,
    )
    .bind(card_id).bind(mem.as_ref().map(|m| m.0))
    .bind(mem.as_ref().map(|m| m.1.as_str()).unwrap_or("演示储值会员"))
    .bind(today + Duration::days(365))
    .execute(pool).await?;
    sqlx::query(
        r#"INSERT INTO member_card_txns (id, txn_no, card_id, txn_type, amount, balance_after, pay_method, operator_name, remark)
           VALUES ($1,'SVT-DEMO-001',$2,'RECHARGE',1000.00,1000.00,'WECHAT','系统管理员','演示开卡首充')
           ON CONFLICT (txn_no) DO NOTHING"#,
    )
    .bind(Uuid::new_v4()).bind(card_id).execute(pool).await?;

    // POS 配置
    sqlx::query(
        r#"INSERT INTO pos_terminal_configs (id, config_group, config_key, config_name, config_value, is_active)
           VALUES
            ($1,'POS_INFO','POS-BASE-DEFAULT','默认前台收银终端参数',$5,TRUE),
            ($2,'GRID_COLUMN','POS-COL-DEFAULT','前台网格列显隐参数',$6,TRUE),
            ($3,'USER_GROUP','POS-GRP-CASHIER','收银员权限组',$7,TRUE),
            ($4,'PRINT_TEMPLATE','POS-TPL-80MM','80mm热敏小票模板',$8,TRUE)
           ON CONFLICT (config_key) DO NOTHING"#,
    )
    .bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4())
    .bind(json!({"auto_print": true, "allow_zero_price": false, "rounding": "NONE"}))
    .bind(json!({"show_batch": true, "show_expiry": true, "show_discount": true}))
    .bind(json!({"max_discount": 0.85, "allow_refund": false, "allow_cash_out": false}))
    .bind(json!({"paper_width": "80mm", "header": "深圳市华畅医疗创新有限公司", "footer": "凭小票30天内退换"}))
    .execute(pool).await?;

    sqlx::query(
        r#"INSERT INTO pos_cash_in_out (id, doc_no, entry_type, amount, cashier_name, entry_date, reason)
           VALUES ($1,'PIO-DEMO-001','PETTY_IN',2000.00,'王泽滔',$2,'早班开箱备用金')
           ON CONFLICT (doc_no) DO NOTHING"#,
    )
    .bind(Uuid::new_v4()).bind(today).execute(pool).await?;

    Ok(())
}
