use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::services::workflow::{act_on_workflow_tx, resolve_node_assignees};
use crate::state::AppState;

#[derive(Debug, Serialize, FromRow)]
pub struct WorkflowDefRow {
    pub id: Uuid,
    pub doc_type: String,
    pub doc_name: String,
    pub qr_code: Option<String>,
    pub is_enabled: bool,
    pub auto_pass_when_empty: bool,
    pub description: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct WorkflowNodeView {
    pub id: Uuid,
    pub step_order: i32,
    pub node_name: String,
    pub approver_type: String,
    pub approver_id: Uuid,
    pub approver_label: String,
    pub active_user_count: usize,
    pub missing_warning: bool,
}

#[derive(Debug, Serialize)]
pub struct WorkflowDefView {
    #[serde(flatten)]
    pub def: WorkflowDefRow,
    pub nodes: Vec<WorkflowNodeView>,
    pub has_warning: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateDefReq {
    pub is_enabled: bool,
    pub auto_pass_when_empty: bool,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct NodeInput {
    pub step_order: i32,
    pub node_name: String,
    pub approver_type: String,
    pub approver_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct ReplaceNodesReq {
    pub nodes: Vec<NodeInput>,
}

#[derive(Debug, Deserialize)]
pub struct MineTasksQuery {
    pub tab: Option<String>, // pending | done | initiated
}

#[derive(Debug, Deserialize)]
pub struct WorkflowActionReq {
    pub action: String, // approve | return | reject | withdraw
    pub comment: Option<String>,
}

pub async fn list_definitions(
    State(state): State<AppState>,
    actor: AuthUser,
) -> ApiResult<Json<Vec<WorkflowDefView>>> {
    actor.require_any_perm(&["workflow:config:view", "workflow:task:view", "dashboard:view"])?;
    let pool = actor.pool(&state);

    let defs: Vec<WorkflowDefRow> = sqlx::query_as(
        "SELECT id, doc_type, doc_name, qr_code, is_enabled, auto_pass_when_empty, description FROM workflow_definitions ORDER BY doc_type ASC",
    )
    .fetch_all(pool)
    .await?;

    let mut out = Vec::new();
    for def in defs {
        let raw_nodes: Vec<(Uuid, i32, String, String, Uuid)> = sqlx::query_as(
            "SELECT id, step_order, node_name, approver_type, approver_id FROM workflow_nodes WHERE definition_id = $1 ORDER BY step_order ASC",
        )
        .bind(def.id)
        .fetch_all(pool)
        .await?;

        let mut nodes = Vec::new();
        let mut has_warning = false;
        let mut tx = pool.begin().await?;
        for (nid, step_order, node_name, approver_type, approver_id) in raw_nodes {
            let (assignees, label) =
                resolve_node_assignees(&mut tx, &approver_type, approver_id).await?;
            let missing = assignees.is_empty();
            if missing {
                has_warning = true;
            }
            nodes.push(WorkflowNodeView {
                id: nid,
                step_order,
                node_name,
                approver_type,
                approver_id,
                approver_label: label,
                active_user_count: assignees.len(),
                missing_warning: missing,
            });
        }
        tx.rollback().await?;

        out.push(WorkflowDefView {
            def,
            nodes,
            has_warning,
        });
    }

    Ok(Json(out))
}

pub async fn update_definition(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateDefReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("workflow:config:manage")?;
    let mut tx = actor.pool(&state).begin().await?;
    sqlx::query(
        "UPDATE workflow_definitions SET is_enabled=$1, auto_pass_when_empty=$2, description=$3, updated_at=NOW() WHERE id=$4",
    )
    .bind(req.is_enabled)
    .bind(req.auto_pass_when_empty)
    .bind(req.description.as_deref())
    .bind(id)
    .execute(&mut *tx)
    .await?;

    record_user_audit_tx(
        &mut tx,
        &actor,
        "UPDATE",
        "workflow_definition",
        Some(id.to_string()),
        None,
        Some(json!({ "is_enabled": req.is_enabled, "auto_pass_when_empty": req.auto_pass_when_empty })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "message": "流程设置已更新" })))
}

pub async fn replace_nodes(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(def_id): Path<Uuid>,
    Json(req): Json<ReplaceNodesReq>,
) -> ApiResult<Json<Value>> {
    actor.require_perm("workflow:config:manage")?;
    let mut tx = actor.pool(&state).begin().await?;

    let def_info: Option<(String, String)> =
        sqlx::query_as("SELECT doc_type, doc_name FROM workflow_definitions WHERE id = $1")
            .bind(def_id)
            .fetch_optional(&mut *tx)
            .await?;
    let (doc_type, doc_name) =
        def_info.ok_or_else(|| ApiError::NotFound("审批流程定义不存在".to_string()))?;

    sqlx::query("DELETE FROM workflow_nodes WHERE definition_id = $1")
        .bind(def_id)
        .execute(&mut *tx)
        .await?;

    let mut sorted = req.nodes;
    sorted.sort_by_key(|n| n.step_order);

    for (idx, n) in sorted.iter().enumerate() {
        if !matches!(n.approver_type.as_str(), "POSITION" | "ROLE" | "USER") {
            return Err(ApiError::BadRequest(format!("非法的审批人类型: {}", n.approver_type)));
        }
        sqlx::query(
            r#"INSERT INTO workflow_nodes (id, definition_id, step_order, node_name, approver_type, approver_id)
               VALUES ($1,$2,$3,$4,$5,$6)"#,
        )
        .bind(Uuid::new_v4())
        .bind(def_id)
        .bind((idx + 1) as i32)
        .bind(n.node_name.trim())
        .bind(&n.approver_type)
        .bind(n.approver_id)
        .execute(&mut *tx)
        .await?;
    }

    record_user_audit_tx(
        &mut tx,
        &actor,
        "UPDATE_NODES",
        "workflow_definition",
        Some(def_id.to_string()),
        None,
        Some(json!({ "doc_type": doc_type, "doc_name": doc_name, "node_count": sorted.len() })),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({
        "message": if sorted.is_empty() {
            "已清空节点（开启免审直通后该单据提交即自动通过）"
        } else {
            "审批节点已保存"
        },
        "node_count": sorted.len()
    })))
}

#[derive(Debug, Serialize, FromRow)]
pub struct MyTaskItem {
    pub task_id: Option<Uuid>,
    pub instance_id: Uuid,
    pub doc_type: String,
    pub doc_id: Uuid,
    pub doc_no: String,
    pub title: String,
    pub applicant_name: String,
    pub instance_status: String,
    pub auto_passed: bool,
    pub current_step: i32,
    pub total_steps: i32,
    pub node_name: Option<String>,
    pub task_status: Option<String>,
    pub comment: Option<String>,
    pub created_at: DateTime<Utc>,
    pub acted_at: Option<DateTime<Utc>>,
}

pub async fn list_my_tasks(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<MineTasksQuery>,
) -> ApiResult<Json<Vec<MyTaskItem>>> {
    actor.require_any_perm(&["workflow:task:view", "dashboard:view"])?;
    let pool = actor.pool(&state);
    let tab = q.tab.as_deref().unwrap_or("pending");

    let rows: Vec<MyTaskItem> = match tab {
        "done" => {
            sqlx::query_as(
                r#"SELECT t.id AS task_id, i.id AS instance_id, i.doc_type, i.doc_id, i.doc_no, i.title,
                          i.applicant_name, i.status AS instance_status, i.auto_passed,
                          i.current_step, i.total_steps, t.node_name, t.status AS task_status,
                          t.comment, i.created_at, t.acted_at
                   FROM workflow_tasks t
                   INNER JOIN workflow_instances i ON i.id = t.instance_id
                   WHERE t.assignee_user_id = $1 AND t.status IN ('APPROVED','REJECTED','RETURNED')
                   ORDER BY t.acted_at DESC NULLS LAST
                   LIMIT 100"#,
            )
            .bind(actor.user_id)
            .fetch_all(pool)
            .await?
        }
        "initiated" => {
            sqlx::query_as(
                r#"SELECT NULL::UUID AS task_id, i.id AS instance_id, i.doc_type, i.doc_id, i.doc_no, i.title,
                          i.applicant_name, i.status AS instance_status, i.auto_passed,
                          i.current_step, i.total_steps, NULL::TEXT AS node_name, NULL::TEXT AS task_status,
                          NULL::TEXT AS comment, i.created_at, i.finished_at AS acted_at
                   FROM workflow_instances i
                   WHERE i.applicant_id = $1
                   ORDER BY i.created_at DESC
                   LIMIT 100"#,
            )
            .bind(actor.user_id)
            .fetch_all(pool)
            .await?
        }
        _ => {
            sqlx::query_as(
                r#"SELECT t.id AS task_id, i.id AS instance_id, i.doc_type, i.doc_id, i.doc_no, i.title,
                          i.applicant_name, i.status AS instance_status, i.auto_passed,
                          i.current_step, i.total_steps, t.node_name, t.status AS task_status,
                          t.comment, t.created_at, t.acted_at
                   FROM workflow_tasks t
                   INNER JOIN workflow_instances i ON i.id = t.instance_id
                   WHERE t.assignee_user_id = $1 AND t.status = 'PENDING' AND i.status = 'IN_APPROVAL'
                   ORDER BY t.created_at DESC
                   LIMIT 100"#,
            )
            .bind(actor.user_id)
            .fetch_all(pool)
            .await?
        }
    };

    Ok(Json(rows))
}

#[derive(Debug, Serialize, FromRow)]
pub struct TaskTimelineRow {
    pub id: Uuid,
    pub step_order: i32,
    pub node_name: String,
    pub assignee_user_id: Uuid,
    pub assignee_name: Option<String>,
    pub status: String,
    pub comment: Option<String>,
    pub acted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

pub async fn get_instance_detail(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["workflow:task:view", "dashboard:view"])?;
    let pool = actor.pool(&state);

    let inst: Option<(
        Uuid,
        String,
        Uuid,
        String,
        String,
        Uuid,
        String,
        String,
        i32,
        i32,
        bool,
        Option<DateTime<Utc>>,
        Option<DateTime<Utc>>,
    )> = sqlx::query_as(
        r#"SELECT id, doc_type, doc_id, doc_no, title, applicant_id, applicant_name, status,
                  current_step, total_steps, auto_passed, submitted_at, finished_at
           FROM workflow_instances WHERE id = $1"#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    let (
        iid,
        doc_type,
        doc_id,
        doc_no,
        title,
        applicant_id,
        applicant_name,
        status,
        current_step,
        total_steps,
        auto_passed,
        submitted_at,
        finished_at,
    ) = inst.ok_or_else(|| ApiError::NotFound("审批实例不存在".to_string()))?;

    let tasks: Vec<TaskTimelineRow> = sqlx::query_as(
        r#"SELECT t.id, t.step_order, t.node_name, t.assignee_user_id, u.real_name AS assignee_name,
                  t.status, t.comment, t.acted_at, t.created_at
           FROM workflow_tasks t
           LEFT JOIN users u ON u.id = t.assignee_user_id
           WHERE t.instance_id = $1
           ORDER BY t.step_order ASC, t.created_at ASC"#,
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    Ok(Json(json!({
        "id": iid,
        "doc_type": doc_type,
        "doc_id": doc_id,
        "doc_no": doc_no,
        "title": title,
        "applicant_id": applicant_id,
        "applicant_name": applicant_name,
        "status": status,
        "current_step": current_step,
        "total_steps": total_steps,
        "auto_passed": auto_passed,
        "submitted_at": submitted_at,
        "finished_at": finished_at,
        "tasks": tasks
    })))
}

pub async fn act_on_instance(
    State(state): State<AppState>,
    actor: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<WorkflowActionReq>,
) -> ApiResult<Json<Value>> {
    if req.action != "withdraw" {
        actor.require_perm("workflow:task:approve")?;
    }
    let mut tx = actor.pool(&state).begin().await?;
    let doc_type_opt: Option<(String,)> = sqlx::query_as("SELECT doc_type FROM workflow_instances WHERE id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let res = act_on_workflow_tx(
        &mut tx,
        &actor,
        id,
        req.action.trim(),
        req.comment.as_deref(),
    )
    .await?;
    tx.commit().await?;

    if res.status == "APPROVED" {
        let _ = state.redis.invalidate_alerts(actor.account_set).await;
        if let Some((ref dt,)) = doc_type_opt {
            if dt == "PERM_CHANGE_REQUEST" {
                if let Some(target_uid) = res.linked_entity_id {
                    let _ = state.redis.invalidate_user_permissions(actor.account_set, target_uid).await;
                }
            }
        }
    }

    Ok(Json(json!({
        "instance_id": res.instance_id,
        "status": res.status,
        "auto_passed": res.auto_passed,
        "linked_entity_id": res.linked_entity_id,
        "message": res.message
    })))
}
