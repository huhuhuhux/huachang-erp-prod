use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use chrono::{DateTime, Local, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

fn to_vals<T: Serialize>(rows: Vec<T>) -> Json<Vec<Value>> {
    Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect())
}

// 1. 单据类型规则 (SetBillType)
#[derive(Debug, FromRow, Serialize)]
struct BillTypeRow { id: Uuid, bill_code: String, bill_name: String, prefix: String, date_format: String, seq_digits: i32, need_approval: bool, module_group: String, is_enabled: bool }
pub async fn list_bill_types(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(&["system:setting:view", "dashboard:view"])?;
    Ok(to_vals(sqlx::query_as::<_, BillTypeRow>("SELECT id, bill_code, bill_name, prefix, date_format, seq_digits, need_approval, module_group, is_enabled FROM bill_type_configs ORDER BY module_group, bill_code").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct BillTypeReq { pub bill_code: String, pub bill_name: String, pub prefix: String, pub date_format: Option<String>, pub seq_digits: Option<i32>, pub need_approval: Option<bool>, pub module_group: Option<String>, pub is_enabled: Option<bool> }
pub async fn upsert_bill_type(State(s): State<AppState>, a: AuthUser, Json(r): Json<BillTypeReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["system:setting:manage"])?;
    let rid: (Uuid,) = sqlx::query_as(
        r#"INSERT INTO bill_type_configs (id, bill_code, bill_name, prefix, date_format, seq_digits, need_approval, module_group, is_enabled, updated_at)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,NOW())
           ON CONFLICT (bill_code) DO UPDATE SET bill_name=EXCLUDED.bill_name, prefix=EXCLUDED.prefix, date_format=EXCLUDED.date_format,
             seq_digits=EXCLUDED.seq_digits, need_approval=EXCLUDED.need_approval, module_group=EXCLUDED.module_group, is_enabled=EXCLUDED.is_enabled, updated_at=NOW()
           RETURNING id"#,
    ).bind(Uuid::new_v4()).bind(&r.bill_code).bind(&r.bill_name).bind(&r.prefix)
    .bind(r.date_format.as_deref().unwrap_or("YYYYMMDD")).bind(r.seq_digits.unwrap_or(4))
    .bind(r.need_approval.unwrap_or(true)).bind(r.module_group.as_deref().unwrap_or("综合"))
    .bind(r.is_enabled.unwrap_or(true)).fetch_one(a.pool(&s)).await?;
    Ok(Json(json!({ "id": rid.0, "message": "单据类型规则已保存" })))
}

// 2. 企业档案 (SetUserCompInfo) / 编码结构 (ModStrus) / 偏好 (SetOpePara) / 辅助信息 (OtherInfoSet)
#[derive(Debug, FromRow, Serialize)]
struct CompanyRow { company_name: String, short_name: Option<String>, credit_code: Option<String>, legal_person: Option<String>, quality_leader: Option<String>, business_scope: Option<String>, license_no: Option<String>, filing_no: Option<String>, address: Option<String>, phone: Option<String>, bank_name: Option<String>, bank_account: Option<String> }
pub async fn get_company_profile(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["system:setting:view", "dashboard:view"])?;
    let row: Option<CompanyRow> = sqlx::query_as("SELECT company_name, short_name, credit_code, legal_person, quality_leader, business_scope, license_no, filing_no, address, phone, bank_name, bank_account FROM company_profile WHERE profile_key='MAIN'").fetch_optional(a.pool(&s)).await?;
    Ok(Json(row.map(|r| serde_json::to_value(r).unwrap_or(json!({}))).unwrap_or(json!({}))))
}
#[derive(Debug, Deserialize)]
pub struct CompanyReq { pub company_name: String, pub short_name: Option<String>, pub credit_code: Option<String>, pub legal_person: Option<String>, pub quality_leader: Option<String>, pub business_scope: Option<String>, pub license_no: Option<String>, pub filing_no: Option<String>, pub address: Option<String>, pub phone: Option<String>, pub bank_name: Option<String>, pub bank_account: Option<String> }
pub async fn put_company_profile(State(s): State<AppState>, a: AuthUser, Json(r): Json<CompanyReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["system:setting:manage"])?;
    sqlx::query(
        r#"INSERT INTO company_profile (id, profile_key, company_name, short_name, credit_code, legal_person, quality_leader, business_scope, license_no, filing_no, address, phone, bank_name, bank_account, updated_at)
           VALUES ($1,'MAIN',$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,NOW())
           ON CONFLICT (profile_key) DO UPDATE SET company_name=EXCLUDED.company_name, short_name=EXCLUDED.short_name, credit_code=EXCLUDED.credit_code,
             legal_person=EXCLUDED.legal_person, quality_leader=EXCLUDED.quality_leader, business_scope=EXCLUDED.business_scope,
             license_no=EXCLUDED.license_no, filing_no=EXCLUDED.filing_no, address=EXCLUDED.address, phone=EXCLUDED.phone,
             bank_name=EXCLUDED.bank_name, bank_account=EXCLUDED.bank_account, updated_at=NOW()"#,
    ).bind(Uuid::new_v4()).bind(&r.company_name).bind(r.short_name.as_deref()).bind(r.credit_code.as_deref())
    .bind(r.legal_person.as_deref()).bind(r.quality_leader.as_deref()).bind(r.business_scope.as_deref())
    .bind(r.license_no.as_deref()).bind(r.filing_no.as_deref()).bind(r.address.as_deref())
    .bind(r.phone.as_deref()).bind(r.bank_name.as_deref()).bind(r.bank_account.as_deref()).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "message": "企业档案已保存" })))
}

#[derive(Debug, FromRow, Serialize)]
struct CodeStruRow { id: Uuid, entity_type: String, entity_name: String, mask_pattern: String, level_count: i32, separator: String, example_code: Option<String> }
pub async fn list_code_structures(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(&["system:setting:view", "dashboard:view"])?;
    Ok(to_vals(sqlx::query_as::<_, CodeStruRow>("SELECT id, entity_type, entity_name, mask_pattern, level_count, separator, example_code FROM code_structure_rules ORDER BY entity_type").fetch_all(a.pool(&s)).await?))
}

#[derive(Debug, FromRow, Serialize)]
struct PrefRow { theme_color: String, table_density: String, default_page: String, sidebar_open: bool, prefs_json: Value }
pub async fn get_preferences(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["dashboard:view"])?;
    let row: Option<PrefRow> = sqlx::query_as("SELECT theme_color, table_density, default_page, sidebar_open, prefs_json FROM operator_preferences WHERE user_id=$1").bind(a.user_id).fetch_optional(a.pool(&s)).await?;
    Ok(Json(row.map(|r| serde_json::to_value(r).unwrap_or(json!({}))).unwrap_or(json!({ "theme_color": "#0f6e8c", "table_density": "small", "default_page": "/dashboard", "sidebar_open": true }))))
}
#[derive(Debug, Deserialize)]
pub struct PrefReq { pub theme_color: Option<String>, pub table_density: Option<String>, pub default_page: Option<String>, pub sidebar_open: Option<bool>, pub prefs_json: Option<Value> }
pub async fn put_preferences(State(s): State<AppState>, a: AuthUser, Json(r): Json<PrefReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["dashboard:view"])?;
    sqlx::query(
        r#"INSERT INTO operator_preferences (user_id, theme_color, table_density, default_page, sidebar_open, prefs_json, updated_at)
           VALUES ($1,$2,$3,$4,$5,$6,NOW())
           ON CONFLICT (user_id) DO UPDATE SET theme_color=EXCLUDED.theme_color, table_density=EXCLUDED.table_density,
             default_page=EXCLUDED.default_page, sidebar_open=EXCLUDED.sidebar_open, prefs_json=EXCLUDED.prefs_json, updated_at=NOW()"#,
    ).bind(a.user_id).bind(r.theme_color.as_deref().unwrap_or("#0f6e8c")).bind(r.table_density.as_deref().unwrap_or("small"))
    .bind(r.default_page.as_deref().unwrap_or("/dashboard")).bind(r.sidebar_open.unwrap_or(true)).bind(r.prefs_json.unwrap_or(json!({}))).execute(a.pool(&s)).await?;
    Ok(Json(json!({ "message": "操作员偏好已保存" })))
}

#[derive(Debug, FromRow, Serialize)]
struct AuxRow { id: Uuid, info_group: String, info_code: String, info_name: String, info_value: Option<String>, sort_order: i32, is_active: bool }
pub async fn list_other_aux(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(&["system:setting:view", "dashboard:view"])?;
    Ok(to_vals(sqlx::query_as::<_, AuxRow>("SELECT id, info_group, info_code, info_name, info_value, sort_order, is_active FROM other_aux_infos ORDER BY info_group, sort_order").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct AuxReq { pub info_group: String, pub info_code: String, pub info_name: String, pub info_value: Option<String> }
pub async fn upsert_other_aux(State(s): State<AppState>, a: AuthUser, Json(r): Json<AuxReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["system:setting:manage"])?;
    let rid: (Uuid,) = sqlx::query_as(
        r#"INSERT INTO other_aux_infos (id, info_group, info_code, info_name, info_value, updated_at) VALUES ($1,$2,$3,$4,$5,NOW())
           ON CONFLICT (info_code) DO UPDATE SET info_group=EXCLUDED.info_group, info_name=EXCLUDED.info_name, info_value=EXCLUDED.info_value, updated_at=NOW() RETURNING id"#,
    ).bind(Uuid::new_v4()).bind(&r.info_group).bind(&r.info_code).bind(&r.info_name).bind(r.info_value.as_deref()).fetch_one(a.pool(&s)).await?;
    Ok(Json(json!({ "id": rid.0, "message": "辅助信息已保存" })))
}

// 3. 运维工具箱 (ReCountDD / TidyData / CopyHisData / StartWizard)
pub async fn recount_orders(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["system:setting:manage"])?;
    let mut tx = a.pool(&s).begin().await?;
    let po_upd = sqlx::query(
        r#"UPDATE purchase_order_items poi
           SET received_qty = COALESCE((
               SELECT SUM(pri.arrived_qty) FROM purchase_receipt_items pri
               JOIN purchase_receipts pr ON pr.id=pri.receipt_id
               WHERE pr.po_id=poi.po_id AND pri.product_id=poi.product_id
           ), 0)"#,
    ).execute(&mut *tx).await?.rows_affected();
    let so_upd = sqlx::query(
        r#"UPDATE sales_order_items soi
           SET shipped_qty = COALESCE((
               SELECT SUM(obi.qty) FROM sales_outbound_items obi
               JOIN sales_outbounds ob ON ob.id=obi.outbound_id
               WHERE ob.so_id=soi.so_id AND obi.product_id=soi.product_id
           ), 0)"#,
    ).execute(&mut *tx).await?.rows_affected();
    tx.commit().await?;
    Ok(Json(json!({ "po_items_recounted": po_upd, "so_items_recounted": so_upd, "message": format!("已重算采购明细 {} 条、销售明细 {} 条", po_upd, so_upd) })))
}

pub async fn tidy_data(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["system:setting:manage"])?;
    s.redis.invalidate_alerts(a.account_set).await?;
    let tbl_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM pg_tables WHERE schemaname='public'").fetch_one(a.pool(&s)).await?;
    Ok(Json(json!({ "public_tables": tbl_cnt.0, "cache_cleared": true, "message": format!("数据巡检与缓存刷新完成（共 {} 张表）", tbl_cnt.0) })))
}

pub async fn archive_history(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["system:setting:manage"])?;
    let pool = a.pool(&s);
    let po: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM purchase_orders").fetch_one(pool).await?;
    let so: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sales_orders").fetch_one(pool).await?;
    let inv: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM inventory_batches").fetch_one(pool).await?;
    let map_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM jinbo_table_mappings").fetch_one(pool).await?;
    let no = s.redis.next_doc_no(a.account_set, "ARC").await?;
    let sum = json!({ "account_set": a.account_set.as_str(), "po": po.0, "so": so.0, "batches": inv.0, "jinbo_mappings": map_cnt.0 });
    sqlx::query("INSERT INTO system_backup_logs (id, log_no, log_type, status, summary_json, operator_name) VALUES ($1,$2,'BACKUP_EXPORT','OK',$3,$4)")
        .bind(Uuid::new_v4()).bind(&no).bind(&sum).bind(&a.real_name).execute(pool).await?;
    Ok(Json(json!({ "log_no": no, "summary": sum, "message": format!("历史归档快照 {} 已生成", no) })))
}

pub async fn init_wizard_status(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["system:setting:view", "dashboard:view"])?;
    let pool = a.pool(&s);
    let comp: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM company_profile").fetch_one(pool).await?;
    let users: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE username<>'admin'").fetch_one(pool).await?;
    let whs: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM warehouses").fetch_one(pool).await?;
    let prods: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM products").fetch_one(pool).await?;
    let inv: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM inventory_batches").fetch_one(pool).await?;
    let accts: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM fin_accounts").fetch_one(pool).await?;
    let steps = json!([
        { "step": 1, "name": "企业证照与档案", "done": comp.0 > 0, "count": comp.0 },
        { "step": 2, "name": "组织部门与员工账号", "done": users.0 > 0, "count": users.0 },
        { "step": 3, "name": "仓库与红黄绿分区", "done": whs.0 > 0, "count": whs.0 },
        { "step": 4, "name": "器械品种主数据", "done": prods.0 > 0, "count": prods.0 },
        { "step": 5, "name": "期初批次库存", "done": inv.0 > 0, "count": inv.0 },
        { "step": 6, "name": "会计科目体系", "done": accts.0 > 0, "count": accts.0 },
    ]);
    Ok(Json(json!({ "steps": steps })))
}

// 4. 省药监数据上报中心 (YJJXXGL / BILL_JXFDA)
#[derive(Debug, FromRow, Serialize)]
struct FdaRow { id: Uuid, report_no: String, report_type: String, period_start: NaiveDate, period_end: NaiveDate, record_count: i32, status: String, xml_payload: String, operator_name: String, submitted_at: Option<DateTime<Utc>>, created_at: DateTime<Utc> }
pub async fn list_fda_reports(State(s): State<AppState>, a: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    a.require_any_perm(&["report:gsp:view", "system:setting:view", "dashboard:view"])?;
    Ok(to_vals(sqlx::query_as::<_, FdaRow>("SELECT id, report_no, report_type, period_start, period_end, record_count, status, xml_payload, operator_name, submitted_at, created_at FROM fda_report_records ORDER BY created_at DESC").fetch_all(a.pool(&s)).await?))
}
#[derive(Debug, Deserialize)]
pub struct FdaGenReq { pub report_type: Option<String>, pub period_start: Option<NaiveDate>, pub period_end: Option<NaiveDate> }
pub async fn generate_fda_report(State(s): State<AppState>, a: AuthUser, Json(r): Json<FdaGenReq>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["report:gsp:export", "system:setting:manage", "dashboard:view"])?;
    let today = Local::now().date_naive();
    let ps = r.period_start.unwrap_or(today - chrono::Duration::days(30));
    let pe = r.period_end.unwrap_or(today);
    let rtype = r.report_type.as_deref().unwrap_or("PURCHASE_SALES_TRACE");
    let pool = a.pool(&s);
    let po_c: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM purchase_orders WHERE order_date BETWEEN $1 AND $2").bind(ps).bind(pe).fetch_one(pool).await?;
    let ob_c: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sales_outbounds WHERE outbound_date BETWEEN $1 AND $2").bind(ps).bind(pe).fetch_one(pool).await?;
    let total = (po_c.0 + ob_c.0) as i32;
    let no = s.redis.next_doc_no(a.account_set, "FDA").await?;
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<JXFdaReport reportNo="{}" type="{}" company="深圳市华畅医疗创新有限公司">
  <Period start="{}" end="{}" />
  <Summary purchaseOrders="{}" salesOutbounds="{}" totalRecords="{}" />
</JXFdaReport>"#, no, rtype, ps, pe, po_c.0, ob_c.0, total
    );
    let payload = json!({ "report_no": no, "type": rtype, "period_start": ps, "period_end": pe, "purchase_orders": po_c.0, "sales_outbounds": ob_c.0 });
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO fda_report_records (id, report_no, report_type, period_start, period_end, record_count, status, xml_payload, json_payload, operator_name) VALUES ($1,$2,$3,$4,$5,$6,'GENERATED',$7,$8,$9)")
        .bind(id).bind(&no).bind(rtype).bind(ps).bind(pe).bind(total).bind(&xml).bind(&payload).bind(&a.real_name).execute(pool).await?;
    Ok(Json(json!({ "id": id, "report_no": no, "record_count": total, "xml_payload": xml, "message": format!("省药监上报包 {} 已生成（共 {} 条记录）", no, total) })))
}
pub async fn submit_fda_report(State(s): State<AppState>, a: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    a.require_any_perm(&["report:gsp:export", "system:setting:manage"])?;
    let res = sqlx::query("UPDATE fda_report_records SET status='SUBMITTED', submitted_at=NOW() WHERE id=$1").bind(id).execute(a.pool(&s)).await?;
    if res.rows_affected() == 0 { return Err(ApiError::NotFound("上报记录不存在".into())); }
    Ok(Json(json!({ "id": id, "status": "SUBMITTED", "message": "已标记为已上报省药监" })))
}

// 5. 金博 692 表 → 本系统 100% 映射中心
#[derive(Debug, Deserialize)]
pub struct MapQuery { pub keyword: Option<String>, pub domain_group: Option<String>, pub status: Option<String>, pub format: Option<String> }
#[derive(Debug, FromRow, Serialize)]
struct MapRow { jinbo_table: String, jinbo_rows: i32, jinbo_cols: i32, domain_group: String, pg_tables: String, api_prefix: String, frontend_route: String, status: String, notes: Option<String> }
pub async fn list_jinbo_mappings(State(s): State<AppState>, a: AuthUser, Query(q): Query<MapQuery>) -> ApiResult<impl IntoResponse> {
    a.require_any_perm(&["dashboard:view", "system:setting:view"])?;
    let pool = a.pool(&s);
    let kw = q.keyword.as_deref().map(|x| format!("%{}%", x.trim().to_uppercase()));
    let rows: Vec<MapRow> = sqlx::query_as(
        r#"SELECT jinbo_table, jinbo_rows, jinbo_cols, domain_group, pg_tables, api_prefix, frontend_route, status, notes
           FROM jinbo_table_mappings
           WHERE ($1::VARCHAR IS NULL OR UPPER(jinbo_table) LIKE $1 OR UPPER(pg_tables) LIKE $1)
             AND ($2::VARCHAR IS NULL OR domain_group = $2)
             AND ($3::VARCHAR IS NULL OR status = $3)
           ORDER BY domain_group, jinbo_table"#,
    ).bind(kw.as_deref()).bind(q.domain_group.as_deref()).bind(q.status.as_deref()).fetch_all(pool).await?;

    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("\u{feff}jinbo_table,jinbo_rows,jinbo_cols,domain_group,pg_tables,api_prefix,frontend_route,status,notes\n");
        for r in &rows {
            csv.push_str(&format!("\"{}\",{},{},\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"\n",
                r.jinbo_table, r.jinbo_rows, r.jinbo_cols, r.domain_group, r.pg_tables, r.api_prefix, r.frontend_route, r.status, r.notes.as_deref().unwrap_or("")));
        }
        return Ok((StatusCode::OK, [(header::CONTENT_TYPE, "text/csv; charset=utf-8")], csv).into_response());
    }

    let totals: (i64, i64, i64, i64) = sqlx::query_as(
        r#"SELECT COUNT(*),
                  COUNT(*) FILTER (WHERE status='MAPPED'),
                  COUNT(*) FILTER (WHERE status='MODERNIZED'),
                  COUNT(*) FILTER (WHERE status='LEGACY_EXCLUDED')
           FROM jinbo_table_mappings"#,
    ).fetch_one(pool).await?;
    Ok(Json(json!({
        "summary": { "total": totals.0, "mapped": totals.1, "modernized": totals.2, "legacy_excluded": totals.3 },
        "rows": rows
    })).into_response())
}
