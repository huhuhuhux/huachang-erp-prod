use chrono::{Local, NaiveDate};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ApiResult;

#[derive(Debug, Clone, Serialize)]
pub struct LicenseIssue {
    pub severity: &'static str, // "BLOCKER" (已过期) | "WARNING" (临期预警)
    pub entity_type: String,
    pub entity_id: Uuid,
    pub entity_name: String,
    pub license_name: String,
    pub license_no: String,
    pub expiry_date: NaiveDate,
    /// 正值 = 剩余天数；负值 = 已超期天数
    pub days_remaining: i64,
    pub message: String,
    pub action_route: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LicenseCheckResult {
    pub passed: bool,
    pub blockers: Vec<LicenseIssue>,
    pub warnings: Vec<LicenseIssue>,
}

impl LicenseCheckResult {
    pub fn from_issues(issues: Vec<LicenseIssue>) -> Self {
        let mut blockers = Vec::new();
        let mut warnings = Vec::new();
        for issue in issues {
            if issue.severity == "BLOCKER" {
                blockers.push(issue);
            } else {
                warnings.push(issue);
            }
        }
        Self {
            passed: blockers.is_empty(),
            blockers,
            warnings,
        }
    }
}

/// 纯领域函数：评估单个证照日期相对基准日的状态
#[allow(clippy::too_many_arguments)]
pub fn evaluate_expiry(
    today: NaiveDate,
    entity_type: &str,
    entity_id: Uuid,
    entity_name: &str,
    license_name: &str,
    license_no: Option<&str>,
    expiry_date: Option<NaiveDate>,
    warn_days: i32,
    action_route: &str,
) -> Option<LicenseIssue> {
    let exp = expiry_date?;
    let days = (exp - today).num_days();
    let no = license_no.unwrap_or("未填写证号").to_string();

    if days < 0 {
        Some(LicenseIssue {
            severity: "BLOCKER",
            entity_type: entity_type.to_string(),
            entity_id,
            entity_name: entity_name.to_string(),
            license_name: license_name.to_string(),
            license_no: no.clone(),
            expiry_date: exp,
            days_remaining: days,
            message: format!(
                "{}「{}」的{}（{}）已于 {} 过期（超期 {} 天）",
                entity_type_label(entity_type),
                entity_name,
                license_name,
                no,
                exp,
                -days
            ),
            action_route: action_route.to_string(),
        })
    } else if days <= warn_days as i64 {
        Some(LicenseIssue {
            severity: "WARNING",
            entity_type: entity_type.to_string(),
            entity_id,
            entity_name: entity_name.to_string(),
            license_name: license_name.to_string(),
            license_no: no.clone(),
            expiry_date: exp,
            days_remaining: days,
            message: format!(
                "{}「{}」的{}（{}）将于 {} 到期（剩余 {} 天）",
                entity_type_label(entity_type),
                entity_name,
                license_name,
                no,
                exp,
                days
            ),
            action_route: action_route.to_string(),
        })
    } else {
        None
    }
}

fn entity_type_label(t: &str) -> &'static str {
    match t {
        "company" => "本企业",
        "manufacturer" => "生产厂家",
        "product" => "器械品种",
        "supplier" => "供应商",
        "customer" => "客户",
        "carrier" => "承运商",
        _ => "资质对象",
    }
}

/// 扫描全库当前所有证照过期/临期问题（供预警铃铛与看板调用）
pub async fn scan_all_license_issues(pool: &PgPool) -> ApiResult<LicenseCheckResult> {
    let today = Local::now().date_naive();
    let mut issues = Vec::new();

    // 1. 本企业证照
    let comp: Vec<(Uuid, String, String, Option<NaiveDate>, i32)> = sqlx::query_as(
        "SELECT id, license_name, license_no, expiry_date, warn_days FROM company_licenses WHERE status <> 'INACTIVE'",
    )
    .fetch_all(pool)
    .await?;
    for (id, name, no, exp, warn) in comp {
        if let Some(i) = evaluate_expiry(
            today,
            "company",
            id,
            "深圳市华畅医疗创新有限公司",
            &name,
            Some(&no),
            exp,
            warn,
            "/mdm/company-licenses",
        ) {
            issues.push(i);
        }
    }

    // 2. 生产厂家
    let mfgs: Vec<(Uuid, String, Option<String>, Option<NaiveDate>, i32)> = sqlx::query_as(
        "SELECT id, name, license_no, license_expiry, license_warn_days FROM manufacturers WHERE is_active = TRUE",
    )
    .fetch_all(pool)
    .await?;
    for (id, name, no, exp, warn) in mfgs {
        if let Some(i) = evaluate_expiry(
            today,
            "manufacturer",
            id,
            &name,
            "生产许可/备案凭证",
            no.as_deref(),
            exp,
            warn,
            "/mdm/manufacturers",
        ) {
            issues.push(i);
        }
    }

    // 3. 器械注册证
    let prods: Vec<(Uuid, String, Option<String>, Option<NaiveDate>, i32)> = sqlx::query_as(
        "SELECT id, name, reg_cert_no, reg_cert_expiry, reg_cert_warn_days FROM products WHERE is_active = TRUE",
    )
    .fetch_all(pool)
    .await?;
    for (id, name, no, exp, warn) in prods {
        if let Some(i) = evaluate_expiry(
            today,
            "product",
            id,
            &name,
            "器械注册证/备案凭证",
            no.as_deref(),
            exp,
            warn,
            "/mdm/products",
        ) {
            issues.push(i);
        }
    }

    // 4. 供应商（营业执照 / 经营许可 / 业务员授权）
    let sups: Vec<(
        Uuid,
        String,
        Option<String>,
        Option<NaiveDate>,
        Option<String>,
        Option<NaiveDate>,
        Option<String>,
        Option<NaiveDate>,
        i32,
    )> = sqlx::query_as(
        r#"
        SELECT id, name, biz_license_no, biz_license_expiry,
               med_license_no, med_license_expiry,
               sales_rep_name, sales_rep_auth_expiry, license_warn_days
        FROM suppliers WHERE is_active = TRUE
        "#,
    )
    .fetch_all(pool)
    .await?;
    for (id, name, bno, bexp, mno, mexp, rep, rexp, warn) in sups {
        if let Some(i) = evaluate_expiry(today, "supplier", id, &name, "营业执照", bno.as_deref(), bexp, warn, "/mdm/suppliers") {
            issues.push(i);
        }
        if let Some(i) = evaluate_expiry(today, "supplier", id, &name, "经营/生产许可证", mno.as_deref(), mexp, warn, "/mdm/suppliers") {
            issues.push(i);
        }
        if let Some(i) = evaluate_expiry(
            today,
            "supplier",
            id,
            &name,
            "业务员法人授权书",
            rep.as_deref(),
            rexp,
            warn,
            "/mdm/suppliers",
        ) {
            issues.push(i);
        }
    }

    // 5. 客户
    let custs: Vec<(
        Uuid,
        String,
        Option<String>,
        Option<NaiveDate>,
        Option<String>,
        Option<NaiveDate>,
        i32,
    )> = sqlx::query_as(
        "SELECT id, name, biz_license_no, biz_license_expiry, med_license_no, med_license_expiry, license_warn_days FROM customers WHERE is_active = TRUE",
    )
    .fetch_all(pool)
    .await?;
    for (id, name, bno, bexp, mno, mexp, warn) in custs {
        if let Some(i) = evaluate_expiry(today, "customer", id, &name, "营业执照/执业许可", bno.as_deref(), bexp, warn, "/mdm/customers") {
            issues.push(i);
        }
        if let Some(i) = evaluate_expiry(today, "customer", id, &name, "医疗器械经营许可/备案", mno.as_deref(), mexp, warn, "/mdm/customers") {
            issues.push(i);
        }
    }

    // 6. 承运商
    let cars: Vec<(
        Uuid,
        String,
        Option<String>,
        Option<NaiveDate>,
        Option<String>,
        Option<NaiveDate>,
        i32,
    )> = sqlx::query_as(
        "SELECT id, name, biz_license_no, biz_license_expiry, transport_license_no, transport_license_expiry, license_warn_days FROM carriers WHERE is_active = TRUE",
    )
    .fetch_all(pool)
    .await?;
    for (id, name, bno, bexp, tno, texp, warn) in cars {
        if let Some(i) = evaluate_expiry(today, "carrier", id, &name, "营业执照", bno.as_deref(), bexp, warn, "/mdm/carriers") {
            issues.push(i);
        }
        if let Some(i) = evaluate_expiry(today, "carrier", id, &name, "运输许可/委托协议", tno.as_deref(), texp, warn, "/mdm/carriers") {
            issues.push(i);
        }
    }

    // 按严重程度与剩余天数排序（最紧急在前）
    issues.sort_by_key(|i| (if i.severity == "BLOCKER" { 0 } else { 1 }, i.days_remaining));
    Ok(LicenseCheckResult::from_issues(issues))
}

/// 校验单个指定对象资质（供开单前实时调用）
pub async fn check_single_entity_license(
    pool: &PgPool,
    entity_type: &str,
    entity_id: Uuid,
) -> ApiResult<LicenseCheckResult> {
    let all = scan_all_license_issues(pool).await?;
    let mut matched: Vec<LicenseIssue> = all
        .blockers
        .into_iter()
        .chain(all.warnings)
        .filter(|i| i.entity_type == entity_type && i.entity_id == entity_id)
        .collect();
    matched.sort_by_key(|i| (if i.severity == "BLOCKER" { 0 } else { 1 }, i.days_remaining));
    Ok(LicenseCheckResult::from_issues(matched))
}
