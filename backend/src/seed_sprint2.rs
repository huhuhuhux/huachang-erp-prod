use anyhow::Result;
use chrono::{Duration, Local, NaiveDate};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

use crate::domain::auth::AccountSet;

pub async fn seed_sprint2_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    // 1. 数据字典（双库共用基线）
    seed_dicts(pool).await?;

    // 2. 本企业证照（双库）
    seed_company_licenses(pool).await?;

    // 3. 仓库与质量分区（双库：001 合格仓 4 区 + 002 不合格仓 1 区）
    seed_warehouses(pool).await?;

    // 4. 10 类审批流程定义（双库，严格对齐华畅岗位）
    seed_workflows(pool).await?;

    // 5. 演示数据（仅限非正式演示账套 demo，绝不污染正式账套 prod！）
    if account_set == AccountSet::Demo {
        seed_demo_business_data(pool).await?;
    }

    Ok(())
}

async fn seed_dicts(pool: &PgPool) -> Result<()> {
    let dicts: Vec<(&str, &str, &str, Vec<(&str, &str)>)> = vec![
        (
            "storage_condition",
            "储运条件",
            "医疗器械储存与运输温湿度条件分类",
            vec![
                ("NORMAL", "常温（10~30℃）"),
                ("COOL", "阴凉（≤20℃）"),
                ("COLD", "冷藏（2~8℃）"),
                ("FROZEN", "冷冻（≤-18℃）"),
                ("SPECIAL", "特殊要求"),
            ],
        ),
        (
            "payment_method",
            "结算方式",
            "采销往来默认结算账期",
            vec![
                ("CASH", "现结"),
                ("NET30", "月结 30 天"),
                ("NET60", "月结 60 天"),
                ("PREPAY", "预付"),
            ],
        ),
        (
            "unit",
            "基本计量单位",
            "器械品种常用计量单位",
            vec![
                ("EA", "个"),
                ("PCS", "支"),
                ("BOX", "盒"),
                ("PACK", "包"),
                ("SET", "套"),
                ("UNIT", "台"),
                ("ROOT", "根"),
                ("BOTTLE", "瓶"),
            ],
        ),
        (
            "business_scope",
            "医疗器械经营范围",
            "常见 Ⅰ/Ⅱ/Ⅲ 类医疗器械经营分类代码",
            vec![
                ("II-01", "Ⅱ类：01 有源手术器械"),
                ("II-06", "Ⅱ类：06 医用成像器械"),
                ("II-07", "Ⅱ类：07 医用诊察和监护器械"),
                ("II-14", "Ⅱ类：14 注输、护理和防护器械"),
                ("II-22", "Ⅱ类：22 临床检验器械"),
                ("III-06", "Ⅲ类：06 医用成像器械"),
                ("III-12", "Ⅲ类：12 有源植入器械"),
                ("III-13", "Ⅲ类：13 无源植入器械"),
                ("III-6840", "Ⅲ类：体外诊断试剂"),
            ],
        ),
        (
            "attach_type",
            "电子附件类型（12类标准）",
            "对齐华畅 GSP 首营与主数据电子档案分类",
            vec![
                ("BIZ_LICENSE", "01 营业执照"),
                ("MED_OP_LICENSE", "02 医疗器械经营许可证"),
                ("MED_FILING", "03 第二类经营备案凭证"),
                ("MFG_LICENSE", "04 生产许可证/备案凭证"),
                ("REG_CERT", "05 产品注册证/备案凭证"),
                ("QUALITY_AGREE", "06 质量保证协议"),
                ("LEGAL_AUTH", "07 法人授权委托书"),
                ("REP_ID_CARD", "08 业务员身份证复印件"),
                ("DELIVERY_SAMPLE", "09 随货同行单样式"),
                ("SEAL_SAMPLE", "10 印章印模样式"),
                ("LABEL_MANUAL", "11 产品说明书与标签样稿"),
                ("OTHER", "12 其他合规证明文件"),
            ],
        ),
    ];

    for (code, name, desc, items) in dicts {
        let (dict_id,): (Uuid,) = sqlx::query_as(
            r#"INSERT INTO dicts (id, code, name, description, is_system)
               VALUES ($1,$2,$3,$4,TRUE)
               ON CONFLICT (code) DO UPDATE SET name = EXCLUDED.name
               RETURNING id"#,
        )
        .bind(Uuid::new_v4())
        .bind(code)
        .bind(name)
        .bind(desc)
        .fetch_one(pool)
        .await?;

        for (idx, (icode, ilabel)) in items.iter().enumerate() {
            sqlx::query(
                r#"INSERT INTO dict_items (id, dict_id, item_code, item_label, sort_order, is_active)
                   VALUES ($1,$2,$3,$4,$5,TRUE)
                   ON CONFLICT (dict_id, item_code) DO NOTHING"#,
            )
            .bind(Uuid::new_v4())
            .bind(dict_id)
            .bind(*icode)
            .bind(*ilabel)
            .bind((idx + 1) as i32 * 10)
            .execute(pool)
            .await?;
        }
    }
    Ok(())
}

async fn seed_company_licenses(pool: &PgPool) -> Result<()> {
    let cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM company_licenses")
        .fetch_one(pool)
        .await?;
    if cnt.0 > 0 {
        return Ok(());
    }

    let today = Local::now().date_naive();
    let rows = vec![
        (
            "BIZ_LICENSE",
            "营业执照（统一社会信用代码）",
            "91440300MA5HUACHANG",
            "深圳市市场监督管理局",
            NaiveDate::from_ymd_opt(2024, 5, 1),
            None::<NaiveDate>,
            "医疗器械销售、技术开发及技术服务",
        ),
        (
            "MED_FILING",
            "第二类医疗器械经营备案凭证",
            "粤深食药监械经营备20250001号",
            "深圳市市场监督管理局",
            NaiveDate::from_ymd_opt(2025, 1, 10),
            None::<NaiveDate>,
            "01、06、07、14、22 类第二类医疗器械",
        ),
        (
            "MED_OP_LICENSE",
            "医疗器械经营许可证（Ⅲ类）",
            "粤深食药监械经营许20250088号",
            "深圳市市场监督管理局",
            Some(today - Duration::days(300)),
            Some(today + Duration::days(365 * 4)),
            "06、12、13 类第三类医疗器械（不含冷藏冷冻）",
        ),
    ];

    for (ltype, name, no, issuer, issue, expiry, scope) in rows {
        sqlx::query(
            r#"INSERT INTO company_licenses (id, license_type, license_name, license_no, issuer, issue_date, expiry_date, warn_days, scope_text, status)
               VALUES ($1,$2,$3,$4,$5,$6,$7,90,$8,'ACTIVE')"#,
        )
        .bind(Uuid::new_v4())
        .bind(ltype)
        .bind(name)
        .bind(no)
        .bind(issuer)
        .bind(issue)
        .bind(expiry)
        .bind(scope)
        .execute(pool)
        .await?;
    }
    Ok(())
}

async fn seed_warehouses(pool: &PgPool) -> Result<()> {
    let wh_keeper: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE username = '0017'")
        .fetch_optional(pool)
        .await?;
    let mgr_id = wh_keeper.map(|(id,)| id);

    let (wh_ok_id,): (Uuid,) = sqlx::query_as(
        r#"INSERT INTO warehouses (id, code, name, address, manager_id, remark)
           VALUES ($1,'001','合格仓','深圳市华畅医疗创新有限公司总部仓库 1F',$2,'含待验/合格品/发货/退货四个 GSP 质量分区')
           ON CONFLICT (code) DO UPDATE SET name = EXCLUDED.name
           RETURNING id"#,
    )
    .bind(Uuid::new_v4())
    .bind(mgr_id)
    .fetch_one(pool)
    .await?;

    let (wh_bad_id,): (Uuid,) = sqlx::query_as(
        r#"INSERT INTO warehouses (id, code, name, address, manager_id, remark)
           VALUES ($1,'002','不合格仓','深圳市华畅医疗创新有限公司总部仓库 1F 隔离角',$2,'红区严格物理隔离，禁止任何销售出库')
           ON CONFLICT (code) DO UPDATE SET name = EXCLUDED.name
           RETURNING id"#,
    )
    .bind(Uuid::new_v4())
    .bind(mgr_id)
    .fetch_one(pool)
    .await?;

    let zones = vec![
        (wh_ok_id, "ZONE-WAIT", "待验区", "PENDING_INSPECT", "YELLOW", false, 10),
        (wh_ok_id, "ZONE-QUAL", "合格品区", "QUALIFIED", "GREEN", true, 20),
        (wh_ok_id, "ZONE-SHIP", "发货区", "SHIPPING", "GREEN", true, 30),
        (wh_ok_id, "ZONE-RET", "退货区", "RETURN", "YELLOW", false, 40),
        (wh_bad_id, "ZONE-BAD", "不合格品区", "UNQUALIFIED", "RED", false, 50),
    ];

    for (wid, code, name, ztype, color, sellable, sort) in zones {
        sqlx::query(
            r#"INSERT INTO warehouse_zones (id, warehouse_id, code, name, zone_type, color_label, is_sellable, temp_min_c, temp_max_c, sort_order)
               VALUES ($1,$2,$3,$4,$5,$6,$7,10.0,30.0,$8)
               ON CONFLICT (warehouse_id, code) DO NOTHING"#,
        )
        .bind(Uuid::new_v4())
        .bind(wid)
        .bind(code)
        .bind(name)
        .bind(ztype)
        .bind(color)
        .bind(sellable)
        .bind(sort)
        .execute(pool)
        .await?;
    }
    Ok(())
}

async fn seed_workflows(pool: &PgPool) -> Result<()> {
    let pos_rows: Vec<(String, Uuid)> = sqlx::query_as("SELECT code, id FROM positions")
        .fetch_all(pool)
        .await?;
    let pos: HashMap<String, Uuid> = pos_rows.into_iter().collect();

    let defs: Vec<(&str, &str, &str, &str, Vec<(&str, &str)>)> = vec![
        (
            "FIRST_PRODUCT",
            "首营产品审批表",
            "QR-034",
            "质量管理员审核 → 质量负责人审批 → 企业负责人批准，通过后自动写入器械档案",
            vec![
                ("质量管理员审核", "POS-QM"),
                ("质量负责人审批", "POS-QD"),
                ("企业负责人批准", "POS-GM"),
            ],
        ),
        (
            "FIRST_SUPPLIER",
            "首营企业审批表",
            "QR-035",
            "质量管理员审核 → 质量负责人审批 → 企业负责人批准，通过后自动写入供应商库",
            vec![
                ("质量管理员审核", "POS-QM"),
                ("质量负责人审批", "POS-QD"),
                ("企业负责人批准", "POS-GM"),
            ],
        ),
        (
            "FIRST_CUSTOMER",
            "客户资质审批表",
            "QR-042",
            "质量管理员审核 → 质量负责人批准，通过后自动写入客户库",
            vec![("质量管理员审核", "POS-QM"), ("质量负责人批准", "POS-QD")],
        ),
        (
            "FIRST_CARRIER",
            "承运商资质审批表",
            "QR-033",
            "质量管理员审核 → 质量负责人批准，通过后自动写入承运商库",
            vec![("质量管理员审核", "POS-QM"), ("质量负责人批准", "POS-QD")],
        ),
        ("PURCHASE_ORDER", "采购订单审批", "QR-036", "预埋流程（Sprint 3 启用；空节点可免审直通）", vec![]),
        ("SALES_ORDER", "销售订单审批", "QR-015", "预埋流程（Sprint 4 启用；空节点可免审直通）", vec![]),
        ("SALES_RETURN_APPLY", "销售退回申请", "QR-038", "预埋流程（Sprint 5 启用）", vec![]),
        ("QUALITY_HOLD", "疑问器械控制/解锁", "QR-008", "预埋流程（Sprint 5 启用）", vec![]),
        ("DISPOSAL", "不合格器械报废销毁", "QR-039", "预埋流程（Sprint 5 启用）", vec![]),
        ("TRANSFER", "库存区位调拨", "QMJY-07", "预埋流程（Sprint 3 启用）", vec![]),
    ];

    for (doc_type, doc_name, qr, desc, nodes) in defs {
        let (def_id,): (Uuid,) = sqlx::query_as(
            r#"INSERT INTO workflow_definitions (id, doc_type, doc_name, qr_code, is_enabled, auto_pass_when_empty, description)
               VALUES ($1,$2,$3,$4,TRUE,TRUE,$5)
               ON CONFLICT (doc_type) DO UPDATE SET doc_name = EXCLUDED.doc_name, qr_code = EXCLUDED.qr_code
               RETURNING id"#,
        )
        .bind(Uuid::new_v4())
        .bind(doc_type)
        .bind(doc_name)
        .bind(qr)
        .bind(desc)
        .fetch_one(pool)
        .await?;

        let existing_nodes: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM workflow_nodes WHERE definition_id = $1")
                .bind(def_id)
                .fetch_one(pool)
                .await?;
        if existing_nodes.0 == 0 && !nodes.is_empty() {
            for (idx, (node_name, pos_code)) in nodes.iter().enumerate() {
                if let Some(pid) = pos.get(*pos_code) {
                    sqlx::query(
                        r#"INSERT INTO workflow_nodes (id, definition_id, step_order, node_name, approver_type, approver_id)
                           VALUES ($1,$2,$3,$4,'POSITION',$5)"#,
                    )
                    .bind(Uuid::new_v4())
                    .bind(def_id)
                    .bind((idx + 1) as i32)
                    .bind(*node_name)
                    .bind(*pid)
                    .execute(pool)
                    .await?;
                }
            }
        }
    }
    Ok(())
}

async fn seed_demo_business_data(pool: &PgPool) -> Result<()> {
    // 仅在 demo 账套空主数据时幂等插入
    let mfg_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM manufacturers")
        .fetch_one(pool)
        .await?;
    if mfg_cnt.0 > 0 {
        return Ok(());
    }

    let today = Local::now().date_naive();

    // 3 家生产厂家（1 正常 / 1 即将到期 35天 / 1 已过期 20天）
    let mfg1 = Uuid::new_v4();
    let mfg2 = Uuid::new_v4();
    let mfg3 = Uuid::new_v4();
    let mfgs = vec![
        (mfg1, "CJ-001", "深圳迈瑞演示医疗有限公司", "迈瑞演示", "粤食药监械生产许20250101号", today + Duration::days(600), "证照正常"),
        (mfg2, "CJ-002", "苏州新光医疗科技（演示）", "新光演示", "苏食药监械生产许20210888号", today + Duration::days(35), "演示：生产许可 35 天后到期预警"),
        (mfg3, "CJ-003", "广州康泰器械厂（演示过期）", "康泰演示", "粤食药监械生产许20200321号", today - Duration::days(20), "演示：生产许可已过期 20 天（阻断）"),
    ];
    for (id, code, name, short, no, exp, remark) in mfgs {
        sqlx::query(
            r#"INSERT INTO manufacturers (id, code, name, short_name, contact_name, contact_phone, license_no, license_expiry, license_warn_days, first_business_status, remark)
               VALUES ($1,$2,$3,$4,'张工','0755-88880000',$5,$6,90,'APPROVED',$7)"#,
        )
        .bind(id).bind(code).bind(name).bind(short).bind(no).bind(exp).bind(remark)
        .execute(pool).await?;
    }

    // 6 个器械品种（含常温/冷链/植介入、1 个注册证即将到期）
    let prod_ids: Vec<Uuid> = (0..6).map(|_| Uuid::new_v4()).collect();
    let prods = vec![
        (prod_ids[0], "CP-001", "多参数病人监护仪", "HC-M12", "台", "II-07", mfg1, "粤械注准20242070001", today + Duration::days(700), "06912345678901", "NORMAL", false, false, false, 180, 12000, 18500),
        (prod_ids[1], "CP-002", "一次性使用无菌注射器", "5ml 带针", "盒", "II-14", mfg1, "国械注准20233140012", today + Duration::days(540), "06912345678902", "NORMAL", false, false, false, 180, 18, 32),
        (prod_ids[2], "CP-003", "新冠/甲乙流联检试剂盒", "25人份/盒", "盒", "III-6840", mfg2, "国械注准20223400088", today + Duration::days(45), "06912345678903", "COLD", true, true, false, 180, 220, 380),
        (prod_ids[3], "CP-004", "骨科钛合金接骨板", "L型 6孔", "套", "III-13", mfg2, "国械注准20243130555", today + Duration::days(900), "06912345678904", "NORMAL", false, true, true, 180, 1600, 3200),
        (prod_ids[4], "CP-005", "全自动血球分析仪", "BC-5000D", "台", "II-22", mfg1, "粤械注准20252220118", today + Duration::days(820), "06912345678905", "NORMAL", false, false, false, 180, 68000, 96000),
        (prod_ids[5], "CP-006", "一次性使用中心静脉导管", "双腔 7Fr", "套", "III-12", mfg3, "国械注准20213030666", today + Duration::days(400), "06912345678906", "COOL", false, true, true, 180, 280, 480),
    ];
    for (id, code, name, spec, unit, cat, mfg_id, rno, rexp, di, storage, cold, key_m, implant, near, pp, sp) in prods {
        sqlx::query(
            r#"INSERT INTO products (id, code, name, spec, unit, category_code, manufacturer_id, registrant_name, reg_cert_no, reg_cert_expiry, reg_cert_warn_days, di_code, storage_condition, is_cold_chain, is_key_maintenance, is_implantable, shelf_life_months, expiry_near_days, purchase_price, sale_price, first_business_status)
               VALUES ($1,$2,$3,$4,$5,$6,$7,'演示注册人',$8,$9,90,$10,$11,$12,$13,$14,24,$15,$16,$17,'APPROVED')"#,
        )
        .bind(id).bind(code).bind(name).bind(spec).bind(unit).bind(cat).bind(mfg_id)
        .bind(rno).bind(rexp).bind(di).bind(storage).bind(cold).bind(key_m).bind(implant)
        .bind(near).bind(Decimal::from(pp)).bind(Decimal::from(sp))
        .execute(pool).await?;
    }

    // 3 家供应商
    let sup1 = Uuid::new_v4();
    let sup2 = Uuid::new_v4();
    let sup3 = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO suppliers (id, code, name, credit_code, contact_name, contact_phone, biz_license_no, biz_license_expiry, med_license_no, med_license_expiry, has_delivery_note_sample, sales_rep_name, sales_rep_auth_expiry, quality_rating, first_business_status)
           VALUES
           ($1,'GF-001','国药器械华南（演示）','91440300DEMO0001','王经理','13800001111','BL-DEMO-001',$4,'ML-DEMO-001',$4,TRUE,'赵代表',$4,'A','APPROVED'),
           ($2,'GF-002','华润医药深圳（演示）','91440300DEMO0002','陈经理','13800002222','BL-DEMO-002',$4,'ML-DEMO-002',$5,TRUE,'周代表',$5,'A','APPROVED'),
           ($3,'GF-003','安康耗材经销（演示）','91440300DEMO0003','刘经理','13800003333','BL-DEMO-003',$4,'ML-DEMO-003',$6,FALSE,'孙代表',$4,'B','APPROVED')"#,
    )
    .bind(sup1).bind(sup2).bind(sup3)
    .bind(today + Duration::days(600))
    .bind(today + Duration::days(40)) // 临期预警
    .bind(today + Duration::days(500))
    .execute(pool).await?;

    // 3 家客户
    sqlx::query(
        r#"INSERT INTO customers (id, code, name, customer_type, credit_code, contact_name, contact_phone, biz_license_no, biz_license_expiry, med_license_no, med_license_expiry, usage_requirement, credit_limit, payment_days, first_business_status)
           VALUES
           ($1,'KH-001','深圳市演示人民医院','HOSPITAL','12440300DEMO0001','医工科李主任','0755-22221111','YLJG-DEMO-001',$4,NULL,NULL,NULL,500000,60,'APPROVED'),
           ($2,'KH-002','广东仁合医疗贸易（演示）','DISTRIBUTOR','91440100DEMO0002','吴总','13900002222','BL-CUST-002',$4,'ML-CUST-002',$4,NULL,200000,30,'APPROVED'),
           ($3,'KH-003','大湾区生物医学研究院（演示）','RESEARCH','12440300DEMO0003','林研究员','0755-33334444','SYDW-DEMO-003',$4,NULL,NULL,'仅用于体外科研检测与方法学验证，不用于临床人体诊疗',100000,30,'APPROVED')"#,
    )
    .bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4())
    .bind(today + Duration::days(720))
    .execute(pool).await?;

    // 2 家承运商
    sqlx::query(
        r#"INSERT INTO carriers (id, code, name, contact_name, contact_phone, biz_license_no, biz_license_expiry, transport_license_no, transport_license_expiry, transport_mode, first_business_status)
           VALUES
           ($1,'CY-001','顺丰冷运医疗（演示）','调度组','95338','BL-CAR-001',$3,'TL-CAR-001',$3,'COLD','APPROVED'),
           ($2,'CY-002','德邦医药物流（演示）','专线经理','95353','BL-CAR-002',$3,'TL-CAR-002',$3,'NORMAL','APPROVED')"#,
    )
    .bind(Uuid::new_v4()).bind(Uuid::new_v4())
    .bind(today + Duration::days(500))
    .execute(pool).await?;

    // 2 张首营演示申请单（1 张待刘爽审批，1 张已批准关联 CP-001）
    let buyer: Option<(Uuid, String)> = sqlx::query_as("SELECT id, real_name FROM users WHERE username = '0016'")
        .fetch_optional(pool).await?;
    let qm: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE username = '0013'")
        .fetch_optional(pool).await?;

    if let (Some((buyer_id, buyer_name)), Some((qm_id,))) = (buyer, qm) {
        let app1_id = Uuid::new_v4();
        let inst1_id = Uuid::new_v4();
        sqlx::query(
            r#"INSERT INTO workflow_instances (id, doc_type, doc_id, doc_no, title, applicant_id, applicant_name, status, current_step, total_steps, auto_passed, submitted_at)
               VALUES ($1,'FIRST_PRODUCT',$2,'SYCP-DEMO-0001','首营产品申报：便携式超声诊断系统（演示待审）',$3,$4,'IN_APPROVAL',1,3,FALSE,NOW())"#,
        )
        .bind(inst1_id).bind(app1_id).bind(buyer_id).bind(&buyer_name)
        .execute(pool).await?;

        sqlx::query(
            r#"INSERT INTO workflow_tasks (id, instance_id, step_order, node_name, assignee_user_id, status)
               VALUES ($1,$2,1,'质量管理员审核',$3,'PENDING')"#,
        )
        .bind(Uuid::new_v4()).bind(inst1_id).bind(qm_id)
        .execute(pool).await?;

        sqlx::query(
            r#"INSERT INTO first_business_applications (id, app_no, app_type, title, applicant_id, applicant_name, status, payload_json, workflow_instance_id, remark)
               VALUES ($1,'SYCP-DEMO-0001','PRODUCT','首营产品申报：便携式超声诊断系统（演示待审）',$2,$3,'IN_APPROVAL',$4,$5,'等待质量管理员刘爽审核')"#,
        )
        .bind(app1_id).bind(buyer_id).bind(&buyer_name)
        .bind(json!({
            "code": "CP-DEMO-NEW",
            "name": "便携式超声诊断系统",
            "spec": "HC-US90 彩色多普勒",
            "unit": "台",
            "manufacturer_id": mfg1,
            "reg_cert_no": "粤械注准20262060999",
            "reg_cert_expiry": (today + Duration::days(900)).to_string(),
            "di_code": "06912345679999",
            "storage_condition": "NORMAL",
            "is_cold_chain": false,
            "is_key_maintenance": false,
            "is_implantable": false,
            "expiry_near_days": 180,
            "purchase_price": 42000,
            "sale_price": 68000
        }))
        .bind(inst1_id)
        .execute(pool).await?;

        let app2_id = Uuid::new_v4();
        let inst2_id = Uuid::new_v4();
        sqlx::query(
            r#"INSERT INTO workflow_instances (id, doc_type, doc_id, doc_no, title, applicant_id, applicant_name, status, current_step, total_steps, auto_passed, submitted_at, finished_at)
               VALUES ($1,'FIRST_PRODUCT',$2,'SYCP-DEMO-0002','首营产品申报：多参数病人监护仪（已批准）',$3,$4,'APPROVED',3,3,FALSE,NOW() - INTERVAL '2 days',NOW() - INTERVAL '1 day')"#,
        )
        .bind(inst2_id).bind(app2_id).bind(buyer_id).bind(&buyer_name)
        .execute(pool).await?;

        sqlx::query(
            r#"INSERT INTO first_business_applications (id, app_no, app_type, title, applicant_id, applicant_name, status, payload_json, workflow_instance_id, linked_entity_id, remark)
               VALUES ($1,'SYCP-DEMO-0002','PRODUCT','首营产品申报：多参数病人监护仪（已批准）',$2,$3,'APPROVED',$4,$5,$6,'已完成三级审批并写入正式器械库')"#,
        )
        .bind(app2_id).bind(buyer_id).bind(&buyer_name)
        .bind(json!({ "code": "CP-001", "name": "多参数病人监护仪", "reg_cert_no": "粤械注准20242070001" }))
        .bind(inst2_id).bind(prod_ids[0])
        .execute(pool).await?;
    }

    Ok(())
}
