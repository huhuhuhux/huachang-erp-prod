use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{Local, NaiveDate};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::FromRow;
use std::collections::HashMap;
use uuid::Uuid;

use crate::domain::expiry::validate_outbound_batch;
use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::services::inventory::{find_zone_by_type_tx, get_expiry_settings_tx, stock_in_tx, stock_out_tx};
use crate::state::AppState;

// ===== 1. BOM 管理与 PostgreSQL WITH RECURSIVE 多级递归展开树 =====

#[derive(Debug, Deserialize)]
pub struct BomItemInput {
    pub component_product_id: Uuid,
    pub qty_per_base: Decimal,
    pub scrap_rate: Option<Decimal>,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateBomReq {
    pub bom_code: Option<String>,
    pub product_id: Uuid,
    pub version: Option<String>,
    pub base_qty: Option<Decimal>,
    pub remark: Option<String>,
    pub items: Vec<BomItemInput>,
}

pub async fn list_boms(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "mdm:product:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, Uuid, Option<String>, Option<String>, String, Decimal, String, Option<String>)> =
        sqlx::query_as(
            "SELECT h.id, h.bom_code, h.product_id, p.code, p.name, h.version, h.base_qty, h.status, h.remark
             FROM bom_headers h LEFT JOIN products p ON p.id=h.product_id ORDER BY h.created_at DESC",
        ).fetch_all(pool).await?;
    let mut out = Vec::new();
    for (id, bc, pid, pc, pn, ver, bq, st, rem) in rows {
        let items: Vec<(Uuid, Uuid, Option<String>, Option<String>, Decimal, Decimal, Option<String>)> =
            sqlx::query_as(
                "SELECT i.id, i.component_product_id, p.code, p.name, i.qty_per_base, i.scrap_rate, i.remark
                 FROM bom_items i LEFT JOIN products p ON p.id=i.component_product_id WHERE i.bom_id=$1",
            ).bind(id).fetch_all(pool).await?;
        out.push(json!({
            "id": id, "bom_code": bc, "product_id": pid, "product_code": pc, "product_name": pn,
            "version": ver, "base_qty": bq, "status": st, "remark": rem,
            "items": items.into_iter().map(|(iid, cpid, cpc, cpn, q, sr, r)| json!({
                "id": iid, "component_product_id": cpid, "component_code": cpc, "component_name": cpn,
                "qty_per_base": q, "scrap_rate": sr, "remark": r
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

pub async fn create_bom(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateBomReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "mdm:product:manage"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("BOM 至少需要一个子件明细".to_string()));
    }
    let code = match req.bom_code.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(c) => c.to_string(),
        None => state.redis.next_doc_no(actor.account_set, "BOM").await?,
    };
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query("INSERT INTO bom_headers (id, bom_code, product_id, version, base_qty, remark) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(id).bind(&code).bind(req.product_id).bind(req.version.as_deref().unwrap_or("V1.0"))
        .bind(req.base_qty.unwrap_or(Decimal::ONE)).bind(req.remark.as_deref())
        .execute(&mut *tx).await?;
    for it in &req.items {
        sqlx::query("INSERT INTO bom_items (id, bom_id, component_product_id, qty_per_base, scrap_rate, remark) VALUES ($1,$2,$3,$4,$5,$6)")
            .bind(Uuid::new_v4()).bind(id).bind(it.component_product_id).bind(it.qty_per_base)
            .bind(it.scrap_rate.unwrap_or(Decimal::ZERO)).bind(it.remark.as_deref())
            .execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "bom_code": code, "message": "BOM 清单已创建" })))
}

#[derive(Debug, Deserialize)]
pub struct ExplodeQuery {
    pub qty: Option<Decimal>,
}

#[derive(Debug, FromRow)]
struct BomExplodeRow {
    level_no: i32,
    parent_product_id: Uuid,
    component_product_id: Uuid,
    component_code: String,
    component_name: String,
    required_qty: Decimal,
    has_sub_bom: bool,
}

async fn explode_bom_recursive(pool: &sqlx::PgPool, bom_id: Uuid, qty: Decimal) -> ApiResult<Vec<BomExplodeRow>> {
    let rows: Vec<BomExplodeRow> = sqlx::query_as(
        r#"WITH RECURSIVE bom_tree AS (
               SELECT 1 AS level_no,
                      h.product_id AS parent_product_id,
                      i.component_product_id,
                      ((i.qty_per_base / h.base_qty) * $2::numeric * (1 + i.scrap_rate))::numeric(18,4) AS required_qty,
                      ARRAY[h.product_id, i.component_product_id] AS path
               FROM bom_headers h
               JOIN bom_items i ON i.bom_id = h.id
               WHERE h.id = $1
               UNION ALL
               SELECT t.level_no + 1,
                      sub_h.product_id AS parent_product_id,
                      sub_i.component_product_id,
                      ((sub_i.qty_per_base / sub_h.base_qty) * t.required_qty * (1 + sub_i.scrap_rate))::numeric(18,4) AS required_qty,
                      t.path || sub_i.component_product_id
               FROM bom_tree t
               JOIN bom_headers sub_h ON sub_h.product_id = t.component_product_id AND sub_h.status = 'ACTIVE'
               JOIN bom_items sub_i ON sub_i.bom_id = sub_h.id
               WHERE t.level_no < 10
                 AND NOT (sub_i.component_product_id = ANY(t.path))
           )
           SELECT t.level_no,
                  t.parent_product_id,
                  t.component_product_id,
                  p.code AS component_code,
                  p.name AS component_name,
                  t.required_qty,
                  EXISTS (SELECT 1 FROM bom_headers bh WHERE bh.product_id = t.component_product_id AND bh.status = 'ACTIVE') AS has_sub_bom
           FROM bom_tree t
           JOIN products p ON p.id = t.component_product_id
           ORDER BY t.level_no, p.code"#,
    ).bind(bom_id).bind(qty).fetch_all(pool).await?;
    Ok(rows)
}

pub async fn explode_bom(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Query(q): Query<ExplodeQuery>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:inventory:view", "mdm:product:view", "dashboard:view"])?;
    let qty = q.qty.unwrap_or(Decimal::ONE);
    let rows = explode_bom_recursive(actor.pool(&state), id, qty).await?;
    Ok(Json(json!({
        "bom_id": id,
        "target_qty": qty,
        "nodes": rows.into_iter().map(|r| json!({
            "level_no": r.level_no, "parent_product_id": r.parent_product_id,
            "component_product_id": r.component_product_id, "component_code": r.component_code,
            "component_name": r.component_name, "required_qty": r.required_qty, "has_sub_bom": r.has_sub_bom
        })).collect::<Vec<_>>()
    })))
}

// ===== 2. 齐套缺料生产分析 (DoCKFX / MRP) =====
#[derive(Debug, Deserialize)]
pub struct MrpReq {
    pub bom_id: Uuid,
    pub plan_qty: Decimal,
}

pub async fn mrp_analyze(State(state): State<AppState>, actor: AuthUser, Json(req): Json<MrpReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:inventory:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let today = Local::now().date_naive();
    let nodes = explode_bom_recursive(pool, req.bom_id, req.plan_qty).await?;

    // Aggregate leaf requirements (components with no active sub-BOM)
    let mut leaf_req: HashMap<Uuid, (String, String, Decimal)> = HashMap::new();
    for n in nodes {
        if !n.has_sub_bom {
            let e = leaf_req.entry(n.component_product_id).or_insert((n.component_code, n.component_name, Decimal::ZERO));
            e.2 += n.required_qty;
        }
    }

    let mut out = Vec::new();
    let mut shortage_items = 0;
    for (pid, (pcode, pname, need)) in leaf_req {
        let avail: (Decimal,) = sqlx::query_as(
            r#"SELECT COALESCE(SUM(b.qty_on_hand - b.qty_reserved), 0)
               FROM inventory_batches b JOIN warehouse_zones z ON z.id=b.zone_id
               WHERE b.product_id=$1 AND z.is_sellable=TRUE AND b.status='NORMAL' AND b.expiry_date >= $2"#,
        ).bind(pid).bind(today).fetch_one(pool).await?;
        let shortage = (need - avail.0).max(Decimal::ZERO);
        if shortage > Decimal::ZERO { shortage_items += 1; }
        out.push(json!({
            "product_id": pid, "product_code": pcode, "product_name": pname,
            "required_qty": need, "available_qty": avail.0, "shortage_qty": shortage,
            "is_ready": shortage == Decimal::ZERO
        }));
    }

    Ok(Json(json!({
        "bom_id": req.bom_id, "plan_qty": req.plan_qty, "shortage_count": shortage_items,
        "all_ready": shortage_items == 0, "items": out
    })))
}

// ===== 3. 生产制令 (SCZL)、物料分解 (WLFJ)、生产领料 (SCLL)、验收完工入库 (SCRK/SCYS) =====
#[derive(Debug, Deserialize)]
pub struct ProdOrderReq {
    pub product_id: Uuid,
    pub bom_id: Option<Uuid>,
    pub plan_qty: Decimal,
    pub workshop: Option<String>,
    pub linked_so_no: Option<String>,
    pub planned_batch_no: Option<String>,
    pub supervisor_name: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub remark: Option<String>,
}

#[derive(Debug, FromRow, serde::Serialize)]
struct ProdOrderDbRow {
    id: Uuid,
    order_no: String,
    product_id: Uuid,
    product_name: Option<String>,
    bom_id: Option<Uuid>,
    bom_code: Option<String>,
    plan_qty: Decimal,
    completed_qty: Decimal,
    workshop: String,
    linked_so_no: Option<String>,
    planned_batch_no: Option<String>,
    supervisor_name: Option<String>,
    start_date: NaiveDate,
    due_date: Option<NaiveDate>,
    status: String,
    creator_name: String,
}

pub async fn list_production_orders(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "dashboard:view"])?;
    let rows: Vec<ProdOrderDbRow> = sqlx::query_as(
        r#"SELECT o.id, o.order_no, o.product_id, p.name AS product_name, o.bom_id, b.bom_code,
                  o.plan_qty, o.completed_qty, o.workshop, o.linked_so_no, o.planned_batch_no,
                  o.supervisor_name, o.start_date, o.due_date, o.status, o.creator_name
           FROM production_orders o LEFT JOIN products p ON p.id=o.product_id LEFT JOIN bom_headers b ON b.id=o.bom_id
           ORDER BY o.created_at DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

pub async fn create_production_order(State(state): State<AppState>, actor: AuthUser, Json(req): Json<ProdOrderReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "warehouse:inventory:view"])?;
    let no = state.redis.next_doc_no(actor.account_set, "SCZL").await?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO production_orders
            (id, order_no, product_id, bom_id, plan_qty, workshop, linked_so_no,
             planned_batch_no, supervisor_name, due_date, status, creator_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,'RELEASED',$11,$12)"#,
    )
    .bind(id).bind(&no).bind(req.product_id).bind(req.bom_id).bind(req.plan_qty)
    .bind(req.workshop.as_deref().unwrap_or("装配一车间"))
    .bind(req.linked_so_no.as_deref()).bind(req.planned_batch_no.as_deref())
    .bind(req.supervisor_name.as_deref()).bind(req.due_date)
    .bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "order_no": no, "status": "RELEASED", "message": "生产制令已下达" })))
}

pub async fn decompose_production_order(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "warehouse:inventory:view"])?;
    let pool = actor.pool(&state);
    let row: Option<(Option<Uuid>, Decimal)> = sqlx::query_as("SELECT bom_id, plan_qty FROM production_orders WHERE id=$1").bind(id).fetch_optional(pool).await?;
    let (opt_bom, pq) = row.ok_or_else(|| ApiError::NotFound("生产制令不存在".to_string()))?;
    let bom_id = opt_bom.ok_or_else(|| ApiError::unprocessable("该生产制令未绑定 BOM", None))?;
    let nodes = explode_bom_recursive(pool, bom_id, pq).await?;
    let items_json: Vec<Value> = nodes.into_iter().map(|n| json!({
        "level_no": n.level_no, "component_product_id": n.component_product_id,
        "component_code": n.component_code, "component_name": n.component_name, "required_qty": n.required_qty
    })).collect();
    let dno = state.redis.next_doc_no(actor.account_set, "WLFJ").await?;
    let did = Uuid::new_v4();
    sqlx::query("INSERT INTO material_decompositions (id, decomp_no, order_id, bom_id, items_json, operator_name) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(did).bind(&dno).bind(id).bind(bom_id).bind(json!(items_json)).bind(&actor.real_name).execute(pool).await?;
    Ok(Json(json!({ "id": did, "decomp_no": dno, "items": items_json, "message": format!("已完成物料分解 {}", dno) })))
}

#[derive(Debug, Deserialize)]
pub struct IssueItemInput {
    pub batch_id: Uuid,
    pub qty: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct IssueReq {
    pub order_id: Uuid,
    pub remark: Option<String>,
    pub items: Vec<IssueItemInput>,
}

pub async fn create_material_issue(State(state): State<AppState>, actor: AuthUser, Json(req): Json<IssueReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "warehouse:inventory:view"])?;
    let no = state.redis.next_doc_no(actor.account_set, "SCLL").await?;
    let id = Uuid::new_v4();
    let today = Local::now().date_naive();
    let mut tx = actor.pool(&state).begin().await?;
    let (near_days, block_expired) = get_expiry_settings_tx(&mut tx).await?;
    sqlx::query("INSERT INTO production_material_issues (id, issue_no, order_id, operator_name, remark) VALUES ($1,$2,$3,$4,$5)")
        .bind(id).bind(&no).bind(req.order_id).bind(&actor.real_name).bind(req.remark.as_deref()).execute(&mut *tx).await?;
    for it in &req.items {
        let meta: Option<(String, NaiveDate, String)> = sqlx::query_as("SELECT batch_no, expiry_date, status FROM inventory_batches WHERE id=$1 FOR UPDATE")
            .bind(it.batch_id).fetch_optional(&mut *tx).await?;
        let (bno, ed, st) = meta.ok_or_else(|| ApiError::NotFound("原料批次不存在".to_string()))?;
        validate_outbound_batch(today, &bno, ed, near_days, block_expired, &st)?;
        let (_, _, pid, _, _, _) = stock_out_tx(&mut tx, &actor, it.batch_id, it.qty, "OUT_PROD_ISSUE", &no, Some(id), Some("生产领料")).await?;
        sqlx::query("INSERT INTO production_material_issue_items (id, issue_id, batch_id, product_id, batch_no, expiry_date, qty) VALUES ($1,$2,$3,$4,$5,$6,$7)")
            .bind(Uuid::new_v4()).bind(id).bind(it.batch_id).bind(pid).bind(&bno).bind(ed).bind(it.qty).execute(&mut *tx).await?;
    }
    sqlx::query("UPDATE production_orders SET status='IN_PROGRESS' WHERE id=$1 AND status='RELEASED'").bind(req.order_id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "PROD_ISSUE", "production_issue", Some(id.to_string()), None, Some(json!({ "issue_no": no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "issue_no": no, "message": "生产领料已过账扣减原料库存" })))
}

#[derive(Debug, Deserialize)]
pub struct ProdReceiptReq {
    pub order_id: Uuid,
    pub batch_no: String,
    pub sterilization_batch: Option<String>,
    pub qualified_qty: Option<Decimal>,
    pub scrap_qty: Option<Decimal>,
    pub remark: Option<String>,
    pub production_date: Option<NaiveDate>,
    pub expiry_date: NaiveDate,
    pub udi_code: Option<String>,
    pub qty: Decimal,
    pub unit_cost: Option<Decimal>,
    pub inspect_result: Option<String>,
}

pub async fn create_production_receipt(State(state): State<AppState>, actor: AuthUser, Json(req): Json<ProdReceiptReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "purchase:inbound:manage", "warehouse:inventory:view"])?;
    let no = state.redis.next_doc_no(actor.account_set, "SCRK").await?;
    let id = Uuid::new_v4();
    let result = req.inspect_result.as_deref().unwrap_or("QUALIFIED");
    let mut tx = actor.pool(&state).begin().await?;
    let ord: Option<(Uuid, Decimal, Decimal)> = sqlx::query_as("SELECT product_id, plan_qty, completed_qty FROM production_orders WHERE id=$1 FOR UPDATE")
        .bind(req.order_id).fetch_optional(&mut *tx).await?;
    let (prod_id, plan_qty, comp_qty) = ord.ok_or_else(|| ApiError::NotFound("生产制令不存在".to_string()))?;

    let (wh, zone) = find_zone_by_type_tx(&mut tx, if result == "QUALIFIED" { "QUALIFIED" } else { "UNQUALIFIED" }).await?;
    let bid = stock_in_tx(
        &mut tx, &actor, wh, zone, prod_id, None, req.batch_no.trim(), "",
        req.sterilization_batch.as_deref(), req.udi_code.as_deref(),
        req.production_date, req.expiry_date, req.unit_cost.unwrap_or(Decimal::ZERO), req.qty,
        if result == "QUALIFIED" { "NORMAL" } else { "UNQUALIFIED" }, None,
        "IN_PROD_RECEIPT", &no, Some(id), Some("生产完工入库"),
    ).await?;

    let qual_q = req.qualified_qty.unwrap_or(if result == "QUALIFIED" { req.qty } else { Decimal::ZERO });
    let scrap_q = req.scrap_qty.unwrap_or(Decimal::ZERO);
    sqlx::query(
        r#"INSERT INTO production_receipts
            (id, receipt_no, order_id, product_id, batch_id, batch_no, sterilization_batch,
             production_date, expiry_date, udi_code, qty, qualified_qty, scrap_qty,
             unit_cost, inspect_result, inspector_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,COALESCE($8, CURRENT_DATE),$9,$10,$11,$12,$13,$14,$15,$16,$17)"#,
    )
    .bind(id).bind(&no).bind(req.order_id).bind(prod_id).bind(bid).bind(req.batch_no.trim())
    .bind(req.sterilization_batch.as_deref()).bind(req.production_date).bind(req.expiry_date)
    .bind(req.udi_code.as_deref()).bind(req.qty).bind(qual_q).bind(scrap_q)
    .bind(req.unit_cost.unwrap_or(Decimal::ZERO)).bind(result).bind(&actor.real_name)
    .bind(req.remark.as_deref()).execute(&mut *tx).await?;

    if result == "QUALIFIED" {
        let new_comp = comp_qty + req.qty;
        let new_st = if new_comp >= plan_qty { "COMPLETED" } else { "IN_PROGRESS" };
        sqlx::query("UPDATE production_orders SET completed_qty=$1, status=$2 WHERE id=$3").bind(new_comp).bind(new_st).bind(req.order_id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "receipt_no": no, "batch_id": bid, "message": "生产验收与完工入库完成" })))
}

// ===== 4. 外协管理 (GWCK / GWRK / GWTH) =====
#[derive(Debug, Deserialize)]
pub struct OutsourceItemInput {
    pub batch_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
    pub batch_no: Option<String>,
    pub expiry_date: Option<NaiveDate>,
    pub qty: Decimal,
    pub unit_cost: Option<Decimal>,
}

#[derive(Debug, Deserialize)]
pub struct OutsourceReq {
    pub doc_type: String, // ISSUE (GWCK) | RECEIPT (GWRK) | RETURN (GWTH)
    pub supplier_id: Uuid,
    pub contract_no: Option<String>,
    pub pay_method: Option<String>,
    pub expected_return_date: Option<NaiveDate>,
    pub quality_standard: Option<String>,
    pub processing_fee: Option<Decimal>,
    pub remark: Option<String>,
    pub items: Vec<OutsourceItemInput>,
}

#[derive(Debug, FromRow, serde::Serialize)]
struct OutsourceDbRow {
    id: Uuid,
    doc_no: String,
    doc_type: String,
    supplier_id: Uuid,
    supplier_name: Option<String>,
    contract_no: Option<String>,
    pay_method: String,
    expected_return_date: Option<NaiveDate>,
    quality_standard: Option<String>,
    processing_fee: Decimal,
    doc_date: NaiveDate,
    operator_name: String,
    remark: Option<String>,
}

pub async fn list_outsource_orders(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "purchase:order:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<OutsourceDbRow> = sqlx::query_as(
        r#"SELECT o.id, o.doc_no, o.doc_type, o.supplier_id, s.name AS supplier_name,
                  o.contract_no, o.pay_method, o.expected_return_date, o.quality_standard,
                  o.processing_fee, o.doc_date, o.operator_name, o.remark
           FROM outsource_orders o LEFT JOIN suppliers s ON s.id=o.supplier_id
           ORDER BY o.created_at DESC"#,
    ).fetch_all(pool).await?;
    let mut out = Vec::new();
    for h in rows {
        let items: Vec<(Uuid, Option<Uuid>, Uuid, Option<String>, String, NaiveDate, Decimal, Decimal)> = sqlx::query_as(
            "SELECT i.id, i.batch_id, i.product_id, p.name, i.batch_no, i.expiry_date, i.qty, i.unit_cost
             FROM outsource_order_items i LEFT JOIN products p ON p.id=i.product_id WHERE i.outsource_id=$1",
        ).bind(h.id).fetch_all(pool).await?;
        let mut v = serde_json::to_value(&h).unwrap_or_else(|_| json!({}));
        if let Some(obj) = v.as_object_mut() {
            obj.insert(
                "items".to_string(),
                json!(items.into_iter().map(|(iid, bid, pid, pn, bn, ed, q, uc)| json!({
                    "id": iid, "batch_id": bid, "product_id": pid, "product_name": pn, "batch_no": bn, "expiry_date": ed, "qty": q, "unit_cost": uc
                })).collect::<Vec<_>>()),
            );
        }
        out.push(v);
    }
    Ok(Json(out))
}

pub async fn create_outsource_order(State(state): State<AppState>, actor: AuthUser, Json(req): Json<OutsourceReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["warehouse:transfer:manage", "purchase:order:manage"])?;
    let prefix = match req.doc_type.as_str() {
        "ISSUE" => "GWCK",
        "RECEIPT" => "GWRK",
        "RETURN" => "GWTH",
        _ => return Err(ApiError::BadRequest("doc_type 仅允许 ISSUE / RECEIPT / RETURN".to_string())),
    };
    let no = state.redis.next_doc_no(actor.account_set, prefix).await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO outsource_orders
            (id, doc_no, doc_type, supplier_id, contract_no, pay_method,
             expected_return_date, quality_standard, processing_fee, operator_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)"#,
    )
    .bind(id).bind(&no).bind(&req.doc_type).bind(req.supplier_id)
    .bind(req.contract_no.as_deref()).bind(req.pay_method.as_deref().unwrap_or("BANK"))
    .bind(req.expected_return_date).bind(req.quality_standard.as_deref())
    .bind(req.processing_fee.unwrap_or(Decimal::ZERO))
    .bind(&actor.real_name).bind(req.remark.as_deref()).execute(&mut *tx).await?;

    let (wh, zone) = find_zone_by_type_tx(&mut tx, "QUALIFIED").await?;
    let (near_days, block_expired) = get_expiry_settings_tx(&mut tx).await?;
    let today = Local::now().date_naive();
    for it in &req.items {
        match req.doc_type.as_str() {
            "ISSUE" | "RETURN" => {
                let bid = it.batch_id.ok_or_else(|| ApiError::BadRequest("外协出库/退货必须选择库存批次".to_string()))?;
                let meta: (String, NaiveDate, String) = sqlx::query_as("SELECT batch_no, expiry_date, status FROM inventory_batches WHERE id=$1")
                    .bind(bid)
                    .fetch_one(&mut *tx)
                    .await?;
                if req.doc_type == "ISSUE" {
                    validate_outbound_batch(today, &meta.0, meta.1, near_days, block_expired, &meta.2)?;
                }
                let ed = meta.1;
                let (_, _, pid, bno, uc, _) = stock_out_tx(&mut tx, &actor, bid, it.qty, if req.doc_type == "ISSUE" { "OUT_OUTSOURCE" } else { "OUT_OUTSOURCE_RET" }, &no, Some(id), Some("外协作业")).await?;
                sqlx::query("INSERT INTO outsource_order_items (id, outsource_id, batch_id, product_id, batch_no, expiry_date, qty, unit_cost) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)")
                    .bind(Uuid::new_v4()).bind(id).bind(bid).bind(pid).bind(&bno).bind(ed).bind(it.qty).bind(uc).execute(&mut *tx).await?;
            }
            "RECEIPT" => {
                let pid = it.product_id.ok_or_else(|| ApiError::BadRequest("外协入库必须选择器械".to_string()))?;
                let bno = it.batch_no.as_deref().map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| ApiError::BadRequest("外协入库必须填写批号".to_string()))?;
                let ed = it.expiry_date.ok_or_else(|| ApiError::BadRequest("外协入库必须填写效期".to_string()))?;
                let uc = it.unit_cost.unwrap_or(Decimal::ZERO);
                let bid = stock_in_tx(&mut tx, &actor, wh, zone, pid, Some(req.supplier_id), bno, "", None, None, None, ed, uc, it.qty, "NORMAL", None, "IN_OUTSOURCE", &no, Some(id), Some("外协成品入库")).await?;
                sqlx::query("INSERT INTO outsource_order_items (id, outsource_id, batch_id, product_id, batch_no, expiry_date, qty, unit_cost) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)")
                    .bind(Uuid::new_v4()).bind(id).bind(bid).bind(pid).bind(bno).bind(ed).bind(it.qty).bind(uc).execute(&mut *tx).await?;
            }
            _ => {}
        }
    }
    record_user_audit_tx(
        &mut tx,
        &actor,
        "OUTSOURCE",
        "outsource_order",
        Some(id.to_string()),
        None,
        Some(json!({ "doc_no": no, "doc_type": req.doc_type, "supplier_id": req.supplier_id })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "doc_no": no, "doc_type": req.doc_type, "message": format!("外协单据 {} 已过账", no) })))
}
