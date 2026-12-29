use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::services::workflow::submit_workflow_tx;
use crate::state::AppState;

// ===== 1. 未审核单据总览 (NOHEBILLLIST) =====

pub async fn list_unapproved_bills(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["aux:control:view", "workflow:task:view", "dashboard:view"])?;
    let pool = actor.pool(&state);

    let rows: Vec<(String, Uuid, String, String, String, String, DateTime<Utc>, String)> = sqlx::query_as(
        r#"
        SELECT 'FIRST_BUSINESS', id, app_no, title, applicant_name, status, created_at, '/first-business/applications'
        FROM first_business_applications WHERE status IN ('DRAFT','IN_APPROVAL','RETURNED')
        UNION ALL
        SELECT 'PURCHASE_ORDER', id, po_no, '采购订单 ' || po_no, buyer_name, status, created_at, '/purchase/orders'
        FROM purchase_orders WHERE status IN ('DRAFT','IN_APPROVAL','RETURNED')
        UNION ALL
        SELECT 'SALES_ORDER', id, so_no, '销售订单 ' || so_no, sales_rep_name, status, created_at, '/sales/outbounds'
        FROM sales_orders WHERE status IN ('DRAFT','IN_APPROVAL','RETURNED')
        UNION ALL
        SELECT 'SALES_RETURN_APPLY', id, return_no, '销售退回申请 ' || return_no, applicant_name, status, created_at, '/quality/events'
        FROM sales_return_applies WHERE status IN ('DRAFT','IN_APPROVAL','RETURNED')
        UNION ALL
        SELECT 'DISPOSAL', id, disposal_no, '报废销毁单 ' || disposal_no, destroyer_name, status, created_at, '/quality/events'
        FROM product_disposals WHERE status IN ('DRAFT','IN_APPROVAL','RETURNED')
        UNION ALL
        SELECT 'DOC_CHANGE_REQUEST', id, request_no, '单据修改申请 ' || target_doc_no, applicant_name, status, created_at, '/aux/controls'
        FROM doc_change_requests WHERE status IN ('DRAFT','IN_APPROVAL','RETURNED')
        UNION ALL
        SELECT 'PERM_CHANGE_REQUEST', id, request_no, '权限修改申请 ' || target_user_name, applicant_name, status, created_at, '/aux/controls'
        FROM permission_change_requests WHERE status IN ('DRAFT','IN_APPROVAL','RETURNED')
        UNION ALL
        SELECT 'QMS_DOC_CHANGE', id, request_no, '体系文件更改 ' || doc_no, applicant_name, status, created_at, '/gsp/system'
        FROM qms_document_change_requests WHERE status IN ('DRAFT','IN_APPROVAL','RETURNED')
        ORDER BY 7 DESC
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(Json(
        rows.into_iter()
            .map(|(bt, id, no, title, owner, st, ca, route)| {
                json!({
                    "bill_type": bt, "id": id, "doc_no": no, "title": title,
                    "applicant_name": owner, "status": st, "created_at": ca, "target_route": route
                })
            })
            .collect(),
    ))
}

// ===== 2. 订单作废管理 (CancelDD) =====

pub async fn list_cancellable_orders(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["aux:control:view", "purchase:order:view", "sales:order:view"])?;
    let pool = actor.pool(&state);

    let pos: Vec<(Uuid, String, Option<String>, NaiveDate, Decimal, String, String)> = sqlx::query_as(
        "SELECT po.id, po.po_no, s.name, po.order_date, po.total_amount, po.status, po.buyer_name
         FROM purchase_orders po LEFT JOIN suppliers s ON s.id = po.supplier_id
         WHERE po.status IN ('DRAFT','IN_APPROVAL','APPROVED','RETURNED','REJECTED')
         ORDER BY po.created_at DESC",
    )
    .fetch_all(pool)
    .await?;

    let sos: Vec<(Uuid, String, Option<String>, NaiveDate, Decimal, String, String)> = sqlx::query_as(
        "SELECT o.id, o.so_no, c.name, o.order_date, o.total_amount, o.status, o.sales_rep_name
         FROM sales_orders o LEFT JOIN customers c ON c.id = o.customer_id
         WHERE o.status IN ('DRAFT','IN_APPROVAL','APPROVED','RETURNED','REJECTED')
         ORDER BY o.created_at DESC",
    )
    .fetch_all(pool)
    .await?;

    let mut out = Vec::new();
    for (id, no, pn, dt, amt, st, op) in pos {
        out.push(json!({ "order_type": "PURCHASE_ORDER", "id": id, "doc_no": no, "partner_name": pn, "order_date": dt, "total_amount": amt, "status": st, "owner_name": op }));
    }
    for (id, no, pn, dt, amt, st, op) in sos {
        out.push(json!({ "order_type": "SALES_ORDER", "id": id, "doc_no": no, "partner_name": pn, "order_date": dt, "total_amount": amt, "status": st, "owner_name": op }));
    }
    Ok(Json(out))
}

#[derive(Debug, Deserialize)]
pub struct CancelOrderReq {
    pub order_type: String, // PURCHASE_ORDER | SALES_ORDER
    pub order_id: Uuid,
    pub reason: String,
}

pub async fn cancel_order(State(state): State<AppState>, actor: AuthUser, Json(req): Json<CancelOrderReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["aux:control:manage", "purchase:order:manage", "sales:order:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let (tbl, no_col, done_st) = match req.order_type.as_str() {
        "PURCHASE_ORDER" => ("purchase_orders", "po_no", "RECEIVED"),
        "SALES_ORDER" => ("sales_orders", "so_no", "SHIPPED"),
        _ => return Err(ApiError::BadRequest("order_type 仅允许 PURCHASE_ORDER 或 SALES_ORDER".to_string())),
    };
    let sql_sel = format!("SELECT {}, status FROM {} WHERE id = $1 FOR UPDATE", no_col, tbl);
    let row: Option<(String, String)> = sqlx::query_as(&sql_sel).bind(req.order_id).fetch_optional(&mut *tx).await?;
    let (doc_no, st) = row.ok_or_else(|| ApiError::NotFound("订单不存在".to_string()))?;
    if st == done_st || st == "VOID" {
        return Err(ApiError::unprocessable(format!("订单 {} 当前状态 [{}] 不允许作废", doc_no, st), None));
    }
    let sql_upd = format!("UPDATE {} SET status='VOID', remark=COALESCE(remark,'') || ' [作废:' || $1 || ']', updated_at=NOW() WHERE id=$2", tbl);
    sqlx::query(&sql_upd).bind(req.reason.trim()).bind(req.order_id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CANCEL_ORDER", tbl, Some(req.order_id.to_string()), Some(json!({ "status": st })), Some(json!({ "doc_no": doc_no, "status": "VOID", "reason": req.reason }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "doc_no": doc_no, "status": "VOID", "message": format!("订单 {} 已成功作废", doc_no) })))
}

// ===== 3. 单据修改申请单 (XGQS) =====

#[derive(Debug, Deserialize)]
pub struct DocChangeCreateReq {
    pub target_doc_type: String,
    pub target_doc_id: Option<Uuid>,
    pub target_doc_no: String,
    pub field_changes_json: Value,
    pub reason: String,
}

pub async fn list_doc_change_requests(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["aux:control:view", "workflow:task:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, String, Option<Uuid>, String, Value, String, String, Option<Uuid>, String, Option<String>, Option<DateTime<Utc>>, DateTime<Utc>)> =
        sqlx::query_as(
            "SELECT id, request_no, target_doc_type, target_doc_id, target_doc_no, field_changes_json, reason, status,
                    workflow_instance_id, applicant_name, executor_name, executed_at, created_at
             FROM doc_change_requests ORDER BY created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, dt, tid, tno, fc, r, st, wfid, app, ex, eat, ca)| json!({
        "id": id, "request_no": no, "target_doc_type": dt, "target_doc_id": tid, "target_doc_no": tno,
        "field_changes": fc, "reason": r, "status": st, "workflow_instance_id": wfid,
        "applicant_name": app, "executor_name": ex, "executed_at": eat, "created_at": ca
    })).collect()))
}

pub async fn create_doc_change_request(State(state): State<AppState>, actor: AuthUser, Json(req): Json<DocChangeCreateReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["aux:control:manage", "purchase:order:manage", "sales:order:manage"])?;
    let no = state.redis.next_doc_no(actor.account_set, "XGQS").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "INSERT INTO doc_change_requests (id, request_no, target_doc_type, target_doc_id, target_doc_no, field_changes_json, reason, status, applicant_name)
         VALUES ($1,$2,$3,$4,$5,$6,$7,'DRAFT',$8)",
    )
    .bind(id).bind(&no).bind(req.target_doc_type.trim()).bind(req.target_doc_id).bind(req.target_doc_no.trim())
    .bind(&req.field_changes_json).bind(req.reason.trim()).bind(&actor.real_name)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "doc_change_request", Some(id.to_string()), None, Some(json!({ "request_no": no, "target_doc_no": req.target_doc_no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "request_no": no, "message": "单据修改申请单草稿已创建（XGQS）" })))
}

pub async fn submit_doc_change_request(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["aux:control:manage", "purchase:order:manage", "sales:order:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String, String)> = sqlx::query_as("SELECT request_no, target_doc_no, status FROM doc_change_requests WHERE id=$1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (no, tno, st) = row.ok_or_else(|| ApiError::NotFound("单据修改申请不存在".to_string()))?;
    if !matches!(st.as_str(), "DRAFT" | "RETURNED" | "REJECTED") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不允许提交审批", st)));
    }
    let wf = submit_workflow_tx(&mut tx, &actor, "DOC_CHANGE_REQUEST", id, &no, &format!("单据修改申请 {} -> {}", no, tno)).await?;
    sqlx::query("UPDATE doc_change_requests SET status=$1, workflow_instance_id=$2, updated_at=NOW() WHERE id=$3")
        .bind(&wf.status).bind(wf.instance_id).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "status": wf.status, "auto_passed": wf.auto_passed, "message": wf.message })))
}

pub async fn execute_doc_change_request(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_perm("aux:control:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, String)> = sqlx::query_as("SELECT request_no, status FROM doc_change_requests WHERE id=$1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (no, st) = row.ok_or_else(|| ApiError::NotFound("单据修改申请不存在".to_string()))?;
    if st != "APPROVED" {
        return Err(ApiError::unprocessable(format!("仅已审批通过（APPROVED）的修改申请可执行（当前：{}）", st), None));
    }
    sqlx::query("UPDATE doc_change_requests SET status='EXECUTED', executor_name=$1, executed_at=NOW(), updated_at=NOW() WHERE id=$2")
        .bind(&actor.real_name).bind(id).execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "EXECUTE", "doc_change_request", Some(id.to_string()), None, Some(json!({ "request_no": no }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "status": "EXECUTED", "message": format!("单据修改申请 {} 已标记执行并归档留痕", no) })))
}

// ===== 4. 权限修改申请 (PARAXGSQ — 审批通过自动变更角色并清缓存!) =====

#[derive(Debug, Deserialize)]
pub struct PermChangeCreateReq {
    pub target_user_id: Uuid,
    pub requested_role_ids: Vec<Uuid>,
    pub reason: String,
}

pub async fn list_perm_change_requests(State(state): State<AppState>, actor: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    actor.require_any_perm(&["aux:control:view", "system:role:view", "dashboard:view"])?;
    let rows: Vec<(Uuid, String, Uuid, String, Value, Option<String>, String, String, Option<Uuid>, String, DateTime<Utc>)> =
        sqlx::query_as(
            "SELECT id, request_no, target_user_id, target_user_name, requested_role_ids, requested_role_names, reason, status, workflow_instance_id, applicant_name, created_at
             FROM permission_change_requests ORDER BY created_at DESC",
        ).fetch_all(actor.pool(&state)).await?;
    Ok(Json(rows.into_iter().map(|(id, no, uid, un, rids, rnames, r, st, wfid, app, ca)| json!({
        "id": id, "request_no": no, "target_user_id": uid, "target_user_name": un,
        "requested_role_ids": rids, "requested_role_names": rnames, "reason": r,
        "status": st, "workflow_instance_id": wfid, "applicant_name": app, "created_at": ca
    })).collect()))
}

pub async fn create_perm_change_request(State(state): State<AppState>, actor: AuthUser, Json(req): Json<PermChangeCreateReq>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["aux:control:manage", "system:role:manage"])?;
    if req.requested_role_ids.is_empty() {
        return Err(ApiError::BadRequest("至少选择一个目标角色".to_string()));
    }
    let no = state.redis.next_doc_no(actor.account_set, "QXBG").await?;
    let id = Uuid::new_v4();
    let mut tx = actor.pool(&state).begin().await?;
    let uname: String = sqlx::query_scalar("SELECT real_name FROM users WHERE id = $1").bind(req.target_user_id).fetch_one(&mut *tx).await?;
    let rnames: Vec<String> = sqlx::query_scalar("SELECT name FROM roles WHERE id = ANY($1)").bind(&req.requested_role_ids).fetch_all(&mut *tx).await?;
    let rnames_str = rnames.join("、");
    sqlx::query(
        "INSERT INTO permission_change_requests (id, request_no, target_user_id, target_user_name, requested_role_ids, requested_role_names, reason, status, applicant_name)
         VALUES ($1,$2,$3,$4,$5,$6,$7,'DRAFT',$8)",
    )
    .bind(id).bind(&no).bind(req.target_user_id).bind(&uname)
    .bind(json!(req.requested_role_ids)).bind(&rnames_str).bind(req.reason.trim()).bind(&actor.real_name)
    .execute(&mut *tx).await?;
    record_user_audit_tx(&mut tx, &actor, "CREATE", "perm_change_request", Some(id.to_string()), None, Some(json!({ "request_no": no, "target_user": uname, "roles": rnames_str }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "request_no": no, "message": "权限修改申请单草稿已创建（PARAXGSQ）" })))
}

pub async fn submit_perm_change_request(State(state): State<AppState>, actor: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["aux:control:manage", "system:role:manage"])?;
    let mut tx = actor.pool(&state).begin().await?;
    let row: Option<(String, Uuid, String, String)> = sqlx::query_as("SELECT request_no, target_user_id, target_user_name, status FROM permission_change_requests WHERE id=$1 FOR UPDATE")
        .bind(id).fetch_optional(&mut *tx).await?;
    let (no, target_uid, target_uname, st) = row.ok_or_else(|| ApiError::NotFound("权限修改申请不存在".to_string()))?;
    if !matches!(st.as_str(), "DRAFT" | "RETURNED" | "REJECTED") {
        return Err(ApiError::Conflict(format!("当前状态 [{}] 不允许提交审批", st)));
    }
    let wf = submit_workflow_tx(&mut tx, &actor, "PERM_CHANGE_REQUEST", id, &no, &format!("权限修改申请 {} ({})", no, target_uname)).await?;
    if wf.status == "IN_APPROVAL" {
        sqlx::query("UPDATE permission_change_requests SET status='IN_APPROVAL', workflow_instance_id=$1, updated_at=NOW() WHERE id=$2")
            .bind(wf.instance_id).bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;

    if wf.status == "APPROVED" {
        // 自动直通并已替换角色：立刻清除目标用户 Redis 权限缓存！
        let _ = state.redis.invalidate_user_permissions(actor.account_set, target_uid).await;
    }
    Ok(Json(json!({ "id": id, "status": wf.status, "auto_passed": wf.auto_passed, "message": wf.message })))
}
