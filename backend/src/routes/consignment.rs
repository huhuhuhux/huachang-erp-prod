use axum::{
    extract::{Query, State},
    Json,
};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::expiry::validate_outbound_batch;
use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;
use crate::services::inventory::{find_zone_by_type_tx, get_expiry_settings_tx, stock_in_tx, stock_out_tx};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct ConsignStockQuery {
    pub consign_type: Option<String>, // ENTRUSTED_IN | CONSIGNED_OUT
    pub partner_id: Option<Uuid>,
}

#[derive(Debug, FromRow, Serialize)]
struct ConsignStockRow {
    id: Uuid,
    consign_type: String,
    partner_id: Uuid,
    partner_name: String,
    product_id: Uuid,
    product_code: String,
    product_name: String,
    batch_no: String,
    expiry_date: Option<NaiveDate>,
    qty_on_hand: Decimal,
    settled_qty: Decimal,
    unit_price: Decimal,
    tax_rate: Decimal,
    updated_at: DateTime<Utc>,
}

pub async fn list_consignment_stocks(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<ConsignStockQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "purchase:order:view", "sales:order:view", "dashboard:view"])?;
    let rows: Vec<ConsignStockRow> = sqlx::query_as(
        r#"SELECT c.id, c.consign_type, c.partner_id, c.partner_name,
                  c.product_id, p.code AS product_code, p.name AS product_name,
                  c.batch_no, c.expiry_date, c.qty_on_hand, c.settled_qty,
                  c.unit_price, c.tax_rate, c.updated_at
           FROM consignment_stocks c
           JOIN products p ON p.id = c.product_id
           WHERE ($1::VARCHAR IS NULL OR c.consign_type = $1)
             AND ($2::UUID IS NULL OR c.partner_id = $2)
           ORDER BY c.consign_type, c.partner_name, p.code"#,
    )
    .bind(q.consign_type.as_deref())
    .bind(q.partner_id)
    .fetch_all(actor.pool(&state))
    .await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, Deserialize)]
pub struct ConsignDocQuery {
    pub doc_type: Option<String>,
    pub consign_type: Option<String>,
}

#[derive(Debug, FromRow, Serialize)]
struct ConsignDocRow {
    id: Uuid,
    doc_no: String,
    doc_type: String,
    consign_type: String,
    partner_id: Uuid,
    partner_name: String,
    warehouse_id: Option<Uuid>,
    doc_date: NaiveDate,
    total_qty: Decimal,
    total_amount: Decimal,
    status: String,
    finance_ref: Option<String>,
    operator_name: String,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow, Serialize)]
struct ConsignDocItemRow {
    id: Uuid,
    product_id: Uuid,
    product_code: String,
    product_name: String,
    batch_id: Option<Uuid>,
    batch_no: String,
    expiry_date: Option<NaiveDate>,
    qty: Decimal,
    old_price: Option<Decimal>,
    unit_price: Decimal,
    tax_rate: Decimal,
    line_amount: Decimal,
    remark: Option<String>,
}

pub async fn list_consignment_docs(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<ConsignDocQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "purchase:order:view", "sales:order:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let headers: Vec<ConsignDocRow> = sqlx::query_as(
        r#"SELECT id, doc_no, doc_type, consign_type, partner_id, partner_name, warehouse_id,
                  doc_date, total_qty, total_amount, status, finance_ref, operator_name, remark, created_at
           FROM consignment_docs
           WHERE ($1::VARCHAR IS NULL OR doc_type = $1)
             AND ($2::VARCHAR IS NULL OR consign_type = $2)
           ORDER BY created_at DESC"#,
    )
    .bind(q.doc_type.as_deref())
    .bind(q.consign_type.as_deref())
    .fetch_all(pool).await?;
    let mut out = Vec::with_capacity(headers.len());
    for h in headers {
        let items: Vec<ConsignDocItemRow> = sqlx::query_as(
            r#"SELECT i.id, i.product_id, p.code AS product_code, p.name AS product_name,
                      i.batch_id, i.batch_no, i.expiry_date, i.qty, i.old_price,
                      i.unit_price, i.tax_rate, i.line_amount, i.remark
               FROM consignment_doc_items i
               JOIN products p ON p.id = i.product_id
               WHERE i.doc_id = $1"#,
        )
        .bind(h.id).fetch_all(pool).await?;
        let mut v = serde_json::to_value(&h).unwrap_or(json!({}));
        if let Some(obj) = v.as_object_mut() { obj.insert("items".into(), json!(items)); }
        out.push(v);
    }
    Ok(Json(out))
}

#[derive(Debug, Deserialize)]
pub struct ConsignItemInput {
    pub product_id: Option<Uuid>,
    pub batch_id: Option<Uuid>,
    pub batch_no: Option<String>,
    pub expiry_date: Option<NaiveDate>,
    pub qty: Decimal,
    pub unit_price: Decimal,
    pub tax_rate: Option<Decimal>,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateConsignDocReq {
    pub doc_type: String, // STSH | STTH | STSB | STJS | WTFH | WTTH | WTSB | WTJS
    pub partner_id: Uuid,
    pub partner_name: Option<String>,
    pub warehouse_id: Option<Uuid>,
    pub doc_date: Option<NaiveDate>,
    pub remark: Option<String>,
    pub items: Vec<ConsignItemInput>,
}

/// 统一处理 8 类受托/委托代销单据（全原子事务 + 过期批 422 硬拦截 + 结算自动生成往来记录）
pub async fn create_consignment_doc(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateConsignDocReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["purchase:order:manage", "sales:outbound:manage", "warehouse:transfer:manage", "finance:payable:manage", "finance:receivable:manage"])?;
    let dtype = req.doc_type.trim().to_uppercase();
    let consign_type = match dtype.as_str() {
        "STSH" | "STTH" | "STSB" | "STJS" => "ENTRUSTED_IN",
        "WTFH" | "WTTH" | "WTSB" | "WTJS" => "CONSIGNED_OUT",
        _ => return Err(ApiError::BadRequest(format!("不支持的代销单据类型: {}", dtype))),
    };
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("代销单据明细不能为空".to_string()));
    }

    let no = state.redis.next_doc_no(actor.account_set, &dtype).await?;
    let doc_id = Uuid::new_v4();
    let today = Local::now().date_naive();
    let doc_date = req.doc_date.unwrap_or(today);

    let mut tx = actor.pool(&state).begin().await?;
    let partner_name = match req.partner_name {
        Some(n) if !n.trim().is_empty() => n.trim().to_string(),
        _ => {
            if consign_type == "ENTRUSTED_IN" {
                sqlx::query_scalar::<_, String>("SELECT name FROM suppliers WHERE id=$1")
                    .bind(req.partner_id).fetch_optional(&mut *tx).await?
                    .unwrap_or_else(|| "未知供应商".to_string())
            } else {
                sqlx::query_scalar::<_, String>("SELECT name FROM customers WHERE id=$1")
                    .bind(req.partner_id).fetch_optional(&mut *tx).await?
                    .unwrap_or_else(|| "未知客户".to_string())
            }
        }
    };

    sqlx::query(
        r#"INSERT INTO consignment_docs
            (id, doc_no, doc_type, consign_type, partner_id, partner_name, warehouse_id, doc_date, status, operator_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,'POSTED',$9,$10)"#,
    )
    .bind(doc_id).bind(&no).bind(&dtype).bind(consign_type)
    .bind(req.partner_id).bind(&partner_name).bind(req.warehouse_id)
    .bind(doc_date).bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;

    let (near_days, block_expired) = get_expiry_settings_tx(&mut tx).await?;
    let mut tot_q = Decimal::ZERO;
    let mut tot_a = Decimal::ZERO;

    for it in &req.items {
        let tax_rate = it.tax_rate.unwrap_or(Decimal::from(13));
        let mut old_price: Option<Decimal> = None;
        let mut resolved_pid = it.product_id;
        let mut resolved_bno = it.batch_no.clone().unwrap_or_default();
        let mut resolved_exp = it.expiry_date;

        match dtype.as_str() {
            "STSH" => {
                // 受托收货：加受托库存
                let pid = resolved_pid.ok_or_else(|| ApiError::BadRequest("STSH 必须指定 product_id".to_string()))?;
                if resolved_bno.trim().is_empty() {
                    return Err(ApiError::BadRequest("STSH 必须指定 batch_no".to_string()));
                }
                if it.qty <= Decimal::ZERO {
                    return Err(ApiError::BadRequest("收货数量必须大于 0".to_string()));
                }
                sqlx::query(
                    r#"INSERT INTO consignment_stocks
                        (id, consign_type, partner_id, partner_name, product_id, batch_no, expiry_date, qty_on_hand, settled_qty, unit_price, tax_rate, updated_at)
                       VALUES ($1,'ENTRUSTED_IN',$2,$3,$4,$5,$6,$7,0,$8,$9,NOW())
                       ON CONFLICT (consign_type, partner_id, product_id, batch_no)
                       DO UPDATE SET qty_on_hand = consignment_stocks.qty_on_hand + EXCLUDED.qty_on_hand,
                                     unit_price = EXCLUDED.unit_price,
                                     expiry_date = COALESCE(EXCLUDED.expiry_date, consignment_stocks.expiry_date),
                                     updated_at = NOW()"#,
                )
                .bind(Uuid::new_v4()).bind(req.partner_id).bind(&partner_name).bind(pid)
                .bind(&resolved_bno).bind(resolved_exp).bind(it.qty).bind(it.unit_price).bind(tax_rate)
                .execute(&mut *tx).await?;
            }
            "WTFH" => {
                // 委托发货：严格过期批 422 硬拦截 + 扣我司正式库存 + 加委托库存
                let bid = it.batch_id.ok_or_else(|| ApiError::BadRequest("WTFH 必须指定 batch_id".to_string()))?;
                let meta: Option<(String, NaiveDate, String)> = sqlx::query_as(
                    "SELECT batch_no, expiry_date, status FROM inventory_batches WHERE id=$1",
                ).bind(bid).fetch_optional(&mut *tx).await?;
                let (bno, exp, bstatus) = meta.ok_or_else(|| ApiError::NotFound("委托发货批次不存在".to_string()))?;
                let _w = validate_outbound_batch(today, &bno, exp, near_days, block_expired, &bstatus)?;
                let (_, _, pid, real_bno, _, _) = stock_out_tx(
                    &mut tx, &actor, bid, it.qty, "CONSIGN_OUT", &no, Some(doc_id), Some("委托代销发货"),
                ).await?;
                resolved_pid = Some(pid);
                resolved_bno = real_bno.clone();
                resolved_exp = Some(exp);

                sqlx::query(
                    r#"INSERT INTO consignment_stocks
                        (id, consign_type, partner_id, partner_name, product_id, batch_no, expiry_date, qty_on_hand, settled_qty, unit_price, tax_rate, updated_at)
                       VALUES ($1,'CONSIGNED_OUT',$2,$3,$4,$5,$6,$7,0,$8,$9,NOW())
                       ON CONFLICT (consign_type, partner_id, product_id, batch_no)
                       DO UPDATE SET qty_on_hand = consignment_stocks.qty_on_hand + EXCLUDED.qty_on_hand,
                                     unit_price = EXCLUDED.unit_price,
                                     updated_at = NOW()"#,
                )
                .bind(Uuid::new_v4()).bind(req.partner_id).bind(&partner_name).bind(pid)
                .bind(&real_bno).bind(exp).bind(it.qty).bind(it.unit_price).bind(tax_rate)
                .execute(&mut *tx).await?;
            }
            "STTH" | "WTTH" => {
                // 退货：扣减对应代销库存（WTTH 同时回入我司合格品区！）
                let pid = resolved_pid.ok_or_else(|| ApiError::BadRequest("退货必须指定 product_id".to_string()))?;
                let row: Option<(Uuid, Decimal, Option<NaiveDate>, Decimal)> = sqlx::query_as(
                    r#"SELECT id, qty_on_hand, expiry_date, unit_price FROM consignment_stocks
                       WHERE consign_type=$1 AND partner_id=$2 AND product_id=$3 AND batch_no=$4 FOR UPDATE"#,
                )
                .bind(consign_type).bind(req.partner_id).bind(pid).bind(&resolved_bno)
                .fetch_optional(&mut *tx).await?;
                let (sid, sqty, sexp, uprice) = row.ok_or_else(|| {
                    ApiError::unprocessable(format!("代销库存不存在：批号 {}", resolved_bno), None)
                })?;
                if it.qty > sqty {
                    return Err(ApiError::unprocessable(
                        format!("代销库存不足：批号 {} 当前 {}，退货 {}", resolved_bno, sqty, it.qty), None,
                    ));
                }
                sqlx::query("UPDATE consignment_stocks SET qty_on_hand = qty_on_hand - $1, updated_at=NOW() WHERE id=$2")
                    .bind(it.qty).bind(sid).execute(&mut *tx).await?;
                if dtype == "WTTH" {
                    let (wh_id, zone_id) = find_zone_by_type_tx(&mut tx, "QUALIFIED").await?;
                    let exp_d = resolved_exp.or(sexp).unwrap_or_else(|| today + chrono::Duration::days(365));
                    resolved_exp = Some(exp_d);
                    stock_in_tx(
                        &mut tx, &actor, wh_id, zone_id, pid, None, &resolved_bno, "", None, None,
                        None, exp_d, uprice, it.qty, "NORMAL", None, "CONSIGN_RETURN", &no, Some(doc_id), Some("委托代销退货回仓"),
                    ).await?;
                }
            }
            "STSB" | "WTSB" => {
                // 调价：更新代销单价
                let pid = resolved_pid.ok_or_else(|| ApiError::BadRequest("调价必须指定 product_id".to_string()))?;
                let row: Option<(Uuid, Decimal)> = sqlx::query_as(
                    r#"SELECT id, unit_price FROM consignment_stocks
                       WHERE consign_type=$1 AND partner_id=$2 AND product_id=$3 AND batch_no=$4 FOR UPDATE"#,
                )
                .bind(consign_type).bind(req.partner_id).bind(pid).bind(&resolved_bno)
                .fetch_optional(&mut *tx).await?;
                let (sid, op) = row.ok_or_else(|| {
                    ApiError::NotFound(format!("未找到待调价代销库存：批号 {}", resolved_bno))
                })?;
                old_price = Some(op);
                sqlx::query("UPDATE consignment_stocks SET unit_price=$1, tax_rate=$2, updated_at=NOW() WHERE id=$3")
                    .bind(it.unit_price).bind(tax_rate).bind(sid).execute(&mut *tx).await?;
            }
            "STJS" | "WTJS" => {
                // 结算：核销代销库存 + 累计 settled_qty
                let pid = resolved_pid.ok_or_else(|| ApiError::BadRequest("结算必须指定 product_id".to_string()))?;
                let row: Option<(Uuid, Decimal)> = sqlx::query_as(
                    r#"SELECT id, qty_on_hand FROM consignment_stocks
                       WHERE consign_type=$1 AND partner_id=$2 AND product_id=$3 AND batch_no=$4 FOR UPDATE"#,
                )
                .bind(consign_type).bind(req.partner_id).bind(pid).bind(&resolved_bno)
                .fetch_optional(&mut *tx).await?;
                let (sid, sqty) = row.ok_or_else(|| {
                    ApiError::unprocessable(format!("代销库存不存在：批号 {}", resolved_bno), None)
                })?;
                if it.qty > sqty {
                    return Err(ApiError::unprocessable(
                        format!("可结算代销库存不足：批号 {} 当前 {}，尝试结算 {}", resolved_bno, sqty, it.qty), None,
                    ));
                }
                sqlx::query(
                    "UPDATE consignment_stocks SET qty_on_hand = qty_on_hand - $1, settled_qty = settled_qty + $1, updated_at=NOW() WHERE id=$2",
                )
                .bind(it.qty).bind(sid).execute(&mut *tx).await?;
            }
            _ => unreachable!(),
        }

        let pid = resolved_pid.ok_or_else(|| ApiError::BadRequest("缺失 product_id".to_string()))?;
        let amt = if matches!(dtype.as_str(), "STSB" | "WTSB") {
            Decimal::ZERO
        } else {
            (it.qty * it.unit_price).round_dp(2)
        };
        tot_q += it.qty;
        tot_a += amt;

        sqlx::query(
            r#"INSERT INTO consignment_doc_items
                (id, doc_id, product_id, batch_id, batch_no, expiry_date, qty, old_price, unit_price, tax_rate, line_amount, remark)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)"#,
        )
        .bind(Uuid::new_v4()).bind(doc_id).bind(pid).bind(it.batch_id)
        .bind(&resolved_bno).bind(resolved_exp).bind(it.qty).bind(old_price)
        .bind(it.unit_price).bind(tax_rate).bind(amt).bind(it.remark.as_deref())
        .execute(&mut *tx).await?;
    }

    // 结算单自动写入 finance_payments 往来记录（STJS -> PAYABLE, WTJS -> RECEIVABLE）
    let mut finance_ref: Option<String> = None;
    if matches!(dtype.as_str(), "STJS" | "WTJS") && tot_a > Decimal::ZERO {
        let dir = if dtype == "STJS" { "PAYABLE" } else { "RECEIVABLE" };
        let pay_no = state.redis.next_doc_no(actor.account_set, if dtype == "STJS" { "FK" } else { "SK" }).await?;
        sqlx::query(
            r#"INSERT INTO finance_payments
                (id, pay_no, direction, partner_id, partner_name, ref_doc_no, amount, pay_method, pay_date, remark, operator_name)
               VALUES ($1,$2,$3,$4,$5,$6,$7,'BANK',$8,$9,$10)"#,
        )
        .bind(Uuid::new_v4()).bind(&pay_no).bind(dir).bind(req.partner_id).bind(&partner_name)
        .bind(&no).bind(tot_a).bind(doc_date)
        .bind(format!("{} 代销结算自动生成", dtype))
        .bind(&actor.real_name)
        .execute(&mut *tx).await?;
        finance_ref = Some(pay_no);
    }

    sqlx::query("UPDATE consignment_docs SET total_qty=$1, total_amount=$2, finance_ref=$3 WHERE id=$4")
        .bind(tot_q).bind(tot_a).bind(finance_ref.as_deref()).bind(doc_id)
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "id": doc_id,
        "doc_no": no,
        "doc_type": dtype,
        "total_amount": tot_a,
        "finance_ref": finance_ref,
        "message": format!("代销单据 {} ({}) 已过账", no, dtype)
    })))
}

#[derive(Debug, FromRow, Serialize)]
struct ConsignSummaryRow {
    consign_type: String,
    partner_count: i64,
    total_on_hand: Decimal,
    total_settled: Decimal,
    total_value: Decimal,
}

pub async fn consignment_summary(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["warehouse:inventory:view", "dashboard:view"])?;
    let rows: Vec<ConsignSummaryRow> = sqlx::query_as(
        r#"SELECT consign_type,
                  COUNT(DISTINCT partner_id) AS partner_count,
                  COALESCE(SUM(qty_on_hand), 0) AS total_on_hand,
                  COALESCE(SUM(settled_qty), 0) AS total_settled,
                  COALESCE(SUM(qty_on_hand * unit_price), 0)::NUMERIC(14,2) AS total_value
           FROM consignment_stocks
           GROUP BY consign_type"#,
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}
