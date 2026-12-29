use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

// ===== 1. 经理查询报表 (MANARep) =====
pub async fn manager_overview(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["report:gsp:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let today = Local::now().date_naive();

    let pur_total: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(total_amount),0) FROM purchase_orders WHERE status IN ('APPROVED','RECEIVED')").fetch_one(pool).await?;
    let sales_total: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(total_amount),0) FROM sales_outbounds WHERE status<>'VOID'").fetch_one(pool).await?;
    let pos_total: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(payable_amount),0) FROM pos_sales").fetch_one(pool).await?;
    let cogs_total: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(qty * unit_cost),0) FROM sales_outbound_items").fetch_one(pool).await?;
    let inv_value: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(qty_on_hand * unit_cost),0) FROM inventory_batches WHERE qty_on_hand > 0").fetch_one(pool).await?;
    let inv_qty: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(qty_on_hand),0) FROM inventory_batches WHERE qty_on_hand > 0").fetch_one(pool).await?;
    let expired_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM inventory_batches WHERE qty_on_hand > 0 AND expiry_date < $1").bind(today).fetch_one(pool).await?;
    let near_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM inventory_batches WHERE qty_on_hand > 0 AND expiry_date >= $1 AND expiry_date <= $2").bind(today).bind(today + chrono::Duration::days(180)).fetch_one(pool).await?;
    let pending_wf: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM workflow_instances WHERE status='IN_APPROVAL'").fetch_one(pool).await?;
    let ap_paid: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(amount),0) FROM finance_payments WHERE direction='PAYABLE' AND pay_kind<>'OPENING'").fetch_one(pool).await?;
    let ar_recv: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(amount),0) FROM finance_payments WHERE direction='RECEIVABLE' AND pay_kind<>'OPENING'").fetch_one(pool).await?;

    let gross_profit = sales_total.0 + pos_total.0 - cogs_total.0;
    Ok(Json(json!({
        "purchase_total": pur_total.0,
        "sales_total": sales_total.0,
        "pos_total": pos_total.0,
        "estimated_cogs": cogs_total.0,
        "estimated_gross_profit": gross_profit,
        "inventory_qty": inv_qty.0,
        "inventory_value": inv_value.0.round_dp(2),
        "expired_batches": expired_cnt.0,
        "near_expiry_batches": near_cnt.0,
        "pending_approvals": pending_wf.0,
        "ap_balance": (pur_total.0 - ap_paid.0).round_dp(2),
        "ar_balance": (sales_total.0 - ar_recv.0).round_dp(2)
    })))
}

// ===== 2. 各类单据全链路跟踪 (LookBill) =====
#[derive(Debug, Deserialize)]
pub struct LookBillQuery {
    pub keyword: Option<String>,
}

pub async fn look_bill(State(state): State<AppState>, actor: AuthUser, Query(q): Query<LookBillQuery>) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["report:gsp:view", "report:trace:view", "dashboard:view"])?;
    let kw = format!("%{}%", q.keyword.as_deref().unwrap_or("").trim());
    let pool = actor.pool(&state);
    let mut results = Vec::new();

    let pos: Vec<(Uuid, String, String, Decimal, String, NaiveDate)> = sqlx::query_as(
        "SELECT po.id, po.po_no, s.name, po.total_amount, po.status, po.order_date FROM purchase_orders po JOIN suppliers s ON s.id=po.supplier_id WHERE po.po_no ILIKE $1 OR s.name ILIKE $1 ORDER BY po.created_at DESC LIMIT 30",
    ).bind(&kw).fetch_all(pool).await?;
    for (id, no, pn, amt, st, dt) in pos {
        results.push(json!({ "doc_type": "采购订单 (CG)", "id": id, "doc_no": no, "partner_name": pn, "amount": amt, "status": st, "doc_date": dt }));
    }

    let sos: Vec<(Uuid, String, String, Decimal, String, NaiveDate)> = sqlx::query_as(
        "SELECT so.id, so.so_no, c.name, so.total_amount, so.status, so.order_date FROM sales_orders so JOIN customers c ON c.id=so.customer_id WHERE so.so_no ILIKE $1 OR c.name ILIKE $1 ORDER BY so.created_at DESC LIMIT 30",
    ).bind(&kw).fetch_all(pool).await?;
    for (id, no, cn, amt, st, dt) in sos {
        results.push(json!({ "doc_type": "销售订单 (XS)", "id": id, "doc_no": no, "partner_name": cn, "amount": amt, "status": st, "doc_date": dt }));
    }

    let obs: Vec<(Uuid, String, String, Decimal, String, NaiveDate)> = sqlx::query_as(
        "SELECT o.id, o.outbound_no, c.name, o.total_amount, o.status, o.outbound_date FROM sales_outbounds o JOIN customers c ON c.id=o.customer_id WHERE o.outbound_no ILIKE $1 OR c.name ILIKE $1 ORDER BY o.created_at DESC LIMIT 30",
    ).bind(&kw).fetch_all(pool).await?;
    for (id, no, cn, amt, st, dt) in obs {
        results.push(json!({ "doc_type": "销售出库 (CK)", "id": id, "doc_no": no, "partner_name": cn, "amount": amt, "status": st, "doc_date": dt }));
    }

    let cts: Vec<(Uuid, String, String, Decimal, String, NaiveDate)> = sqlx::query_as(
        "SELECT sc.id, sc.contract_no, c.name, sc.total_amount, sc.status, sc.start_date FROM sales_contracts sc JOIN customers c ON c.id=sc.customer_id WHERE sc.contract_no ILIKE $1 OR c.name ILIKE $1 ORDER BY sc.created_at DESC LIMIT 20",
    ).bind(&kw).fetch_all(pool).await?;
    for (id, no, cn, amt, st, dt) in cts {
        results.push(json!({ "doc_type": "销售合同 (XSHT)", "id": id, "doc_no": no, "partner_name": cn, "amount": amt, "status": st, "doc_date": dt }));
    }

    let pss: Vec<(Uuid, String, Decimal, NaiveDate, bool)> = sqlx::query_as(
        "SELECT id, sale_no, payable_amount, sale_date, is_closed FROM pos_sales WHERE sale_no ILIKE $1 ORDER BY created_at DESC LIMIT 20",
    ).bind(&kw).fetch_all(pool).await?;
    for (id, no, amt, dt, cl) in pss {
        results.push(json!({ "doc_type": "POS收银 (XSPS)", "id": id, "doc_no": no, "partner_name": "零售客户", "amount": amt, "status": if cl { "CLOSED" } else { "POSTED" }, "doc_date": dt }));
    }

    Ok(Json(results))
}

// ===== 3. 器械流向表 (LIUXIANG) & 滞销表 (XTZXB) =====
#[derive(Debug, Deserialize)]
pub struct ExportQuery {
    pub format: Option<String>,
    pub days: Option<i64>,
}

pub async fn device_flow_report(State(state): State<AppState>, actor: AuthUser, Query(q): Query<ExportQuery>) -> ApiResult<Response> {
    actor.require_any_perm(&["report:gsp:view", "report:trace:view", "dashboard:view"])?;
    let rows: Vec<(String, NaiveDate, String, String, String, String, Decimal, Decimal)> = sqlx::query_as(
        r#"SELECT o.outbound_no, o.outbound_date, c.name, p.code, p.name, i.batch_no, i.qty, i.line_amount
           FROM sales_outbound_items i
           JOIN sales_outbounds o ON o.id=i.outbound_id
           JOIN customers c ON c.id=o.customer_id
           JOIN products p ON p.id=i.product_id
           WHERE o.status<>'VOID'
           ORDER BY o.outbound_date DESC, o.outbound_no DESC"#,
    ).fetch_all(actor.pool(&state)).await?;

    if q.format.as_deref() == Some("csv") {
        let mut csv = String::from("\u{feff}出库单号,出库日期,流向客户,器械编码,器械名称,批号,数量,金额\n");
        for (no, dt, cn, pc, pn, bn, qty, amt) in &rows {
            csv.push_str(&format!("{},{},\"{}\",{},\"{}\",{},{},{}\n", no, dt, cn, pc, pn, bn, qty, amt));
        }
        return Ok((
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/csv; charset=utf-8"), (header::CONTENT_DISPOSITION, "attachment; filename=\"device_flow_liuxiang.csv\"")],
            csv,
        ).into_response());
    }

    Ok(Json(rows.into_iter().map(|(no, dt, cn, pc, pn, bn, qty, amt)| json!({
        "outbound_no": no, "outbound_date": dt, "customer_name": cn, "product_code": pc,
        "product_name": pn, "batch_no": bn, "qty": qty, "line_amount": amt
    })).collect::<Vec<_>>()).into_response())
}

pub async fn slow_moving_report(State(state): State<AppState>, actor: AuthUser, Query(q): Query<ExportQuery>) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["report:gsp:view", "warehouse:inventory:view", "dashboard:view"])?;
    let days = q.days.unwrap_or(30).max(1);
    let cutoff = Local::now().date_naive() - chrono::Duration::days(days);
    let rows: Vec<(Uuid, String, String, String, Decimal, Decimal, NaiveDate, Option<NaiveDate>)> = sqlx::query_as(
        r#"SELECT b.id, p.code, p.name, b.batch_no, b.qty_on_hand, (b.qty_on_hand * b.unit_cost) AS stock_val, b.expiry_date,
                  (SELECT MAX(o.outbound_date) FROM sales_outbound_items oi JOIN sales_outbounds o ON o.id=oi.outbound_id WHERE oi.batch_id=b.id) AS last_sale_date
           FROM inventory_batches b
           JOIN products p ON p.id=b.product_id
           WHERE b.qty_on_hand > 0
           ORDER BY last_sale_date ASC NULLS FIRST, b.expiry_date ASC"#,
    ).fetch_all(actor.pool(&state)).await?;

    Ok(Json(rows.into_iter().filter_map(|(id, pc, pn, bn, q, val, ed, lsd)| {
        let is_slow = match lsd {
            None => true,
            Some(d) => d < cutoff,
        };
        if !is_slow { return None; }
        Some(json!({
            "batch_id": id, "product_code": pc, "product_name": pn, "batch_no": bn,
            "qty_on_hand": q, "stock_value": val.round_dp(2), "expiry_date": ed,
            "last_sale_date": lsd, "idle_threshold_days": days
        }))
    }).collect()))
}

// ===== 4. 会计期间结转 (JieTerm2) & 反结转 (JieTermF2) =====
pub async fn list_periods(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["finance:payable:view", "finance:receivable:view", "report:gsp:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, NaiveDate, NaiveDate, String, Option<String>, Option<DateTime<Utc>>, Option<Value>)> =
        sqlx::query_as("SELECT id, period_code, start_date, end_date, status, closed_by, closed_at, snapshot_json FROM accounting_periods ORDER BY period_code DESC")
            .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, pc, sd, ed, st, cb, ca, sj)| json!({
        "id": id, "period_code": pc, "start_date": sd, "end_date": ed, "status": st, "closed_by": cb, "closed_at": ca, "snapshot_json": sj
    })).collect()))
}

fn next_period(code: &str) -> (String, NaiveDate, NaiveDate) {
    let parts: Vec<&str> = code.split('-').collect();
    let (mut y, mut m) = (
        parts.first().and_then(|s| s.parse::<i32>().ok()).unwrap_or(2026),
        parts.get(1).and_then(|s| s.parse::<u32>().ok()).unwrap_or(12),
    );
    m += 1;
    if m > 12 { m = 1; y += 1; }
    let start = NaiveDate::from_ymd_opt(y, m, 1).unwrap();
    let next_m_start = if m == 12 { NaiveDate::from_ymd_opt(y + 1, 1, 1).unwrap() } else { NaiveDate::from_ymd_opt(y, m + 1, 1).unwrap() };
    let end = next_m_start - chrono::Duration::days(1);
    (format!("{:04}-{:02}", y, m), start, end)
}

pub async fn close_period(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage", "system:setting:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String)> = sqlx::query_as("SELECT period_code, status FROM accounting_periods WHERE id=$1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (pcode, st) = row.ok_or_else(|| ApiError::NotFound("会计期间不存在".to_string()))?;
    if st == "CLOSED" {
        return Err(ApiError::Conflict("该期间已结转".to_string()));
    }

    let inv_qty: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(qty_on_hand),0) FROM inventory_batches").fetch_one(&mut *tx).await?;
    let inv_val: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(qty_on_hand * unit_cost),0) FROM inventory_batches").fetch_one(&mut *tx).await?;
    let ap_tot: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(total_amount),0) FROM purchase_orders WHERE status IN ('APPROVED','RECEIVED')").fetch_one(&mut *tx).await?;
    let ar_tot: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(total_amount),0) FROM sales_outbounds WHERE status<>'VOID'").fetch_one(&mut *tx).await?;
    let paid: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(amount),0) FROM finance_payments WHERE direction='PAYABLE' AND pay_kind<>'OPENING'").fetch_one(&mut *tx).await?;
    let recv: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(amount),0) FROM finance_payments WHERE direction='RECEIVABLE' AND pay_kind<>'OPENING'").fetch_one(&mut *tx).await?;

    let snapshot = json!({
        "period_code": pcode,
        "inventory_qty": inv_qty.0,
        "inventory_value": inv_val.0.round_dp(2),
        "ap_total": ap_tot.0,
        "ap_paid": paid.0,
        "ap_balance": (ap_tot.0 - paid.0).round_dp(2),
        "ar_total": ar_tot.0,
        "ar_received": recv.0,
        "ar_balance": (ar_tot.0 - recv.0).round_dp(2)
    });

    sqlx::query("UPDATE accounting_periods SET status='CLOSED', closed_by=$1, closed_at=NOW(), snapshot_json=$2 WHERE id=$3")
        .bind(&actor.real_name).bind(&snapshot).bind(id).execute(&mut *tx).await?;

    let (nc, ns, ne) = next_period(&pcode);
    sqlx::query("INSERT INTO accounting_periods (id, period_code, start_date, end_date, status) VALUES ($1,$2,$3,$4,'OPEN') ON CONFLICT (period_code) DO NOTHING")
        .bind(Uuid::new_v4()).bind(&nc).bind(ns).bind(ne).execute(&mut *tx).await?;

    record_user_audit_tx(&mut tx, &actor, "PERIOD_CLOSE", "accounting_period", Some(id.to_string()), None, Some(json!({ "closed": pcode, "opened": nc, "snapshot": snapshot }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "period_code": pcode, "next_period": nc, "snapshot": snapshot, "message": format!("期间 {} 已结转并自动开启下一期间 {}", pcode, nc) })))
}

pub async fn reopen_period(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["finance:payable:manage", "finance:receivable:manage", "system:setting:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String)> = sqlx::query_as("SELECT period_code, status FROM accounting_periods WHERE id=$1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (pcode, st) = row.ok_or_else(|| ApiError::NotFound("会计期间不存在".to_string()))?;
    if st == "OPEN" {
        return Err(ApiError::Conflict("该期间当前已处于开放状态".to_string()));
    }
    sqlx::query("UPDATE accounting_periods SET status='OPEN', closed_by=NULL, closed_at=NULL WHERE id=$1").bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "PERIOD_REOPEN", "accounting_period", Some(id.to_string()), None, Some(json!({ "period_code": pcode }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "period_code": pcode, "status": "OPEN", "message": format!("期间 {} 已反结转重新开放", pcode) })))
}

// ===== 5. 库存与资金一致性核算 (HeAllKu) & 快照备份导出 (BackAllData) =====
pub async fn reconcile_all(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["report:gsp:view", "system:setting:manage", "dashboard:view"])?;
    let mut tx = actor.pool(&state).begin().await?;

    let mismatches: Vec<(Uuid, String, Decimal, Decimal)> = sqlx::query_as(
        r#"SELECT b.id, b.batch_no, b.qty_on_hand, COALESCE(SUM(l.change_qty), 0) AS ledger_sum
           FROM inventory_batches b
           LEFT JOIN inventory_ledger l ON l.batch_id = b.id
           GROUP BY b.id, b.batch_no, b.qty_on_hand
           HAVING b.qty_on_hand <> COALESCE(SUM(l.change_qty), 0)"#,
    ).fetch_all(&mut *tx).await?;

    let total_batches: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM inventory_batches").fetch_one(&mut *tx).await?;
    let inv_qty: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(qty_on_hand),0) FROM inventory_batches").fetch_one(&mut *tx).await?;
    let ledger_qty: (Decimal,) = sqlx::query_as("SELECT COALESCE(SUM(change_qty),0) FROM inventory_ledger").fetch_one(&mut *tx).await?;
    let is_consistent = mismatches.is_empty();

    let summary = json!({
        "total_batches": total_batches.0,
        "batch_total_qty": inv_qty.0,
        "ledger_total_qty": ledger_qty.0,
        "mismatch_count": mismatches.len(),
        "is_consistent": is_consistent,
        "mismatches": mismatches.into_iter().map(|(id, bno, bq, lq)| json!({
            "batch_id": id, "batch_no": bno, "batch_qty": bq, "ledger_sum": lq, "diff": bq - lq
        })).collect::<Vec<_>>()
    });

    let log_no = state.redis.next_doc_no(actor.account_set, "HS").await?;
    sqlx::query("INSERT INTO system_backup_logs (id, log_no, log_type, status, summary_json, operator_name) VALUES ($1,$2,'RECONCILE',$3,$4,$5)")
        .bind(Uuid::new_v4()).bind(&log_no).bind(if is_consistent { "OK" } else { "DIFF" }).bind(&summary).bind(&actor.real_name)
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(summary))
}

pub async fn export_backup_snapshot(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Response> {
    actor.require_any_perm(&["system:setting:manage", "report:gsp:export", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let mut tx = pool.begin().await?;

    let prod_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM products").fetch_one(&mut *tx).await?;
    let batch_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM inventory_batches").fetch_one(&mut *tx).await?;
    let ledger_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM inventory_ledger").fetch_one(&mut *tx).await?;
    let po_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM purchase_orders").fetch_one(&mut *tx).await?;
    let so_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sales_orders").fetch_one(&mut *tx).await?;
    let ob_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sales_outbounds").fetch_one(&mut *tx).await?;

    let snapshot = json!({
        "exported_at": Utc::now(),
        "account_set": actor.account_set.as_str(),
        "exported_by": actor.real_name,
        "counts": {
            "products": prod_cnt.0, "inventory_batches": batch_cnt.0, "inventory_ledger": ledger_cnt.0,
            "purchase_orders": po_cnt.0, "sales_orders": so_cnt.0, "sales_outbounds": ob_cnt.0
        }
    });

    let log_no = state.redis.next_doc_no(actor.account_set, "BK").await?;
    sqlx::query("INSERT INTO system_backup_logs (id, log_no, log_type, status, summary_json, operator_name) VALUES ($1,$2,'BACKUP_EXPORT','OK',$3,$4)")
        .bind(Uuid::new_v4()).bind(&log_no).bind(&snapshot).bind(&actor.real_name)
        .execute(&mut *tx).await?;
    tx.commit().await?;

    let body = serde_json::to_string_pretty(&snapshot).unwrap_or_else(|_| "{}".to_string());
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CONTENT_DISPOSITION, "attachment; filename=\"huachang_backup_snapshot.json\"")],
        body,
    ).into_response())
}

pub async fn list_backup_logs(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["report:gsp:view", "system:setting:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, String, Value, String, DateTime<Utc>)> =
        sqlx::query_as("SELECT id, log_no, log_type, status, summary_json, operator_name, created_at FROM system_backup_logs ORDER BY created_at DESC LIMIT 50")
            .fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, lt, st, sj, op, ca)| json!({
        "id": id, "log_no": no, "log_type": lt, "status": st, "summary_json": sj, "operator_name": op, "created_at": ca
    })).collect()))
}
