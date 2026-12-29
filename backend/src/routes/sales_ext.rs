use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::expiry::validate_outbound_batch;
use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::services::inventory::{get_expiry_settings_tx, stock_out_tx};
use crate::services::workflow::submit_workflow_tx;
use crate::state::AppState;

/// 内部工具：自动刷新客户价格记忆 (oewkxd)
pub async fn upsert_customer_price_memory_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    customer_id: Uuid,
    product_id: Uuid,
    price: Decimal,
    so_no: Option<&str>,
) -> ApiResult<()> {
    if price <= Decimal::ZERO {
        return Ok(());
    }
    sqlx::query(
        r#"INSERT INTO customer_price_memories (id, customer_id, product_id, last_price, lowest_price, highest_price, avg_price, last_so_no, last_date, updated_at)
           VALUES ($1,$2,$3,$4,$4,$4,$4,$5,CURRENT_DATE,NOW())
           ON CONFLICT (customer_id, product_id) DO UPDATE SET
               last_price = EXCLUDED.last_price,
               lowest_price = LEAST(customer_price_memories.lowest_price, EXCLUDED.last_price),
               highest_price = GREATEST(customer_price_memories.highest_price, EXCLUDED.last_price),
               avg_price = ROUND((customer_price_memories.avg_price + EXCLUDED.last_price) / 2.0, 4),
               last_so_no = COALESCE(EXCLUDED.last_so_no, customer_price_memories.last_so_no),
               last_date = CURRENT_DATE,
               updated_at = NOW()"#,
    )
    .bind(Uuid::new_v4())
    .bind(customer_id)
    .bind(product_id)
    .bind(price)
    .bind(so_no)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

// ===== 1. 销售合同 (XSHT) =====

#[derive(Debug, Deserialize)]
pub struct SalesContractItemInput {
    pub product_id: Uuid,
    pub qty: Decimal,
    pub unit_price: Decimal,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSalesContractReq {
    pub title: Option<String>,
    pub customer_id: Uuid,
    pub sign_date: Option<NaiveDate>,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub pay_method: Option<String>,
    pub delivery_address: Option<String>,
    pub quality_clause: Option<String>,
    pub remark: Option<String>,
    pub items: Vec<SalesContractItemInput>,
}

#[derive(Debug, FromRow, serde::Serialize)]
struct SalesContractDbRow {
    id: Uuid,
    contract_no: String,
    title: Option<String>,
    customer_id: Uuid,
    customer_name: Option<String>,
    sign_date: NaiveDate,
    start_date: NaiveDate,
    end_date: NaiveDate,
    pay_method: String,
    delivery_address: Option<String>,
    quality_clause: Option<String>,
    subtotal_excl_tax: Decimal,
    total_tax: Decimal,
    total_amount: Decimal,
    status: String,
    workflow_instance_id: Option<Uuid>,
    sales_rep_name: String,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_sales_contracts(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<SalesContractDbRow> = sqlx::query_as(
        r#"SELECT sc.id, sc.contract_no, sc.title, sc.customer_id, c.name AS customer_name,
                  sc.sign_date, sc.start_date, sc.end_date, sc.pay_method,
                  sc.delivery_address, sc.quality_clause, sc.subtotal_excl_tax, sc.total_tax,
                  sc.total_amount, sc.status, sc.workflow_instance_id, sc.sales_rep_name,
                  sc.remark, sc.created_at
           FROM sales_contracts sc LEFT JOIN customers c ON c.id=sc.customer_id
           ORDER BY sc.created_at DESC"#,
    )
    .fetch_all(pool)
    .await?;
    let mut out = Vec::new();
    for h in rows {
        let items: Vec<(Uuid, Uuid, Option<String>, Decimal, Decimal, Decimal, Decimal)> = sqlx::query_as(
            "SELECT i.id, i.product_id, p.name, i.qty, i.ordered_qty, i.unit_price, i.line_amount
             FROM sales_contract_items i LEFT JOIN products p ON p.id=i.product_id WHERE i.contract_id=$1",
        )
        .bind(h.id)
        .fetch_all(pool)
        .await?;
        let mut v = serde_json::to_value(&h).unwrap_or_else(|_| json!({}));
        if let Some(obj) = v.as_object_mut() {
            obj.insert(
                "items".to_string(),
                json!(items.into_iter().map(|(iid, pid, pn, q, oq, up, amt)| json!({
                    "id": iid, "product_id": pid, "product_name": pn, "qty": q, "ordered_qty": oq,
                    "remaining_qty": q - oq, "unit_price": up, "line_amount": amt
                })).collect::<Vec<_>>()),
            );
        }
        out.push(v);
    }
    Ok(Json(out))
}

pub async fn create_sales_contract(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateSalesContractReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:order:manage")?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("销售合同至少需要一条明细".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "XSHT").await?;
    let id = Uuid::new_v4();
    let total: Decimal = req.items.iter().map(|i| (i.qty * i.unit_price).round_dp(2)).sum();
    let excl = (total / Decimal::new(113, 2)).round_dp(2);
    let tax = total - excl;
    let today = Local::now().date_naive();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO sales_contracts
            (id, contract_no, title, customer_id, sign_date, start_date, end_date,
             pay_method, delivery_address, quality_clause, subtotal_excl_tax, total_tax,
             total_amount, status, sales_rep_name, remark)
           VALUES ($1,$2,$3,$4,COALESCE($5,$6),$6,$7,$8,$9,$10,$11,$12,$13,'DRAFT',$14,$15)"#,
    )
    .bind(id).bind(&no).bind(req.title.as_deref()).bind(req.customer_id)
    .bind(req.sign_date).bind(req.start_date.unwrap_or(today))
    .bind(req.end_date.unwrap_or(today + chrono::Duration::days(180)))
    .bind(req.pay_method.as_deref().unwrap_or("BANK"))
    .bind(req.delivery_address.as_deref()).bind(req.quality_clause.as_deref())
    .bind(excl).bind(tax).bind(total).bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    for it in &req.items {
        let amt = (it.qty * it.unit_price).round_dp(2);
        sqlx::query(
            "INSERT INTO sales_contract_items (id, contract_id, product_id, qty, ordered_qty, unit_price, line_amount, remark) VALUES ($1,$2,$3,$4,0,$5,$6,$7)",
        )
        .bind(Uuid::new_v4()).bind(id).bind(it.product_id).bind(it.qty).bind(it.unit_price).bind(amt).bind(it.remark.as_deref())
        .execute(&mut *tx).await?;
    }
    record_user_audit_tx(&mut tx, &actor, "CREATE", "sales_contract", Some(id.to_string()), None, Some(json!({ "contract_no": no, "total": total }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "contract_no": no, "status": "DRAFT", "message": "销售合同已创建" })))
}

pub async fn submit_sales_contract(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:order:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String)> = sqlx::query_as("SELECT contract_no, status FROM sales_contracts WHERE id=$1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (no, st) = row.ok_or_else(|| ApiError::NotFound("销售合同不存在".to_string()))?;
    if !matches!(st.as_str(), "DRAFT" | "RETURNED") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不可提交审批", st)));
    }
    let wf = submit_workflow_tx(&mut tx, &actor, "SALES_CONTRACT", id, &no, &format!("销售合同 {}", no)).await?;
    if wf.status == "IN_APPROVAL" {
        sqlx::query("UPDATE sales_contracts SET status='IN_APPROVAL', workflow_instance_id=$1, updated_at=NOW() WHERE id=$2")
            .bind(wf.instance_id).bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "contract_no": no, "status": wf.status, "auto_passed": wf.auto_passed, "message": wf.message })))
}

#[derive(Debug, Deserialize)]
pub struct PushSoLineInput {
    pub contract_item_id: Uuid,
    pub qty: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct PushSoFromContractReq {
    pub items: Option<Vec<PushSoLineInput>>,
}

pub async fn push_so_from_contract(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    body: Option<Json<PushSoFromContractReq>>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:order:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let hdr: Option<(String, Uuid, String)> = sqlx::query_as("SELECT contract_no, customer_id, status FROM sales_contracts WHERE id=$1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (ct_no, cust_id, st) = hdr.ok_or_else(|| ApiError::NotFound("销售合同不存在".to_string()))?;
    if st != "ACTIVE" {
        return Err(ApiError::unprocessable(format!("仅已生效(ACTIVE)的销售合同可下推订单，当前状态为 [{}]", st), None));
    }

    let req_lines = body.and_then(|b| b.0.items);
    let mut to_order: Vec<(Uuid, Uuid, Decimal, Decimal)> = Vec::new();
    if let Some(lines) = req_lines {
        for l in lines {
            if l.qty <= Decimal::ZERO { continue; }
            let row: Option<(Uuid, Decimal, Decimal, Decimal)> = sqlx::query_as(
                "SELECT product_id, qty, ordered_qty, unit_price FROM sales_contract_items WHERE id=$1 AND contract_id=$2 FOR UPDATE",
            ).bind(l.contract_item_id).bind(id).fetch_optional(&mut *tx).await?;
            let (pid, total_q, ordered_q, up) = row.ok_or_else(|| ApiError::BadRequest("合同行不存在".to_string()))?;
            let rem = total_q - ordered_q;
            if l.qty > rem {
                return Err(ApiError::unprocessable(
                    format!("超合同余量拦截：本行剩余可下推数量 {}，尝试下推 {}", rem, l.qty),
                    Some(json!({ "remaining": rem, "requested": l.qty })),
                ));
            }
            to_order.push((l.contract_item_id, pid, l.qty, up));
        }
    } else {
        let rows: Vec<(Uuid, Uuid, Decimal, Decimal, Decimal)> = sqlx::query_as(
            "SELECT id, product_id, qty, ordered_qty, unit_price FROM sales_contract_items WHERE contract_id=$1 FOR UPDATE",
        ).bind(id).fetch_all(&mut *tx).await?;
        for (iid, pid, tq, oq, up) in rows {
            if tq - oq > Decimal::ZERO {
                to_order.push((iid, pid, tq - oq, up));
            }
        }
    }

    if to_order.is_empty() {
        return Err(ApiError::unprocessable("该合同已无剩余可下推数量", None));
    }

    let so_no = state.redis.next_doc_no(actor.account_set, "XS").await?;
    let so_id = Uuid::new_v4();
    let total_amt: Decimal = to_order.iter().map(|(_, _, q, up)| (*q * *up).round_dp(2)).sum();
    sqlx::query(
        r#"INSERT INTO sales_orders (id, so_no, customer_id, order_date, total_amount, status, sales_rep_id, sales_rep_name, remark)
           VALUES ($1,$2,$3,CURRENT_DATE,$4,'DRAFT',$5,$6,$7)"#,
    )
    .bind(so_id).bind(&so_no).bind(cust_id).bind(total_amt).bind(actor.user_id).bind(&actor.real_name)
    .bind(format!("由销售合同 {} 下推", ct_no)).execute(&mut *tx).await?;

    for (ciid, pid, q, up) in &to_order {
        let amt = (*q * *up).round_dp(2);
        sqlx::query(
            "INSERT INTO sales_order_items (id, so_id, product_id, qty, unit_price, line_amount) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(Uuid::new_v4()).bind(so_id).bind(pid).bind(q).bind(up).bind(amt).execute(&mut *tx).await?;
        sqlx::query("UPDATE sales_contract_items SET ordered_qty = ordered_qty + $1 WHERE id=$2")
            .bind(q).bind(ciid).execute(&mut *tx).await?;
        upsert_customer_price_memory_tx(&mut tx, cust_id, *pid, *up, Some(&so_no)).await?;
    }

    let remain: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(qty - ordered_qty), 0) FROM sales_contract_items WHERE contract_id=$1")
        .bind(id).fetch_one(&mut *tx).await?;
    if remain.0 <= Decimal::ZERO {
        sqlx::query("UPDATE sales_contracts SET status='CLOSED', updated_at=NOW() WHERE id=$1").bind(id).execute(&mut *tx).await?;
    }

    record_user_audit_tx(&mut tx, &actor, "PUSH_SO", "sales_contract", Some(id.to_string()), None, Some(json!({ "contract_no": ct_no, "so_no": so_no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": so_id, "so_no": so_no, "total_amount": total_amt, "message": format!("已从合同 {} 下推销售订单 {}", ct_no, so_no) })))
}

// ===== 2. 销售调价 (XSJT)、客户价格记忆 (oewkxd)、客户委托品种 (CLWT) =====

#[derive(Debug, Deserialize)]
pub struct SalesPriceAdjReq {
    pub customer_id: Option<Uuid>,
    pub product_id: Uuid,
    pub new_price: Decimal,
    pub reason: String,
}

pub async fn list_sales_price_adjs(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "sales:price:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<String>, Uuid, Option<String>, Decimal, Decimal, NaiveDate, String, String)> =
        sqlx::query_as(
            r#"SELECT a.id, a.adj_no, a.customer_id, c.name, a.product_id, p.name, a.old_price, a.new_price, a.effective_date, a.reason, a.operator_name
               FROM sales_price_adjustments a LEFT JOIN customers c ON c.id=a.customer_id LEFT JOIN products p ON p.id=a.product_id
               ORDER BY a.created_at DESC"#,
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, cid, cn, pid, pn, op, np, ed, r, op_n)| json!({
        "id": id, "adj_no": no, "customer_id": cid, "customer_name": cn, "product_id": pid, "product_name": pn,
        "old_price": op, "new_price": np, "effective_date": ed, "reason": r, "operator_name": op_n
    })).collect()))
}

pub async fn create_sales_price_adj(State(state): State<AppState>, actor: AuthUser, Json(req): Json<SalesPriceAdjReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:order:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "XSJT").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let old_price: Decimal = sqlx::query_scalar::<_, Option<Decimal>>("SELECT sale_price FROM products WHERE id=$1")
        .bind(req.product_id).fetch_optional(&mut *tx).await?.flatten().unwrap_or(Decimal::ZERO);
    sqlx::query(
        "INSERT INTO sales_price_adjustments (id, adj_no, customer_id, product_id, old_price, new_price, reason, operator_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(id).bind(&no).bind(req.customer_id).bind(req.product_id).bind(old_price).bind(req.new_price).bind(req.reason.trim()).bind(&actor.real_name)
    .execute(&mut *tx).await?;
    if let Some(cid) = req.customer_id {
        sqlx::query(
            r#"INSERT INTO customer_price_memories (id, customer_id, product_id, agreed_price, last_price, lowest_price, highest_price, avg_price, last_date, updated_at)
               VALUES ($1,$2,$3,$4,$4,$4,$4,$4,CURRENT_DATE,NOW())
               ON CONFLICT (customer_id, product_id) DO UPDATE SET agreed_price=EXCLUDED.agreed_price, last_price=EXCLUDED.last_price, updated_at=NOW()"#,
        )
        .bind(Uuid::new_v4()).bind(cid).bind(req.product_id).bind(req.new_price).execute(&mut *tx).await?;
    } else {
        sqlx::query("UPDATE products SET sale_price=$1 WHERE id=$2").bind(req.new_price).bind(req.product_id).execute(&mut *tx).await?;
    }
    record_user_audit_tx(&mut tx, &actor, "SALES_PRICE_ADJ", "sales_price_adjustment", Some(id.to_string()), Some(json!({ "old_price": old_price })), Some(json!({ "new_price": req.new_price, "adj_no": no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "adj_no": no, "message": "销售调价已生效并刷新价格记忆" })))
}

#[derive(Debug, Deserialize)]
pub struct CustPriceQuery {
    pub customer_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
}

pub async fn list_customer_price_memories(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<CustPriceQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "sales:price:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, Uuid, Option<String>, Uuid, Option<String>, Option<Decimal>, Decimal, Decimal, Decimal, Decimal, Option<String>, NaiveDate)> =
        sqlx::query_as(
            r#"SELECT m.id, m.customer_id, c.name, m.product_id, p.name, m.agreed_price, m.last_price, m.lowest_price,
                      m.highest_price, m.avg_price, m.last_so_no, m.last_date
               FROM customer_price_memories m
               LEFT JOIN customers c ON c.id=m.customer_id
               LEFT JOIN products p ON p.id=m.product_id
               WHERE ($1::uuid IS NULL OR m.customer_id=$1)
                 AND ($2::uuid IS NULL OR m.product_id=$2)
               ORDER BY m.updated_at DESC"#,
        ).bind(q.customer_id).bind(q.product_id).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, cid, cn, pid, pn, ap, lp, lo, hi, av, lso, ld)| json!({
        "id": id, "customer_id": cid, "customer_name": cn, "product_id": pid, "product_name": pn,
        "agreed_price": ap, "last_price": lp, "lowest_price": lo, "highest_price": hi, "avg_price": av,
        "last_so_no": lso, "last_date": ld
    })).collect()))
}

#[derive(Debug, Deserialize)]
pub struct CustAuthProdReq {
    pub customer_id: Uuid,
    pub product_id: Uuid,
    pub delegate_name: String,
    pub delegate_id_no: Option<String>,
    pub auth_start: Option<NaiveDate>,
    pub auth_expiry: NaiveDate,
    pub remark: Option<String>,
}

pub async fn list_cust_auth_products(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "mdm:customer:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, Uuid, Option<String>, Uuid, Option<String>, String, Option<String>, NaiveDate, NaiveDate, bool, Option<String>)> =
        sqlx::query_as(
            r#"SELECT a.id, a.customer_id, c.name, a.product_id, p.name, a.delegate_name, a.delegate_id_no, a.auth_start, a.auth_expiry, a.is_active, a.remark
               FROM customer_authorized_products a LEFT JOIN customers c ON c.id=a.customer_id LEFT JOIN products p ON p.id=a.product_id
               ORDER BY a.created_at DESC"#,
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, cid, cn, pid, pn, dn, di, s, e, act, rem)| json!({
        "id": id, "customer_id": cid, "customer_name": cn, "product_id": pid, "product_name": pn,
        "delegate_name": dn, "delegate_id_no": di, "auth_start": s, "auth_expiry": e, "is_active": act, "remark": rem
    })).collect()))
}

pub async fn create_cust_auth_product(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CustAuthProdReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["mdm:customer:manage", "sales:order:manage"])?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO customer_authorized_products (id, customer_id, product_id, delegate_name, delegate_id_no, auth_start, auth_expiry, remark) VALUES ($1,$2,$3,$4,$5,COALESCE($6, CURRENT_DATE),$7,$8)",
    )
    .bind(id).bind(req.customer_id).bind(req.product_id).bind(req.delegate_name.trim()).bind(req.delegate_id_no.as_deref())
    .bind(req.auth_start).bind(req.auth_expiry).bind(req.remark.as_deref()).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "客户委托品种已登记" })))
}

// ===== 3. 促销赠品 (promotions)、销售退补 (XSBT)、使用出库 (SYLX)、销售状态 (XSZT) =====

#[derive(Debug, Deserialize)]
pub struct PromoReq {
    pub promo_name: String,
    pub channel: Option<String>,
    pub promo_type: String,
    pub product_id: Option<Uuid>,
    pub gift_product_id: Option<Uuid>,
    pub gift_qty: Option<Decimal>,
    pub threshold_amt: Option<Decimal>,
    pub reduce_amt: Option<Decimal>,
    pub discount_rate: Option<Decimal>,
    pub start_date: Option<NaiveDate>,
    pub end_date: NaiveDate,
    pub is_active: Option<bool>,
    pub remark: Option<String>,
}

#[derive(Debug, FromRow)]
struct PromoRow {
    id: Uuid,
    promo_code: String,
    promo_name: String,
    channel: String,
    promo_type: String,
    product_id: Option<Uuid>,
    product_name: Option<String>,
    gift_product_id: Option<Uuid>,
    gift_qty: Decimal,
    threshold_amt: Decimal,
    reduce_amt: Decimal,
    discount_rate: Decimal,
    start_date: NaiveDate,
    end_date: NaiveDate,
    is_active: bool,
    remark: Option<String>,
}

pub async fn list_promotions(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "dashboard:view"])?;
    let rows: Vec<PromoRow> = sqlx::query_as(
        r#"SELECT pr.id, pr.promo_code, pr.promo_name, pr.channel, pr.promo_type, pr.product_id, p.name AS product_name,
                  pr.gift_product_id, pr.gift_qty, pr.threshold_amt, pr.reduce_amt, pr.discount_rate, pr.start_date, pr.end_date, pr.is_active, pr.remark
           FROM promotions pr LEFT JOIN products p ON p.id=pr.product_id ORDER BY pr.created_at DESC"#,
    ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| json!({
        "id": r.id, "promo_code": r.promo_code, "promo_name": r.promo_name, "channel": r.channel, "promo_type": r.promo_type,
        "product_id": r.product_id, "product_name": r.product_name, "gift_product_id": r.gift_product_id, "gift_qty": r.gift_qty,
        "threshold_amt": r.threshold_amt, "reduce_amt": r.reduce_amt, "discount_rate": r.discount_rate,
        "start_date": r.start_date, "end_date": r.end_date, "is_active": r.is_active, "remark": r.remark
    })).collect()))
}

pub async fn create_promotion(State(state): State<AppState>, actor: AuthUser, Json(req): Json<PromoReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:order:manage")?;
    let code = state.redis.next_doc_no(actor.account_set, "CX").await?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO promotions (id, promo_code, promo_name, channel, promo_type, product_id, gift_product_id, gift_qty, threshold_amt, reduce_amt, discount_rate, start_date, end_date, is_active, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,COALESCE($12, CURRENT_DATE),$13,$14,$15)"#,
    )
    .bind(id).bind(&code).bind(req.promo_name.trim()).bind(req.channel.as_deref().unwrap_or("ALL"))
    .bind(&req.promo_type).bind(req.product_id).bind(req.gift_product_id).bind(req.gift_qty.unwrap_or(Decimal::ZERO))
    .bind(req.threshold_amt.unwrap_or(Decimal::ZERO)).bind(req.reduce_amt.unwrap_or(Decimal::ZERO))
    .bind(req.discount_rate.unwrap_or(Decimal::ONE)).bind(req.start_date).bind(req.end_date)
    .bind(req.is_active.unwrap_or(true)).bind(req.remark.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "promo_code": code, "message": "促销/赠品活动已创建" })))
}

pub async fn delete_promotion(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:order:manage")?;
    sqlx::query("DELETE FROM promotions WHERE id=$1").bind(id).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "message": "促销活动已删除" })))
}

#[derive(Debug, Deserialize)]
pub struct SalesRebateReq {
    pub customer_id: Uuid,
    pub ref_outbound_no: Option<String>,
    pub adj_type: String, // SUPPLEMENT | REBATE
    pub total_diff_amount: Decimal,
    pub adj_date: Option<NaiveDate>,
    pub reason: String,
}

pub async fn list_sales_rebates(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Uuid, Option<String>, Option<String>, String, Decimal, NaiveDate, String, String, String)> =
        sqlx::query_as(
            r#"SELECT r.id, r.rebate_no, r.customer_id, c.name, r.ref_outbound_no, r.adj_type, r.total_diff_amount, r.adj_date, r.status, r.reason, r.operator_name
               FROM sales_price_rebates r LEFT JOIN customers c ON c.id=r.customer_id ORDER BY r.created_at DESC"#,
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, cid, cn, rob, at, amt, dt, st, rea, op)| json!({
        "id": id, "rebate_no": no, "customer_id": cid, "customer_name": cn, "ref_outbound_no": rob,
        "adj_type": at, "total_diff_amount": amt, "adj_date": dt, "status": st, "reason": rea, "operator_name": op
    })).collect()))
}

pub async fn create_sales_rebate(State(state): State<AppState>, actor: AuthUser, Json(req): Json<SalesRebateReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "finance:receivable:manage"])?;
    if !matches!(req.adj_type.as_str(), "SUPPLEMENT" | "REBATE") {
        return Err(ApiError::BadRequest("adj_type 仅允许 SUPPLEMENT 或 REBATE".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "XSBT").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "INSERT INTO sales_price_rebates (id, rebate_no, customer_id, ref_outbound_no, adj_type, total_diff_amount, adj_date, status, reason, operator_name) VALUES ($1,$2,$3,$4,$5,$6,COALESCE($7, CURRENT_DATE),'POSTED',$8,$9)",
    )
    .bind(id).bind(&no).bind(req.customer_id).bind(req.ref_outbound_no.as_deref())
    .bind(&req.adj_type).bind(req.total_diff_amount).bind(req.adj_date).bind(req.reason.trim()).bind(&actor.real_name)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "sales_price_rebate", Some(id.to_string()), None, Some(json!({ "rebate_no": no, "adj_type": req.adj_type, "amount": req.total_diff_amount }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "rebate_no": no, "message": "销售退补单已过账并实时联动应收账本" })))
}

#[derive(Debug, Deserialize)]
pub struct UsageItemInput {
    pub batch_id: Uuid,
    pub qty: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct CreateUsageOutboundReq {
    pub customer_id: Option<Uuid>,
    pub department_name: String,
    pub usage_type: Option<String>,
    pub remark: Option<String>,
    pub items: Vec<UsageItemInput>,
}

pub async fn list_usage_outbounds(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "warehouse:inventory:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<String>, String, String, NaiveDate, String, Option<String>)> =
        sqlx::query_as(
            r#"SELECT u.id, u.usage_no, u.customer_id, c.name, u.department_name, u.usage_type, u.usage_date, u.operator_name, u.remark
               FROM usage_outbounds u LEFT JOIN customers c ON c.id=u.customer_id ORDER BY u.created_at DESC"#,
        ).fetch_all(pool).await?;
    let mut out = Vec::new();
    for (id, no, cid, cname, dept, ut, dt, op, rem) in rows {
        let items: Vec<(Uuid, Uuid, Uuid, Option<String>, String, NaiveDate, Decimal, Decimal)> = sqlx::query_as(
            "SELECT i.id, i.batch_id, i.product_id, p.name, i.batch_no, i.expiry_date, i.qty, i.unit_cost
             FROM usage_outbound_items i LEFT JOIN products p ON p.id=i.product_id WHERE i.usage_id=$1",
        ).bind(id).fetch_all(pool).await?;
        out.push(json!({
            "id": id, "usage_no": no, "customer_id": cid, "customer_name": cname, "department_name": dept,
            "usage_type": ut, "usage_date": dt, "operator_name": op, "remark": rem,
            "items": items.into_iter().map(|(iid, bid, pid, pn, bno, ed, q, uc)| json!({
                "id": iid, "batch_id": bid, "product_id": pid, "product_name": pn, "batch_no": bno, "expiry_date": ed, "qty": q, "unit_cost": uc
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(out))
}

pub async fn create_usage_outbound(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreateUsageOutboundReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:outbound:manage", "warehouse:transfer:manage"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("使用出库至少需要一条明细".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "SYLX").await?;
    let id = Uuid::new_v4();
    let today = Local::now().date_naive();
    let mut tx = actor.pool(&state).begin().await?;
    let (near_days, block_expired) = get_expiry_settings_tx(&mut tx).await?;

    sqlx::query(
        "INSERT INTO usage_outbounds (id, usage_no, customer_id, department_name, usage_type, operator_name, remark) VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(id).bind(&no).bind(req.customer_id).bind(req.department_name.trim())
    .bind(req.usage_type.as_deref().unwrap_or("HOSPITAL")).bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;

    for it in &req.items {
        let meta: Option<(String, NaiveDate, String)> = sqlx::query_as("SELECT batch_no, expiry_date, status FROM inventory_batches WHERE id=$1 FOR UPDATE")
            .bind(it.batch_id).fetch_optional(&mut *tx).await?;
        let (bno, ed, st) = meta.ok_or_else(|| ApiError::NotFound("库存批次不存在".to_string()))?;
        validate_outbound_batch(today, &bno, ed, near_days, block_expired, &st)?;
        let (_, _, pid, _, uc, _) = stock_out_tx(&mut tx, &actor, it.batch_id, it.qty, "OUT_USAGE", &no, Some(id), Some(&req.department_name)).await?;
        sqlx::query(
            "INSERT INTO usage_outbound_items (id, usage_id, batch_id, product_id, batch_no, expiry_date, qty, unit_cost) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
        )
        .bind(Uuid::new_v4()).bind(id).bind(it.batch_id).bind(pid).bind(&bno).bind(ed).bind(it.qty).bind(uc)
        .execute(&mut *tx).await?;
    }
    record_user_audit_tx(&mut tx, &actor, "CREATE", "usage_outbound", Some(id.to_string()), None, Some(json!({ "usage_no": no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "usage_no": no, "message": "使用出库已过账扣减库存" })))
}

#[derive(Debug, Deserialize)]
pub struct SalesStatusReq {
    pub customer_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
    pub region_name: Option<String>,
    pub sale_status: String,
    pub reason: String,
}

pub async fn list_sales_status_orders(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<String>, Option<Uuid>, Option<String>, Option<String>, String, String, String, DateTime<Utc>)> =
        sqlx::query_as(
            r#"SELECT s.id, s.order_no, s.customer_id, c.name, s.product_id, p.name, s.region_name, s.sale_status, s.reason, s.operator_name, s.created_at
               FROM sales_status_orders s LEFT JOIN customers c ON c.id=s.customer_id LEFT JOIN products p ON p.id=s.product_id
               ORDER BY s.created_at DESC"#,
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, cid, cn, pid, pn, rn, ss, rea, op, ca)| json!({
        "id": id, "order_no": no, "customer_id": cid, "customer_name": cn, "product_id": pid, "product_name": pn,
        "region_name": rn, "sale_status": ss, "reason": rea, "operator_name": op, "created_at": ca
    })).collect()))
}

pub async fn create_sales_status_order(State(state): State<AppState>, actor: AuthUser, Json(req): Json<SalesStatusReq>) -> ApiResult<Json<Value>> {
    actor.require_perm("sales:order:manage")?;
    let no = state.redis.next_doc_no(actor.account_set, "XSZT").await?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO sales_status_orders (id, order_no, customer_id, product_id, region_name, sale_status, reason, operator_name) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(id).bind(&no).bind(req.customer_id).bind(req.product_id).bind(req.region_name.as_deref())
    .bind(&req.sale_status).bind(req.reason.trim()).bind(&actor.real_name).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "order_no": no, "message": "销售状态单已生效" })))
}

// ===== 4. POS 会员/积分/换卡/现金券 & POS 收银 (XSPS) & POS 日结 (XSRJ) =====

#[derive(Debug, Deserialize)]
pub struct MemberReq {
    pub card_no: Option<String>,
    pub member_name: String,
    pub gender: Option<String>,
    pub birthday: Option<NaiveDate>,
    pub id_card_no: Option<String>,
    pub med_insurance_no: Option<String>,
    pub address: Option<String>,
    pub referrer_name: Option<String>,
    pub valid_until: Option<NaiveDate>,
    pub phone: Option<String>,
    pub level_name: Option<String>,
    pub discount_rate: Option<Decimal>,
    pub remark: Option<String>,
}

#[derive(Debug, FromRow, serde::Serialize)]
struct PosMemberDbRow {
    id: Uuid,
    card_no: String,
    member_name: String,
    gender: Option<String>,
    birthday: Option<NaiveDate>,
    id_card_no: Option<String>,
    med_insurance_no: Option<String>,
    address: Option<String>,
    referrer_name: Option<String>,
    valid_until: Option<NaiveDate>,
    phone: Option<String>,
    level_name: String,
    discount_rate: Decimal,
    points: Decimal,
    total_spent: Decimal,
    status: String,
    remark: Option<String>,
}

pub async fn list_pos_members(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "dashboard:view"])?;
    let rows: Vec<PosMemberDbRow> = sqlx::query_as(
        r#"SELECT id, card_no, member_name, gender, birthday, id_card_no, med_insurance_no,
                  address, referrer_name, valid_until, phone, level_name, discount_rate,
                  points, total_spent, status, remark
           FROM pos_members ORDER BY created_at DESC"#,
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or_else(|_| json!({}))).collect()))
}

pub async fn create_pos_member(State(state): State<AppState>, actor: AuthUser, Json(req): Json<MemberReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "sales:outbound:manage"])?;
    let cn = match req.card_no.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(c) => c.to_string(),
        None => state.redis.next_doc_no(actor.account_set, "HY").await?,
    };
    let id = Uuid::new_v4();
    let lv = req.level_name.as_deref().unwrap_or("SILVER");
    let dr = req.discount_rate.unwrap_or_else(|| match lv {
        "VIP" => Decimal::new(85, 2),
        "GOLD" => Decimal::new(90, 2),
        "SILVER" => Decimal::new(95, 2),
        _ => Decimal::ONE,
    });
    sqlx::query(
        r#"INSERT INTO pos_members
            (id, card_no, member_name, gender, birthday, id_card_no, med_insurance_no,
             address, referrer_name, valid_until, phone, level_name, discount_rate, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)"#,
    )
    .bind(id).bind(&cn).bind(req.member_name.trim())
    .bind(req.gender.as_deref()).bind(req.birthday).bind(req.id_card_no.as_deref())
    .bind(req.med_insurance_no.as_deref()).bind(req.address.as_deref())
    .bind(req.referrer_name.as_deref()).bind(req.valid_until)
    .bind(req.phone.as_deref()).bind(lv).bind(dr).bind(req.remark.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "card_no": cn, "message": "POS 会员档案已建档" })))
}

#[derive(Debug, Deserialize)]
pub struct MemberAdjustReq {
    pub delta_points: Decimal,
    pub reason: String,
}

pub async fn adjust_member_points(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<MemberAdjustReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "sales:outbound:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let cur: Option<(Decimal,)> = sqlx::query_as("SELECT points FROM pos_members WHERE id=$1 FOR UPDATE").bind(id).fetch_optional(&mut *tx).await?;
    let (old_pts,) = cur.ok_or_else(|| ApiError::NotFound("会员不存在".to_string()))?;
    let after_pts = (old_pts + req.delta_points).max(Decimal::ZERO);
    sqlx::query("UPDATE pos_members SET points=$1 WHERE id=$2").bind(after_pts).bind(id).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO pos_point_logs (id, member_id, change_type, delta_points, after_points, remark, operator_name) VALUES ($1,$2,'ADJUST',$3,$4,$5,$6)")
        .bind(Uuid::new_v4()).bind(id).bind(req.delta_points).bind(after_pts).bind(req.reason.trim()).bind(&actor.real_name)
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "after_points": after_pts, "message": "会员积分已调整" })))
}

#[derive(Debug, Deserialize)]
pub struct ReplaceCardReq {
    pub new_card_no: String,
    pub reason: Option<String>,
}

pub async fn replace_member_card(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>, Json(req): Json<ReplaceCardReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "sales:outbound:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let cur: Option<(String, Decimal)> = sqlx::query_as("SELECT card_no, points FROM pos_members WHERE id=$1 FOR UPDATE").bind(id).fetch_optional(&mut *tx).await?;
    let (old_no, pts) = cur.ok_or_else(|| ApiError::NotFound("会员不存在".to_string()))?;
    sqlx::query("UPDATE pos_members SET card_no=$1 WHERE id=$2").bind(req.new_card_no.trim()).bind(id).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO pos_point_logs (id, member_id, change_type, delta_points, after_points, remark, operator_name) VALUES ($1,$2,'CARD_REPLACE',0,$3,$4,$5)")
        .bind(Uuid::new_v4()).bind(id).bind(pts)
        .bind(format!("换卡: {} -> {} ({})", old_no, req.new_card_no.trim(), req.reason.as_deref().unwrap_or("补换")))
        .bind(&actor.real_name).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "new_card_no": req.new_card_no.trim(), "message": "会员换卡成功" })))
}

#[derive(Debug, Deserialize)]
pub struct VoucherReq {
    pub voucher_code: Option<String>,
    pub member_id: Option<Uuid>,
    pub face_value: Decimal,
    pub min_spend: Option<Decimal>,
    pub expiry_date: NaiveDate,
}

pub async fn list_pos_vouchers(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<String>, Decimal, Decimal, NaiveDate, String, Option<String>)> =
        sqlx::query_as(
            "SELECT v.id, v.voucher_code, v.member_id, m.member_name, v.face_value, v.min_spend, v.expiry_date, v.status, v.used_sale_no
             FROM pos_vouchers v LEFT JOIN pos_members m ON m.id=v.member_id ORDER BY v.created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, code, mid, mn, fv, ms, ed, st, usn)| json!({
        "id": id, "voucher_code": code, "member_id": mid, "member_name": mn, "face_value": fv,
        "min_spend": ms, "expiry_date": ed, "status": st, "used_sale_no": usn
    })).collect()))
}

pub async fn create_pos_voucher(State(state): State<AppState>, actor: AuthUser, Json(req): Json<VoucherReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "sales:outbound:manage"])?;
    let code = match req.voucher_code.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(c) => c.to_string(),
        None => state.redis.next_doc_no(actor.account_set, "XJJB").await?,
    };
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO pos_vouchers (id, voucher_code, member_id, face_value, min_spend, expiry_date, status) VALUES ($1,$2,$3,$4,$5,$6,'UNUSED')")
        .bind(id).bind(&code).bind(req.member_id).bind(req.face_value).bind(req.min_spend.unwrap_or(Decimal::ZERO)).bind(req.expiry_date)
        .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "voucher_code": code, "message": "现金券已发放" })))
}

#[derive(Debug, Deserialize)]
pub struct PosSaleItemInput {
    pub batch_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
    pub qty: Decimal,
    pub unit_price: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct CreatePosSaleReq {
    pub member_id: Option<Uuid>,
    pub voucher_code: Option<String>,
    pub pay_method: Option<String>,
    pub remark: Option<String>,
    pub items: Vec<PosSaleItemInput>,
}

pub async fn list_pos_sales(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<String>, NaiveDate, String, Decimal, Decimal, Option<String>, Decimal, Decimal, String, Decimal, bool)> =
        sqlx::query_as(
            r#"SELECT s.id, s.sale_no, s.member_id, m.member_name, s.sale_date, s.cashier_name, s.gross_amount,
                      s.discount_amount, s.voucher_code, s.voucher_deduct, s.payable_amount, s.pay_method, s.points_earned, s.is_closed
               FROM pos_sales s LEFT JOIN pos_members m ON m.id=s.member_id ORDER BY s.created_at DESC"#,
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, mid, mn, dt, cn, ga, da, vc, vd, pa, pm, pe, cl)| json!({
        "id": id, "sale_no": no, "member_id": mid, "member_name": mn, "sale_date": dt, "cashier_name": cn,
        "gross_amount": ga, "discount_amount": da, "voucher_code": vc, "voucher_deduct": vd,
        "payable_amount": pa, "pay_method": pm, "points_earned": pe, "is_closed": cl
    })).collect()))
}

pub async fn create_pos_sale(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CreatePosSaleReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:outbound:manage", "sales:order:manage"])?;
    if req.items.is_empty() {
        return Err(ApiError::BadRequest("POS 收银至少需要一条商品明细".to_string()));
    }
    let sale_no = state.redis.next_doc_no(actor.account_set, "XSPS").await?;
    let sale_id = Uuid::new_v4();
    let today = Local::now().date_naive();
    let pay_method = req.pay_method.as_deref().unwrap_or("WECHAT");
    let mut tx = actor.pool(&state).begin().await?;
    let (near_days, block_expired) = get_expiry_settings_tx(&mut tx).await?;

    let mut gross = Decimal::ZERO;
    let mut resolved_lines = Vec::new();
    for it in &req.items {
        let (bid, pid, bno, ed, st) = if let Some(b_id) = it.batch_id {
            let row: Option<(Uuid, String, NaiveDate, String)> = sqlx::query_as("SELECT product_id, batch_no, expiry_date, status FROM inventory_batches WHERE id=$1 FOR UPDATE")
                .bind(b_id).fetch_optional(&mut *tx).await?;
            let (p, bn, e, s) = row.ok_or_else(|| ApiError::NotFound("指定库存批次不存在".to_string()))?;
            (b_id, p, bn, e, s)
        } else if let Some(p_id) = it.product_id {
            let fefo: Option<(Uuid, String, NaiveDate, String)> = sqlx::query_as(
                r#"SELECT b.id, b.batch_no, b.expiry_date, b.status FROM inventory_batches b
                   JOIN warehouse_zones z ON z.id=b.zone_id
                   WHERE b.product_id=$1 AND z.is_sellable=TRUE AND b.status='NORMAL' AND (b.qty_on_hand-b.qty_reserved)>=$2
                     AND ($3=FALSE OR b.expiry_date>=$4)
                   ORDER BY b.expiry_date ASC LIMIT 1 FOR UPDATE OF b"#,
            ).bind(p_id).bind(it.qty).bind(block_expired).bind(today).fetch_optional(&mut *tx).await?;
            let (b, bn, e, s) = fefo.ok_or_else(|| ApiError::unprocessable("POS FEFO 拦截：该商品无足够合格未过期可用库存！", None))?;
            (b, p_id, bn, e, s)
        } else {
            return Err(ApiError::BadRequest("每行明细必须提供 batch_id 或 product_id".to_string()));
        };

        validate_outbound_batch(today, &bno, ed, near_days, block_expired, &st)?;
        let line_amt = (it.qty * it.unit_price).round_dp(2);
        gross += line_amt;
        resolved_lines.push((bid, pid, bno, ed, it.qty, it.unit_price, line_amt));
    }

    // 会员折扣
    let mut discount_rate = Decimal::ONE;
    if let Some(mid) = req.member_id {
        if let Some((dr,)) = sqlx::query_as::<_, (Decimal,)>("SELECT discount_rate FROM pos_members WHERE id=$1 AND status='ACTIVE'").bind(mid).fetch_optional(&mut *tx).await? {
            discount_rate = dr;
        }
    }
    let after_member = (gross * discount_rate).round_dp(2);
    let discount_amt = gross - after_member;

    // 现金券核销
    let mut voucher_deduct = Decimal::ZERO;
    let used_voucher_code = req.voucher_code.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(vc) = used_voucher_code {
        let vrow: Option<(Uuid, Decimal, Decimal, NaiveDate, String)> = sqlx::query_as(
            "SELECT id, face_value, min_spend, expiry_date, status FROM pos_vouchers WHERE voucher_code=$1 FOR UPDATE",
        ).bind(vc).fetch_optional(&mut *tx).await?;
        let (vid, fv, ms, ved, vst) = vrow.ok_or_else(|| ApiError::NotFound("现金券不存在".to_string()))?;
        if vst != "UNUSED" || ved < today {
            return Err(ApiError::unprocessable("该现金券已使用或已过期", None));
        }
        if after_member < ms {
            return Err(ApiError::unprocessable(format!("未达现金券满减门槛 {}", ms), None));
        }
        voucher_deduct = fv.min(after_member);
        sqlx::query("UPDATE pos_vouchers SET status='USED', used_sale_no=$1, used_at=NOW() WHERE id=$2")
            .bind(&sale_no).bind(vid).execute(&mut *tx).await?;
    }

    let payable = (after_member - voucher_deduct).max(Decimal::ZERO);
    let points_earned = if req.member_id.is_some() { payable.round_dp(0) } else { Decimal::ZERO };

    sqlx::query(
        r#"INSERT INTO pos_sales (id, sale_no, member_id, sale_date, cashier_name, gross_amount, discount_amount, voucher_code, voucher_deduct, payable_amount, pay_method, points_earned, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)"#,
    )
    .bind(sale_id).bind(&sale_no).bind(req.member_id).bind(today).bind(&actor.real_name)
    .bind(gross).bind(discount_amt).bind(used_voucher_code).bind(voucher_deduct).bind(payable)
    .bind(pay_method).bind(points_earned).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;

    for (bid, pid, bno, ed, q, up, amt) in resolved_lines {
        stock_out_tx(&mut tx, &actor, bid, q, "OUT_POS", &sale_no, Some(sale_id), Some("POS前台收银")).await?;
        sqlx::query("INSERT INTO pos_sale_items (id, sale_id, batch_id, product_id, batch_no, expiry_date, qty, unit_price, line_amount) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)")
            .bind(Uuid::new_v4()).bind(sale_id).bind(bid).bind(pid).bind(&bno).bind(ed).bind(q).bind(up).bind(amt)
            .execute(&mut *tx).await?;
    }

    if let Some(mid) = req.member_id {
        let after_pts: (Decimal,) = sqlx::query_as(
            "UPDATE pos_members SET points = points + $1, total_spent = total_spent + $2 WHERE id=$3 RETURNING points",
        ).bind(points_earned).bind(payable).bind(mid).fetch_one(&mut *tx).await?;
        sqlx::query("INSERT INTO pos_point_logs (id, member_id, change_type, delta_points, after_points, ref_doc_no, remark, operator_name) VALUES ($1,$2,'EARN',$3,$4,$5,'POS消费积分',$6)")
            .bind(Uuid::new_v4()).bind(mid).bind(points_earned).bind(after_pts.0).bind(&sale_no).bind(&actor.real_name)
            .execute(&mut *tx).await?;
    }

    record_user_audit_tx(&mut tx, &actor, "POS_SALE", "pos_sale", Some(sale_id.to_string()), None, Some(json!({ "sale_no": sale_no, "payable": payable, "points_earned": points_earned }))).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "id": sale_id, "sale_no": sale_no, "gross_amount": gross, "discount_amount": discount_amt,
        "voucher_deduct": voucher_deduct, "payable_amount": payable, "points_earned": points_earned,
        "message": format!("POS 收银成功！实收 ￥{}，累计积分 {}", payable, points_earned)
    })))
}

pub async fn list_pos_daily_closings(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, NaiveDate, String, i32, Decimal, Decimal, Decimal, Decimal, Decimal, Decimal, Decimal)> =
        sqlx::query_as(
            "SELECT id, close_no, close_date, cashier_name, order_count, total_amount, cash_amount, wechat_amount, alipay_amount, card_amount, med_ins_amount, voucher_total
             FROM pos_daily_closings ORDER BY created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, dt, cn, oc, tot, ca, wx, ali, cd, mi, vt)| json!({
        "id": id, "close_no": no, "close_date": dt, "cashier_name": cn, "order_count": oc,
        "total_amount": tot, "cash_amount": ca, "wechat_amount": wx, "alipay_amount": ali,
        "card_amount": cd, "med_ins_amount": mi, "voucher_total": vt
    })).collect()))
}

#[derive(Debug, Deserialize)]
pub struct DailyCloseReq {
    pub close_date: Option<NaiveDate>,
}

pub async fn create_pos_daily_closing(State(state): State<AppState>, actor: AuthUser, body: Option<Json<DailyCloseReq>>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:outbound:manage", "finance:receivable:manage"])?;
    let dt = body.and_then(|b| b.0.close_date).unwrap_or_else(|| Local::now().date_naive());
    let mut tx = actor.pool(&state).begin().await?;
    let rows: Vec<(Uuid, String, Decimal, Decimal)> = sqlx::query_as(
        "SELECT id, pay_method, payable_amount, voucher_deduct FROM pos_sales WHERE sale_date=$1 AND is_closed=FALSE FOR UPDATE",
    ).bind(dt).fetch_all(&mut *tx).await?;
    if rows.is_empty() {
        return Err(ApiError::unprocessable(format!("{} 无未日结的 POS 收银单", dt), None));
    }
    let mut cash = Decimal::ZERO;
    let mut wx = Decimal::ZERO;
    let mut ali = Decimal::ZERO;
    let mut card = Decimal::ZERO;
    let mut med = Decimal::ZERO;
    let mut vtot = Decimal::ZERO;
    let mut tot = Decimal::ZERO;
    for (_, pm, pa, vd) in &rows {
        tot += *pa;
        vtot += *vd;
        match pm.as_str() {
            "CASH" => cash += *pa,
            "WECHAT" => wx += *pa,
            "ALIPAY" => ali += *pa,
            "CARD" => card += *pa,
            "MEDICAL_INS" => med += *pa,
            _ => {}
        }
    }
    let no = state.redis.next_doc_no(actor.account_set, "XSRJ").await?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO pos_daily_closings (id, close_no, close_date, cashier_name, order_count, total_amount, cash_amount, wechat_amount, alipay_amount, card_amount, med_ins_amount, voucher_total)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)"#,
    )
    .bind(id).bind(&no).bind(dt).bind(&actor.real_name).bind(rows.len() as i32)
    .bind(tot).bind(cash).bind(wx).bind(ali).bind(card).bind(med).bind(vtot)
    .execute(&mut *tx).await?;
    sqlx::query("UPDATE pos_sales SET is_closed=TRUE WHERE sale_date=$1 AND is_closed=FALSE").bind(dt).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "POS_DAILY_CLOSE", "pos_daily_closing", Some(id.to_string()), None, Some(json!({ "close_no": no, "order_count": rows.len(), "total_amount": tot }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "close_no": no, "order_count": rows.len(), "total_amount": tot, "message": format!("POS 日结锁账完成（{} 笔，合计 ￥{}）", rows.len(), tot) })))
}
