use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

// ===== 1. 真实 GS1 / MA UDI 条码解析引擎 =====

fn parse_gs1_date(raw: &str) -> Option<String> {
    if raw.len() != 6 || !raw.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let yy: i32 = raw[0..2].parse().ok()?;
    let mm: u32 = raw[2..4].parse().ok()?;
    let dd: u32 = raw[4..6].parse().ok()?;
    let year = 2000 + yy;
    let day = if dd == 0 { 28 } else { dd };
    NaiveDate::from_ymd_opt(year, mm, day).map(|d| d.to_string())
}

pub fn parse_udi_string(input: &str) -> Value {
    let s = input.trim();
    let mut di = None::<String>;
    let mut prod_date = None::<String>;
    let mut expiry_date = None::<String>;
    let mut batch_no = None::<String>;
    let mut serial_no = None::<String>;
    let mut standard = "GS1";

    if s.starts_with("MA.") || s.starts_with("MA") {
        standard = "MA";
    }

    if s.contains('(') && s.contains(')') {
        // 带括号标准形式：(01)06901234567890(11)250101(17)281231(10)LOT01(21)SN001
        let mut idx = 0;
        let bytes = s.as_bytes();
        while idx < bytes.len() {
            if let Some(open_rel) = s[idx..].find('(') {
                let open = idx + open_rel;
                if let Some(close_rel) = s[open + 1..].find(')') {
                    let close = open + 1 + close_rel;
                    let ai = &s[open + 1..close];
                    let val_start = close + 1;
                    let val_end = s[val_start..].find('(').map(|p| val_start + p).unwrap_or(s.len());
                    let val = s[val_start..val_end].trim().trim_matches('\u{001d}').to_string();
                    match ai {
                        "01" => di = Some(val),
                        "11" => prod_date = parse_gs1_date(&val).or(Some(val)),
                        "17" => expiry_date = parse_gs1_date(&val).or(Some(val)),
                        "10" => batch_no = Some(val),
                        "21" => serial_no = Some(val),
                        _ => {}
                    }
                    idx = val_end;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    } else if s.starts_with("01") && s.len() >= 16 {
        // 无括号 GS1 紧凑串：01<14位DI>[11<6>][17<6>][10<batch>\x1d?][21<serial>]
        di = Some(s[2..16].to_string());
        let mut rest = &s[16..];
        while !rest.is_empty() {
            rest = rest.trim_start_matches('\u{001d}');
            if rest.starts_with("11") && rest.len() >= 8 {
                prod_date = parse_gs1_date(&rest[2..8]);
                rest = &rest[8..];
            } else if rest.starts_with("17") && rest.len() >= 8 {
                expiry_date = parse_gs1_date(&rest[2..8]);
                rest = &rest[8..];
            } else if rest.starts_with("10") {
                let body = &rest[2..];
                if let Some(gs_pos) = body.find('\u{001d}') {
                    batch_no = Some(body[..gs_pos].to_string());
                    rest = &body[gs_pos + 1..];
                } else {
                    batch_no = Some(body.to_string());
                    break;
                }
            } else if rest.starts_with("21") {
                let body = &rest[2..];
                if let Some(gs_pos) = body.find('\u{001d}') {
                    serial_no = Some(body[..gs_pos].to_string());
                    rest = &body[gs_pos + 1..];
                } else {
                    serial_no = Some(body.to_string());
                    break;
                }
            } else {
                break;
            }
        }
    }

    json!({
        "raw": s,
        "standard_type": standard,
        "di_code": di,
        "production_date": prod_date,
        "expiry_date": expiry_date,
        "batch_no": batch_no,
        "serial_no": serial_no,
        "parsed_ok": di.is_some()
    })
}

#[derive(Debug, Deserialize)]
pub struct ParseReq { pub code: String }

pub async fn parse_udi(State(state): State<AppState>, actor: AuthUser, Json(req): Json<ParseReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:inventory:view", "sales:outbound:manage", "dashboard:view"])?;
    let mut parsed = parse_udi_string(&req.code);
    if let Some(di) = parsed.get("di_code").and_then(|v| v.as_str()) {
        let prod: Option<(Uuid, String, String)> = sqlx::query_as("SELECT id, code, name FROM products WHERE di_code=$1 LIMIT 1")
            .bind(di).fetch_optional(actor.pool(&state)).await?;
        if let Some((pid, pcode, pname)) = prod {
            parsed["matched_product"] = json!({ "id": pid, "code": pcode, "name": pname });
        }
    }
    Ok(Json(parsed))
}

// ===== 2. 条码/UDI 解析规则 CRUD (QXTM / UDIQXTM) =====

#[derive(Debug, Deserialize)]
pub struct RuleReq {
    pub rule_code: String,
    pub rule_name: String,
    pub standard_type: Option<String>,
    pub di_prefix: Option<String>,
    pub batch_ai: Option<String>,
    pub prod_date_ai: Option<String>,
    pub expiry_ai: Option<String>,
    pub serial_ai: Option<String>,
    pub is_active: Option<bool>,
    pub remark: Option<String>,
}

pub async fn list_rules(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, String, Option<String>, String, String, String, String, bool, Option<String>)> =
        sqlx::query_as("SELECT id, rule_code, rule_name, standard_type, di_prefix, batch_ai, prod_date_ai, expiry_ai, serial_ai, is_active, remark FROM barcode_udi_rules ORDER BY rule_code")
            .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, rc, rn, st, dp, ba, pa, ea, sa, act, rem)| json!({
        "id": id, "rule_code": rc, "rule_name": rn, "standard_type": st, "di_prefix": dp,
        "batch_ai": ba, "prod_date_ai": pa, "expiry_ai": ea, "serial_ai": sa, "is_active": act, "remark": rem
    })).collect()))
}

pub async fn create_rule(State(state): State<AppState>, actor: AuthUser, Json(req): Json<RuleReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["system:setting:manage", "mdm:product:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO barcode_udi_rules (id, rule_code, rule_name, standard_type, di_prefix, batch_ai, prod_date_ai, expiry_ai, serial_ai, is_active, remark)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
    )
    .bind(id).bind(req.rule_code.trim()).bind(req.rule_name.trim()).bind(req.standard_type.as_deref().unwrap_or("GS1"))
    .bind(req.di_prefix.as_deref()).bind(req.batch_ai.as_deref().unwrap_or("10"))
    .bind(req.prod_date_ai.as_deref().unwrap_or("11")).bind(req.expiry_ai.as_deref().unwrap_or("17"))
    .bind(req.serial_ai.as_deref().unwrap_or("21")).bind(req.is_active.unwrap_or(true)).bind(req.remark.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "条码/UDI 规则已创建" })))
}

// ===== 3. UDI 包装层级表 (UDICJB) =====

#[derive(Debug, Deserialize)]
pub struct HierarchyReq {
    pub product_id: Uuid,
    pub di_code: String,
    pub pack_level: String, // BASE | BOX | CASE
    pub next_level_di: Option<String>,
    pub contains_qty: i32,
    pub remark: Option<String>,
}

pub async fn list_hierarchies(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "mdm:product:view"])?;
    let rows: Vec<(Uuid, Uuid, Option<String>, String, String, Option<String>, i32, Option<String>)> =
        sqlx::query_as("SELECT h.id, h.product_id, p.name, h.di_code, h.pack_level, h.next_level_di, h.contains_qty, h.remark FROM udi_hierarchies h LEFT JOIN products p ON p.id=h.product_id ORDER BY h.created_at DESC")
            .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, pid, pn, di, pl, nld, cq, rem)| json!({
        "id": id, "product_id": pid, "product_name": pn, "di_code": di, "pack_level": pl,
        "next_level_di": nld, "contains_qty": cq, "remark": rem
    })).collect()))
}

pub async fn create_hierarchy(State(state): State<AppState>, actor: AuthUser, Json(req): Json<HierarchyReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:product:manage", "warehouse:inventory:view"])?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO udi_hierarchies (id, product_id, di_code, pack_level, next_level_di, contains_qty, remark) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(id).bind(req.product_id).bind(req.di_code.trim()).bind(&req.pack_level).bind(req.next_level_di.as_deref()).bind(req.contains_qty).bind(req.remark.as_deref())
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "UDI 包装层级记录已创建（UDICJB）" })))
}

pub async fn delete_hierarchy(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:product:manage", "warehouse:inventory:view"])?;
    sqlx::query("DELETE FROM udi_hierarchies WHERE id=$1").bind(id).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "message": "已删除" })))
}

// ===== 4. UDI / 序列号 / 监管码核销与更正 (UDIHX / XNOHX) =====

#[derive(Debug, Deserialize)]
pub struct VerifyQuery {
    pub verify_type: Option<String>,
    pub keyword: Option<String>,
    pub format: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct VerifyReq {
    pub verify_type: String, // UDI | SERIAL | SUPERVISION_CODE
    pub code_value: String,
    pub product_id: Option<Uuid>,
    pub batch_no: Option<String>,
    pub serial_no: Option<String>,
    pub expiry_date: Option<NaiveDate>,
    pub direction: Option<String>, // IN | OUT | RETURN | CORRECTION
    pub ref_doc_no: Option<String>,
    pub remark: Option<String>,
}

pub async fn list_verifications(State(state): State<AppState>, actor: AuthUser, Query(q): Query<VerifyQuery>) -> ApiResult<Response> {
    actor.require_any_perm(&["warehouse:inventory:view", "report:trace:view"])?;
    let kw = q.keyword.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|s| format!("%{}%", s));
    let rows: Vec<(Uuid, String, String, Option<String>, Option<String>, Option<String>, Option<NaiveDate>, Option<String>, String, Option<String>, String, String, DateTime<Utc>)> =
        sqlx::query_as(
            "SELECT v.id, v.verify_type, v.code_value, v.di_code, v.batch_no, v.serial_no, v.expiry_date, p.name, v.direction, v.ref_doc_no, v.status, v.operator_name, v.verified_at
             FROM udi_verifications v LEFT JOIN products p ON p.id=v.product_id
             WHERE ($1::TEXT IS NULL OR v.verify_type=$1)
               AND ($2::TEXT IS NULL OR v.code_value ILIKE $2 OR COALESCE(v.batch_no,'') ILIKE $2 OR COALESCE(v.serial_no,'') ILIKE $2)
             ORDER BY v.verified_at DESC LIMIT 200",
        )
        .bind(q.verify_type.as_deref().filter(|s| !s.is_empty()))
        .bind(&kw)
        .fetch_all(actor.pool(&state)).await?;

    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("\u{FEFF}类型,标识码,DI,批号,序列号,效期,器械,方向,关联单号,状态,核销人\n");
        for (_, vt, cv, di, bn, sn, ed, pn, dir, rd, st, op, _) in rows {
            csv.push_str(&format!("\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"\n",
                vt, cv, di.unwrap_or_default(), bn.unwrap_or_default(), sn.unwrap_or_default(),
                ed.map(|d| d.to_string()).unwrap_or_default(), pn.unwrap_or_default(), dir, rd.unwrap_or_default(), st, op));
        }
        return Ok((StatusCode::OK, [(header::CONTENT_TYPE, "text/csv; charset=utf-8"), (header::CONTENT_DISPOSITION, "attachment; filename=\"udi_verifications.csv\"")], csv).into_response());
    }
    Ok(Json(rows.into_iter().map(|(id, vt, cv, di, bn, sn, ed, pn, dir, rd, st, op, va)| json!({
        "id": id, "verify_type": vt, "code_value": cv, "di_code": di, "batch_no": bn, "serial_no": sn,
        "expiry_date": ed, "product_name": pn, "direction": dir, "ref_doc_no": rd, "status": st,
        "operator_name": op, "verified_at": va
    })).collect::<Vec<_>>()).into_response())
}

pub async fn create_verification(State(state): State<AppState>, actor: AuthUser, Json(req): Json<VerifyReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:inventory:view", "sales:outbound:manage", "purchase:inspect:manage"])?;
    let parsed = parse_udi_string(&req.code_value);
    let di = parsed.get("di_code").and_then(|v| v.as_str()).map(String::from);
    let bno = req.batch_no.or_else(|| parsed.get("batch_no").and_then(|v| v.as_str()).map(String::from));
    let sno = req.serial_no.or_else(|| parsed.get("serial_no").and_then(|v| v.as_str()).map(String::from));
    let exp = req.expiry_date.or_else(|| {
        parsed.get("expiry_date").and_then(|v| v.as_str()).and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
    });
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "INSERT INTO udi_verifications (id, verify_type, code_value, di_code, batch_no, serial_no, expiry_date, product_id, direction, ref_doc_no, status, operator_name, remark)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,'VERIFIED',$11,$12)",
    )
    .bind(id).bind(&req.verify_type).bind(req.code_value.trim()).bind(di.as_deref())
    .bind(bno.as_deref()).bind(sno.as_deref()).bind(exp).bind(req.product_id)
    .bind(req.direction.as_deref().unwrap_or("IN")).bind(req.ref_doc_no.as_deref())
    .bind(&actor.real_name).bind(req.remark.as_deref()).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "UDI_VERIFY", "udi_verification", Some(id.to_string()), None, Some(json!({ "type": req.verify_type, "code": req.code_value }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "parsed": parsed, "message": "UDI/序列号/监管码核销记录已登记" })))
}

#[derive(Debug, Deserialize)]
pub struct UpdateVerifyReq {
    pub batch_no: Option<String>,
    pub serial_no: Option<String>,
    pub status: Option<String>,
    pub remark: Option<String>,
}

pub async fn update_verification(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<UpdateVerifyReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:inventory:view", "mdm:product:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let updated = sqlx::query(
        "UPDATE udi_verifications SET batch_no=COALESCE($1,batch_no), serial_no=COALESCE($2,serial_no), status=COALESCE($3,status), remark=COALESCE($4,remark) WHERE id=$5",
    )
    .bind(req.batch_no.as_deref()).bind(req.serial_no.as_deref()).bind(req.status.as_deref()).bind(req.remark.as_deref()).bind(id)
    .execute(&mut *tx).await?;
    if updated.rows_affected() == 0 {
        return Err(ApiError::NotFound("核销记录不存在".to_string()));
    }
    record_user_audit_tx(&mut tx, &actor, "UDI_CORRECT", "udi_verification", Some(id.to_string()), None, Some(json!({ "batch_no": req.batch_no, "status": req.status }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "message": "监管码/UDI 核销记录已更正留痕" })))
}
