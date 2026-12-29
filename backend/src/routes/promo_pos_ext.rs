use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

// =============================================================================
// 1. 全套 8 类促销规则 (MZCX/PSCX/PSCJ/GMDZ/LDCY/ZHCX/ZHCJ/PSZP)
// =============================================================================

#[derive(Debug, FromRow, Serialize)]
struct PromoRuleRow {
    id: Uuid,
    rule_code: String,
    rule_name: String,
    promo_category: String,
    store_id: Option<Uuid>,
    store_name: Option<String>,
    member_day: Option<String>,
    time_window: Option<String>,
    start_date: NaiveDate,
    end_date: NaiveDate,
    rule_json: Value,
    is_active: bool,
    remark: Option<String>,
}

pub async fn list_promo_rules(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "dashboard:view"])?;
    let rows: Vec<PromoRuleRow> = sqlx::query_as(
        r#"SELECT r.id, r.rule_code, r.rule_name, r.promo_category, r.store_id, s.store_name,
                  r.member_day, r.time_window, r.start_date, r.end_date, r.rule_json, r.is_active, r.remark
           FROM promo_rules_ext r LEFT JOIN retail_stores s ON s.id = r.store_id
           ORDER BY r.created_at DESC"#,
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, Deserialize)]
pub struct CreatePromoRuleReq {
    pub rule_code: Option<String>,
    pub rule_name: String,
    pub promo_category: String,
    pub store_id: Option<Uuid>,
    pub member_day: Option<String>,
    pub time_window: Option<String>,
    pub start_date: Option<NaiveDate>,
    pub end_date: NaiveDate,
    pub rule_json: Option<Value>,
    pub is_active: Option<bool>,
    pub remark: Option<String>,
}

pub async fn create_promo_rule(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreatePromoRuleReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "system:setting:manage"])?;
    let id = Uuid::new_v4();
    let code = match req.rule_code {
        Some(c) if !c.trim().is_empty() => c.trim().to_string(),
        _ => state.redis.next_doc_no(actor.account_set, &req.promo_category).await?,
    };
    sqlx::query(
        r#"INSERT INTO promo_rules_ext
            (id, rule_code, rule_name, promo_category, store_id, member_day, time_window, start_date, end_date, rule_json, is_active, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)"#,
    )
    .bind(id).bind(&code).bind(&req.rule_name).bind(&req.promo_category)
    .bind(req.store_id).bind(req.member_day.as_deref()).bind(req.time_window.as_deref())
    .bind(req.start_date.unwrap_or_else(|| Local::now().date_naive()))
    .bind(req.end_date)
    .bind(req.rule_json.unwrap_or(json!({})))
    .bind(req.is_active.unwrap_or(true)).bind(req.remark.as_deref())
    .execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "rule_code": code, "message": format!("促销规则 {} 已创建", code) })))
}

pub async fn delete_promo_rule(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "system:setting:manage"])?;
    sqlx::query("DELETE FROM promo_rules_ext WHERE id=$1").bind(id).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "message": "已删除" })))
}

// =============================================================================
// 2. 会员积分配置 (HYJFGZSZ / HYJFDJZK / HYDHJFInfo / sdhyjfjb) & 批量制卡
// =============================================================================

#[derive(Debug, FromRow, Serialize)]
struct MemberPointConfigRow {
    id: Uuid,
    config_type: String,
    code: String,
    name: String,
    ratio_value: Decimal,
    points_cost: i32,
    time_range: Option<String>,
    detail_json: Value,
    is_active: bool,
}

pub async fn list_point_configs(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "dashboard:view"])?;
    let rows: Vec<MemberPointConfigRow> = sqlx::query_as(
        "SELECT id, config_type, code, name, ratio_value, points_cost, time_range, detail_json, is_active FROM member_point_configs ORDER BY config_type, code",
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, Deserialize)]
pub struct UpsertPointConfigReq {
    pub config_type: String,
    pub code: String,
    pub name: String,
    pub ratio_value: Option<Decimal>,
    pub points_cost: Option<i32>,
    pub time_range: Option<String>,
    pub detail_json: Option<Value>,
    pub is_active: Option<bool>,
}

pub async fn upsert_point_config(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<UpsertPointConfigReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "system:setting:manage"])?;
    let id = Uuid::new_v4();
    let res_id: (Uuid,) = sqlx::query_as(
        r#"INSERT INTO member_point_configs (id, config_type, code, name, ratio_value, points_cost, time_range, detail_json, is_active, updated_at)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,NOW())
           ON CONFLICT (code) DO UPDATE SET
             config_type=EXCLUDED.config_type, name=EXCLUDED.name, ratio_value=EXCLUDED.ratio_value,
             points_cost=EXCLUDED.points_cost, time_range=EXCLUDED.time_range,
             detail_json=EXCLUDED.detail_json, is_active=EXCLUDED.is_active, updated_at=NOW()
           RETURNING id"#,
    )
    .bind(id).bind(&req.config_type).bind(req.code.trim()).bind(&req.name)
    .bind(req.ratio_value.unwrap_or(Decimal::ONE)).bind(req.points_cost.unwrap_or(0))
    .bind(req.time_range.as_deref()).bind(req.detail_json.unwrap_or(json!({})))
    .bind(req.is_active.unwrap_or(true))
    .fetch_one(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": res_id.0, "code": req.code, "message": "会员积分规则已保存" })))
}

#[derive(Debug, Deserialize)]
pub struct BatchCardsReq {
    pub prefix: String,
    pub start_no: i32,
    pub count: i32,
    pub level_name: Option<String>,
}

/// 批量制卡 (BatchHYCard)
pub async fn batch_create_member_cards(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<BatchCardsReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "system:setting:manage"])?;
    if req.count <= 0 || req.count > 200 {
        return Err(ApiError::BadRequest("批量制卡数量必须在 1~200 张之间".to_string()));
    }
    let level = req.level_name.as_deref().unwrap_or("NORMAL");
    let discount = match level {
        "VIP" => Decimal::try_from(0.85).unwrap(),
        "GOLD" => Decimal::try_from(0.90).unwrap(),
        "SILVER" => Decimal::try_from(0.95).unwrap(),
        _ => Decimal::ONE,
    };
    let mut tx = actor.pool(&state).begin().await?;
    let mut created = Vec::new();
    for i in 0..req.count {
        let card_no = format!("{}{:04}", req.prefix.trim(), req.start_no + i);
        let res = sqlx::query(
            r#"INSERT INTO pos_members (id, card_no, member_name, level_name, discount_rate, points, total_spent)
               VALUES ($1,$2,$3,$4,$5,0,0)
               ON CONFLICT (card_no) DO NOTHING"#,
        )
        .bind(Uuid::new_v4()).bind(&card_no).bind(format!("预制会员卡 {}", card_no))
        .bind(level).bind(discount)
        .execute(&mut *tx).await?;
        if res.rows_affected() > 0 {
            created.push(card_no);
        }
    }
    tx.commit().await?;
    Ok(Json(json!({ "created_count": created.len(), "cards": created, "message": format!("已批量生成 {} 张会员卡", created.len()) })))
}

// =============================================================================
// 3. 储值卡余额与流水 (CARD_BALANCE / CARD_BALANCE_MX / CARD_LOG)
// =============================================================================

#[derive(Debug, FromRow, Serialize)]
struct StoredCardRow {
    id: Uuid,
    card_no: String,
    member_id: Option<Uuid>,
    holder_name: String,
    phone: Option<String>,
    balance: Decimal,
    total_loaded: Decimal,
    total_spent: Decimal,
    status: String,
    expiry_date: Option<NaiveDate>,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_stored_cards(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<StoredCardRow> = sqlx::query_as(
        "SELECT id, card_no, member_id, holder_name, phone, balance, total_loaded, total_spent, status, expiry_date, remark, created_at FROM member_stored_cards ORDER BY created_at DESC",
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, Deserialize)]
pub struct CreateStoredCardReq {
    pub card_no: Option<String>,
    pub member_id: Option<Uuid>,
    pub holder_name: String,
    pub phone: Option<String>,
    pub initial_balance: Option<Decimal>,
    pub expiry_date: Option<NaiveDate>,
    pub remark: Option<String>,
}

pub async fn create_stored_card(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreateStoredCardReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "finance:receivable:manage"])?;
    let id = Uuid::new_v4();
    let card_no = match req.card_no {
        Some(c) if !c.trim().is_empty() => c.trim().to_string(),
        _ => state.redis.next_doc_no(actor.account_set, "SVC").await?,
    };
    let init_bal = req.initial_balance.unwrap_or(Decimal::ZERO);
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        r#"INSERT INTO member_stored_cards (id, card_no, member_id, holder_name, phone, balance, total_loaded, total_spent, status, expiry_date, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$6,0,'ACTIVE',$7,$8)"#,
    )
    .bind(id).bind(&card_no).bind(req.member_id).bind(&req.holder_name)
    .bind(req.phone.as_deref()).bind(init_bal).bind(req.expiry_date).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    if init_bal > Decimal::ZERO {
        let tno = state.redis.next_doc_no(actor.account_set, "SVT").await?;
        sqlx::query(
            r#"INSERT INTO member_card_txns (id, txn_no, card_id, txn_type, amount, balance_after, pay_method, operator_name, remark)
               VALUES ($1,$2,$3,'RECHARGE',$4,$4,'CASH',$5,'开卡首充')"#,
        )
        .bind(Uuid::new_v4()).bind(&tno).bind(id).bind(init_bal).bind(&actor.real_name)
        .execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "card_no": card_no, "balance": init_bal, "message": format!("储值卡 {} 已开卡", card_no) })))
}

#[derive(Debug, Deserialize)]
pub struct CardTxnReq {
    pub txn_type: String, // RECHARGE | CONSUME | REFUND
    pub amount: Decimal,
    pub pay_method: Option<String>,
    pub ref_doc_no: Option<String>,
    pub remark: Option<String>,
}

/// 储值卡充值/消费(余额不足 HTTP 422 硬拦截)/退款 原子事务
pub async fn stored_card_txn(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(card_id): Path<Uuid>,
    Json(req): Json<CardTxnReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "sales:outbound:manage", "finance:receivable:manage"])?;
    if req.amount <= Decimal::ZERO {
        return Err(ApiError::BadRequest("交易金额必须大于 0".to_string()));
    }
    let ttype = req.txn_type.trim().to_uppercase();
    let tno = state.redis.next_doc_no(actor.account_set, "SVT").await?;
    let mut tx = actor.pool(&state).begin().await?;

    let row: Option<(String, Decimal, String)> = sqlx::query_as(
        "SELECT card_no, balance, status FROM member_stored_cards WHERE id=$1 FOR UPDATE",
    )
    .bind(card_id).fetch_optional(&mut *tx).await?;
    let (card_no, bal, st) = row.ok_or_else(|| ApiError::NotFound("储值卡不存在".to_string()))?;
    if st != "ACTIVE" {
        return Err(ApiError::unprocessable(format!("储值卡 {} 当前状态为 {}，无法交易", card_no, st), None));
    }

    let (new_bal, add_load, add_spent) = match ttype.as_str() {
        "RECHARGE" => (bal + req.amount, req.amount, Decimal::ZERO),
        "REFUND" => (bal + req.amount, Decimal::ZERO, -req.amount),
        "CONSUME" => {
            if req.amount > bal {
                return Err(ApiError::unprocessable(
                    format!("储值卡余额不足：卡号 {} 当前余额 ￥{}，尝试扣款 ￥{}", card_no, bal, req.amount),
                    Some(json!({ "reason": "INSUFFICIENT_CARD_BALANCE", "balance": bal, "requested": req.amount })),
                ));
            }
            (bal - req.amount, Decimal::ZERO, req.amount)
        }
        _ => return Err(ApiError::BadRequest("交易类型仅支持 RECHARGE/CONSUME/REFUND".to_string())),
    };

    sqlx::query(
        "UPDATE member_stored_cards SET balance=$1, total_loaded=total_loaded+$2, total_spent=GREATEST(0, total_spent+$3), updated_at=NOW() WHERE id=$4",
    )
    .bind(new_bal).bind(add_load).bind(add_spent).bind(card_id)
    .execute(&mut *tx).await?;

    let txn_id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO member_card_txns (id, txn_no, card_id, txn_type, amount, balance_after, pay_method, ref_doc_no, operator_name, remark)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)"#,
    )
    .bind(txn_id).bind(&tno).bind(card_id).bind(&ttype).bind(req.amount).bind(new_bal)
    .bind(req.pay_method.as_deref().unwrap_or("WECHAT")).bind(req.ref_doc_no.as_deref())
    .bind(&actor.real_name).bind(req.remark.as_deref())
    .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": txn_id, "txn_no": tno, "balance_after": new_bal, "message": format!("储值卡交易 {} 成功，当前余额 ￥{}", tno, new_bal) })))
}

#[derive(Debug, Deserialize)]
pub struct CardTxnQuery {
    pub card_id: Option<Uuid>,
}

#[derive(Debug, FromRow, Serialize)]
struct CardTxnRow {
    id: Uuid,
    txn_no: String,
    card_id: Uuid,
    card_no: String,
    txn_type: String,
    amount: Decimal,
    balance_after: Decimal,
    pay_method: String,
    ref_doc_no: Option<String>,
    operator_name: String,
    remark: Option<String>,
    created_at: DateTime<Utc>,
}

pub async fn list_card_txns(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<CardTxnQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<CardTxnRow> = sqlx::query_as(
        r#"SELECT t.id, t.txn_no, t.card_id, c.card_no, t.txn_type, t.amount, t.balance_after,
                  t.pay_method, t.ref_doc_no, t.operator_name, t.remark, t.created_at
           FROM member_card_txns t JOIN member_stored_cards c ON c.id = t.card_id
           WHERE ($1::UUID IS NULL OR t.card_id = $1)
           ORDER BY t.created_at DESC LIMIT 200"#,
    )
    .bind(q.card_id).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

// =============================================================================
// 4. POS 终端参数配置 & 备用金收支 (SetPosInfo / POS_INOUTMONEY)
// =============================================================================

#[derive(Debug, FromRow, Serialize)]
struct PosConfigRow {
    id: Uuid,
    config_group: String,
    config_key: String,
    config_name: String,
    config_value: Value,
    is_active: bool,
}

pub async fn list_pos_configs(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "system:setting:view", "dashboard:view"])?;
    let rows: Vec<PosConfigRow> = sqlx::query_as(
        "SELECT id, config_group, config_key, config_name, config_value, is_active FROM pos_terminal_configs ORDER BY config_group, config_key",
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, Deserialize)]
pub struct UpsertPosConfigReq {
    pub config_group: String,
    pub config_key: String,
    pub config_name: String,
    pub config_value: Value,
    pub is_active: Option<bool>,
}

pub async fn upsert_pos_config(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<UpsertPosConfigReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["system:setting:manage", "sales:order:manage"])?;
    let row_id: (Uuid,) = sqlx::query_as(
        r#"INSERT INTO pos_terminal_configs (id, config_group, config_key, config_name, config_value, is_active, updated_at)
           VALUES ($1,$2,$3,$4,$5,$6,NOW())
           ON CONFLICT (config_key) DO UPDATE SET
             config_group=EXCLUDED.config_group, config_name=EXCLUDED.config_name,
             config_value=EXCLUDED.config_value, is_active=EXCLUDED.is_active, updated_at=NOW()
           RETURNING id"#,
    )
    .bind(Uuid::new_v4()).bind(&req.config_group).bind(req.config_key.trim())
    .bind(&req.config_name).bind(&req.config_value).bind(req.is_active.unwrap_or(true))
    .fetch_one(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": row_id.0, "message": "POS 终端配置已保存" })))
}

#[derive(Debug, FromRow, Serialize)]
struct PosCashRow {
    id: Uuid,
    doc_no: String,
    store_id: Option<Uuid>,
    store_name: Option<String>,
    entry_type: String,
    amount: Decimal,
    cashier_name: String,
    entry_date: NaiveDate,
    reason: String,
    created_at: DateTime<Utc>,
}

pub async fn list_pos_cash_in_out(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["sales:order:view", "finance:receivable:view", "dashboard:view"])?;
    let rows: Vec<PosCashRow> = sqlx::query_as(
        r#"SELECT c.id, c.doc_no, c.store_id, s.store_name, c.entry_type, c.amount,
                  c.cashier_name, c.entry_date, c.reason, c.created_at
           FROM pos_cash_in_out c LEFT JOIN retail_stores s ON s.id = c.store_id
           ORDER BY c.created_at DESC"#,
    )
    .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|r| serde_json::to_value(r).unwrap_or(json!({}))).collect()))
}

#[derive(Debug, Deserialize)]
pub struct CreatePosCashReq {
    pub store_id: Option<Uuid>,
    pub entry_type: String,
    pub amount: Decimal,
    pub reason: String,
    pub entry_date: Option<NaiveDate>,
}

pub async fn create_pos_cash_in_out(
    State(state): State<AppState>,
    actor: AuthUser,
    Json(req): Json<CreatePosCashReq>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["sales:order:manage", "finance:receivable:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "PIO").await?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO pos_cash_in_out (id, doc_no, store_id, entry_type, amount, cashier_name, entry_date, reason)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8)"#,
    )
    .bind(id).bind(&no).bind(req.store_id).bind(&req.entry_type).bind(req.amount)
    .bind(&actor.real_name).bind(req.entry_date.unwrap_or_else(|| Local::now().date_naive()))
    .bind(&req.reason).execute(actor.pool(&state)).await?;
    Ok(Json(json!({ "id": id, "doc_no": no, "message": format!("POS 备用金/收支单 {} 已登记", no) })))
}
