use anyhow::Result;
use chrono::NaiveDate;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

use crate::domain::auth::{hash_password, AccountSet};

struct PermDef {
    code: &'static str,
    name: &'static str,
    module: &'static str,
    module_name: &'static str,
    perm_type: &'static str,
    sort_order: i32,
}

const COMPANY_NAME: &str = "深圳市华畅医疗创新有限公司";

pub async fn seed_all(prod: &PgPool, demo: &PgPool) -> Result<()> {
    tracing::info!("正在幂等初始化正式账套 (prod) 种子数据...");
    seed_account_set(prod, AccountSet::Prod).await?;
    tracing::info!("正在幂等初始化非正式演示账套 (demo) 种子数据...");
    seed_account_set(demo, AccountSet::Demo).await?;
    Ok(())
}

pub async fn seed_account_set(pool: &PgPool, account_set: AccountSet) -> Result<()> {
    // 1. 权限点树（全量覆盖 Sprint 1~5 业务域）
    let perms = permission_definitions();
    let mut perm_ids: HashMap<String, Uuid> = HashMap::new();
    for p in &perms {
        let id: (Uuid,) = sqlx::query_as(
            r#"
            INSERT INTO permissions (id, code, name, module, module_name, perm_type, sort_order)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (code) DO UPDATE SET
                name = EXCLUDED.name,
                module = EXCLUDED.module,
                module_name = EXCLUDED.module_name,
                perm_type = EXCLUDED.perm_type,
                sort_order = EXCLUDED.sort_order
            RETURNING id
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(p.code)
        .bind(p.name)
        .bind(p.module)
        .bind(p.module_name)
        .bind(p.perm_type)
        .bind(p.sort_order)
        .fetch_one(pool)
        .await?;
        perm_ids.insert(p.code.to_string(), id.0);
    }

    // 2. 组织部门（6 大部门，严格对齐华畅组织架构）
    let depts = vec![
        ("DEPT-EXEC", "企业管理层", None::<&str>, 1, "企业经营决策与统筹管理"),
        ("DEPT-QA", "质量部", Some("DEPT-EXEC"), 2, "质量体系、首营审批、验收养护与计算机系统管理"),
        ("DEPT-PUR", "采购部", Some("DEPT-EXEC"), 3, "采购计划、供方对接、收货与库房管理"),
        ("DEPT-SALES", "销售部", Some("DEPT-EXEC"), 4, "销售订货、客户对接与售后服务"),
        ("DEPT-HR", "人事行政部", Some("DEPT-EXEC"), 5, "人事档案、健康培训与行政事务"),
        ("DEPT-FIN", "财务部", Some("DEPT-EXEC"), 6, "往来对账、收付款与发票管理"),
    ];

    let mut dept_ids: HashMap<String, Uuid> = HashMap::new();
    for (code, name, parent_code, sort, desc) in depts {
        let parent_id = parent_code.and_then(|pc| dept_ids.get(pc).copied());
        let id: (Uuid,) = sqlx::query_as(
            r#"
            INSERT INTO departments (id, code, name, parent_id, sort_order, description)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (code) DO UPDATE SET
                name = EXCLUDED.name,
                parent_id = COALESCE(departments.parent_id, EXCLUDED.parent_id),
                sort_order = EXCLUDED.sort_order
            RETURNING id
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(code)
        .bind(name)
        .bind(parent_id)
        .bind(sort)
        .bind(desc)
        .fetch_one(pool)
        .await?;
        dept_ids.insert(code.to_string(), id.0);
    }

    // 3. 岗位定义（含审批管辖部门数组）
    let positions = vec![
        (
            "POS-SUPER",
            "超级管理员",
            "DEPT-EXEC",
            vec!["DEPT-EXEC", "DEPT-QA", "DEPT-PUR", "DEPT-SALES", "DEPT-HR", "DEPT-FIN"],
            "系统最高管理权限",
        ),
        (
            "POS-GM",
            "企业负责人",
            "DEPT-EXEC",
            vec!["DEPT-EXEC", "DEPT-QA", "DEPT-PUR", "DEPT-SALES", "DEPT-HR", "DEPT-FIN"],
            "企业质量管理第一责任人",
        ),
        (
            "POS-QD",
            "质量负责人",
            "DEPT-QA",
            vec!["DEPT-QA", "DEPT-PUR", "DEPT-SALES"],
            "全面负责医疗器械质量管理与审批",
        ),
        ("POS-QM", "质量管理员", "DEPT-QA", vec!["DEPT-QA"], "日常质量管理、首营与不良事件跟踪"),
        ("POS-INSP", "验收员", "DEPT-QA", vec!["DEPT-QA"], "负责采购收货查验与退货验收"),
        (
            "POS-IT",
            "计算机管理员",
            "DEPT-QA",
            vec!["DEPT-QA", "DEPT-EXEC"],
            "负责信息系统运维、权限与数据安全",
        ),
        ("POS-BUYER", "采购员", "DEPT-PUR", vec!["DEPT-PUR"], "负责供应商开发与采购执行"),
        ("POS-WH", "库房管理员", "DEPT-PUR", vec!["DEPT-PUR"], "负责收发货、库存、温湿度与养护"),
        ("POS-SALES", "销售员/售后", "DEPT-SALES", vec!["DEPT-SALES"], "负责客户销售、出库对接与售后"),
        ("POS-HR", "人事行政专员", "DEPT-HR", vec!["DEPT-HR"], "负责人事档案、员工健康与培训行政"),
    ];

    let mut pos_ids: HashMap<String, Uuid> = HashMap::new();
    for (code, name, dept_code, managed_codes, desc) in positions {
        let dept_id = dept_ids.get(dept_code).copied();
        let managed_ids: Vec<Uuid> = managed_codes
            .iter()
            .filter_map(|c| dept_ids.get(*c).copied())
            .collect();
        let id: (Uuid,) = sqlx::query_as(
            r#"
            INSERT INTO positions (id, code, name, department_id, managed_department_ids, description)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (code) DO UPDATE SET
                name = EXCLUDED.name,
                department_id = EXCLUDED.department_id,
                managed_department_ids = EXCLUDED.managed_department_ids
            RETURNING id
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(code)
        .bind(name)
        .bind(dept_id)
        .bind(&managed_ids)
        .bind(desc)
        .fetch_one(pool)
        .await?;
        pos_ids.insert(code.to_string(), id.0);
    }

    // 4. 角色定义（白名单 RBAC）
    let all_perm_codes: Vec<&'static str> = perms.iter().map(|p| p.code).collect();

    let roles: Vec<(&str, &str, &str, &str, bool, Vec<&str>)> = vec![
        ("super_admin", "超级管理员", "ALL", "拥有全系统所有菜单与操作权限", true, all_perm_codes.clone()),
        (
            "general_manager",
            "企业负责人",
            "ALL",
            "查看全局经营数据、审批核心单据与合规审计",
            true,
            vec![
                "dashboard:view", "dashboard:alert:view", "dashboard:alert:ack",
                "system:dept:view", "system:position:view", "system:user:view", "system:role:view",
                "system:setting:view", "system:audit:view",
                "mdm:product:view", "mdm:manufacturer:view", "mdm:supplier:view", "mdm:customer:view",
                "mdm:carrier:view", "mdm:warehouse:view", "mdm:license:view",
                "workflow:config:view", "workflow:task:view", "workflow:task:approve",
                "first_business:supplier:view", "first_business:product:view",
                "first_business:customer:view", "first_business:carrier:view",
                "purchase:order:view", "purchase:cost:view",
                "warehouse:inventory:view",
                "sales:order:view", "sales:price:view",
                "finance:payable:view", "finance:receivable:view",
                "report:gsp:view", "report:gsp:export", "report:trace:view",
                "print:template:view", "print:execute",
            ],
        ),
        (
            "quality_director",
            "质量负责人",
            "ALL",
            "质量决策、首营审批、放行/锁定与 GSP 体系总负责",
            true,
            vec![
                "dashboard:view", "dashboard:alert:view", "dashboard:alert:ack",
                "system:dept:view", "system:user:view", "system:setting:view", "system:audit:view",
                "mdm:product:view", "mdm:manufacturer:view", "mdm:supplier:view", "mdm:customer:view",
                "mdm:carrier:view", "mdm:warehouse:view", "mdm:license:view", "mdm:license:manage",
                "workflow:config:view", "workflow:task:view", "workflow:task:approve",
                "first_business:supplier:view", "first_business:supplier:manage",
                "first_business:product:view", "first_business:product:manage",
                "first_business:customer:view", "first_business:customer:manage",
                "first_business:carrier:view", "first_business:carrier:manage",
                "purchase:order:view", "purchase:inspect:manage",
                "warehouse:inventory:view", "warehouse:expiry:manage", "warehouse:temp:manage", "warehouse:maintain:manage",
                "sales:order:view", "sales:review:manage",
                "quality:return:manage", "quality:doubt:manage", "quality:nonconforming:manage",
                "quality:destroy:manage", "quality:adverse:manage", "quality:recall:manage",
                "gsp_system:doc:manage", "gsp_system:health:manage", "gsp_system:training:manage",
                "gsp_system:equipment:manage", "gsp_system:audit:manage",
                "report:gsp:view", "report:gsp:export", "report:trace:view",
                "print:template:view", "print:execute",
            ],
        ),
        (
            "quality_manager",
            "质量管理员",
            "DEPT",
            "日常质量检查、首营资料审查、效期与不良事件管理",
            false,
            vec![
                "dashboard:view", "dashboard:alert:view", "dashboard:alert:ack",
                "mdm:product:view", "mdm:manufacturer:view", "mdm:supplier:view", "mdm:customer:view",
                "mdm:carrier:view", "mdm:warehouse:view", "mdm:license:view", "mdm:license:manage",
                "workflow:task:view", "workflow:task:approve",
                "first_business:supplier:view", "first_business:supplier:manage",
                "first_business:product:view", "first_business:product:manage",
                "first_business:customer:view", "first_business:customer:manage",
                "first_business:carrier:view", "first_business:carrier:manage",
                "purchase:order:view", "purchase:inspect:manage",
                "warehouse:inventory:view", "warehouse:expiry:manage", "warehouse:temp:manage", "warehouse:maintain:manage",
                "sales:review:manage",
                "quality:return:manage", "quality:doubt:manage", "quality:nonconforming:manage",
                "quality:adverse:manage", "quality:recall:manage",
                "gsp_system:doc:manage", "gsp_system:health:manage", "gsp_system:training:manage",
                "gsp_system:equipment:manage", "gsp_system:audit:manage",
                "report:gsp:view", "report:gsp:export", "report:trace:view",
                "print:template:view", "print:execute",
            ],
        ),
        (
            "inspector",
            "验收员",
            "DEPT",
            "采购进货查验、退货验收与出库质量复核",
            false,
            vec![
                "dashboard:view", "dashboard:alert:view",
                "mdm:product:view", "mdm:supplier:view", "mdm:license:view",
                "purchase:order:view", "purchase:receive:manage", "purchase:inspect:manage",
                "warehouse:inventory:view", "warehouse:temp:manage",
                "sales:review:manage",
                "workflow:task:view", "workflow:task:approve",
                "quality:return:manage",
                "report:trace:view", "print:execute",
            ],
        ),
        (
            "it_admin",
            "计算机管理员",
            "ALL",
            "系统参数、组织人员、角色权限矩阵与审计日志运维",
            true,
            vec![
                "dashboard:view", "dashboard:alert:view", "dashboard:alert:ack",
                "system:dept:view", "system:dept:manage",
                "system:position:view", "system:position:manage",
                "system:user:view", "system:user:manage", "system:user:reset_password",
                "system:role:view", "system:role:manage",
                "system:setting:view", "system:setting:manage",
                "system:audit:view",
                "workflow:config:view", "workflow:config:manage",
                "gsp_system:equipment:manage",
                "report:trace:view",
                "print:template:view", "print:template:manage",
            ],
        ),
        (
            "buyer",
            "采购员",
            "DEPT",
            "首营供方/产品申报、采购订单与采购退货",
            false,
            vec![
                "dashboard:view", "dashboard:alert:view",
                "mdm:product:view", "mdm:manufacturer:view", "mdm:supplier:view", "mdm:supplier:manage", "mdm:license:view",
                "first_business:supplier:view", "first_business:supplier:manage",
                "first_business:product:view", "first_business:product:manage",
                "purchase:order:view", "purchase:order:manage", "purchase:return:manage", "purchase:cost:view",
                "warehouse:inventory:view",
                "finance:payable:view",
                "report:gsp:view", "print:execute",
            ],
        ),
        (
            "warehouse_keeper",
            "库房管理员",
            "DEPT",
            "收货入库、批次库存、调拨盘点、温湿度养护与出库发运",
            false,
            vec![
                "dashboard:view", "dashboard:alert:view",
                "mdm:product:view", "mdm:warehouse:view", "mdm:carrier:view",
                "purchase:receive:manage", "purchase:inbound:manage",
                "warehouse:inventory:view", "warehouse:transfer:manage", "warehouse:stocktake:manage",
                "warehouse:expiry:manage", "warehouse:temp:manage", "warehouse:maintain:manage",
                "sales:outbound:manage", "sales:delivery:manage", "sales:transport:manage",
                "quality:return:manage",
                "print:execute",
            ],
        ),
        (
            "sales_rep",
            "销售员/售后",
            "SELF",
            "客户资质申报、销售订货、客户对接与售后服务",
            false,
            vec![
                "dashboard:view", "dashboard:alert:view",
                "mdm:product:view", "mdm:customer:view", "mdm:customer:manage", "mdm:license:view",
                "first_business:customer:view", "first_business:customer:manage",
                "sales:order:view", "sales:order:manage", "sales:aftersale:manage", "sales:price:view",
                "workflow:task:view", "workflow:task:approve",
                "warehouse:inventory:view",
                "finance:receivable:view",
                "report:trace:view", "print:execute",
            ],
        ),
        (
            "hr_admin",
            "人事行政专员",
            "DEPT",
            "员工档案、健康与培训管理（无财务、采购、销售、角色及审计权限）",
            false,
            vec![
                "dashboard:view", "dashboard:alert:view",
                "system:dept:view", "system:position:view",
                "system:user:view", "system:user:manage",
                "gsp_system:health:manage", "gsp_system:training:manage", "gsp_system:doc:manage",
            ],
        ),
    ];

    let mut role_ids: HashMap<String, Uuid> = HashMap::new();
    for (code, name, data_scope, desc, is_system, r_perms) in roles {
        let role_row: (Uuid,) = sqlx::query_as(
            r#"
            INSERT INTO roles (id, code, name, data_scope, description, is_system)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (code) DO UPDATE SET
                name = EXCLUDED.name,
                data_scope = EXCLUDED.data_scope,
                description = EXCLUDED.description,
                is_system = EXCLUDED.is_system
            RETURNING id
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(code)
        .bind(name)
        .bind(data_scope)
        .bind(desc)
        .bind(is_system)
        .fetch_one(pool)
        .await?;

        let rid = role_row.0;
        role_ids.insert(code.to_string(), rid);

        // 仅在角色当前尚未配置权限时写入默认权限（避免覆盖用户在 UI 上做的自定义调整）
        let existing_cnt: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM role_permissions WHERE role_id = $1")
                .bind(rid)
                .fetch_one(pool)
                .await?;
        if existing_cnt.0 == 0 {
            for p_code in r_perms {
                if let Some(pid) = perm_ids.get(p_code) {
                    sqlx::query(
                        r#"
                        INSERT INTO role_permissions (role_id, permission_id)
                        VALUES ($1, $2)
                        ON CONFLICT DO NOTHING
                        "#,
                    )
                    .bind(rid)
                    .bind(*pid)
                    .execute(pool)
                    .await?;
                }
            }
        }
    }

    // 5. 统一员工与账号种子（严格核对华畅《经营组织架构图》全部 9 名员工 + admin，零错别字）
    let hire_date = NaiveDate::from_ymd_opt(2026, 1, 1);
    let admin_hash = hash_password("admin123")?;
    let default_emp_hash = hash_password("123456")?;

    let employees: Vec<(&str, &str, &str, &str, &str, &str, &str, bool)> = vec![
        ("ADMIN", "admin", "系统管理员", "DEPT-EXEC", "POS-SUPER", "super_admin", &admin_hash, true),
        ("0011", "0011", "李喆洋", "DEPT-EXEC", "POS-GM", "general_manager", &default_emp_hash, false),
        ("0012", "0012", "黄铖荣", "DEPT-QA", "POS-QD", "quality_director", &default_emp_hash, true),
        ("0013", "0013", "刘爽", "DEPT-QA", "POS-QM", "quality_manager", &default_emp_hash, true),
        ("0014", "0014", "李春玉", "DEPT-QA", "POS-INSP", "inspector", &default_emp_hash, true),
        ("0015", "0015", "胡佳纬", "DEPT-QA", "POS-IT", "it_admin", &default_emp_hash, false),
        ("0016", "0016", "李欢欢", "DEPT-PUR", "POS-BUYER", "buyer", &default_emp_hash, false),
        ("0017", "0017", "冯晓风", "DEPT-PUR", "POS-WH", "warehouse_keeper", &default_emp_hash, true),
        ("0018", "0018", "王泽滔", "DEPT-SALES", "POS-SALES", "sales_rep", &default_emp_hash, false),
        ("0019", "0019", "陈淑娟", "DEPT-HR", "POS-HR", "hr_admin", &default_emp_hash, false),
    ];

    let mut user_ids: HashMap<String, Uuid> = HashMap::new();
    for (emp_no, username, real_name, dept_code, pos_code, role_code, pw_hash, is_reviewer) in employees {
        let dept_id = dept_ids.get(dept_code).copied();
        let pos_id = pos_ids.get(pos_code).copied();

        let existing: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE username = $1")
            .bind(username)
            .fetch_optional(pool)
            .await?;

        let uid = match existing {
            Some((id,)) => id,
            None => {
                let new_id = Uuid::new_v4();
                sqlx::query(
                    r#"
                    INSERT INTO users
                        (id, employee_no, username, real_name, password_hash, department_id, position_id,
                         company_name, hire_date, is_reviewer, is_active)
                    VALUES
                        ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, TRUE)
                    "#,
                )
                .bind(new_id)
                .bind(emp_no)
                .bind(username)
                .bind(real_name)
                .bind(pw_hash)
                .bind(dept_id)
                .bind(pos_id)
                .bind(COMPANY_NAME)
                .bind(hire_date)
                .bind(is_reviewer)
                .execute(pool)
                .await?;
                new_id
            }
        };
        user_ids.insert(username.to_string(), uid);

        // 仅在用户无角色绑定时赋予默认角色
        let role_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM user_roles WHERE user_id = $1")
            .bind(uid)
            .fetch_one(pool)
            .await?;
        if role_cnt.0 == 0 {
            if let Some(rid) = role_ids.get(role_code) {
                sqlx::query(
                    "INSERT INTO user_roles (user_id, role_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
                )
                .bind(uid)
                .bind(*rid)
                .execute(pool)
                .await?;
            }
        }
    }

    // 回填部门负责人（仅在未设置时）
    let dept_managers = vec![
        ("DEPT-EXEC", "0011"),
        ("DEPT-QA", "0012"),
        ("DEPT-PUR", "0016"),
        ("DEPT-SALES", "0018"),
        ("DEPT-HR", "0019"),
    ];
    for (d_code, u_name) in dept_managers {
        if let (Some(did), Some(uid)) = (dept_ids.get(d_code), user_ids.get(u_name)) {
            sqlx::query(
                "UPDATE departments SET manager_user_id = $1 WHERE id = $2 AND manager_user_id IS NULL",
            )
            .bind(*uid)
            .bind(*did)
            .execute(pool)
            .await?;
        }
    }

    // 6. 系统参数中心（单一真相源）
    let settings: Vec<(&str, Value, &str, &str, &str, &str)> = vec![
        ("company_name", json!(COMPANY_NAME), "string", "company", "企业全称", "打印单据抬头与合规报表使用的企业名称"),
        ("company_short_name", json!("华畅医疗"), "string", "company", "企业简称", "系统顶栏与快捷标题显示名称"),
        ("expiry_near_days", json!(180), "number", "expiry", "近效期预警天数", "严格对齐 QMJY-07-A 制度：距失效日 <= 180 天触发黄色预警"),
        ("expiry_block_outbound", json!(true), "boolean", "expiry", "过期库存禁止出库", "开启后对已过期批次执行前端+后端双重事务级硬拦截"),
        ("outbound_fefo_enabled", json!(true), "boolean", "expiry", "先到期先出 (FEFO)", "销售出库自动按效期升序推荐可用批号"),
        ("license_warn_days", json!(90), "number", "expiry", "证照到期预警天数", "产品注册证、厂家/供方/客户资质到期前提醒天数"),
        ("workflow_empty_auto_pass", json!(true), "boolean", "workflow", "空审批流免审直通", "当某类单据未配置审批流程时，提交即自动通过生效，避免卡死"),
        ("temp_min_c", json!(10), "number", "warehouse", "常温库温度下限 (℃)", "低于此温度触发温湿度异常报警（QR-013）"),
        ("temp_max_c", json!(30), "number", "warehouse", "常温库温度上限 (℃)", "高于此温度触发温湿度异常报警（QR-013）"),
        ("humidity_min_pct", json!(20), "number", "warehouse", "常温库湿度下限 (%)", "低于此湿度触发温湿度异常报警（QR-013）"),
        ("humidity_max_pct", json!(80), "number", "warehouse", "常温库湿度上限 (%)", "高于此湿度触发温湿度异常报警（QR-013）"),
        ("doc_prefix_purchase", json!("CG"), "string", "numbering", "采购单号前缀", "自动生成的采购单据编号前缀"),
        ("doc_prefix_sales", json!("XS"), "string", "numbering", "销售单号前缀", "自动生成的销售单据编号前缀"),
        ("doc_prefix_outbound", json!("CK"), "string", "numbering", "出库单号前缀", "自动生成的出库单据编号前缀"),
    ];

    for (key, value, vtype, category, label, desc) in settings {
        sqlx::query(
            r#"
            INSERT INTO system_settings (id, key, value, value_type, category, label, description)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (key) DO NOTHING
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(key)
        .bind(value)
        .bind(vtype)
        .bind(category)
        .bind(label)
        .bind(desc)
        .execute(pool)
        .await?;
    }

    // 7. 首次初始化写入一条审计日志基线
    let audit_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM audit_logs")
        .fetch_one(pool)
        .await?;
    if audit_cnt.0 == 0 {
        sqlx::query(
            r#"
            INSERT INTO audit_logs (id, user_id, username, real_name, action, resource, resource_id, after_json)
            VALUES ($1, $2, 'system', '系统初始化', 'INIT', 'system', $3, $4)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(user_ids.get("admin").copied())
        .bind(account_set.as_str())
        .bind(json!({
            "account_set": account_set.as_str(),
            "account_set_name": account_set.display_name(),
            "company": COMPANY_NAME,
            "seeded_employees": 9,
            "note": "Sprint 1 数据库迁移与种子数据初始化完成"
        }))
        .execute(pool)
        .await?;
    }

    // 8. Sprint 2 幂等种子（字典、本企业证照、仓库红黄绿分区、10 类审批流；demo 账套另含演示主数据与首营单）
    crate::seed_sprint2::seed_sprint2_account_set(pool, account_set).await?;
    // 9. Sprint 3 幂等种子（仅 demo 账套：8 批库存 + 超温记录 + 示例已批采购单）
    crate::seed_sprint3::seed_sprint3_account_set(pool, account_set).await?;
    // 10. Sprint 4 幂等种子（仅 demo 账套：销售出库复核随货同行单 + 运输 + 售后投诉）
    crate::seed_sprint4::seed_sprint4_account_set(pool, account_set).await?;
    // 11. Sprint 5 幂等种子（仅 demo 账套：体系保障 + 召回/不良事件/会商 + 收付款与发票）
    crate::seed_sprint5::seed_sprint5_account_set(pool, account_set).await?;
    // 12. Phase 7 幂等种子（仅 demo 账套）
    crate::seed_phase7::seed_phase7_account_set(pool, account_set).await?;
    // 13. Phase 8 幂等种子（仅 demo 账套）
    crate::seed_phase8::seed_phase8_account_set(pool, account_set).await?;
    // 14. Phase 9 幂等种子（仅 demo 账套：货位/禁拣/签到/拣货单/借货单）
    crate::seed_phase9::seed_phase9_account_set(pool, account_set).await?;
    // 15. Phase 10 幂等种子（仅 demo 账套：会员/现金券/促销/价格记忆/合同/车辆冷藏箱/冷链在途）
    crate::seed_phase10::seed_phase10_account_set(pool, account_set).await?;
    // 16. Phase 11 幂等种子（仅 demo 账套：凭证/期初/出纳/固定资产/二级BOM）
    crate::seed_phase11::seed_phase11_account_set(pool, account_set).await?;
    // 17. Sub-Phase 13A 演示数据扩展字段补全（仅 demo 账套）
    crate::seed_phase13a::seed_phase13a_account_set(pool, account_set).await?;
    // 18. Phase 14 演示数据：多门店连锁配送 + 委托/受托代销（仅 demo 账套）
    crate::seed_phase14::seed_phase14_account_set(pool, account_set).await?;
    // 19. Phase 15 演示数据：HR完整档案考勤 + CRM + 8类促销/储值卡/POS配置（仅 demo 账套）
    crate::seed_phase15::seed_phase15_account_set(pool, account_set).await?;
    // 20. Phase 16 演示数据：剩余全部 GSP_* 质量表 + 企业文档柜 + 批号检验报告（仅 demo 账套）
    crate::seed_phase16::seed_phase16_account_set(pool, account_set).await?;
    // 21. Phase 17 纯元数据（prod/demo 双库：36 单据规则 + 企业档案 + 编码结构 + 金博 692 表 100% 映射）
    crate::seed_phase17::seed_phase17_metadata(pool).await?;
    // 22. Phase 17 演示业务数据（严格仅 demo 账套！）
    crate::seed_phase17::seed_phase17_demo(pool, account_set).await?;

    Ok(())
}

fn permission_definitions() -> Vec<PermDef> {
    let mut i = 0;
    let mut next = || {
        i += 10;
        i
    };
    vec![
        // 工作台
        PermDef { code: "dashboard:view", name: "查看工作台", module: "dashboard", module_name: "工作台与预警", perm_type: "menu", sort_order: next() },
        PermDef { code: "dashboard:alert:view", name: "查看实时预警", module: "dashboard", module_name: "工作台与预警", perm_type: "action", sort_order: next() },
        PermDef { code: "dashboard:alert:ack", name: "确认/处置预警", module: "dashboard", module_name: "工作台与预警", perm_type: "action", sort_order: next() },
        // 系统与组织
        PermDef { code: "system:dept:view", name: "查看组织部门", module: "system", module_name: "组织权限与系统", perm_type: "menu", sort_order: next() },
        PermDef { code: "system:dept:manage", name: "维护组织部门", module: "system", module_name: "组织权限与系统", perm_type: "action", sort_order: next() },
        PermDef { code: "system:position:view", name: "查看岗位架构", module: "system", module_name: "组织权限与系统", perm_type: "menu", sort_order: next() },
        PermDef { code: "system:position:manage", name: "维护岗位架构", module: "system", module_name: "组织权限与系统", perm_type: "action", sort_order: next() },
        PermDef { code: "system:user:view", name: "查看人员账号", module: "system", module_name: "组织权限与系统", perm_type: "menu", sort_order: next() },
        PermDef { code: "system:user:manage", name: "新增/编辑/停用人员", module: "system", module_name: "组织权限与系统", perm_type: "action", sort_order: next() },
        PermDef { code: "system:user:reset_password", name: "重置员工密码", module: "system", module_name: "组织权限与系统", perm_type: "action", sort_order: next() },
        PermDef { code: "system:role:view", name: "查看角色权限", module: "system", module_name: "组织权限与系统", perm_type: "menu", sort_order: next() },
        PermDef { code: "system:role:manage", name: "维护角色与授权", module: "system", module_name: "组织权限与系统", perm_type: "action", sort_order: next() },
        PermDef { code: "system:setting:view", name: "查看系统参数", module: "system", module_name: "组织权限与系统", perm_type: "menu", sort_order: next() },
        PermDef { code: "system:setting:manage", name: "修改系统参数", module: "system", module_name: "组织权限与系统", perm_type: "action", sort_order: next() },
        PermDef { code: "system:audit:view", name: "查看审计日志", module: "system", module_name: "组织权限与系统", perm_type: "menu", sort_order: next() },
        // 主数据（Sprint 2）
        PermDef { code: "mdm:product:view", name: "查看器械品种", module: "mdm", module_name: "基础主数据", perm_type: "menu", sort_order: next() },
        PermDef { code: "mdm:product:manage", name: "维护器械品种", module: "mdm", module_name: "基础主数据", perm_type: "action", sort_order: next() },
        PermDef { code: "mdm:manufacturer:view", name: "查看生产厂家", module: "mdm", module_name: "基础主数据", perm_type: "menu", sort_order: next() },
        PermDef { code: "mdm:manufacturer:manage", name: "维护生产厂家", module: "mdm", module_name: "基础主数据", perm_type: "action", sort_order: next() },
        PermDef { code: "mdm:supplier:view", name: "查看供应商", module: "mdm", module_name: "基础主数据", perm_type: "menu", sort_order: next() },
        PermDef { code: "mdm:supplier:manage", name: "维护供应商", module: "mdm", module_name: "基础主数据", perm_type: "action", sort_order: next() },
        PermDef { code: "mdm:customer:view", name: "查看客户档案", module: "mdm", module_name: "基础主数据", perm_type: "menu", sort_order: next() },
        PermDef { code: "mdm:customer:manage", name: "维护客户档案", module: "mdm", module_name: "基础主数据", perm_type: "action", sort_order: next() },
        PermDef { code: "mdm:carrier:view", name: "查看承运商", module: "mdm", module_name: "基础主数据", perm_type: "menu", sort_order: next() },
        PermDef { code: "mdm:carrier:manage", name: "维护承运商", module: "mdm", module_name: "基础主数据", perm_type: "action", sort_order: next() },
        PermDef { code: "mdm:warehouse:view", name: "查看仓库与分区", module: "mdm", module_name: "基础主数据", perm_type: "menu", sort_order: next() },
        PermDef { code: "mdm:warehouse:manage", name: "维护仓库与分区", module: "mdm", module_name: "基础主数据", perm_type: "action", sort_order: next() },
        PermDef { code: "mdm:license:view", name: "查看证照附件", module: "mdm", module_name: "基础主数据", perm_type: "action", sort_order: next() },
        PermDef { code: "mdm:license:manage", name: "维护证照附件", module: "mdm", module_name: "基础主数据", perm_type: "action", sort_order: next() },
        // 统一审批（Sprint 2）
        PermDef { code: "workflow:config:view", name: "查看审批流程配置", module: "workflow", module_name: "统一审批", perm_type: "menu", sort_order: next() },
        PermDef { code: "workflow:config:manage", name: "维护审批流程配置", module: "workflow", module_name: "统一审批", perm_type: "action", sort_order: next() },
        PermDef { code: "workflow:task:view", name: "查看审批待办", module: "workflow", module_name: "统一审批", perm_type: "menu", sort_order: next() },
        PermDef { code: "workflow:task:approve", name: "执行审批同意/驳回", module: "workflow", module_name: "统一审批", perm_type: "action", sort_order: next() },
        // 首营（Sprint 2）
        PermDef { code: "first_business:supplier:view", name: "查看首营企业", module: "first_business", module_name: "首营与准入", perm_type: "menu", sort_order: next() },
        PermDef { code: "first_business:supplier:manage", name: "申报/编辑首营企业", module: "first_business", module_name: "首营与准入", perm_type: "action", sort_order: next() },
        PermDef { code: "first_business:product:view", name: "查看首营产品", module: "first_business", module_name: "首营与准入", perm_type: "menu", sort_order: next() },
        PermDef { code: "first_business:product:manage", name: "申报/编辑首营产品", module: "first_business", module_name: "首营与准入", perm_type: "action", sort_order: next() },
        PermDef { code: "first_business:customer:view", name: "查看客户资质审批", module: "first_business", module_name: "首营与准入", perm_type: "menu", sort_order: next() },
        PermDef { code: "first_business:customer:manage", name: "申报/编辑客户资质", module: "first_business", module_name: "首营与准入", perm_type: "action", sort_order: next() },
        PermDef { code: "first_business:carrier:view", name: "查看承运商准入", module: "first_business", module_name: "首营与准入", perm_type: "menu", sort_order: next() },
        PermDef { code: "first_business:carrier:manage", name: "申报/编辑承运商准入", module: "first_business", module_name: "首营与准入", perm_type: "action", sort_order: next() },
        // 采购（Sprint 3）
        PermDef { code: "purchase:order:view", name: "查看采购订单", module: "purchase", module_name: "采购与入库", perm_type: "menu", sort_order: next() },
        PermDef { code: "purchase:order:manage", name: "维护采购订单", module: "purchase", module_name: "采购与入库", perm_type: "action", sort_order: next() },
        PermDef { code: "purchase:receive:manage", name: "采购收货", module: "purchase", module_name: "采购与入库", perm_type: "action", sort_order: next() },
        PermDef { code: "purchase:inspect:manage", name: "进货查验验收", module: "purchase", module_name: "采购与入库", perm_type: "action", sort_order: next() },
        PermDef { code: "purchase:inbound:manage", name: "验收入库", module: "purchase", module_name: "采购与入库", perm_type: "action", sort_order: next() },
        PermDef { code: "purchase:return:manage", name: "采购退货", module: "purchase", module_name: "采购与入库", perm_type: "action", sort_order: next() },
        PermDef { code: "purchase:cost:view", name: "查看采购单价/成本", module: "purchase", module_name: "采购与入库", perm_type: "field", sort_order: next() },
        // 仓储（Sprint 3）
        PermDef { code: "warehouse:inventory:view", name: "查看批次库存", module: "warehouse", module_name: "仓储与效期", perm_type: "menu", sort_order: next() },
        PermDef { code: "warehouse:transfer:manage", name: "库存调拨", module: "warehouse", module_name: "仓储与效期", perm_type: "action", sort_order: next() },
        PermDef { code: "warehouse:stocktake:manage", name: "库存盘点", module: "warehouse", module_name: "仓储与效期", perm_type: "action", sort_order: next() },
        PermDef { code: "warehouse:expiry:manage", name: "效期锁定与处置", module: "warehouse", module_name: "仓储与效期", perm_type: "action", sort_order: next() },
        PermDef { code: "warehouse:temp:manage", name: "温湿度记录", module: "warehouse", module_name: "仓储与效期", perm_type: "action", sort_order: next() },
        PermDef { code: "warehouse:maintain:manage", name: "在库检查与养护", module: "warehouse", module_name: "仓储与效期", perm_type: "action", sort_order: next() },
        // 销售（Sprint 4）
        PermDef { code: "sales:order:view", name: "查看销售订单", module: "sales", module_name: "销售与运输", perm_type: "menu", sort_order: next() },
        PermDef { code: "sales:order:manage", name: "维护销售订单", module: "sales", module_name: "销售与运输", perm_type: "action", sort_order: next() },
        PermDef { code: "sales:outbound:manage", name: "销售出库", module: "sales", module_name: "销售与运输", perm_type: "action", sort_order: next() },
        PermDef { code: "sales:review:manage", name: "出库复核", module: "sales", module_name: "销售与运输", perm_type: "action", sort_order: next() },
        PermDef { code: "sales:delivery:manage", name: "随货同行单", module: "sales", module_name: "销售与运输", perm_type: "action", sort_order: next() },
        PermDef { code: "sales:transport:manage", name: "运输与冷链跟踪", module: "sales", module_name: "销售与运输", perm_type: "action", sort_order: next() },
        PermDef { code: "sales:aftersale:manage", name: "售后与投诉", module: "sales", module_name: "销售与运输", perm_type: "action", sort_order: next() },
        PermDef { code: "sales:price:view", name: "查看销售单价", module: "sales", module_name: "销售与运输", perm_type: "field", sort_order: next() },
        // 质量与不良事件（Sprint 5）
        PermDef { code: "quality:return:manage", name: "销售退回与验收", module: "quality", module_name: "质量与不良事件", perm_type: "action", sort_order: next() },
        PermDef { code: "quality:doubt:manage", name: "疑问器械控制", module: "quality", module_name: "质量与不良事件", perm_type: "action", sort_order: next() },
        PermDef { code: "quality:nonconforming:manage", name: "不合格品处置", module: "quality", module_name: "质量与不良事件", perm_type: "action", sort_order: next() },
        PermDef { code: "quality:destroy:manage", name: "报废销毁管理", module: "quality", module_name: "质量与不良事件", perm_type: "action", sort_order: next() },
        PermDef { code: "quality:adverse:manage", name: "不良事件管理", module: "quality", module_name: "质量与不良事件", perm_type: "action", sort_order: next() },
        PermDef { code: "quality:recall:manage", name: "召回管理", module: "quality", module_name: "质量与不良事件", perm_type: "action", sort_order: next() },
        // 质量体系保障（Sprint 5）
        PermDef { code: "gsp_system:doc:manage", name: "体系文件控制", module: "gsp_system", module_name: "质量体系保障", perm_type: "action", sort_order: next() },
        PermDef { code: "gsp_system:health:manage", name: "员工健康档案", module: "gsp_system", module_name: "质量体系保障", perm_type: "action", sort_order: next() },
        PermDef { code: "gsp_system:training:manage", name: "培训计划与记录", module: "gsp_system", module_name: "质量体系保障", perm_type: "action", sort_order: next() },
        PermDef { code: "gsp_system:equipment:manage", name: "设施设备台账", module: "gsp_system", module_name: "质量体系保障", perm_type: "action", sort_order: next() },
        PermDef { code: "gsp_system:audit:manage", name: "体系内审自查", module: "gsp_system", module_name: "质量体系保障", perm_type: "action", sort_order: next() },
        // 财务往来（Sprint 5）
        PermDef { code: "finance:payable:view", name: "查看应付账款", module: "finance", module_name: "往来与开票", perm_type: "menu", sort_order: next() },
        PermDef { code: "finance:payable:manage", name: "维护应付/付款", module: "finance", module_name: "往来与开票", perm_type: "action", sort_order: next() },
        PermDef { code: "finance:receivable:view", name: "查看应收账款", module: "finance", module_name: "往来与开票", perm_type: "menu", sort_order: next() },
        PermDef { code: "finance:receivable:manage", name: "维护应收/收款", module: "finance", module_name: "往来与开票", perm_type: "action", sort_order: next() },
        PermDef { code: "finance:invoice:manage", name: "收票/开票登记", module: "finance", module_name: "往来与开票", perm_type: "action", sort_order: next() },
        // 报表与追溯（Sprint 5）
        PermDef { code: "report:gsp:view", name: "查看 GSP 台账", module: "report", module_name: "报表与追溯", perm_type: "menu", sort_order: next() },
        PermDef { code: "report:gsp:export", name: "导出 GSP 台账", module: "report", module_name: "报表与追溯", perm_type: "action", sort_order: next() },
        PermDef { code: "report:trace:view", name: "UDI/批号全链路追溯", module: "report", module_name: "报表与追溯", perm_type: "menu", sort_order: next() },
        // 打印中心（Sprint 5）
        PermDef { code: "print:template:view", name: "查看打印模板", module: "print", module_name: "打印中心", perm_type: "menu", sort_order: next() },
        PermDef { code: "print:template:manage", name: "编辑打印模板", module: "print", module_name: "打印中心", perm_type: "action", sort_order: next() },
        PermDef { code: "print:execute", name: "执行单据打印", module: "print", module_name: "打印中心", perm_type: "action", sort_order: next() },
        // 辅助管控（Phase 7）
        PermDef { code: "aux:control:view", name: "查看辅助管控(未审/作废/修改申请)", module: "aux", module_name: "辅助管控", perm_type: "menu", sort_order: next() },
        PermDef { code: "aux:control:manage", name: "提交/执行辅助管控与权限变更", module: "aux", module_name: "辅助管控", perm_type: "action", sort_order: next() },
    ]
}
