use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::license::{check_single_entity_license, scan_all_license_issues};
use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

// ===== 1. 数据字典 =====

#[derive(Debug, Serialize, FromRow)]
pub struct DictRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    pub is_system: bool,
}

#[derive(Debug, Serialize, FromRow)]
pub struct DictItemRow {
    pub id: Uuid,
    pub dict_id: Uuid,
    pub item_code: String,
    pub item_label: String,
    pub sort_order: i32,
    pub extra_json: Option<Value>,
    pub is_active: bool,
}

#[derive(Debug, Serialize)]
pub struct DictWithItems {
    #[serde(flatten)]
    pub dict: DictRow,
    pub items: Vec<DictItemRow>,
}

#[derive(Debug, Deserialize)]
pub struct CreateDictItemReq {
    pub item_code: String,
    pub item_label: String,
    pub sort_order: Option<i32>,
    pub is_active: Option<bool>,
}

pub async fn list_dicts(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<DictWithItems>>> {
    actor.require_any_perm(&["dashboard:view", "mdm:product:view", "system:setting:view"])?;
    let pool = actor.pool(&state);
    let dicts: Vec<DictRow> =
        sqlx::query_as("SELECT id, code, name, description, is_system FROM dicts ORDER BY code")
            .fetch_all(pool)
            .await?;
    let items: Vec<DictItemRow> = sqlx::query_as(
        "SELECT id, dict_id, item_code, item_label, sort_order, extra_json, is_active FROM dict_items ORDER BY sort_order, item_code",
    )
    .fetch_all(pool)
    .await?;

    let out = dicts
        .into_iter()
        .map(|d| {
            let children = items.iter().filter(|i| i.dict_id == d.id).map(|i| DictItemRow {
                id: i.id,
                dict_id: i.dict_id,
                item_code: i.item_code.clone(),
                item_label: i.item_label.clone(),
                sort_order: i.sort_order,
                extra_json: i.extra_json.clone(),
                is_active: i.is_active,
            }).collect();
            DictWithItems { dict: d, items: children }
        })
        .collect();
    Ok(Json(out))
}

pub async fn add_dict_item(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(dict_id): Path<Uuid>,
    Json(req): Json<CreateDictItemReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("system:setting:manage")?;
    let code = req.item_code.trim();
    let label = req.item_label.trim();
    if code.is_empty() || label.is_empty() {
        return Err(ApiError::BadRequest("字典项编码和名称不能为空".to_string()));
    }
    let pool = actor.pool(&state);
    let id = Uuid::new_v4();
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO dict_items (id, dict_id, item_code, item_label, sort_order, is_active) VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(id)
    .bind(dict_id)
    .bind(code)
    .bind(label)
    .bind(req.sort_order.unwrap_or(100))
    .bind(req.is_active.unwrap_or(true))
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "dict_item", Some(id.to_string()), None, Some(json!({ "dict_id": dict_id, "code": code, "label": label }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "字典项已添加" })))
}

pub async fn delete_dict_item(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(item_id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("system:setting:manage")?;
    let pool = actor.pool(&state);
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM dict_items WHERE id = $1")
        .bind(item_id)
        .execute(&mut *tx)
        .await?;
    record_user_audit_tx(&mut tx, &actor, "DELETE", "dict_item", Some(item_id.to_string()), None, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "字典项已删除" })))
}

// ===== 2. 本企业证照 =====

#[derive(Debug, Serialize, FromRow)]
pub struct CompanyLicenseRow {
    pub id: Uuid,
    pub license_type: String,
    pub license_name: String,
    pub license_no: String,
    pub issuer: Option<String>,
    pub issue_date: Option<NaiveDate>,
    pub expiry_date: Option<NaiveDate>,
    pub warn_days: i32,
    pub scope_text: Option<String>,
    pub status: String,
    pub remark: Option<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertCompanyLicenseReq {
    pub license_type: String,
    pub license_name: String,
    pub license_no: String,
    pub issuer: Option<String>,
    pub issue_date: Option<NaiveDate>,
    pub expiry_date: Option<NaiveDate>,
    pub warn_days: Option<i32>,
    pub scope_text: Option<String>,
    pub status: Option<String>,
    pub remark: Option<String>,
}

pub async fn list_company_licenses(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<CompanyLicenseRow>>> {
    actor.require_any_perm(&["mdm:license:view", "dashboard:view"])?;
    let rows = sqlx::query_as("SELECT id, license_type, license_name, license_no, issuer, issue_date, expiry_date, warn_days, scope_text, status, remark, updated_at FROM company_licenses ORDER BY created_at ASC")
        .fetch_all(actor.pool(&state))
        .await?;
    Ok(Json(rows))
}

pub async fn create_company_license(State(state): State<AppState>, actor: AuthUser, Json(req): Json<UpsertCompanyLicenseReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:license:manage")?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO company_licenses (id, license_type, license_name, license_no, issuer, issue_date, expiry_date, warn_days, scope_text, status, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)"#,
    )
    .bind(id)
    .bind(req.license_type.trim())
    .bind(req.license_name.trim())
    .bind(req.license_no.trim())
    .bind(req.issuer.as_deref())
    .bind(req.issue_date)
    .bind(req.expiry_date)
    .bind(req.warn_days.unwrap_or(90))
    .bind(req.scope_text.as_deref())
    .bind(req.status.as_deref().unwrap_or("ACTIVE"))
    .bind(req.remark.as_deref())
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "company_license", Some(id.to_string()), None, Some(json!({ "name": req.license_name, "no": req.license_no, "expiry": req.expiry_date }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "本企业证照已登记" })))
}

pub async fn update_company_license(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<UpsertCompanyLicenseReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:license:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"UPDATE company_licenses SET license_type=$1, license_name=$2, license_no=$3, issuer=$4, issue_date=$5, expiry_date=$6,
           warn_days=$7, scope_text=$8, status=$9, remark=$10, updated_at=NOW() WHERE id=$11"#,
    )
    .bind(req.license_type.trim())
    .bind(req.license_name.trim())
    .bind(req.license_no.trim())
    .bind(req.issuer.as_deref())
    .bind(req.issue_date)
    .bind(req.expiry_date)
    .bind(req.warn_days.unwrap_or(90))
    .bind(req.scope_text.as_deref())
    .bind(req.status.as_deref().unwrap_or("ACTIVE"))
    .bind(req.remark.as_deref())
    .bind(id)
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "company_license", Some(id.to_string()), None, Some(json!({ "name": req.license_name, "no": req.license_no, "expiry": req.expiry_date }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "本企业证照已更新" })))
}

pub async fn delete_company_license(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:license:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("DELETE FROM company_licenses WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DELETE", "company_license", Some(id.to_string()), None, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "本企业证照已删除" })))
}

// ===== 3. 生产厂家 =====

#[derive(Debug, Serialize, FromRow)]
pub struct ManufacturerRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub short_name: Option<String>,
    pub address: Option<String>,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub license_no: Option<String>,
    pub license_expiry: Option<NaiveDate>,
    pub license_warn_days: i32,
    pub credit_code: Option<String>,
    pub legal_rep: Option<String>,
    pub filing_no: Option<String>,
    pub business_scope: Option<String>,
    pub fax: Option<String>,
    pub email: Option<String>,
    pub first_business_status: String,
    pub remark: Option<String>,
    pub is_active: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertManufacturerReq {
    pub code: String,
    pub name: String,
    pub short_name: Option<String>,
    pub address: Option<String>,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub license_no: Option<String>,
    pub license_expiry: Option<NaiveDate>,
    pub license_warn_days: Option<i32>,
    pub credit_code: Option<String>,
    pub legal_rep: Option<String>,
    pub filing_no: Option<String>,
    pub business_scope: Option<String>,
    pub fax: Option<String>,
    pub email: Option<String>,
    pub remark: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct KeywordQuery {
    pub keyword: Option<String>,
}

pub async fn list_manufacturers(State(state): State<AppState>, actor: AuthUser, Query(q): Query<KeywordQuery>) -> ApiResult<Json<Vec<ManufacturerRow>>> {
    actor.require_any_perm(&["mdm:manufacturer:view", "mdm:product:view", "first_business:product:view"])?;
    let kw = q.keyword.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|s| format!("%{}%", s));
    let rows = sqlx::query_as(
        r#"SELECT id, code, name, short_name, address, contact_name, contact_phone, license_no, license_expiry,
                  license_warn_days, credit_code, legal_rep, filing_no, business_scope, fax, email,
                  first_business_status, remark, is_active, updated_at
           FROM manufacturers
           WHERE ($1::TEXT IS NULL OR code ILIKE $1 OR name ILIKE $1 OR COALESCE(license_no, '') ILIKE $1)
           ORDER BY code ASC"#,
    )
    .bind(&kw)
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(rows))
}

pub async fn create_manufacturer(State(state): State<AppState>, actor: AuthUser, Json(req): Json<UpsertManufacturerReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:manufacturer:manage")?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO manufacturers (id, code, name, short_name, address, contact_name, contact_phone, license_no, license_expiry, license_warn_days,
           credit_code, legal_rep, filing_no, business_scope, fax, email, remark, is_active)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)"#,
    )
    .bind(id)
    .bind(req.code.trim())
    .bind(req.name.trim())
    .bind(req.short_name.as_deref())
    .bind(req.address.as_deref())
    .bind(req.contact_name.as_deref())
    .bind(req.contact_phone.as_deref())
    .bind(req.license_no.as_deref())
    .bind(req.license_expiry)
    .bind(req.license_warn_days.unwrap_or(90))
    .bind(req.credit_code.as_deref())
    .bind(req.legal_rep.as_deref())
    .bind(req.filing_no.as_deref())
    .bind(req.business_scope.as_deref())
    .bind(req.fax.as_deref())
    .bind(req.email.as_deref())
    .bind(req.remark.as_deref())
    .bind(req.is_active.unwrap_or(true))
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "manufacturer", Some(id.to_string()), None, Some(json!({ "code": req.code, "name": req.name, "license_expiry": req.license_expiry }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "生产厂家已创建" })))
}

pub async fn update_manufacturer(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<UpsertManufacturerReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:manufacturer:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"UPDATE manufacturers SET name=$1, short_name=$2, address=$3, contact_name=$4, contact_phone=$5,
           license_no=$6, license_expiry=$7, license_warn_days=$8, credit_code=$9, legal_rep=$10,
           filing_no=$11, business_scope=$12, fax=$13, email=$14, remark=$15, is_active=$16, updated_at=NOW() WHERE id=$17"#,
    )
    .bind(req.name.trim())
    .bind(req.short_name.as_deref())
    .bind(req.address.as_deref())
    .bind(req.contact_name.as_deref())
    .bind(req.contact_phone.as_deref())
    .bind(req.license_no.as_deref())
    .bind(req.license_expiry)
    .bind(req.license_warn_days.unwrap_or(90))
    .bind(req.credit_code.as_deref())
    .bind(req.legal_rep.as_deref())
    .bind(req.filing_no.as_deref())
    .bind(req.business_scope.as_deref())
    .bind(req.fax.as_deref())
    .bind(req.email.as_deref())
    .bind(req.remark.as_deref())
    .bind(req.is_active.unwrap_or(true))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "manufacturer", Some(id.to_string()), None, Some(json!({ "name": req.name, "license_expiry": req.license_expiry }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "生产厂家已更新" })))
}

pub async fn delete_manufacturer(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:manufacturer:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("DELETE FROM manufacturers WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DELETE", "manufacturer", Some(id.to_string()), None, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "生产厂家已删除" })))
}

// ===== 4. 器械品种档案（对齐金博 INFO_GOOD / GOOD 56 字段） =====

const PRODUCT_SELECT_COLS: &str = r#"p.id, p.code, p.name, p.generic_name, p.spec, p.model, p.unit, p.category_code,
    p.manufacturer_id, m.name AS manufacturer_name, p.registrant_name,
    p.reg_cert_no, p.reg_cert_expiry, p.reg_cert_warn_days, p.di_code,
    p.storage_condition, p.is_cold_chain, p.is_key_maintenance, p.is_implantable,
    p.shelf_life_months, p.expiry_near_days, p.purchase_price, p.sale_price, p.tax_code,
    p.pinyin_code, p.barcode, p.pack_spec, p.pack_unit, p.pack_rate, p.pack_discount,
    p.contract_manufacturer, p.mfg_license_no, p.mfg_license_expiry, p.manage_class,
    p.device_type, p.quality_standard, p.business_scope, p.approval_doc_note,
    p.inner_pack_material, p.intended_use, p.default_zone_name, p.default_bin_code,
    p.reject_days, p.maintain_cycle_days, p.maintain_warn_days, p.transport_hours,
    p.udi_rule_code, p.pack_level, p.next_pack_qty, p.next_pack_di,
    p.disable_expiry_offset, p.default_tax_rate, p.retail_price,
    p.first_business_status, p.remark, p.is_active, p.updated_at"#;

#[derive(Debug, Serialize, FromRow)]
pub struct ProductRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub spec: Option<String>,
    pub model: Option<String>,
    pub unit: String,
    pub category_code: Option<String>,
    pub manufacturer_id: Option<Uuid>,
    pub manufacturer_name: Option<String>,
    pub registrant_name: Option<String>,
    pub reg_cert_no: Option<String>,
    pub reg_cert_expiry: Option<NaiveDate>,
    pub reg_cert_warn_days: i32,
    pub di_code: Option<String>,
    pub storage_condition: String,
    pub is_cold_chain: bool,
    pub is_key_maintenance: bool,
    pub is_implantable: bool,
    pub shelf_life_months: Option<i32>,
    pub expiry_near_days: i32,
    pub purchase_price: Option<Decimal>,
    pub sale_price: Option<Decimal>,
    pub tax_code: Option<String>,
    pub pinyin_code: Option<String>,
    pub barcode: Option<String>,
    pub pack_spec: Option<String>,
    pub pack_unit: Option<String>,
    pub pack_rate: Decimal,
    pub pack_discount: Decimal,
    pub contract_manufacturer: Option<String>,
    pub mfg_license_no: Option<String>,
    pub mfg_license_expiry: Option<NaiveDate>,
    pub manage_class: String,
    pub device_type: String,
    pub quality_standard: Option<String>,
    pub business_scope: Option<String>,
    pub approval_doc_note: Option<String>,
    pub inner_pack_material: Option<String>,
    pub intended_use: Option<String>,
    pub default_zone_name: Option<String>,
    pub default_bin_code: Option<String>,
    pub reject_days: i32,
    pub maintain_cycle_days: i32,
    pub maintain_warn_days: i32,
    pub transport_hours: Option<Decimal>,
    pub udi_rule_code: Option<String>,
    pub pack_level: Option<String>,
    pub next_pack_qty: Option<i32>,
    pub next_pack_di: Option<String>,
    pub disable_expiry_offset: bool,
    pub default_tax_rate: Decimal,
    pub retail_price: Decimal,
    pub first_business_status: String,
    pub remark: Option<String>,
    pub is_active: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertProductReq {
    pub code: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub spec: Option<String>,
    pub model: Option<String>,
    pub unit: Option<String>,
    pub category_code: Option<String>,
    pub manufacturer_id: Option<Uuid>,
    pub registrant_name: Option<String>,
    pub reg_cert_no: Option<String>,
    pub reg_cert_expiry: Option<NaiveDate>,
    pub reg_cert_warn_days: Option<i32>,
    pub di_code: Option<String>,
    pub storage_condition: Option<String>,
    pub is_cold_chain: Option<bool>,
    pub is_key_maintenance: Option<bool>,
    pub is_implantable: Option<bool>,
    pub shelf_life_months: Option<i32>,
    pub expiry_near_days: Option<i32>,
    pub purchase_price: Option<Decimal>,
    pub sale_price: Option<Decimal>,
    pub tax_code: Option<String>,
    pub pinyin_code: Option<String>,
    pub barcode: Option<String>,
    pub pack_spec: Option<String>,
    pub pack_unit: Option<String>,
    pub pack_rate: Option<Decimal>,
    pub pack_discount: Option<Decimal>,
    pub contract_manufacturer: Option<String>,
    pub mfg_license_no: Option<String>,
    pub mfg_license_expiry: Option<NaiveDate>,
    pub manage_class: Option<String>,
    pub device_type: Option<String>,
    pub quality_standard: Option<String>,
    pub business_scope: Option<String>,
    pub approval_doc_note: Option<String>,
    pub inner_pack_material: Option<String>,
    pub intended_use: Option<String>,
    pub default_zone_name: Option<String>,
    pub default_bin_code: Option<String>,
    pub reject_days: Option<i32>,
    pub maintain_cycle_days: Option<i32>,
    pub maintain_warn_days: Option<i32>,
    pub transport_hours: Option<Decimal>,
    pub udi_rule_code: Option<String>,
    pub pack_level: Option<String>,
    pub next_pack_qty: Option<i32>,
    pub next_pack_di: Option<String>,
    pub disable_expiry_offset: Option<bool>,
    pub default_tax_rate: Option<Decimal>,
    pub retail_price: Option<Decimal>,
    pub remark: Option<String>,
    pub is_active: Option<bool>,
}

pub async fn list_products(State(state): State<AppState>, actor: AuthUser, Query(q): Query<KeywordQuery>) -> ApiResult<Json<Vec<ProductRow>>> {
    actor.require_perm("mdm:product:view")?;
    let kw = q.keyword.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|s| format!("%{}%", s));
    let sql = format!(
        r#"SELECT {} FROM products p LEFT JOIN manufacturers m ON m.id = p.manufacturer_id
           WHERE ($1::TEXT IS NULL OR p.code ILIKE $1 OR p.name ILIKE $1 OR COALESCE(p.pinyin_code,'') ILIKE $1 OR COALESCE(p.reg_cert_no, '') ILIKE $1 OR COALESCE(p.di_code, '') ILIKE $1 OR COALESCE(p.barcode,'') ILIKE $1)
           ORDER BY p.code ASC"#,
        PRODUCT_SELECT_COLS
    );
    let rows = sqlx::query_as(&sql)
        .bind(&kw)
        .fetch_all(actor.pool(&state))
        .await?;
    Ok(Json(rows))
}

pub async fn export_products_csv(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Response> {
    actor.require_perm("mdm:product:view")?;
    let sql = format!(
        "SELECT {} FROM products p LEFT JOIN manufacturers m ON m.id = p.manufacturer_id ORDER BY p.code ASC",
        PRODUCT_SELECT_COLS
    );
    let rows: Vec<ProductRow> = sqlx::query_as(&sql)
        .fetch_all(actor.pool(&state))
        .await?;

    let mut csv = String::from("\u{FEFF}编码,助记码,器械名称,通用名,规格,型号,单位,包装规格,大包装单位,包装换算率,管理类别,器械类型,生产厂家,注册人,注册证号,注册证有效期,生产许可证号,UDI/DI码,税率%,参考进价,参考售价,零售指导价,储运条件,默认货位,冷链,植介入,重点养护,近效期预警天数,首营状态\n");
    for r in rows {
        csv.push_str(&format!(
            "\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"\n",
            esc_csv(&r.code),
            esc_csv(r.pinyin_code.as_deref().unwrap_or("")),
            esc_csv(&r.name),
            esc_csv(r.generic_name.as_deref().unwrap_or("")),
            esc_csv(r.spec.as_deref().unwrap_or("")),
            esc_csv(r.model.as_deref().unwrap_or("")),
            esc_csv(&r.unit),
            esc_csv(r.pack_spec.as_deref().unwrap_or("")),
            esc_csv(r.pack_unit.as_deref().unwrap_or("")),
            r.pack_rate,
            esc_csv(&r.manage_class),
            esc_csv(&r.device_type),
            esc_csv(r.manufacturer_name.as_deref().unwrap_or("")),
            esc_csv(r.registrant_name.as_deref().unwrap_or("")),
            esc_csv(r.reg_cert_no.as_deref().unwrap_or("")),
            r.reg_cert_expiry.map(|d| d.to_string()).unwrap_or_default(),
            esc_csv(r.mfg_license_no.as_deref().unwrap_or("")),
            esc_csv(r.di_code.as_deref().unwrap_or("")),
            r.default_tax_rate,
            r.purchase_price.map(|d| d.to_string()).unwrap_or_default(),
            r.sale_price.map(|d| d.to_string()).unwrap_or_default(),
            r.retail_price,
            esc_csv(&r.storage_condition),
            esc_csv(r.default_bin_code.as_deref().unwrap_or("")),
            if r.is_cold_chain { "是" } else { "否" },
            if r.is_implantable { "是" } else { "否" },
            if r.is_key_maintenance { "是" } else { "否" },
            r.expiry_near_days,
            r.first_business_status
        ));
    }

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"products.csv\""),
        ],
        csv,
    )
        .into_response())
}

fn esc_csv(s: &str) -> String {
    s.replace('"', "\"\"")
}

pub async fn create_product(State(state): State<AppState>, actor: AuthUser, Json(req): Json<UpsertProductReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:product:manage")?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO products
            (id, code, name, generic_name, spec, model, unit, category_code, manufacturer_id, registrant_name,
             reg_cert_no, reg_cert_expiry, reg_cert_warn_days, di_code, storage_condition,
             is_cold_chain, is_key_maintenance, is_implantable, shelf_life_months, expiry_near_days,
             purchase_price, sale_price, tax_code,
             pinyin_code, barcode, pack_spec, pack_unit, pack_rate, pack_discount,
             contract_manufacturer, mfg_license_no, mfg_license_expiry, manage_class, device_type,
             quality_standard, business_scope, approval_doc_note, inner_pack_material, intended_use,
             default_zone_name, default_bin_code, reject_days, maintain_cycle_days, maintain_warn_days,
             transport_hours, udi_rule_code, pack_level, next_pack_qty, next_pack_di,
             disable_expiry_offset, default_tax_rate, retail_price,
             first_business_status, remark, is_active)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,
                   $24,$25,$26,$27,$28,$29,$30,$31,$32,$33,$34,$35,$36,$37,$38,$39,$40,$41,$42,$43,$44,
                   $45,$46,$47,$48,$49,$50,$51,$52,'APPROVED',$53,$54)"#,
    )
    .bind(id)
    .bind(req.code.trim())
    .bind(req.name.trim())
    .bind(req.generic_name.as_deref())
    .bind(req.spec.as_deref())
    .bind(req.model.as_deref())
    .bind(req.unit.as_deref().unwrap_or("盒"))
    .bind(req.category_code.as_deref())
    .bind(req.manufacturer_id)
    .bind(req.registrant_name.as_deref())
    .bind(req.reg_cert_no.as_deref())
    .bind(req.reg_cert_expiry)
    .bind(req.reg_cert_warn_days.unwrap_or(90))
    .bind(req.di_code.as_deref())
    .bind(req.storage_condition.as_deref().unwrap_or("NORMAL"))
    .bind(req.is_cold_chain.unwrap_or(false))
    .bind(req.is_key_maintenance.unwrap_or(false))
    .bind(req.is_implantable.unwrap_or(false))
    .bind(req.shelf_life_months)
    .bind(req.expiry_near_days.unwrap_or(180))
    .bind(req.purchase_price)
    .bind(req.sale_price)
    .bind(req.tax_code.as_deref())
    .bind(req.pinyin_code.as_deref())
    .bind(req.barcode.as_deref())
    .bind(req.pack_spec.as_deref())
    .bind(req.pack_unit.as_deref())
    .bind(req.pack_rate.unwrap_or(Decimal::ONE))
    .bind(req.pack_discount.unwrap_or(Decimal::from(100)))
    .bind(req.contract_manufacturer.as_deref())
    .bind(req.mfg_license_no.as_deref())
    .bind(req.mfg_license_expiry)
    .bind(req.manage_class.as_deref().unwrap_or("II"))
    .bind(req.device_type.as_deref().unwrap_or("普通器械"))
    .bind(req.quality_standard.as_deref())
    .bind(req.business_scope.as_deref())
    .bind(req.approval_doc_note.as_deref())
    .bind(req.inner_pack_material.as_deref())
    .bind(req.intended_use.as_deref())
    .bind(req.default_zone_name.as_deref())
    .bind(req.default_bin_code.as_deref())
    .bind(req.reject_days.unwrap_or(0))
    .bind(req.maintain_cycle_days.unwrap_or(90))
    .bind(req.maintain_warn_days.unwrap_or(15))
    .bind(req.transport_hours)
    .bind(req.udi_rule_code.as_deref())
    .bind(req.pack_level.as_deref().or(Some("BASE")))
    .bind(req.next_pack_qty)
    .bind(req.next_pack_di.as_deref())
    .bind(req.disable_expiry_offset.unwrap_or(false))
    .bind(req.default_tax_rate.unwrap_or(Decimal::from(13)))
    .bind(req.retail_price.unwrap_or(Decimal::ZERO))
    .bind(req.remark.as_deref())
    .bind(req.is_active.unwrap_or(true))
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "product", Some(id.to_string()), None, Some(json!({ "code": req.code, "name": req.name, "reg_cert_no": req.reg_cert_no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "器械品种已创建" })))
}

pub async fn update_product(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<UpsertProductReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:product:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"UPDATE products SET name=$1, generic_name=$2, spec=$3, model=$4, unit=$5, category_code=$6,
           manufacturer_id=$7, registrant_name=$8, reg_cert_no=$9, reg_cert_expiry=$10, reg_cert_warn_days=$11,
           di_code=$12, storage_condition=$13, is_cold_chain=$14, is_key_maintenance=$15, is_implantable=$16,
           shelf_life_months=$17, expiry_near_days=$18, purchase_price=$19, sale_price=$20, tax_code=$21,
           pinyin_code=$22, barcode=$23, pack_spec=$24, pack_unit=$25, pack_rate=$26, pack_discount=$27,
           contract_manufacturer=$28, mfg_license_no=$29, mfg_license_expiry=$30, manage_class=$31, device_type=$32,
           quality_standard=$33, business_scope=$34, approval_doc_note=$35, inner_pack_material=$36, intended_use=$37,
           default_zone_name=$38, default_bin_code=$39, reject_days=$40, maintain_cycle_days=$41, maintain_warn_days=$42,
           transport_hours=$43, udi_rule_code=$44, pack_level=$45, next_pack_qty=$46, next_pack_di=$47,
           disable_expiry_offset=$48, default_tax_rate=$49, retail_price=$50,
           remark=$51, is_active=$52, updated_at=NOW()
           WHERE id=$53"#,
    )
    .bind(req.name.trim())
    .bind(req.generic_name.as_deref())
    .bind(req.spec.as_deref())
    .bind(req.model.as_deref())
    .bind(req.unit.as_deref().unwrap_or("盒"))
    .bind(req.category_code.as_deref())
    .bind(req.manufacturer_id)
    .bind(req.registrant_name.as_deref())
    .bind(req.reg_cert_no.as_deref())
    .bind(req.reg_cert_expiry)
    .bind(req.reg_cert_warn_days.unwrap_or(90))
    .bind(req.di_code.as_deref())
    .bind(req.storage_condition.as_deref().unwrap_or("NORMAL"))
    .bind(req.is_cold_chain.unwrap_or(false))
    .bind(req.is_key_maintenance.unwrap_or(false))
    .bind(req.is_implantable.unwrap_or(false))
    .bind(req.shelf_life_months)
    .bind(req.expiry_near_days.unwrap_or(180))
    .bind(req.purchase_price)
    .bind(req.sale_price)
    .bind(req.tax_code.as_deref())
    .bind(req.pinyin_code.as_deref())
    .bind(req.barcode.as_deref())
    .bind(req.pack_spec.as_deref())
    .bind(req.pack_unit.as_deref())
    .bind(req.pack_rate.unwrap_or(Decimal::ONE))
    .bind(req.pack_discount.unwrap_or(Decimal::from(100)))
    .bind(req.contract_manufacturer.as_deref())
    .bind(req.mfg_license_no.as_deref())
    .bind(req.mfg_license_expiry)
    .bind(req.manage_class.as_deref().unwrap_or("II"))
    .bind(req.device_type.as_deref().unwrap_or("普通器械"))
    .bind(req.quality_standard.as_deref())
    .bind(req.business_scope.as_deref())
    .bind(req.approval_doc_note.as_deref())
    .bind(req.inner_pack_material.as_deref())
    .bind(req.intended_use.as_deref())
    .bind(req.default_zone_name.as_deref())
    .bind(req.default_bin_code.as_deref())
    .bind(req.reject_days.unwrap_or(0))
    .bind(req.maintain_cycle_days.unwrap_or(90))
    .bind(req.maintain_warn_days.unwrap_or(15))
    .bind(req.transport_hours)
    .bind(req.udi_rule_code.as_deref())
    .bind(req.pack_level.as_deref().or(Some("BASE")))
    .bind(req.next_pack_qty)
    .bind(req.next_pack_di.as_deref())
    .bind(req.disable_expiry_offset.unwrap_or(false))
    .bind(req.default_tax_rate.unwrap_or(Decimal::from(13)))
    .bind(req.retail_price.unwrap_or(Decimal::ZERO))
    .bind(req.remark.as_deref())
    .bind(req.is_active.unwrap_or(true))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "product", Some(id.to_string()), None, Some(json!({ "name": req.name, "reg_cert_expiry": req.reg_cert_expiry }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "器械品种已更新" })))
}

pub async fn delete_product(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:product:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("DELETE FROM products WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DELETE", "product", Some(id.to_string()), None, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "器械品种已删除" })))
}

// ===== 4.1 商品 CSV 批量导入 (GetExeclToGood) =====

pub async fn download_products_template(actor: AuthUser) -> ApiResult<Response> {
    actor.require_perm("mdm:product:view")?;
    let csv = "\u{FEFF}code,name,spec,unit,reg_cert_no,reg_cert_expiry,di_code,storage_condition,tax_code,purchase_price,sale_price\nIMP-001,医用无菌纱布块,10cm*10cm,包,粤械注准20262140001,2030-12-31,06909999000011,NORMAL,1090601140000000000,12.50,25.00\n";
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"products_import_template.csv\""),
        ],
        csv,
    )
        .into_response())
}

#[derive(Debug, Deserialize)]
pub struct ImportProductsReq {
    pub csv_text: String,
    pub dry_run: Option<bool>,
}

pub async fn import_products_csv(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<ImportProductsReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:product:manage")?;
    let dry_run = req.dry_run.unwrap_or(false);
    let cleaned = req.csv_text.trim_start_matches('\u{FEFF}');
    let mut lines = cleaned.lines().map(str::trim).filter(|l| !l.is_empty());
    let _header = lines.next().ok_or_else(|| ApiError::BadRequest("CSV 内容为空".to_string()))?;

    let mut preview_rows = Vec::new();
    let mut ok_count = 0usize;
    let mut err_count = 0usize;
    let mut tx = actor.pool(&state).begin().await?;

    for (idx, line) in lines.enumerate() {
        let cols: Vec<&str> = line.split(',').map(|c| c.trim().trim_matches('"')).collect();
        let row_num = idx + 2;
        if cols.len() < 2 || cols[0].is_empty() || cols[1].is_empty() {
            err_count += 1;
            preview_rows.push(json!({ "row": row_num, "status": "ERROR", "message": "缺少必填字段 code 或 name" }));
            continue;
        }
        let code = cols[0];
        let name = cols[1];
        let spec = cols.get(2).copied().filter(|s| !s.is_empty());
        let unit = cols.get(3).copied().filter(|s| !s.is_empty()).unwrap_or("盒");
        let reg_no = cols.get(4).copied().filter(|s| !s.is_empty());
        let reg_exp_raw = cols.get(5).copied().filter(|s| !s.is_empty());
        let reg_exp = match reg_exp_raw {
            Some(s) => match NaiveDate::parse_from_str(s, "%Y-%m-%d") {
                Ok(d) => Some(d),
                Err(_) => {
                    err_count += 1;
                    preview_rows.push(json!({ "row": row_num, "code": code, "status": "ERROR", "message": format!("注册证效期格式错误: {}（需 YYYY-MM-DD）", s) }));
                    continue;
                }
            },
            None => None,
        };
        let di = cols.get(6).copied().filter(|s| !s.is_empty());
        let storage = cols.get(7).copied().filter(|s| !s.is_empty()).unwrap_or("NORMAL");
        let tax_code = cols.get(8).copied().filter(|s| !s.is_empty());
        let pur_price = cols.get(9).and_then(|s| s.parse::<Decimal>().ok());
        let sale_price = cols.get(10).and_then(|s| s.parse::<Decimal>().ok());

        if !dry_run {
            sqlx::query(
                r#"INSERT INTO products (id, code, name, spec, unit, reg_cert_no, reg_cert_expiry, di_code, storage_condition, tax_code, purchase_price, sale_price, first_business_status, is_active)
                   VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,'APPROVED',TRUE)
                   ON CONFLICT (code) DO UPDATE SET
                       name=EXCLUDED.name, spec=COALESCE(EXCLUDED.spec,products.spec), unit=EXCLUDED.unit,
                       reg_cert_no=COALESCE(EXCLUDED.reg_cert_no,products.reg_cert_no),
                       reg_cert_expiry=COALESCE(EXCLUDED.reg_cert_expiry,products.reg_cert_expiry),
                       di_code=COALESCE(EXCLUDED.di_code,products.di_code),
                       storage_condition=EXCLUDED.storage_condition,
                       tax_code=COALESCE(EXCLUDED.tax_code,products.tax_code),
                       purchase_price=COALESCE(EXCLUDED.purchase_price,products.purchase_price),
                       sale_price=COALESCE(EXCLUDED.sale_price,products.sale_price),
                       updated_at=NOW()"#,
            )
            .bind(Uuid::new_v4()).bind(code).bind(name).bind(spec).bind(unit).bind(reg_no).bind(reg_exp)
            .bind(di).bind(storage).bind(tax_code).bind(pur_price).bind(sale_price)
            .execute(&mut *tx).await?;
        }

        ok_count += 1;
        preview_rows.push(json!({ "row": row_num, "code": code, "name": name, "status": "OK", "message": if dry_run { "预检通过" } else { "已导入" } }));
    }

    if !dry_run && ok_count > 0 {
        record_user_audit_tx(&mut tx, &actor, "IMPORT_CSV", "product", None, None, Some(json!({ "ok_count": ok_count, "err_count": err_count }))).await?;
        tx.commit().await?;
    }

    Ok(Json(json!({
        "dry_run": dry_run,
        "ok_count": ok_count,
        "err_count": err_count,
        "rows": preview_rows,
        "message": if dry_run {
            format!("预检完成：通过 {} 行，错误 {} 行", ok_count, err_count)
        } else {
            format!("批量导入完成：成功 {} 行，跳过错误 {} 行", ok_count, err_count)
        }
    })))
}

// ===== 4.2 证照对照表 (TreeZzDzb / SuppZzDzb / ClntZzDzb) =====

#[derive(Debug, Deserialize)]
pub struct LicenseMatrixReq {
    pub subject_type: String,
    pub device_class: Option<String>,
    pub license_name: String,
    pub is_required: Option<bool>,
    pub block_on_exp: Option<bool>,
    pub warn_days: Option<i32>,
    pub remark: Option<String>,
}

pub async fn list_license_matrix(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["mdm:license:view", "mdm:product:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, String, bool, bool, i32, Option<String>)> =
        sqlx::query_as("SELECT id, subject_type, device_class, license_name, is_required, block_on_exp, warn_days, remark FROM license_check_matrix ORDER BY subject_type, device_class, license_name")
            .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, st, dc, ln, req, blk, wd, rem)| json!({
        "id": id, "subject_type": st, "device_class": dc, "license_name": ln,
        "is_required": req, "block_on_exp": blk, "warn_days": wd, "remark": rem
    })).collect()))
}

pub async fn create_license_matrix(State(state): State<AppState>, actor: AuthUser, Json(req): Json<LicenseMatrixReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:license:manage")?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO license_check_matrix (id, subject_type, device_class, license_name, is_required, block_on_exp, warn_days, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(id).bind(&req.subject_type).bind(req.device_class.as_deref().unwrap_or("ALL")).bind(req.license_name.trim())
        .bind(req.is_required.unwrap_or(true)).bind(req.block_on_exp.unwrap_or(true)).bind(req.warn_days.unwrap_or(90)).bind(req.remark.as_deref())
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "证照对照规则已新增" })))
}

pub async fn update_license_matrix(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<LicenseMatrixReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:license:manage")?;
    sqlx::query("UPDATE license_check_matrix SET subject_type=$1, device_class=$2, license_name=$3, is_required=$4, block_on_exp=$5, warn_days=$6, remark=$7 WHERE id=$8")
        .bind(&req.subject_type).bind(req.device_class.as_deref().unwrap_or("ALL")).bind(req.license_name.trim())
        .bind(req.is_required.unwrap_or(true)).bind(req.block_on_exp.unwrap_or(true)).bind(req.warn_days.unwrap_or(90)).bind(req.remark.as_deref()).bind(id)
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "证照对照规则已更新" })))
}

pub async fn delete_license_matrix(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:license:manage")?;
    sqlx::query("DELETE FROM license_check_matrix WHERE id=$1").bind(id).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "message": "已删除" })))
}

// ===== 4.3 税收编码分类 (Ssbh) =====

#[derive(Debug, Deserialize)]
pub struct TaxCodeReq {
    pub code: String,
    pub name: String,
    pub short_name: Option<String>,
    pub default_tax_rate: Option<Decimal>,
    pub description: Option<String>,
}

pub async fn list_tax_codes(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["mdm:product:view", "finance:invoice:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, Option<String>, Decimal, Option<String>)> =
        sqlx::query_as("SELECT id, code, name, short_name, default_tax_rate, description FROM tax_codes ORDER BY code")
            .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, c, n, sn, tr, d)| json!({
        "id": id, "code": c, "name": n, "short_name": sn, "default_tax_rate": tr, "description": d
    })).collect()))
}

pub async fn create_tax_code(State(state): State<AppState>, actor: AuthUser, Json(req): Json<TaxCodeReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:product:manage", "finance:invoice:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO tax_codes (id, code, name, short_name, default_tax_rate, description) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(id).bind(req.code.trim()).bind(req.name.trim()).bind(req.short_name.as_deref())
        .bind(req.default_tax_rate.unwrap_or(Decimal::from(13))).bind(req.description.as_deref())
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "税收编码已新增" })))
}

pub async fn update_tax_code(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<TaxCodeReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:product:manage", "finance:invoice:manage"])?;
    sqlx::query("UPDATE tax_codes SET name=$1, short_name=$2, default_tax_rate=$3, description=$4 WHERE id=$5")
        .bind(req.name.trim()).bind(req.short_name.as_deref()).bind(req.default_tax_rate.unwrap_or(Decimal::from(13))).bind(req.description.as_deref()).bind(id)
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "税收编码已更新" })))
}

pub async fn delete_tax_code(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:product:manage", "finance:invoice:manage"])?;
    sqlx::query("DELETE FROM tax_codes WHERE id=$1").bind(id).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "message": "已删除" })))
}

// ===== 5. 供应商（对齐金博 INFO_SUPP / SUPP 52 字段） =====

#[derive(Debug, Serialize, FromRow)]
pub struct SupplierRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub credit_code: Option<String>,
    pub address: Option<String>,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub bank_name: Option<String>,
    pub bank_account: Option<String>,
    pub biz_license_no: Option<String>,
    pub biz_license_expiry: Option<NaiveDate>,
    pub med_license_no: Option<String>,
    pub med_license_expiry: Option<NaiveDate>,
    pub license_warn_days: i32,
    pub has_delivery_note_sample: bool,
    pub sales_rep_name: Option<String>,
    pub sales_rep_id_card: Option<String>,
    pub sales_rep_auth_expiry: Option<NaiveDate>,
    pub quality_rating: String,
    pub pinyin_code: Option<String>,
    pub category_name: Option<String>,
    pub company_type: Option<String>,
    pub legal_rep: Option<String>,
    pub qa_director: Option<String>,
    pub warehouse_address: Option<String>,
    pub fax: Option<String>,
    pub postal_code: Option<String>,
    pub credit_code_expiry: Option<NaiveDate>,
    pub gsp_cert_no: Option<String>,
    pub gsp_cert_expiry: Option<NaiveDate>,
    pub quality_agreement_expiry: Option<NaiveDate>,
    pub has_seal_sample: bool,
    pub has_bank_permit: bool,
    pub bank_account_name: Option<String>,
    pub proposed_products: Option<String>,
    pub sales_rep_phone: Option<String>,
    pub pay_method: Option<String>,
    pub first_business_status: String,
    pub business_scope: Option<String>,
    pub remark: Option<String>,
    pub is_active: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertSupplierReq {
    pub code: String,
    pub name: String,
    pub credit_code: Option<String>,
    pub address: Option<String>,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub bank_name: Option<String>,
    pub bank_account: Option<String>,
    pub biz_license_no: Option<String>,
    pub biz_license_expiry: Option<NaiveDate>,
    pub med_license_no: Option<String>,
    pub med_license_expiry: Option<NaiveDate>,
    pub license_warn_days: Option<i32>,
    pub has_delivery_note_sample: Option<bool>,
    pub sales_rep_name: Option<String>,
    pub sales_rep_id_card: Option<String>,
    pub sales_rep_auth_expiry: Option<NaiveDate>,
    pub quality_rating: Option<String>,
    pub pinyin_code: Option<String>,
    pub category_name: Option<String>,
    pub company_type: Option<String>,
    pub legal_rep: Option<String>,
    pub qa_director: Option<String>,
    pub warehouse_address: Option<String>,
    pub fax: Option<String>,
    pub postal_code: Option<String>,
    pub credit_code_expiry: Option<NaiveDate>,
    pub gsp_cert_no: Option<String>,
    pub gsp_cert_expiry: Option<NaiveDate>,
    pub quality_agreement_expiry: Option<NaiveDate>,
    pub has_seal_sample: Option<bool>,
    pub has_bank_permit: Option<bool>,
    pub bank_account_name: Option<String>,
    pub proposed_products: Option<String>,
    pub sales_rep_phone: Option<String>,
    pub pay_method: Option<String>,
    pub business_scope: Option<String>,
    pub remark: Option<String>,
    pub is_active: Option<bool>,
}

pub async fn list_suppliers(State(state): State<AppState>, actor: AuthUser, Query(q): Query<KeywordQuery>) -> ApiResult<Json<Vec<SupplierRow>>> {
    actor.require_perm("mdm:supplier:view")?;
    let kw = q.keyword.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|s| format!("%{}%", s));
    let rows = sqlx::query_as(
        r#"SELECT id, code, name, credit_code, address, contact_name, contact_phone, bank_name, bank_account,
                  biz_license_no, biz_license_expiry, med_license_no, med_license_expiry, license_warn_days,
                  has_delivery_note_sample, sales_rep_name, sales_rep_id_card, sales_rep_auth_expiry,
                  quality_rating,
                  pinyin_code, category_name, company_type, legal_rep, qa_director, warehouse_address,
                  fax, postal_code, credit_code_expiry, gsp_cert_no, gsp_cert_expiry, quality_agreement_expiry,
                  has_seal_sample, has_bank_permit, bank_account_name, proposed_products, sales_rep_phone, pay_method,
                  first_business_status, business_scope, remark, is_active, updated_at
           FROM suppliers
           WHERE ($1::TEXT IS NULL OR code ILIKE $1 OR name ILIKE $1 OR COALESCE(pinyin_code,'') ILIKE $1)
           ORDER BY code ASC"#,
    )
    .bind(&kw)
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(rows))
}

pub async fn create_supplier(State(state): State<AppState>, actor: AuthUser, Json(req): Json<UpsertSupplierReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:supplier:manage")?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO suppliers (id, code, name, credit_code, address, contact_name, contact_phone, bank_name, bank_account,
           biz_license_no, biz_license_expiry, med_license_no, med_license_expiry, license_warn_days,
           has_delivery_note_sample, sales_rep_name, sales_rep_id_card, sales_rep_auth_expiry,
           quality_rating,
           pinyin_code, category_name, company_type, legal_rep, qa_director, warehouse_address,
           fax, postal_code, credit_code_expiry, gsp_cert_no, gsp_cert_expiry, quality_agreement_expiry,
           has_seal_sample, has_bank_permit, bank_account_name, proposed_products, sales_rep_phone, pay_method,
           first_business_status, business_scope, remark, is_active)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,
                   $20,$21,$22,$23,$24,$25,$26,$27,$28,$29,$30,$31,$32,$33,$34,$35,$36,$37,
                   'APPROVED',$38,$39,$40)"#,
    )
    .bind(id)
    .bind(req.code.trim())
    .bind(req.name.trim())
    .bind(req.credit_code.as_deref())
    .bind(req.address.as_deref())
    .bind(req.contact_name.as_deref())
    .bind(req.contact_phone.as_deref())
    .bind(req.bank_name.as_deref())
    .bind(req.bank_account.as_deref())
    .bind(req.biz_license_no.as_deref())
    .bind(req.biz_license_expiry)
    .bind(req.med_license_no.as_deref())
    .bind(req.med_license_expiry)
    .bind(req.license_warn_days.unwrap_or(90))
    .bind(req.has_delivery_note_sample.unwrap_or(false))
    .bind(req.sales_rep_name.as_deref())
    .bind(req.sales_rep_id_card.as_deref())
    .bind(req.sales_rep_auth_expiry)
    .bind(req.quality_rating.as_deref().unwrap_or("A"))
    .bind(req.pinyin_code.as_deref())
    .bind(req.category_name.as_deref())
    .bind(req.company_type.as_deref().or(Some("经营企业")))
    .bind(req.legal_rep.as_deref())
    .bind(req.qa_director.as_deref())
    .bind(req.warehouse_address.as_deref())
    .bind(req.fax.as_deref())
    .bind(req.postal_code.as_deref())
    .bind(req.credit_code_expiry)
    .bind(req.gsp_cert_no.as_deref())
    .bind(req.gsp_cert_expiry)
    .bind(req.quality_agreement_expiry)
    .bind(req.has_seal_sample.unwrap_or(false))
    .bind(req.has_bank_permit.unwrap_or(false))
    .bind(req.bank_account_name.as_deref())
    .bind(req.proposed_products.as_deref())
    .bind(req.sales_rep_phone.as_deref())
    .bind(req.pay_method.as_deref().or(Some("BANK")))
    .bind(req.business_scope.as_deref())
    .bind(req.remark.as_deref())
    .bind(req.is_active.unwrap_or(true))
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "supplier", Some(id.to_string()), None, Some(json!({ "code": req.code, "name": req.name }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "供应商已创建" })))
}

pub async fn update_supplier(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<UpsertSupplierReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:supplier:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"UPDATE suppliers SET name=$1, credit_code=$2, address=$3, contact_name=$4, contact_phone=$5,
           bank_name=$6, bank_account=$7, biz_license_no=$8, biz_license_expiry=$9, med_license_no=$10, med_license_expiry=$11,
           license_warn_days=$12, has_delivery_note_sample=$13, sales_rep_name=$14, sales_rep_id_card=$15, sales_rep_auth_expiry=$16,
           quality_rating=$17,
           pinyin_code=$18, category_name=$19, company_type=$20, legal_rep=$21, qa_director=$22, warehouse_address=$23,
           fax=$24, postal_code=$25, credit_code_expiry=$26, gsp_cert_no=$27, gsp_cert_expiry=$28, quality_agreement_expiry=$29,
           has_seal_sample=$30, has_bank_permit=$31, bank_account_name=$32, proposed_products=$33, sales_rep_phone=$34, pay_method=$35,
           business_scope=$36, remark=$37, is_active=$38, updated_at=NOW() WHERE id=$39"#,
    )
    .bind(req.name.trim())
    .bind(req.credit_code.as_deref())
    .bind(req.address.as_deref())
    .bind(req.contact_name.as_deref())
    .bind(req.contact_phone.as_deref())
    .bind(req.bank_name.as_deref())
    .bind(req.bank_account.as_deref())
    .bind(req.biz_license_no.as_deref())
    .bind(req.biz_license_expiry)
    .bind(req.med_license_no.as_deref())
    .bind(req.med_license_expiry)
    .bind(req.license_warn_days.unwrap_or(90))
    .bind(req.has_delivery_note_sample.unwrap_or(false))
    .bind(req.sales_rep_name.as_deref())
    .bind(req.sales_rep_id_card.as_deref())
    .bind(req.sales_rep_auth_expiry)
    .bind(req.quality_rating.as_deref().unwrap_or("A"))
    .bind(req.pinyin_code.as_deref())
    .bind(req.category_name.as_deref())
    .bind(req.company_type.as_deref().or(Some("经营企业")))
    .bind(req.legal_rep.as_deref())
    .bind(req.qa_director.as_deref())
    .bind(req.warehouse_address.as_deref())
    .bind(req.fax.as_deref())
    .bind(req.postal_code.as_deref())
    .bind(req.credit_code_expiry)
    .bind(req.gsp_cert_no.as_deref())
    .bind(req.gsp_cert_expiry)
    .bind(req.quality_agreement_expiry)
    .bind(req.has_seal_sample.unwrap_or(false))
    .bind(req.has_bank_permit.unwrap_or(false))
    .bind(req.bank_account_name.as_deref())
    .bind(req.proposed_products.as_deref())
    .bind(req.sales_rep_phone.as_deref())
    .bind(req.pay_method.as_deref().or(Some("BANK")))
    .bind(req.business_scope.as_deref())
    .bind(req.remark.as_deref())
    .bind(req.is_active.unwrap_or(true))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "supplier", Some(id.to_string()), None, Some(json!({ "name": req.name, "is_active": req.is_active }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "供应商已更新" })))
}

pub async fn delete_supplier(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:supplier:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("DELETE FROM suppliers WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DELETE", "supplier", Some(id.to_string()), None, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "供应商已删除" })))
}

// ===== 6. 客户（对齐金博 INFO_CLNT / CLNT 52 字段） =====

#[derive(Debug, Serialize, FromRow)]
pub struct CustomerRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub customer_type: String,
    pub credit_code: Option<String>,
    pub address: Option<String>,
    pub shipping_address: Option<String>,
    pub invoice_info: Option<String>,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub biz_license_no: Option<String>,
    pub biz_license_expiry: Option<NaiveDate>,
    pub med_license_no: Option<String>,
    pub med_license_expiry: Option<NaiveDate>,
    pub license_warn_days: i32,
    pub usage_requirement: Option<String>,
    pub credit_limit: Decimal,
    pub payment_days: i32,
    pub pinyin_code: Option<String>,
    pub category_name: Option<String>,
    pub legal_rep: Option<String>,
    pub qa_director: Option<String>,
    pub warehouse_address: Option<String>,
    pub fax: Option<String>,
    pub postal_code: Option<String>,
    pub credit_code_expiry: Option<NaiveDate>,
    pub gsp_cert_no: Option<String>,
    pub gsp_cert_expiry: Option<NaiveDate>,
    pub medical_inst_license_no: Option<String>,
    pub medical_inst_license_expiry: Option<NaiveDate>,
    pub filing_no: Option<String>,
    pub buyer_name: Option<String>,
    pub buyer_phone: Option<String>,
    pub buyer_id_card: Option<String>,
    pub buyer_auth_expiry: Option<NaiveDate>,
    pub picker_name: Option<String>,
    pub picker_phone: Option<String>,
    pub picker_id_card: Option<String>,
    pub picker_auth_expiry: Option<NaiveDate>,
    pub business_scope: Option<String>,
    pub region_name: Option<String>,
    pub pay_method: Option<String>,
    pub first_business_status: String,
    pub remark: Option<String>,
    pub is_active: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertCustomerReq {
    pub code: String,
    pub name: String,
    pub customer_type: Option<String>,
    pub credit_code: Option<String>,
    pub address: Option<String>,
    pub shipping_address: Option<String>,
    pub invoice_info: Option<String>,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub biz_license_no: Option<String>,
    pub biz_license_expiry: Option<NaiveDate>,
    pub med_license_no: Option<String>,
    pub med_license_expiry: Option<NaiveDate>,
    pub license_warn_days: Option<i32>,
    pub usage_requirement: Option<String>,
    pub credit_limit: Option<Decimal>,
    pub payment_days: Option<i32>,
    pub pinyin_code: Option<String>,
    pub category_name: Option<String>,
    pub legal_rep: Option<String>,
    pub qa_director: Option<String>,
    pub warehouse_address: Option<String>,
    pub fax: Option<String>,
    pub postal_code: Option<String>,
    pub credit_code_expiry: Option<NaiveDate>,
    pub gsp_cert_no: Option<String>,
    pub gsp_cert_expiry: Option<NaiveDate>,
    pub medical_inst_license_no: Option<String>,
    pub medical_inst_license_expiry: Option<NaiveDate>,
    pub filing_no: Option<String>,
    pub buyer_name: Option<String>,
    pub buyer_phone: Option<String>,
    pub buyer_id_card: Option<String>,
    pub buyer_auth_expiry: Option<NaiveDate>,
    pub picker_name: Option<String>,
    pub picker_phone: Option<String>,
    pub picker_id_card: Option<String>,
    pub picker_auth_expiry: Option<NaiveDate>,
    pub business_scope: Option<String>,
    pub region_name: Option<String>,
    pub pay_method: Option<String>,
    pub remark: Option<String>,
    pub is_active: Option<bool>,
}

pub async fn list_customers(State(state): State<AppState>, actor: AuthUser, Query(q): Query<KeywordQuery>) -> ApiResult<Json<Vec<CustomerRow>>> {
    actor.require_perm("mdm:customer:view")?;
    let kw = q.keyword.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|s| format!("%{}%", s));
    let rows = sqlx::query_as(
        r#"SELECT id, code, name, customer_type, credit_code, address, shipping_address, invoice_info,
                  contact_name, contact_phone, biz_license_no, biz_license_expiry, med_license_no, med_license_expiry,
                  license_warn_days, usage_requirement, credit_limit, payment_days,
                  pinyin_code, category_name, legal_rep, qa_director, warehouse_address, fax, postal_code,
                  credit_code_expiry, gsp_cert_no, gsp_cert_expiry, medical_inst_license_no, medical_inst_license_expiry,
                  filing_no, buyer_name, buyer_phone, buyer_id_card, buyer_auth_expiry,
                  picker_name, picker_phone, picker_id_card, picker_auth_expiry, business_scope, region_name, pay_method,
                  first_business_status, remark, is_active, updated_at
           FROM customers
           WHERE ($1::TEXT IS NULL OR code ILIKE $1 OR name ILIKE $1 OR COALESCE(pinyin_code,'') ILIKE $1)
           ORDER BY code ASC"#,
    )
    .bind(&kw)
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(rows))
}

pub async fn create_customer(State(state): State<AppState>, actor: AuthUser, Json(req): Json<UpsertCustomerReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:customer:manage")?;
    let ctype = req.customer_type.as_deref().unwrap_or("HOSPITAL");
    if matches!(ctype, "RESEARCH" | "OTHER") && req.usage_requirement.as_deref().map(str::trim).unwrap_or("").is_empty() {
        return Err(ApiError::unprocessable("科研机构/其他单位必须填写「使用需求说明」", None));
    }
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO customers (id, code, name, customer_type, credit_code, address, shipping_address, invoice_info,
           contact_name, contact_phone, biz_license_no, biz_license_expiry, med_license_no, med_license_expiry,
           license_warn_days, usage_requirement, credit_limit, payment_days,
           pinyin_code, category_name, legal_rep, qa_director, warehouse_address, fax, postal_code,
           credit_code_expiry, gsp_cert_no, gsp_cert_expiry, medical_inst_license_no, medical_inst_license_expiry,
           filing_no, buyer_name, buyer_phone, buyer_id_card, buyer_auth_expiry,
           picker_name, picker_phone, picker_id_card, picker_auth_expiry, business_scope, region_name, pay_method,
           first_business_status, remark, is_active)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,
                   $19,$20,$21,$22,$23,$24,$25,$26,$27,$28,$29,$30,$31,$32,$33,$34,$35,$36,$37,$38,$39,$40,$41,$42,
                   'APPROVED',$43,$44)"#,
    )
    .bind(id)
    .bind(req.code.trim())
    .bind(req.name.trim())
    .bind(ctype)
    .bind(req.credit_code.as_deref())
    .bind(req.address.as_deref())
    .bind(req.shipping_address.as_deref())
    .bind(req.invoice_info.as_deref())
    .bind(req.contact_name.as_deref())
    .bind(req.contact_phone.as_deref())
    .bind(req.biz_license_no.as_deref())
    .bind(req.biz_license_expiry)
    .bind(req.med_license_no.as_deref())
    .bind(req.med_license_expiry)
    .bind(req.license_warn_days.unwrap_or(90))
    .bind(req.usage_requirement.as_deref())
    .bind(req.credit_limit.unwrap_or(Decimal::ZERO))
    .bind(req.payment_days.unwrap_or(30))
    .bind(req.pinyin_code.as_deref())
    .bind(req.category_name.as_deref())
    .bind(req.legal_rep.as_deref())
    .bind(req.qa_director.as_deref())
    .bind(req.warehouse_address.as_deref())
    .bind(req.fax.as_deref())
    .bind(req.postal_code.as_deref())
    .bind(req.credit_code_expiry)
    .bind(req.gsp_cert_no.as_deref())
    .bind(req.gsp_cert_expiry)
    .bind(req.medical_inst_license_no.as_deref())
    .bind(req.medical_inst_license_expiry)
    .bind(req.filing_no.as_deref())
    .bind(req.buyer_name.as_deref())
    .bind(req.buyer_phone.as_deref())
    .bind(req.buyer_id_card.as_deref())
    .bind(req.buyer_auth_expiry)
    .bind(req.picker_name.as_deref())
    .bind(req.picker_phone.as_deref())
    .bind(req.picker_id_card.as_deref())
    .bind(req.picker_auth_expiry)
    .bind(req.business_scope.as_deref())
    .bind(req.region_name.as_deref())
    .bind(req.pay_method.as_deref().or(Some("BANK")))
    .bind(req.remark.as_deref())
    .bind(req.is_active.unwrap_or(true))
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "customer", Some(id.to_string()), None, Some(json!({ "code": req.code, "name": req.name, "type": ctype }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "客户档案已创建" })))
}

pub async fn update_customer(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<UpsertCustomerReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:customer:manage")?;
    let ctype = req.customer_type.as_deref().unwrap_or("HOSPITAL");
    if matches!(ctype, "RESEARCH" | "OTHER") && req.usage_requirement.as_deref().map(str::trim).unwrap_or("").is_empty() {
        return Err(ApiError::unprocessable("科研机构/其他单位必须填写「使用需求说明」", None));
    }
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"UPDATE customers SET name=$1, customer_type=$2, credit_code=$3, address=$4, shipping_address=$5, invoice_info=$6,
           contact_name=$7, contact_phone=$8, biz_license_no=$9, biz_license_expiry=$10, med_license_no=$11, med_license_expiry=$12,
           license_warn_days=$13, usage_requirement=$14, credit_limit=$15, payment_days=$16,
           pinyin_code=$17, category_name=$18, legal_rep=$19, qa_director=$20, warehouse_address=$21, fax=$22, postal_code=$23,
           credit_code_expiry=$24, gsp_cert_no=$25, gsp_cert_expiry=$26, medical_inst_license_no=$27, medical_inst_license_expiry=$28,
           filing_no=$29, buyer_name=$30, buyer_phone=$31, buyer_id_card=$32, buyer_auth_expiry=$33,
           picker_name=$34, picker_phone=$35, picker_id_card=$36, picker_auth_expiry=$37, business_scope=$38, region_name=$39, pay_method=$40,
           remark=$41, is_active=$42, updated_at=NOW() WHERE id=$43"#,
    )
    .bind(req.name.trim())
    .bind(ctype)
    .bind(req.credit_code.as_deref())
    .bind(req.address.as_deref())
    .bind(req.shipping_address.as_deref())
    .bind(req.invoice_info.as_deref())
    .bind(req.contact_name.as_deref())
    .bind(req.contact_phone.as_deref())
    .bind(req.biz_license_no.as_deref())
    .bind(req.biz_license_expiry)
    .bind(req.med_license_no.as_deref())
    .bind(req.med_license_expiry)
    .bind(req.license_warn_days.unwrap_or(90))
    .bind(req.usage_requirement.as_deref())
    .bind(req.credit_limit.unwrap_or(Decimal::ZERO))
    .bind(req.payment_days.unwrap_or(30))
    .bind(req.pinyin_code.as_deref())
    .bind(req.category_name.as_deref())
    .bind(req.legal_rep.as_deref())
    .bind(req.qa_director.as_deref())
    .bind(req.warehouse_address.as_deref())
    .bind(req.fax.as_deref())
    .bind(req.postal_code.as_deref())
    .bind(req.credit_code_expiry)
    .bind(req.gsp_cert_no.as_deref())
    .bind(req.gsp_cert_expiry)
    .bind(req.medical_inst_license_no.as_deref())
    .bind(req.medical_inst_license_expiry)
    .bind(req.filing_no.as_deref())
    .bind(req.buyer_name.as_deref())
    .bind(req.buyer_phone.as_deref())
    .bind(req.buyer_id_card.as_deref())
    .bind(req.buyer_auth_expiry)
    .bind(req.picker_name.as_deref())
    .bind(req.picker_phone.as_deref())
    .bind(req.picker_id_card.as_deref())
    .bind(req.picker_auth_expiry)
    .bind(req.business_scope.as_deref())
    .bind(req.region_name.as_deref())
    .bind(req.pay_method.as_deref().or(Some("BANK")))
    .bind(req.remark.as_deref())
    .bind(req.is_active.unwrap_or(true))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "customer", Some(id.to_string()), None, Some(json!({ "name": req.name, "type": ctype }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "客户档案已更新" })))
}

pub async fn delete_customer(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:customer:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("DELETE FROM customers WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DELETE", "customer", Some(id.to_string()), None, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "客户档案已删除" })))
}

// ===== 7. 承运商（对齐金博 CHYS） =====

#[derive(Debug, Serialize, FromRow)]
pub struct CarrierRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub biz_license_no: Option<String>,
    pub biz_license_expiry: Option<NaiveDate>,
    pub transport_license_no: Option<String>,
    pub transport_license_expiry: Option<NaiveDate>,
    pub license_warn_days: i32,
    pub transport_mode: String,
    pub insurance_rate: Decimal,
    pub deductible_amount: Decimal,
    pub fax: Option<String>,
    pub email: Option<String>,
    pub reg_address: Option<String>,
    pub tax_rate: Decimal,
    pub contract_info: Option<String>,
    pub auth_expiry: Option<NaiveDate>,
    pub first_business_status: String,
    pub remark: Option<String>,
    pub is_active: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertCarrierReq {
    pub code: String,
    pub name: String,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub biz_license_no: Option<String>,
    pub biz_license_expiry: Option<NaiveDate>,
    pub transport_license_no: Option<String>,
    pub transport_license_expiry: Option<NaiveDate>,
    pub license_warn_days: Option<i32>,
    pub transport_mode: Option<String>,
    pub insurance_rate: Option<Decimal>,
    pub deductible_amount: Option<Decimal>,
    pub fax: Option<String>,
    pub email: Option<String>,
    pub reg_address: Option<String>,
    pub tax_rate: Option<Decimal>,
    pub contract_info: Option<String>,
    pub auth_expiry: Option<NaiveDate>,
    pub remark: Option<String>,
    pub is_active: Option<bool>,
}

pub async fn list_carriers(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<CarrierRow>>> {
    actor.require_perm("mdm:carrier:view")?;
    let rows = sqlx::query_as(
        r#"SELECT id, code, name, contact_name, contact_phone, biz_license_no, biz_license_expiry,
                  transport_license_no, transport_license_expiry, license_warn_days, transport_mode,
                  insurance_rate, deductible_amount, fax, email, reg_address, tax_rate, contract_info, auth_expiry,
                  first_business_status, remark, is_active, updated_at
           FROM carriers ORDER BY code ASC"#,
    )
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(rows))
}

pub async fn create_carrier(State(state): State<AppState>, actor: AuthUser, Json(req): Json<UpsertCarrierReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:carrier:manage")?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO carriers (id, code, name, contact_name, contact_phone, biz_license_no, biz_license_expiry,
           transport_license_no, transport_license_expiry, license_warn_days, transport_mode,
           insurance_rate, deductible_amount, fax, email, reg_address, tax_rate, contract_info, auth_expiry,
           first_business_status, remark, is_active)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,'APPROVED',$20,$21)"#,
    )
    .bind(id)
    .bind(req.code.trim())
    .bind(req.name.trim())
    .bind(req.contact_name.as_deref())
    .bind(req.contact_phone.as_deref())
    .bind(req.biz_license_no.as_deref())
    .bind(req.biz_license_expiry)
    .bind(req.transport_license_no.as_deref())
    .bind(req.transport_license_expiry)
    .bind(req.license_warn_days.unwrap_or(90))
    .bind(req.transport_mode.as_deref().unwrap_or("NORMAL"))
    .bind(req.insurance_rate.unwrap_or(Decimal::ZERO))
    .bind(req.deductible_amount.unwrap_or(Decimal::ZERO))
    .bind(req.fax.as_deref())
    .bind(req.email.as_deref())
    .bind(req.reg_address.as_deref())
    .bind(req.tax_rate.unwrap_or(Decimal::from(9)))
    .bind(req.contract_info.as_deref())
    .bind(req.auth_expiry)
    .bind(req.remark.as_deref())
    .bind(req.is_active.unwrap_or(true))
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "carrier", Some(id.to_string()), None, Some(json!({ "code": req.code, "name": req.name }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "承运商已创建" })))
}

pub async fn update_carrier(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<UpsertCarrierReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:carrier:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"UPDATE carriers SET name=$1, contact_name=$2, contact_phone=$3, biz_license_no=$4, biz_license_expiry=$5,
           transport_license_no=$6, transport_license_expiry=$7, license_warn_days=$8, transport_mode=$9,
           insurance_rate=$10, deductible_amount=$11, fax=$12, email=$13, reg_address=$14, tax_rate=$15,
           contract_info=$16, auth_expiry=$17, remark=$18, is_active=$19, updated_at=NOW() WHERE id=$20"#,
    )
    .bind(req.name.trim())
    .bind(req.contact_name.as_deref())
    .bind(req.contact_phone.as_deref())
    .bind(req.biz_license_no.as_deref())
    .bind(req.biz_license_expiry)
    .bind(req.transport_license_no.as_deref())
    .bind(req.transport_license_expiry)
    .bind(req.license_warn_days.unwrap_or(90))
    .bind(req.transport_mode.as_deref().unwrap_or("NORMAL"))
    .bind(req.insurance_rate.unwrap_or(Decimal::ZERO))
    .bind(req.deductible_amount.unwrap_or(Decimal::ZERO))
    .bind(req.fax.as_deref())
    .bind(req.email.as_deref())
    .bind(req.reg_address.as_deref())
    .bind(req.tax_rate.unwrap_or(Decimal::from(9)))
    .bind(req.contract_info.as_deref())
    .bind(req.auth_expiry)
    .bind(req.remark.as_deref())
    .bind(req.is_active.unwrap_or(true))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    record_user_audit_tx(&mut tx, &actor, "UPDATE", "carrier", Some(id.to_string()), None, Some(json!({ "name": req.name }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "承运商已更新" })))
}

pub async fn delete_carrier(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("mdm:carrier:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("DELETE FROM carriers WHERE id = $1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "DELETE", "carrier", Some(id.to_string()), None, None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "承运商已删除" })))
}

// ===== 8. 仓库与质量分区 =====

#[derive(Debug, Serialize, FromRow)]
pub struct WarehouseRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub address: Option<String>,
    pub manager_id: Option<Uuid>,
    pub manager_name: Option<String>,
    pub is_active: bool,
    pub remark: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ZoneRow {
    pub id: Uuid,
    pub warehouse_id: Uuid,
    pub code: String,
    pub name: String,
    pub zone_type: String,
    pub color_label: String,
    pub is_sellable: bool,
    pub temp_min_c: Option<Decimal>,
    pub temp_max_c: Option<Decimal>,
    pub sort_order: i32,
    pub is_active: bool,
    pub remark: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct WarehouseWithZones {
    #[serde(flatten)]
    pub warehouse: WarehouseRow,
    pub zones: Vec<ZoneRow>,
}

pub async fn list_warehouses(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<WarehouseWithZones>>> {
    actor.require_any_perm(&["mdm:warehouse:view", "warehouse:inventory:view"])?;
    let pool = actor.pool(&state);
    let whs: Vec<WarehouseRow> = sqlx::query_as(
        r#"SELECT w.id, w.code, w.name, w.address, w.manager_id, u.real_name AS manager_name, w.is_active, w.remark
           FROM warehouses w LEFT JOIN users u ON u.id = w.manager_id ORDER BY w.code ASC"#,
    )
    .fetch_all(pool)
    .await?;
    let zones: Vec<ZoneRow> = sqlx::query_as(
        r#"SELECT id, warehouse_id, code, name, zone_type, color_label, is_sellable, temp_min_c, temp_max_c, sort_order, is_active, remark
           FROM warehouse_zones ORDER BY sort_order ASC, code ASC"#,
    )
    .fetch_all(pool)
    .await?;

    let out = whs
        .into_iter()
        .map(|w| {
            let zs = zones
                .iter()
                .filter(|z| z.warehouse_id == w.id)
                .map(|z| ZoneRow {
                    id: z.id,
                    warehouse_id: z.warehouse_id,
                    code: z.code.clone(),
                    name: z.name.clone(),
                    zone_type: z.zone_type.clone(),
                    color_label: z.color_label.clone(),
                    is_sellable: z.is_sellable,
                    temp_min_c: z.temp_min_c,
                    temp_max_c: z.temp_max_c,
                    sort_order: z.sort_order,
                    is_active: z.is_active,
                    remark: z.remark.clone(),
                })
                .collect();
            WarehouseWithZones { warehouse: w, zones: zs }
        })
        .collect();
    Ok(Json(out))
}

// ===== 9. 证照校验实时 API =====

#[derive(Debug, Deserialize)]
pub struct LicenseCheckQuery {
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
}

pub async fn check_licenses(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<LicenseCheckQuery>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:license:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let result = match (q.entity_type.as_deref(), q.entity_id) {
        (Some(et), Some(eid)) => check_single_entity_license(pool, et, eid).await?,
        _ => scan_all_license_issues(pool).await?,
    };
    Ok(Json(serde_json::to_value(result).unwrap_or(json!({}))))
}
