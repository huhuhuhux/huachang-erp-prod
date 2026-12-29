use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::error::ApiResult;
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

// ===== 1. 车辆管理 (CLGL) =====
#[derive(Debug, Deserialize)]
pub struct VehicleReq {
    pub plate_no: String,
    pub carrier_id: Option<Uuid>,
    pub vehicle_type: Option<String>,
    pub is_refrigerated: Option<bool>,
    pub temp_range: Option<String>,
    pub inspection_expiry: Option<NaiveDate>,
    pub remark: Option<String>,
}

pub async fn list_vehicles(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["mdm:carrier:view", "sales:transport:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<String>, String, bool, Option<String>, Option<NaiveDate>, String, Option<String>)> =
        sqlx::query_as(
            "SELECT v.id, v.plate_no, v.carrier_id, c.name, v.vehicle_type, v.is_refrigerated, v.temp_range, v.inspection_expiry, v.status, v.remark
             FROM carrier_vehicles v LEFT JOIN carriers c ON c.id=v.carrier_id ORDER BY v.created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, p, cid, cn, vt, rf, tr, ie, st, rem)| json!({
        "id": id, "plate_no": p, "carrier_id": cid, "carrier_name": cn, "vehicle_type": vt,
        "is_refrigerated": rf, "temp_range": tr, "inspection_expiry": ie, "status": st, "remark": rem
    })).collect()))
}

pub async fn create_vehicle(State(state): State<AppState>, actor: AuthUser, Json(req): Json<VehicleReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:carrier:manage", "sales:transport:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO carrier_vehicles (id, plate_no, carrier_id, vehicle_type, is_refrigerated, temp_range, inspection_expiry, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(id).bind(req.plate_no.trim()).bind(req.carrier_id).bind(req.vehicle_type.as_deref().unwrap_or("VAN"))
    .bind(req.is_refrigerated.unwrap_or(false)).bind(req.temp_range.as_deref()).bind(req.inspection_expiry).bind(req.remark.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "运输车辆已登记" })))
}

pub async fn delete_vehicle(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:carrier:manage", "sales:transport:manage"])?;
    sqlx::query("DELETE FROM carrier_vehicles WHERE id=$1").bind(id).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "message": "车辆档案已删除" })))
}

// ===== 2. 冷藏箱信息 (LCXH) =====
#[derive(Debug, Deserialize)]
pub struct ColdBoxReq {
    pub box_code: String,
    pub box_name: String,
    pub volume_l: Option<Decimal>,
    pub temp_range: Option<String>,
    pub validation_expiry: Option<NaiveDate>,
    pub remark: Option<String>,
}

pub async fn list_cold_boxes(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["mdm:carrier:view", "sales:transport:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, Decimal, String, Option<NaiveDate>, String, Option<String>)> =
        sqlx::query_as("SELECT id, box_code, box_name, volume_l, temp_range, validation_expiry, status, remark FROM cold_boxes ORDER BY created_at DESC")
            .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, bc, bn, vol, tr, ve, st, rem)| json!({
        "id": id, "box_code": bc, "box_name": bn, "volume_l": vol, "temp_range": tr, "validation_expiry": ve, "status": st, "remark": rem
    })).collect()))
}

pub async fn create_cold_box(State(state): State<AppState>, actor: AuthUser, Json(req): Json<ColdBoxReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:carrier:manage", "sales:transport:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO cold_boxes (id, box_code, box_name, volume_l, temp_range, validation_expiry, remark) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(id).bind(req.box_code.trim()).bind(req.box_name.trim()).bind(req.volume_l.unwrap_or(Decimal::from(30)))
        .bind(req.temp_range.as_deref().unwrap_or("2~8℃")).bind(req.validation_expiry).bind(req.remark.as_deref())
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "冷藏箱档案已登记" })))
}

// ===== 3. 送货地点 (SHDDB) & 运输网络 (yslxxx) =====
#[derive(Debug, Deserialize)]
pub struct LocationReq {
    pub location_code: String,
    pub location_name: String,
    pub customer_id: Option<Uuid>,
    pub province_city: Option<String>,
    pub address: Option<String>,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
}

pub async fn list_delivery_locations(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["mdm:carrier:view", "sales:transport:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, Option<Uuid>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> =
        sqlx::query_as(
            "SELECT l.id, l.location_code, l.location_name, l.customer_id, c.name, l.province_city, l.address, l.contact_name, l.contact_phone
             FROM delivery_locations l LEFT JOIN customers c ON c.id=l.customer_id ORDER BY l.created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, lc, ln, cid, cn, pc, ad, ct, ph)| json!({
        "id": id, "location_code": lc, "location_name": ln, "customer_id": cid, "customer_name": cn,
        "province_city": pc, "address": ad, "contact_name": ct, "contact_phone": ph
    })).collect()))
}

pub async fn create_delivery_location(State(state): State<AppState>, actor: AuthUser, Json(req): Json<LocationReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:carrier:manage", "sales:transport:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO delivery_locations (id, location_code, location_name, customer_id, province_city, address, contact_name, contact_phone) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(id).bind(req.location_code.trim()).bind(req.location_name.trim()).bind(req.customer_id)
    .bind(req.province_city.as_deref()).bind(req.address.as_deref()).bind(req.contact_name.as_deref()).bind(req.contact_phone.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "送货地点已登记" })))
}

#[derive(Debug, Deserialize)]
pub struct RouteReq {
    pub route_code: String,
    pub route_name: String,
    pub origin_city: String,
    pub dest_city: String,
    pub carrier_id: Option<Uuid>,
    pub transit_hours: Option<i32>,
    pub standard_fee: Option<Decimal>,
    pub temp_req: Option<String>,
}

pub async fn list_transport_routes(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["mdm:carrier:view", "sales:transport:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, String, String, Option<Uuid>, Option<String>, i32, Decimal, Option<String>)> =
        sqlx::query_as(
            "SELECT r.id, r.route_code, r.route_name, r.origin_city, r.dest_city, r.carrier_id, c.name, r.transit_hours, r.standard_fee, r.temp_req
             FROM transport_routes r LEFT JOIN carriers c ON c.id=r.carrier_id ORDER BY r.created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, rc, rn, oc, dc, cid, cn, th, sf, tr)| json!({
        "id": id, "route_code": rc, "route_name": rn, "origin_city": oc, "dest_city": dc,
        "carrier_id": cid, "carrier_name": cn, "transit_hours": th, "standard_fee": sf, "temp_req": tr
    })).collect()))
}

pub async fn create_transport_route(State(state): State<AppState>, actor: AuthUser, Json(req): Json<RouteReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:carrier:manage", "sales:transport:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO transport_routes (id, route_code, route_name, origin_city, dest_city, carrier_id, transit_hours, standard_fee, temp_req) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
    )
    .bind(id).bind(req.route_code.trim()).bind(req.route_name.trim()).bind(req.origin_city.trim()).bind(req.dest_city.trim())
    .bind(req.carrier_id).bind(req.transit_hours.unwrap_or(24)).bind(req.standard_fee.unwrap_or(Decimal::ZERO)).bind(req.temp_req.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "运输网络路线已登记" })))
}

// ===== 4. 承运商资质评估 (QR-033) =====
#[derive(Debug, Deserialize)]
pub struct CarrierEvalReq {
    pub carrier_id: Uuid,
    pub qual_score: i32,
    pub cold_chain_score: i32,
    pub timeliness_score: i32,
    pub damage_rate_score: i32,
    pub service_score: i32,
    pub remark: Option<String>,
}

pub async fn list_carrier_evals(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["mdm:carrier:view", "sales:transport:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Uuid, Option<String>, NaiveDate, i32, i32, i32, i32, i32, i32, String, String, Option<String>)> =
        sqlx::query_as(
            "SELECT e.id, e.eval_no, e.carrier_id, c.name, e.eval_date, e.qual_score, e.cold_chain_score, e.timeliness_score, e.damage_rate_score, e.service_score, e.total_score, e.conclusion, e.evaluator_name, e.remark
             FROM carrier_evaluations e LEFT JOIN carriers c ON c.id=e.carrier_id ORDER BY e.created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, cid, cn, ed, q, cc, tm, dm, sv, tot, con, en, rem)| json!({
        "id": id, "eval_no": no, "carrier_id": cid, "carrier_name": cn, "eval_date": ed,
        "qual_score": q, "cold_chain_score": cc, "timeliness_score": tm, "damage_rate_score": dm, "service_score": sv,
        "total_score": tot, "conclusion": con, "evaluator_name": en, "remark": rem
    })).collect()))
}

pub async fn create_carrier_eval(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CarrierEvalReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:carrier:manage", "sales:transport:manage", "first_business:carrier:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "CYPG").await?;
    let id = Uuid::new_v4();
    let total = req.qual_score + req.cold_chain_score + req.timeliness_score + req.damage_rate_score + req.service_score;
    let conclusion = if total >= 80 { "QUALIFIED" } else if total >= 60 { "RECTIFY" } else { "ELIMINATED" };
    sqlx::query(
        r#"INSERT INTO carrier_evaluations (id, eval_no, carrier_id, qual_score, cold_chain_score, timeliness_score, damage_rate_score, service_score, total_score, conclusion, evaluator_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)"#,
    )
    .bind(id).bind(&no).bind(req.carrier_id).bind(req.qual_score).bind(req.cold_chain_score)
    .bind(req.timeliness_score).bind(req.damage_rate_score).bind(req.service_score)
    .bind(total).bind(conclusion).bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "eval_no": no, "total_score": total, "conclusion": conclusion, "message": format!("QR-033 评估完成：总分 {}，结论 {}", total, conclusion) })))
}

// ===== 5. 承运商签收 (CYQS)、投诉 (cystsglrg)、保险理赔 (BSLP)、冷链在途温湿度 (GSPJL213) =====
#[derive(Debug, Deserialize)]
pub struct CarrierReceiptReq {
    pub carrier_id: Option<Uuid>,
    pub waybill_no: Option<String>,
    pub customer_id: Option<Uuid>,
    pub signed_by: String,
    pub freight_fee: Option<Decimal>,
    pub insurance_fee: Option<Decimal>,
    pub region_name: Option<String>,
    pub pricing_type: Option<String>,
    pub volume_m3: Option<Decimal>,
    pub weight_kg: Option<Decimal>,
    pub pay_method: Option<String>,
    pub temp_ok: Option<bool>,
    pub package_ok: Option<bool>,
    pub remark: Option<String>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct CarrierReceiptDbRow {
    id: Uuid,
    receipt_no: String,
    carrier_id: Option<Uuid>,
    carrier_name: Option<String>,
    waybill_no: Option<String>,
    customer_name: Option<String>,
    signed_by: String,
    signed_at: DateTime<Utc>,
    freight_fee: Decimal,
    insurance_fee: Decimal,
    region_name: Option<String>,
    pricing_type: Option<String>,
    volume_m3: Decimal,
    weight_kg: Decimal,
    pay_method: String,
    temp_ok: bool,
    package_ok: bool,
    remark: Option<String>,
}

pub async fn list_carrier_receipts(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:transport:manage", "mdm:carrier:view", "dashboard:view"])?;
    let rows: Vec<CarrierReceiptDbRow> = sqlx::query_as(
        r#"SELECT r.id, r.receipt_no, r.carrier_id, c.name AS carrier_name, r.waybill_no,
                  cu.name AS customer_name, r.signed_by, r.signed_at,
                  r.freight_fee, r.insurance_fee, r.region_name, r.pricing_type,
                  r.volume_m3, r.weight_kg, r.pay_method, r.temp_ok, r.package_ok, r.remark
           FROM carrier_receipts r
           LEFT JOIN carriers c ON c.id=r.carrier_id
           LEFT JOIN customers cu ON cu.id=r.customer_id
           ORDER BY r.signed_at DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

pub async fn create_carrier_receipt(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CarrierReceiptReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:transport:manage", "mdm:carrier:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "CYQS").await?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO carrier_receipts
            (id, receipt_no, carrier_id, waybill_no, customer_id, signed_by,
             freight_fee, insurance_fee, region_name, pricing_type, volume_m3, weight_kg, pay_method,
             temp_ok, package_ok, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)"#,
    )
    .bind(id).bind(&no).bind(req.carrier_id).bind(req.waybill_no.as_deref()).bind(req.customer_id)
    .bind(req.signed_by.trim())
    .bind(req.freight_fee.unwrap_or(Decimal::ZERO)).bind(req.insurance_fee.unwrap_or(Decimal::ZERO))
    .bind(req.region_name.as_deref()).bind(req.pricing_type.as_deref())
    .bind(req.volume_m3.unwrap_or(Decimal::ZERO)).bind(req.weight_kg.unwrap_or(Decimal::ZERO))
    .bind(req.pay_method.as_deref().unwrap_or("BANK"))
    .bind(req.temp_ok.unwrap_or(true)).bind(req.package_ok.unwrap_or(true)).bind(req.remark.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "receipt_no": no, "message": "承运商签收已登记" })))
}

#[derive(Debug, Deserialize)]
pub struct CarrierComplaintReq {
    pub carrier_id: Uuid,
    pub waybill_no: Option<String>,
    pub complaint_type: String,
    pub description: String,
}

pub async fn list_carrier_complaints(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:transport:manage", "mdm:carrier:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Uuid, Option<String>, Option<String>, String, String, String, Option<String>, Option<String>)> =
        sqlx::query_as(
            "SELECT cc.id, cc.complaint_no, cc.carrier_id, c.name, cc.waybill_no, cc.complaint_type, cc.description, cc.status, cc.resolution, cc.handler_name
             FROM carrier_complaints cc LEFT JOIN carriers c ON c.id=cc.carrier_id ORDER BY cc.created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, cid, cn, wb, ct, desc, st, res, hn)| json!({
        "id": id, "complaint_no": no, "carrier_id": cid, "carrier_name": cn, "waybill_no": wb,
        "complaint_type": ct, "description": desc, "status": st, "resolution": res, "handler_name": hn
    })).collect()))
}

pub async fn create_carrier_complaint(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CarrierComplaintReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:transport:manage", "mdm:carrier:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "CYTS").await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO carrier_complaints (id, complaint_no, carrier_id, waybill_no, complaint_type, description, handler_name) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(id).bind(&no).bind(req.carrier_id).bind(req.waybill_no.as_deref()).bind(req.complaint_type.trim()).bind(req.description.trim()).bind(&actor.real_name)
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "complaint_no": no, "message": "承运商投诉已登记" })))
}

#[derive(Debug, Deserialize)]
pub struct InsuranceClaimReq {
    pub carrier_id: Option<Uuid>,
    pub waybill_no: Option<String>,
    pub claim_letter_no: Option<String>,
    pub letter_sent_at: Option<NaiveDate>,
    pub insured_person: Option<String>,
    pub deductible_amt: Option<Decimal>,
    pub origin_city: Option<String>,
    pub dest_city: Option<String>,
    pub abnormal_type: Option<String>,
    pub loss_qty: Option<Decimal>,
    pub loss_weight_kg: Option<Decimal>,
    pub confirmed_at: Option<NaiveDate>,
    pub insured_amt: Decimal,
    pub claim_amt: Decimal,
    pub payout_amt: Option<Decimal>,
    pub loss_detail: String,
    pub status: Option<String>,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
struct InsuranceClaimDbRow {
    id: Uuid,
    claim_no: String,
    carrier_id: Option<Uuid>,
    carrier_name: Option<String>,
    waybill_no: Option<String>,
    claim_letter_no: Option<String>,
    letter_sent_at: Option<NaiveDate>,
    insured_person: Option<String>,
    deductible_amt: Decimal,
    origin_city: Option<String>,
    dest_city: Option<String>,
    abnormal_type: Option<String>,
    loss_qty: Decimal,
    loss_weight_kg: Decimal,
    confirmed_at: Option<NaiveDate>,
    insured_amt: Decimal,
    claim_amt: Decimal,
    payout_amt: Decimal,
    loss_detail: String,
    status: String,
    operator_name: String,
}

pub async fn list_insurance_claims(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:transport:manage", "mdm:carrier:view", "dashboard:view"])?;
    let rows: Vec<InsuranceClaimDbRow> = sqlx::query_as(
        r#"SELECT ic.id, ic.claim_no, ic.carrier_id, c.name AS carrier_name, ic.waybill_no,
                  ic.claim_letter_no, ic.letter_sent_at, ic.insured_person, ic.deductible_amt,
                  ic.origin_city, ic.dest_city, ic.abnormal_type, ic.loss_qty, ic.loss_weight_kg,
                  ic.confirmed_at, ic.insured_amt, ic.claim_amt, ic.payout_amt,
                  ic.loss_detail, ic.status, ic.operator_name
           FROM insurance_claims ic LEFT JOIN carriers c ON c.id=ic.carrier_id
           ORDER BY ic.created_at DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

pub async fn create_insurance_claim(State(state): State<AppState>, actor: AuthUser, Json(req): Json<InsuranceClaimReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:transport:manage", "mdm:carrier:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "BSLP").await?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO insurance_claims
            (id, claim_no, carrier_id, waybill_no, claim_letter_no, letter_sent_at,
             insured_person, deductible_amt, origin_city, dest_city, abnormal_type,
             loss_qty, loss_weight_kg, confirmed_at, insured_amt, claim_amt, payout_amt,
             loss_detail, status, operator_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20)"#,
    )
    .bind(id).bind(&no).bind(req.carrier_id).bind(req.waybill_no.as_deref())
    .bind(req.claim_letter_no.as_deref()).bind(req.letter_sent_at)
    .bind(req.insured_person.as_deref()).bind(req.deductible_amt.unwrap_or(Decimal::ZERO))
    .bind(req.origin_city.as_deref()).bind(req.dest_city.as_deref())
    .bind(req.abnormal_type.as_deref())
    .bind(req.loss_qty.unwrap_or(Decimal::ZERO)).bind(req.loss_weight_kg.unwrap_or(Decimal::ZERO))
    .bind(req.confirmed_at).bind(req.insured_amt).bind(req.claim_amt)
    .bind(req.payout_amt.unwrap_or(Decimal::ZERO)).bind(req.loss_detail.trim())
    .bind(req.status.as_deref().unwrap_or("FILED")).bind(&actor.real_name)
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "claim_no": no, "message": "保险理赔单已建立" })))
}

#[derive(Debug, Deserialize)]
pub struct TransitTempReq {
    pub waybill_no: String,
    pub vehicle_id: Option<Uuid>,
    pub cold_box_id: Option<Uuid>,
    pub temp_c: Decimal,
    pub humidity_pct: Option<Decimal>,
    pub temp_min_c: Option<Decimal>,
    pub temp_max_c: Option<Decimal>,
    pub remark: Option<String>,
}

pub async fn list_transit_temps(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:transport:manage", "warehouse:temp:manage", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<String>, Option<Uuid>, Option<String>, DateTime<Utc>, Decimal, Option<Decimal>, Decimal, Decimal, bool, Option<String>)> =
        sqlx::query_as(
            r#"SELECT t.id, t.waybill_no, t.vehicle_id, v.plate_no, t.cold_box_id, cb.box_code, t.recorded_at,
                      t.temp_c, t.humidity_pct, t.temp_min_c, t.temp_max_c, t.is_alarm, t.remark
               FROM cold_chain_transit_temps t
               LEFT JOIN carrier_vehicles v ON v.id=t.vehicle_id
               LEFT JOIN cold_boxes cb ON cb.id=t.cold_box_id
               ORDER BY t.recorded_at DESC"#,
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, wb, vid, pn, cbid, cbc, ra, tc, hp, tmin, tmax, alarm, rem)| json!({
        "id": id, "waybill_no": wb, "vehicle_id": vid, "plate_no": pn, "cold_box_id": cbid, "box_code": cbc,
        "recorded_at": ra, "temp_c": tc, "humidity_pct": hp, "temp_min_c": tmin, "temp_max_c": tmax,
        "is_alarm": alarm, "remark": rem
    })).collect()))
}

pub async fn create_transit_temp(State(state): State<AppState>, actor: AuthUser, Json(req): Json<TransitTempReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:transport:manage", "warehouse:temp:manage"])?;
    let tmin = req.temp_min_c.unwrap_or(Decimal::from(2));
    let tmax = req.temp_max_c.unwrap_or(Decimal::from(8));
    let is_alarm = req.temp_c < tmin || req.temp_c > tmax;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "INSERT INTO cold_chain_transit_temps (id, waybill_no, vehicle_id, cold_box_id, temp_c, humidity_pct, temp_min_c, temp_max_c, is_alarm, remark) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
    )
    .bind(id).bind(req.waybill_no.trim()).bind(req.vehicle_id).bind(req.cold_box_id)
    .bind(req.temp_c).bind(req.humidity_pct).bind(tmin).bind(tmax).bind(is_alarm).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    if is_alarm {
        record_user_audit_tx(&mut tx, &actor, "COLD_CHAIN_ALARM", "cold_chain_transit_temp", Some(id.to_string()), None, Some(json!({ "waybill_no": req.waybill_no, "temp_c": req.temp_c, "range": format!("{}~{}℃", tmin, tmax) }))).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({
        "id": id, "is_alarm": is_alarm,
        "message": if is_alarm { format!("超温预警！当前温度 {}℃ 超出 {}~{}℃ 范围", req.temp_c, tmin, tmax) } else { "冷链在途温湿度记录正常".to_string() }
    })))
}
