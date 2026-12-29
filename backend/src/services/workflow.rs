use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use sqlx::{Postgres, Transaction};
use std::str::FromStr;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::audit::record_user_audit_tx;
use crate::middleware::auth::AuthUser;
use crate::services::inventory::stock_out_tx;

#[derive(Debug)]
pub struct SubmitResult {
    pub instance_id: Uuid,
    pub status: String, // "IN_APPROVAL" | "APPROVED"
    pub auto_passed: bool,
    pub linked_entity_id: Option<Uuid>,
    pub message: String,
}

/// 解析某审批节点当前可用的启用审批人 ID 列表
pub async fn resolve_node_assignees(
    tx: &mut Transaction<'_, Postgres>,
    approver_type: &str,
    approver_id: Uuid,
) -> ApiResult<(Vec<Uuid>, String)> {
    match approver_type {
        "POSITION" => {
            let pos_name: Option<(String,)> =
                sqlx::query_as("SELECT name FROM positions WHERE id = $1")
                    .bind(approver_id)
                    .fetch_optional(&mut **tx)
                    .await?;
            let label = pos_name
                .map(|p| format!("岗位「{}」", p.0))
                .unwrap_or_else(|| format!("岗位({})", approver_id));
            let users: Vec<Uuid> = sqlx::query_scalar(
                "SELECT id FROM users WHERE position_id = $1 AND is_active = TRUE ORDER BY employee_no",
            )
            .bind(approver_id)
            .fetch_all(&mut **tx)
            .await?;
            Ok((users, label))
        }
        "ROLE" => {
            let role_name: Option<(String,)> =
                sqlx::query_as("SELECT name FROM roles WHERE id = $1")
                    .bind(approver_id)
                    .fetch_optional(&mut **tx)
                    .await?;
            let label = role_name
                .map(|r| format!("角色「{}」", r.0))
                .unwrap_or_else(|| format!("角色({})", approver_id));
            let users: Vec<Uuid> = sqlx::query_scalar(
                r#"
                SELECT DISTINCT u.id
                FROM users u
                INNER JOIN user_roles ur ON ur.user_id = u.id
                WHERE ur.role_id = $1 AND u.is_active = TRUE
                ORDER BY u.id
                "#,
            )
            .bind(approver_id)
            .fetch_all(&mut **tx)
            .await?;
            Ok((users, label))
        }
        "USER" => {
            let u_row: Option<(Uuid, String, bool)> =
                sqlx::query_as("SELECT id, real_name, is_active FROM users WHERE id = $1")
                    .bind(approver_id)
                    .fetch_optional(&mut **tx)
                    .await?;
            match u_row {
                Some((id, name, true)) => Ok((vec![id], format!("员工「{}」", name))),
                Some((_, name, false)) => Ok((vec![], format!("员工「{}（已停用）」", name))),
                None => Ok((vec![], format!("指定用户({})", approver_id))),
            }
        }
        _ => Err(ApiError::BadRequest(format!("不支持的审批人类型: {}", approver_type))),
    }
}

/// 读取系统参数 workflow_empty_auto_pass（默认 true）
async fn get_empty_auto_pass_setting(tx: &mut Transaction<'_, Postgres>) -> ApiResult<bool> {
    let val: Option<(Value,)> =
        sqlx::query_as("SELECT value FROM system_settings WHERE key = 'workflow_empty_auto_pass'")
            .fetch_optional(&mut **tx)
            .await?;
    Ok(val.and_then(|(v,)| v.as_bool()).unwrap_or(true))
}

/// 统一提交审批（同事务）：
/// - 空流程且开启免审直通 -> 自动 APPROVED (auto_passed=true) 并立即执行领域回调！
/// - 节点找不到启用审批人 -> 立即返回清晰中文 422 提示，绝不静默卡死！
#[allow(clippy::too_many_arguments)]
pub async fn submit_workflow_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor: &AuthUser,
    doc_type: &str,
    doc_id: Uuid,
    doc_no: &str,
    title: &str,
) -> ApiResult<SubmitResult> {
    // 1. 查流程定义
    let def: Option<(Uuid, String, bool, bool)> = sqlx::query_as(
        "SELECT id, doc_name, is_enabled, auto_pass_when_empty FROM workflow_definitions WHERE doc_type = $1",
    )
    .bind(doc_type)
    .fetch_optional(&mut **tx)
    .await?;

    let (nodes, auto_pass_allowed, doc_name) = match def {
        Some((def_id, dname, is_enabled, auto_empty)) => {
            if !is_enabled {
                let global = get_empty_auto_pass_setting(tx).await?;
                (vec![], auto_empty && global, dname)
            } else {
                let rows: Vec<(i32, String, String, Uuid)> = sqlx::query_as(
                    r#"
                    SELECT step_order, node_name, approver_type, approver_id
                    FROM workflow_nodes
                    WHERE definition_id = $1
                    ORDER BY step_order ASC
                    "#,
                )
                .bind(def_id)
                .fetch_all(&mut **tx)
                .await?;
                let global = get_empty_auto_pass_setting(tx).await?;
                (rows, auto_empty && global, dname)
            }
        }
        None => {
            let global = get_empty_auto_pass_setting(tx).await?;
            (vec![], global, doc_type.to_string())
        }
    };

    // 获取申请人所属部门
    let applicant_dept_id: Option<Uuid> =
        sqlx::query_scalar("SELECT department_id FROM users WHERE id = $1")
            .bind(actor.user_id)
            .fetch_optional(&mut **tx)
            .await?
            .flatten();

    let instance_id = Uuid::new_v4();

    // 2. 空流程 -> 免审直通
    if nodes.is_empty() {
        if !auto_pass_allowed {
            return Err(ApiError::unprocessable(
                format!(
                    "单据类型「{}」尚未配置审批节点，且系统已关闭“空审批流免审直通”，请前往「审批流程配置」添加节点。",
                    doc_name
                ),
                Some(json!({ "doc_type": doc_type, "config_route": "/workflow/config" })),
            ));
        }

        sqlx::query(
            r#"
            INSERT INTO workflow_instances
                (id, doc_type, doc_id, doc_no, title, applicant_id, applicant_name, applicant_dept_id,
                 status, current_step, total_steps, auto_passed, submitted_at, finished_at)
            VALUES
                ($1, $2, $3, $4, $5, $6, $7, $8, 'APPROVED', 0, 0, TRUE, NOW(), NOW())
            "#,
        )
        .bind(instance_id)
        .bind(doc_type)
        .bind(doc_id)
        .bind(doc_no)
        .bind(title)
        .bind(actor.user_id)
        .bind(&actor.real_name)
        .bind(applicant_dept_id)
        .execute(&mut **tx)
        .await?;

        let linked_id = on_workflow_approved_tx(tx, actor, doc_type, doc_id, instance_id).await?;

        record_user_audit_tx(
            tx,
            actor,
            "WF_AUTO_PASS",
            "workflow",
            Some(instance_id.to_string()),
            None,
            Some(json!({
                "doc_type": doc_type,
                "doc_no": doc_no,
                "title": title,
                "auto_passed": true,
                "linked_entity_id": linked_id
            })),
        )
        .await?;

        return Ok(SubmitResult {
            instance_id,
            status: "APPROVED".to_string(),
            auto_passed: true,
            linked_entity_id: linked_id,
            message: format!("「{}」未配置审批节点，已自动免审直通生效", doc_name),
        });
    }

    // 3. 提交前预校验所有节点都存在启用审批人（杜绝审批到一半卡死）
    let mut first_step_assignees = Vec::new();
    let mut first_step_name = String::new();
    let first_order = nodes[0].0;

    for (step_order, node_name, approver_type, approver_id) in &nodes {
        let (assignees, label) =
            resolve_node_assignees(tx, approver_type, *approver_id).await?;
        if assignees.is_empty() {
            return Err(ApiError::unprocessable(
                format!(
                    "审批流配置异常：「{}」第 {} 步「{}」指定的{}当前没有任何启用状态员工，无法提交！请前往「审批流程配置」或「人员管理」补齐。",
                    doc_name, step_order, node_name, label
                ),
                Some(json!({
                    "doc_type": doc_type,
                    "step_order": step_order,
                    "node_name": node_name,
                    "approver_type": approver_type,
                    "approver_id": approver_id,
                    "config_route": "/workflow/config"
                })),
            ));
        }
        if *step_order == first_order {
            first_step_assignees = assignees;
            first_step_name = node_name.clone();
        }
    }

    let total_steps = nodes.len() as i32;
    sqlx::query(
        r#"
        INSERT INTO workflow_instances
            (id, doc_type, doc_id, doc_no, title, applicant_id, applicant_name, applicant_dept_id,
             status, current_step, total_steps, auto_passed, submitted_at)
        VALUES
            ($1, $2, $3, $4, $5, $6, $7, $8, 'IN_APPROVAL', $9, $10, FALSE, NOW())
        "#,
    )
    .bind(instance_id)
    .bind(doc_type)
    .bind(doc_id)
    .bind(doc_no)
    .bind(title)
    .bind(actor.user_id)
    .bind(&actor.real_name)
    .bind(applicant_dept_id)
    .bind(first_order)
    .bind(total_steps)
    .execute(&mut **tx)
    .await?;

    // 生成第一节点待办任务
    for uid in first_step_assignees {
        sqlx::query(
            r#"
            INSERT INTO workflow_tasks (id, instance_id, step_order, node_name, assignee_user_id, status)
            VALUES ($1, $2, $3, $4, $5, 'PENDING')
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(instance_id)
        .bind(first_order)
        .bind(&first_step_name)
        .bind(uid)
        .execute(&mut **tx)
        .await?;
    }

    record_user_audit_tx(
        tx,
        actor,
        "WF_SUBMIT",
        "workflow",
        Some(instance_id.to_string()),
        None,
        Some(json!({
            "doc_type": doc_type,
            "doc_no": doc_no,
            "title": title,
            "current_step": first_order,
            "total_steps": total_steps
        })),
    )
    .await?;

    Ok(SubmitResult {
        instance_id,
        status: "IN_APPROVAL".to_string(),
        auto_passed: false,
        linked_entity_id: None,
        message: format!("已提交审批，当前待第 {} 步「{}」处理", first_order, first_step_name),
    })
}

/// 审批动作：approve / return / reject / withdraw
pub async fn act_on_workflow_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor: &AuthUser,
    instance_id: Uuid,
    action: &str,
    comment: Option<&str>,
) -> ApiResult<SubmitResult> {
    let inst: Option<(String, Uuid, String, String, Uuid, String, i32, i32)> = sqlx::query_as(
        r#"
        SELECT doc_type, doc_id, doc_no, title, applicant_id, status, current_step, total_steps
        FROM workflow_instances
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(instance_id)
    .fetch_optional(&mut **tx)
    .await?;

    let (doc_type, doc_id, doc_no, title, applicant_id, status, current_step, _total_steps) =
        inst.ok_or_else(|| ApiError::NotFound("审批实例不存在".to_string()))?;

    if status != "IN_APPROVAL" {
        return Err(ApiError::Conflict(format!(
            "当前审批单状态为 [{}]，无法重复操作",
            status
        )));
    }

    if action == "withdraw" {
        if applicant_id != actor.user_id && !actor.permissions.iter().any(|p| p == "system:role:manage") {
            return Err(ApiError::Forbidden("仅发起人或系统管理员可撤回审批单".to_string()));
        }
        sqlx::query(
            "UPDATE workflow_tasks SET status = 'CANCELLED', acted_at = NOW(), comment = $1 WHERE instance_id = $2 AND status = 'PENDING'",
        )
        .bind(comment.unwrap_or("发起人撤回"))
        .bind(instance_id)
        .execute(&mut **tx)
        .await?;

        sqlx::query(
            "UPDATE workflow_instances SET status = 'DRAFT', finished_at = NOW(), updated_at = NOW() WHERE id = $1",
        )
        .bind(instance_id)
        .execute(&mut **tx)
        .await?;

        on_workflow_status_sync_tx(tx, &doc_type, doc_id, "DRAFT").await?;
        record_user_audit_tx(
            tx,
            actor,
            "WF_WITHDRAW",
            "workflow",
            Some(instance_id.to_string()),
            Some(json!({ "status": "IN_APPROVAL" })),
            Some(json!({ "status": "DRAFT", "comment": comment })),
        )
        .await?;

        return Ok(SubmitResult {
            instance_id,
            status: "DRAFT".to_string(),
            auto_passed: false,
            linked_entity_id: None,
            message: "已撤回审批单，恢复为草稿状态".to_string(),
        });
    }

    // 检查当前用户是否有本步骤的 PENDING 待办
    let my_task: Option<(Uuid,)> = sqlx::query_as(
        r#"
        SELECT id FROM workflow_tasks
        WHERE instance_id = $1 AND step_order = $2 AND assignee_user_id = $3 AND status = 'PENDING'
        "#,
    )
    .bind(instance_id)
    .bind(current_step)
    .bind(actor.user_id)
    .fetch_optional(&mut **tx)
    .await?;

    let is_super = actor.permissions.iter().any(|p| p == "system:role:manage");
    let task_id = match my_task {
        Some((tid,)) => tid,
        None if is_super => {
            // 管理员代审兜底：取本步骤任意一条待办
            let fallback: Option<(Uuid,)> = sqlx::query_as(
                "SELECT id FROM workflow_tasks WHERE instance_id = $1 AND step_order = $2 AND status = 'PENDING' LIMIT 1",
            )
            .bind(instance_id)
            .bind(current_step)
            .fetch_optional(&mut **tx)
            .await?;
            fallback
                .map(|(id,)| id)
                .ok_or_else(|| ApiError::Conflict("未找到待处理任务".to_string()))?
        }
        None => {
            return Err(ApiError::Forbidden("您不是当前审批节点的指定审批人".to_string()));
        }
    };

    match action {
        "approve" => {
            sqlx::query(
                "UPDATE workflow_tasks SET status = 'APPROVED', comment = $1, acted_at = NOW(), assignee_user_id = $2 WHERE id = $3",
            )
            .bind(comment)
            .bind(actor.user_id)
            .bind(task_id)
            .execute(&mut **tx)
            .await?;

            // 同步骤其他或签人标记 SKIPPED
            sqlx::query(
                "UPDATE workflow_tasks SET status = 'SKIPPED', acted_at = NOW() WHERE instance_id = $1 AND step_order = $2 AND status = 'PENDING'",
            )
            .bind(instance_id)
            .bind(current_step)
            .execute(&mut **tx)
            .await?;

            // 查找下一个节点
            let next_node: Option<(i32, String, String, Uuid)> = sqlx::query_as(
                r#"
                SELECT n.step_order, n.node_name, n.approver_type, n.approver_id
                FROM workflow_nodes n
                INNER JOIN workflow_definitions d ON d.id = n.definition_id
                WHERE d.doc_type = $1 AND n.step_order > $2
                ORDER BY n.step_order ASC
                LIMIT 1
                "#,
            )
            .bind(&doc_type)
            .bind(current_step)
            .fetch_optional(&mut **tx)
            .await?;

            if let Some((next_order, next_name, approver_type, approver_id)) = next_node {
                let (assignees, label) =
                    resolve_node_assignees(tx, &approver_type, approver_id).await?;
                if assignees.is_empty() {
                    return Err(ApiError::unprocessable(
                        format!(
                            "下一审批节点「{}」指定的{}当前无启用员工，请先在人员管理或流程配置中补齐！",
                            next_name, label
                        ),
                        None,
                    ));
                }

                for uid in assignees {
                    sqlx::query(
                        r#"
                        INSERT INTO workflow_tasks (id, instance_id, step_order, node_name, assignee_user_id, status)
                        VALUES ($1, $2, $3, $4, $5, 'PENDING')
                        "#,
                    )
                    .bind(Uuid::new_v4())
                    .bind(instance_id)
                    .bind(next_order)
                    .bind(&next_name)
                    .bind(uid)
                    .execute(&mut **tx)
                    .await?;
                }

                sqlx::query(
                    "UPDATE workflow_instances SET current_step = $1, updated_at = NOW() WHERE id = $2",
                )
                .bind(next_order)
                .bind(instance_id)
                .execute(&mut **tx)
                .await?;

                record_user_audit_tx(
                    tx,
                    actor,
                    "WF_APPROVE",
                    "workflow",
                    Some(instance_id.to_string()),
                    Some(json!({ "step": current_step, "status": "IN_APPROVAL" })),
                    Some(json!({ "step": next_order, "next_node": next_name, "comment": comment, "doc_no": doc_no })),
                )
                .await?;

                Ok(SubmitResult {
                    instance_id,
                    status: "IN_APPROVAL".to_string(),
                    auto_passed: false,
                    linked_entity_id: None,
                    message: format!("已同意，已流转至第 {} 步「{}」", next_order, next_name),
                })
            } else {
                // 最终批准 -> 执行领域回调（例如首营自动入主数据正式表）
                sqlx::query(
                    "UPDATE workflow_instances SET status = 'APPROVED', finished_at = NOW(), updated_at = NOW() WHERE id = $1",
                )
                .bind(instance_id)
                .execute(&mut **tx)
                .await?;

                let linked_id =
                    on_workflow_approved_tx(tx, actor, &doc_type, doc_id, instance_id).await?;

                record_user_audit_tx(
                    tx,
                    actor,
                    "WF_APPROVED_FINAL",
                    "workflow",
                    Some(instance_id.to_string()),
                    Some(json!({ "step": current_step, "status": "IN_APPROVAL" })),
                    Some(json!({
                        "status": "APPROVED",
                        "doc_type": doc_type,
                        "doc_no": doc_no,
                        "title": title,
                        "comment": comment,
                        "linked_entity_id": linked_id
                    })),
                )
                .await?;

                Ok(SubmitResult {
                    instance_id,
                    status: "APPROVED".to_string(),
                    auto_passed: false,
                    linked_entity_id: linked_id,
                    message: "最终审批通过！业务单据已生效并完成联动写入".to_string(),
                })
            }
        }
        "return" | "reject" => {
            let new_status = if action == "return" { "RETURNED" } else { "REJECTED" };
            let task_status = new_status;
            sqlx::query(
                "UPDATE workflow_tasks SET status = $1, comment = $2, acted_at = NOW(), assignee_user_id = $3 WHERE id = $4",
            )
            .bind(task_status)
            .bind(comment)
            .bind(actor.user_id)
            .bind(task_id)
            .execute(&mut **tx)
            .await?;

            sqlx::query(
                "UPDATE workflow_tasks SET status = 'CANCELLED', acted_at = NOW() WHERE instance_id = $1 AND status = 'PENDING'",
            )
            .bind(instance_id)
            .execute(&mut **tx)
            .await?;

            sqlx::query(
                "UPDATE workflow_instances SET status = $1, finished_at = NOW(), updated_at = NOW() WHERE id = $2",
            )
            .bind(new_status)
            .bind(instance_id)
            .execute(&mut **tx)
            .await?;

            on_workflow_status_sync_tx(tx, &doc_type, doc_id, new_status).await?;

            record_user_audit_tx(
                tx,
                actor,
                if action == "return" { "WF_RETURN" } else { "WF_REJECT" },
                "workflow",
                Some(instance_id.to_string()),
                Some(json!({ "status": "IN_APPROVAL" })),
                Some(json!({ "status": new_status, "comment": comment, "doc_no": doc_no })),
            )
            .await?;

            Ok(SubmitResult {
                instance_id,
                status: new_status.to_string(),
                auto_passed: false,
                linked_entity_id: None,
                message: if action == "return" {
                    "已驳回修改，发起人可调整后重新提交".to_string()
                } else {
                    "已拒绝该审批单".to_string()
                },
            })
        }
        _ => Err(ApiError::BadRequest(format!(
            "不支持的审批动作 [{}]，仅允许 approve / return / reject / withdraw",
            action
        ))),
    }
}

async fn on_workflow_status_sync_tx(
    tx: &mut Transaction<'_, Postgres>,
    doc_type: &str,
    doc_id: Uuid,
    new_status: &str,
) -> ApiResult<()> {
    match doc_type {
        "FIRST_PRODUCT" | "FIRST_SUPPLIER" | "FIRST_CUSTOMER" | "FIRST_CARRIER" => {
            sqlx::query(
                "UPDATE first_business_applications SET status = $1, updated_at = NOW() WHERE id = $2",
            )
            .bind(new_status)
            .bind(doc_id)
            .execute(&mut **tx)
            .await?;
        }
        "PURCHASE_ORDER" => {
            sqlx::query("UPDATE purchase_orders SET status = $1, updated_at = NOW() WHERE id = $2")
                .bind(new_status)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        "SALES_ORDER" => {
            sqlx::query("UPDATE sales_orders SET status = $1, updated_at = NOW() WHERE id = $2")
                .bind(new_status)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        "TRANSFER" => {
            sqlx::query("UPDATE stock_transfers SET status = $1 WHERE id = $2")
                .bind(new_status)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        "SALES_RETURN_APPLY" => {
            sqlx::query("UPDATE sales_return_applies SET status = $1, updated_at = NOW() WHERE id = $2")
                .bind(new_status)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        "DISPOSAL" => {
            sqlx::query("UPDATE product_disposals SET status = $1 WHERE id = $2")
                .bind(new_status)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        "QUALITY_HOLD" => {
            // 驳回/拒绝放行时保持批次锁定
            let st = if new_status == "DRAFT" || new_status == "RETURNED" { "LOCKED" } else { new_status };
            sqlx::query("UPDATE quality_holds SET status = $1, updated_at = NOW() WHERE id = $2")
                .bind(st)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        "QMS_DOC_CHANGE" => {
            sqlx::query("UPDATE qms_document_change_requests SET status = $1, updated_at = NOW() WHERE id = $2")
                .bind(new_status)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        "DOC_CHANGE_REQUEST" => {
            sqlx::query("UPDATE doc_change_requests SET status = $1, updated_at = NOW() WHERE id = $2")
                .bind(new_status)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        "PERM_CHANGE_REQUEST" => {
            sqlx::query("UPDATE permission_change_requests SET status = $1, updated_at = NOW() WHERE id = $2")
                .bind(new_status)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        "PURCHASE_PLAN" => {
            sqlx::query("UPDATE purchase_plans SET status = $1, updated_at = NOW() WHERE id = $2")
                .bind(new_status)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        "PURCHASE_CONTRACT" => {
            sqlx::query("UPDATE purchase_contracts SET status = $1, updated_at = NOW() WHERE id = $2")
                .bind(new_status)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        "PURCHASE_RETURN_APPLY" => {
            sqlx::query("UPDATE purchase_return_applies SET status = $1, updated_at = NOW() WHERE id = $2")
                .bind(new_status)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        "TRANSFER_APPLY" => {
            sqlx::query("UPDATE transfer_applies SET status = $1, updated_at = NOW() WHERE id = $2")
                .bind(new_status)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        "SALES_CONTRACT" => {
            sqlx::query("UPDATE sales_contracts SET status = $1, updated_at = NOW() WHERE id = $2")
                .bind(new_status)
                .bind(doc_id)
                .execute(&mut **tx)
                .await?;
        }
        _ => {}
    }
    Ok(())
}

/// 末级审批通过后的领域回调（同事务自动写入正式主数据表、扣减销毁库存、更新文件版本或授予角色！）
async fn on_workflow_approved_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor: &AuthUser,
    doc_type: &str,
    doc_id: Uuid,
    instance_id: Uuid,
) -> ApiResult<Option<Uuid>> {
    match doc_type {
        "PURCHASE_ORDER" => {
            sqlx::query("UPDATE purchase_orders SET status = 'APPROVED', workflow_instance_id = $1, updated_at = NOW() WHERE id = $2")
                .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;
            return Ok(Some(doc_id));
        }
        "SALES_ORDER" => {
            sqlx::query("UPDATE sales_orders SET status = 'APPROVED', workflow_instance_id = $1, updated_at = NOW() WHERE id = $2")
                .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;
            return Ok(Some(doc_id));
        }
        "TRANSFER" => {
            sqlx::query("UPDATE stock_transfers SET status = 'POSTED', workflow_instance_id = $1, posted_at = NOW() WHERE id = $2")
                .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;
            return Ok(Some(doc_id));
        }
        "SALES_RETURN_APPLY" => {
            sqlx::query("UPDATE sales_return_applies SET status = 'APPROVED', workflow_instance_id = $1, updated_at = NOW() WHERE id = $2")
                .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;
            return Ok(Some(doc_id));
        }
        "QUALITY_HOLD" => {
            let row: Option<(String, Uuid, String)> = sqlx::query_as(
                "SELECT hold_no, batch_id, batch_no FROM quality_holds WHERE id = $1 FOR UPDATE",
            )
            .bind(doc_id)
            .fetch_optional(&mut **tx)
            .await?;
            if let Some((hold_no, batch_id, batch_no)) = row {
                sqlx::query(
                    "UPDATE quality_holds SET status='RELEASED', disposition='RELEASE', workflow_instance_id=$1, comment=COALESCE(comment,'审批通过解锁放行'), updated_at=NOW() WHERE id=$2",
                )
                .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;
                sqlx::query(
                    "UPDATE inventory_batches SET status='NORMAL', lock_reason=NULL, locked_by=NULL, locked_at=NULL, updated_at=NOW() WHERE id=$1",
                )
                .bind(batch_id).execute(&mut **tx).await?;
                record_user_audit_tx(
                    tx, actor, "QUALITY_HOLD_RELEASE", "quality_hold", Some(doc_id.to_string()),
                    None, Some(json!({ "hold_no": hold_no, "batch_no": batch_no, "status": "RELEASED", "workflow_instance_id": instance_id })),
                ).await?;
                return Ok(Some(batch_id));
            }
            return Ok(None);
        }
        "DISPOSAL" => {
            let disp: Option<(String, Uuid, Decimal, String, String)> = sqlx::query_as(
                "SELECT disposal_no, batch_id, qty, reason, status FROM product_disposals WHERE id = $1 FOR UPDATE",
            )
            .bind(doc_id)
            .fetch_optional(&mut **tx)
            .await?;
            let (disp_no, batch_id, qty, reason, cur_st) =
                disp.ok_or_else(|| ApiError::NotFound("关联报废销毁单不存在".to_string()))?;
            if cur_st != "POSTED" {
                let (_, _, _, bno, _, _) = stock_out_tx(
                    tx, actor, batch_id, qty, "OUT_DISPOSAL", &disp_no, Some(doc_id), Some(&reason),
                ).await?;
                sqlx::query(
                    "UPDATE product_disposals SET status='POSTED', workflow_instance_id=$1, posted_at=NOW() WHERE id=$2",
                )
                .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;
                record_user_audit_tx(
                    tx, actor, "DISPOSAL_POST", "product_disposal", Some(doc_id.to_string()),
                    Some(json!({ "status": cur_st })),
                    Some(json!({ "disposal_no": disp_no, "batch_no": bno, "qty": qty, "status": "POSTED" })),
                ).await?;
            }
            return Ok(Some(doc_id));
        }
        "QMS_DOC_CHANGE" => {
            let req_row: Option<(Option<Uuid>, String, String, String, Option<String>, String)> = sqlx::query_as(
                "SELECT document_id, doc_no, doc_name, change_type, new_version, reason FROM qms_document_change_requests WHERE id = $1 FOR UPDATE",
            )
            .bind(doc_id)
            .fetch_optional(&mut **tx)
            .await?;
            if let Some((opt_doc_id, dno, dname, ctype, new_ver, reason)) = req_row {
                sqlx::query(
                    "UPDATE qms_document_change_requests SET status='APPROVED', workflow_instance_id=$1, updated_at=NOW() WHERE id=$2",
                )
                .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;

                match ctype.as_str() {
                    "CREATE" => {
                        let new_id = Uuid::new_v4();
                        sqlx::query(
                            "INSERT INTO qms_documents (id, doc_no, doc_name, category, version, is_external, status, issue_date, remark)
                             VALUES ($1,$2,$3,'SOP',$4,FALSE,'ACTIVE',CURRENT_DATE,$5)
                             ON CONFLICT (doc_no) DO UPDATE SET version=EXCLUDED.version, status='ACTIVE', doc_name=EXCLUDED.doc_name",
                        )
                        .bind(new_id).bind(&dno).bind(&dname).bind(new_ver.as_deref().unwrap_or("A/0")).bind(&reason)
                        .execute(&mut **tx).await?;
                    }
                    "REVISE" => {
                        if let Some(did) = opt_doc_id {
                            sqlx::query("UPDATE qms_documents SET version=$1, doc_name=$2, issue_date=CURRENT_DATE, remark=$3 WHERE id=$4")
                                .bind(new_ver.as_deref().unwrap_or("A/1")).bind(&dname).bind(&reason).bind(did)
                                .execute(&mut **tx).await?;
                        } else {
                            sqlx::query("UPDATE qms_documents SET version=$1, issue_date=CURRENT_DATE WHERE doc_no=$2")
                                .bind(new_ver.as_deref().unwrap_or("A/1")).bind(&dno)
                                .execute(&mut **tx).await?;
                        }
                    }
                    "OBSOLETE" | "DESTROY" => {
                        if let Some(did) = opt_doc_id {
                            sqlx::query("UPDATE qms_documents SET status='OBSOLETE', remark=$1 WHERE id=$2")
                                .bind(&reason).bind(did).execute(&mut **tx).await?;
                        } else {
                            sqlx::query("UPDATE qms_documents SET status='OBSOLETE' WHERE doc_no=$1")
                                .bind(&dno).execute(&mut **tx).await?;
                        }
                    }
                    _ => {}
                }
            }
            return Ok(Some(doc_id));
        }
        "DOC_CHANGE_REQUEST" => {
            sqlx::query(
                "UPDATE doc_change_requests SET status='APPROVED', workflow_instance_id=$1, updated_at=NOW() WHERE id=$2",
            )
            .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;
            return Ok(Some(doc_id));
        }
        "PURCHASE_PLAN" => {
            sqlx::query("UPDATE purchase_plans SET status='APPROVED', workflow_instance_id=$1, updated_at=NOW() WHERE id=$2")
                .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;
            return Ok(Some(doc_id));
        }
        "PURCHASE_CONTRACT" => {
            sqlx::query("UPDATE purchase_contracts SET status='ACTIVE', workflow_instance_id=$1, updated_at=NOW() WHERE id=$2")
                .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;
            return Ok(Some(doc_id));
        }
        "PURCHASE_RETURN_APPLY" => {
            sqlx::query("UPDATE purchase_return_applies SET status='APPROVED', workflow_instance_id=$1, updated_at=NOW() WHERE id=$2")
                .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;
            return Ok(Some(doc_id));
        }
        "TRANSFER_APPLY" => {
            sqlx::query("UPDATE transfer_applies SET status='APPROVED', workflow_instance_id=$1, updated_at=NOW() WHERE id=$2")
                .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;
            return Ok(Some(doc_id));
        }
        "SALES_CONTRACT" => {
            sqlx::query("UPDATE sales_contracts SET status='ACTIVE', workflow_instance_id=$1, updated_at=NOW() WHERE id=$2")
                .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;
            return Ok(Some(doc_id));
        }
        "PERM_CHANGE_REQUEST" => {
            let pr: Option<(String, Uuid, String, Value)> = sqlx::query_as(
                "SELECT request_no, target_user_id, target_user_name, requested_role_ids FROM permission_change_requests WHERE id = $1 FOR UPDATE",
            )
            .bind(doc_id)
            .fetch_optional(&mut **tx)
            .await?;
            if let Some((req_no, target_uid, target_uname, role_ids_val)) = pr {
                let role_ids: Vec<Uuid> = role_ids_val
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok()))
                            .collect()
                    })
                    .unwrap_or_default();
                sqlx::query("DELETE FROM user_roles WHERE user_id = $1")
                    .bind(target_uid).execute(&mut **tx).await?;
                for rid in &role_ids {
                    sqlx::query("INSERT INTO user_roles (user_id, role_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
                        .bind(target_uid).bind(rid).execute(&mut **tx).await?;
                }
                sqlx::query(
                    "UPDATE permission_change_requests SET status='EXECUTED', workflow_instance_id=$1, updated_at=NOW() WHERE id=$2",
                )
                .bind(instance_id).bind(doc_id).execute(&mut **tx).await?;
                record_user_audit_tx(
                    tx, actor, "PERM_CHANGE_EXECUTED", "user_roles", Some(target_uid.to_string()),
                    None, Some(json!({ "request_no": req_no, "target_user": target_uname, "new_role_ids": role_ids })),
                ).await?;
                return Ok(Some(target_uid));
            }
            return Ok(None);
        }
        "FIRST_PRODUCT" | "FIRST_SUPPLIER" | "FIRST_CUSTOMER" | "FIRST_CARRIER" => {}
        _ => return Ok(None),
    }

    let row: Option<(String, String, Value)> = sqlx::query_as(
        "SELECT app_type, app_no, payload_json FROM first_business_applications WHERE id = $1 FOR UPDATE",
    )
    .bind(doc_id)
    .fetch_optional(&mut **tx)
    .await?;

    let (app_type, app_no, payload) =
        row.ok_or_else(|| ApiError::NotFound("关联的首营申请单不存在".to_string()))?;

    let s = |k: &str| -> Option<String> {
        payload
            .get(k)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .map(|x| x.to_string())
    };
    let d = |k: &str| -> Option<NaiveDate> {
        s(k).and_then(|v| NaiveDate::parse_from_str(&v, "%Y-%m-%d").ok())
    };
    let b = |k: &str| -> bool { payload.get(k).and_then(|v| v.as_bool()).unwrap_or(false) };
    let dec = |k: &str| -> Option<Decimal> {
        payload.get(k).and_then(|v| match v {
            Value::Number(n) => Decimal::from_str(&n.to_string()).ok(),
            Value::String(st) => Decimal::from_str(st.trim()).ok(),
            _ => None,
        })
    };

    let entity_id = Uuid::new_v4();
    match app_type.as_str() {
        "PRODUCT" => {
            let code = s("code").unwrap_or_else(|| format!("CP-{}", &app_no[app_no.len().saturating_sub(6)..]));
            let name = s("name").ok_or_else(|| ApiError::BadRequest("首营产品缺少器械名称".to_string()))?;
            let mfg_id = s("manufacturer_id").and_then(|id| Uuid::parse_str(&id).ok());
            let near_days = payload.get("expiry_near_days").and_then(|v| v.as_i64()).unwrap_or(180) as i32;
            let warn_days = payload.get("reg_cert_warn_days").and_then(|v| v.as_i64()).unwrap_or(90) as i32;
            let shelf_life = payload.get("shelf_life_months").and_then(|v| v.as_i64()).map(|x| x as i32);

            sqlx::query(
                r#"
                INSERT INTO products
                    (id, code, name, generic_name, spec, model, unit, category_code, manufacturer_id,
                     registrant_name, reg_cert_no, reg_cert_expiry, reg_cert_warn_days, di_code,
                     storage_condition, is_cold_chain, is_key_maintenance, is_implantable,
                     shelf_life_months, expiry_near_days, purchase_price, sale_price, tax_code,
                     pinyin_code, barcode, pack_spec, pack_unit, pack_rate, pack_discount,
                     contract_manufacturer, mfg_license_no, mfg_license_expiry, manage_class,
                     device_type, quality_standard, business_scope, approval_doc_note,
                     inner_pack_material, intended_use, default_zone_name, default_bin_code,
                     reject_days, maintain_cycle_days, maintain_warn_days, transport_hours,
                     udi_rule_code, pack_level, next_pack_qty, next_pack_di,
                     disable_expiry_offset, default_tax_rate, retail_price,
                     first_business_status, remark, is_active)
                VALUES
                    ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,
                     $24,$25,$26,$27,$28,$29,$30,$31,$32,$33,$34,$35,$36,$37,$38,$39,$40,$41,$42,$43,$44,$45,
                     $46,$47,$48,$49,$50,$51,$52,'APPROVED',$53,TRUE)
                "#,
            )
            .bind(entity_id)
            .bind(&code)
            .bind(&name)
            .bind(s("generic_name"))
            .bind(s("spec"))
            .bind(s("model"))
            .bind(s("unit").unwrap_or_else(|| "盒".to_string()))
            .bind(s("category_code"))
            .bind(mfg_id)
            .bind(s("registrant_name"))
            .bind(s("reg_cert_no"))
            .bind(d("reg_cert_expiry"))
            .bind(warn_days)
            .bind(s("di_code"))
            .bind(s("storage_condition").unwrap_or_else(|| "NORMAL".to_string()))
            .bind(b("is_cold_chain"))
            .bind(b("is_key_maintenance"))
            .bind(b("is_implantable"))
            .bind(shelf_life)
            .bind(near_days)
            .bind(dec("purchase_price"))
            .bind(dec("sale_price"))
            .bind(s("tax_code"))
            .bind(s("pinyin_code"))
            .bind(s("barcode"))
            .bind(s("pack_spec"))
            .bind(s("pack_unit"))
            .bind(dec("pack_rate").unwrap_or(Decimal::ONE))
            .bind(dec("pack_discount").unwrap_or(Decimal::from(100)))
            .bind(s("contract_manufacturer"))
            .bind(s("mfg_license_no"))
            .bind(d("mfg_license_expiry"))
            .bind(s("manage_class").unwrap_or_else(|| "II".to_string()))
            .bind(s("device_type").unwrap_or_else(|| "普通器械".to_string()))
            .bind(s("quality_standard"))
            .bind(s("business_scope"))
            .bind(s("approval_doc_note"))
            .bind(s("inner_pack_material"))
            .bind(s("intended_use"))
            .bind(s("default_zone_name"))
            .bind(s("default_bin_code"))
            .bind(payload.get("reject_days").and_then(|v| v.as_i64()).unwrap_or(0) as i32)
            .bind(payload.get("maintain_cycle_days").and_then(|v| v.as_i64()).unwrap_or(90) as i32)
            .bind(payload.get("maintain_warn_days").and_then(|v| v.as_i64()).unwrap_or(15) as i32)
            .bind(dec("transport_hours"))
            .bind(s("udi_rule_code"))
            .bind(s("pack_level").unwrap_or_else(|| "BASE".to_string()))
            .bind(payload.get("next_pack_qty").and_then(|v| v.as_i64()).map(|x| x as i32))
            .bind(s("next_pack_di"))
            .bind(b("disable_expiry_offset"))
            .bind(dec("default_tax_rate").unwrap_or(Decimal::from(13)))
            .bind(dec("retail_price").unwrap_or(Decimal::ZERO))
            .bind(format!("由首营产品审批单 {} 自动生成", app_no))
            .execute(&mut **tx)
            .await?;

            record_user_audit_tx(
                tx,
                actor,
                "CREATE_FROM_FIRST_BUSINESS",
                "product",
                Some(entity_id.to_string()),
                None,
                Some(json!({ "app_no": app_no, "code": code, "name": name, "workflow_instance_id": instance_id })),
            )
            .await?;
        }
        "SUPPLIER" => {
            let code = s("code").unwrap_or_else(|| format!("GF-{}", &app_no[app_no.len().saturating_sub(6)..]));
            let name = s("name").ok_or_else(|| ApiError::BadRequest("首营企业缺少供应商名称".to_string()))?;

            sqlx::query(
                r#"
                INSERT INTO suppliers
                    (id, code, name, credit_code, address, contact_name, contact_phone,
                     bank_name, bank_account, biz_license_no, biz_license_expiry,
                     med_license_no, med_license_expiry, has_delivery_note_sample,
                     sales_rep_name, sales_rep_id_card, sales_rep_auth_expiry,
                     pinyin_code, category_name, company_type, legal_rep, qa_director, warehouse_address,
                     fax, postal_code, credit_code_expiry, gsp_cert_no, gsp_cert_expiry,
                     quality_agreement_expiry, has_seal_sample, has_bank_permit, bank_account_name,
                     proposed_products, sales_rep_phone, pay_method,
                     business_scope, first_business_status, remark, is_active)
                VALUES
                    ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,
                     $18,$19,$20,$21,$22,$23,$24,$25,$26,$27,$28,$29,$30,$31,$32,$33,$34,$35,
                     $36,'APPROVED',$37,TRUE)
                "#,
            )
            .bind(entity_id)
            .bind(&code)
            .bind(&name)
            .bind(s("credit_code"))
            .bind(s("address"))
            .bind(s("contact_name"))
            .bind(s("contact_phone"))
            .bind(s("bank_name"))
            .bind(s("bank_account"))
            .bind(s("biz_license_no"))
            .bind(d("biz_license_expiry"))
            .bind(s("med_license_no"))
            .bind(d("med_license_expiry"))
            .bind(b("has_delivery_note_sample"))
            .bind(s("sales_rep_name"))
            .bind(s("sales_rep_id_card"))
            .bind(d("sales_rep_auth_expiry"))
            .bind(s("pinyin_code"))
            .bind(s("category_name"))
            .bind(s("company_type").unwrap_or_else(|| "经营企业".to_string()))
            .bind(s("legal_rep"))
            .bind(s("qa_director"))
            .bind(s("warehouse_address"))
            .bind(s("fax"))
            .bind(s("postal_code"))
            .bind(d("credit_code_expiry"))
            .bind(s("gsp_cert_no"))
            .bind(d("gsp_cert_expiry"))
            .bind(d("quality_agreement_expiry"))
            .bind(b("has_seal_sample"))
            .bind(b("has_bank_permit"))
            .bind(s("bank_account_name"))
            .bind(s("proposed_products"))
            .bind(s("sales_rep_phone"))
            .bind(s("pay_method").unwrap_or_else(|| "BANK".to_string()))
            .bind(s("business_scope"))
            .bind(format!("由首营企业审批单 {} 自动生成", app_no))
            .execute(&mut **tx)
            .await?;

            record_user_audit_tx(
                tx,
                actor,
                "CREATE_FROM_FIRST_BUSINESS",
                "supplier",
                Some(entity_id.to_string()),
                None,
                Some(json!({ "app_no": app_no, "code": code, "name": name })),
            )
            .await?;
        }
        "CUSTOMER" => {
            let code = s("code").unwrap_or_else(|| format!("KH-{}", &app_no[app_no.len().saturating_sub(6)..]));
            let name = s("name").ok_or_else(|| ApiError::BadRequest("客户资质缺少客户名称".to_string()))?;
            let payment_days = payload.get("payment_days").and_then(|v| v.as_i64()).unwrap_or(30) as i32;

            sqlx::query(
                r#"
                INSERT INTO customers
                    (id, code, name, customer_type, credit_code, address, shipping_address, invoice_info,
                     contact_name, contact_phone, biz_license_no, biz_license_expiry,
                     med_license_no, med_license_expiry, usage_requirement, credit_limit, payment_days,
                     pinyin_code, category_name, legal_rep, qa_director, warehouse_address, fax, postal_code,
                     credit_code_expiry, gsp_cert_no, gsp_cert_expiry, medical_inst_license_no, medical_inst_license_expiry,
                     filing_no, buyer_name, buyer_phone, buyer_id_card, buyer_auth_expiry,
                     picker_name, picker_phone, picker_id_card, picker_auth_expiry, business_scope, region_name, pay_method,
                     first_business_status, remark, is_active)
                VALUES
                    ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,
                     $18,$19,$20,$21,$22,$23,$24,$25,$26,$27,$28,$29,$30,$31,$32,$33,$34,$35,$36,$37,$38,$39,$40,$41,
                     'APPROVED',$42,TRUE)
                "#,
            )
            .bind(entity_id)
            .bind(&code)
            .bind(&name)
            .bind(s("customer_type").unwrap_or_else(|| "HOSPITAL".to_string()))
            .bind(s("credit_code"))
            .bind(s("address"))
            .bind(s("shipping_address"))
            .bind(s("invoice_info"))
            .bind(s("contact_name"))
            .bind(s("contact_phone"))
            .bind(s("biz_license_no"))
            .bind(d("biz_license_expiry"))
            .bind(s("med_license_no"))
            .bind(d("med_license_expiry"))
            .bind(s("usage_requirement"))
            .bind(dec("credit_limit").unwrap_or(Decimal::ZERO))
            .bind(payment_days)
            .bind(s("pinyin_code"))
            .bind(s("category_name"))
            .bind(s("legal_rep"))
            .bind(s("qa_director"))
            .bind(s("warehouse_address"))
            .bind(s("fax"))
            .bind(s("postal_code"))
            .bind(d("credit_code_expiry"))
            .bind(s("gsp_cert_no"))
            .bind(d("gsp_cert_expiry"))
            .bind(s("medical_inst_license_no"))
            .bind(d("medical_inst_license_expiry"))
            .bind(s("filing_no"))
            .bind(s("buyer_name"))
            .bind(s("buyer_phone"))
            .bind(s("buyer_id_card"))
            .bind(d("buyer_auth_expiry"))
            .bind(s("picker_name"))
            .bind(s("picker_phone"))
            .bind(s("picker_id_card"))
            .bind(d("picker_auth_expiry"))
            .bind(s("business_scope"))
            .bind(s("region_name"))
            .bind(s("pay_method").unwrap_or_else(|| "BANK".to_string()))
            .bind(format!("由客户资质审批单 {} 自动生成", app_no))
            .execute(&mut **tx)
            .await?;

            record_user_audit_tx(
                tx,
                actor,
                "CREATE_FROM_FIRST_BUSINESS",
                "customer",
                Some(entity_id.to_string()),
                None,
                Some(json!({ "app_no": app_no, "code": code, "name": name })),
            )
            .await?;
        }
        "CARRIER" => {
            let code = s("code").unwrap_or_else(|| format!("CY-{}", &app_no[app_no.len().saturating_sub(6)..]));
            let name = s("name").ok_or_else(|| ApiError::BadRequest("承运商准入缺少名称".to_string()))?;

            sqlx::query(
                r#"
                INSERT INTO carriers
                    (id, code, name, contact_name, contact_phone, biz_license_no, biz_license_expiry,
                     transport_license_no, transport_license_expiry, transport_mode,
                     insurance_rate, deductible_amount, fax, email, reg_address, tax_rate, contract_info, auth_expiry,
                     first_business_status, remark, is_active)
                VALUES
                    ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,'APPROVED',$19,TRUE)
                "#,
            )
            .bind(entity_id)
            .bind(&code)
            .bind(&name)
            .bind(s("contact_name"))
            .bind(s("contact_phone"))
            .bind(s("biz_license_no"))
            .bind(d("biz_license_expiry"))
            .bind(s("transport_license_no"))
            .bind(d("transport_license_expiry"))
            .bind(s("transport_mode").unwrap_or_else(|| "NORMAL".to_string()))
            .bind(dec("insurance_rate").unwrap_or(Decimal::ZERO))
            .bind(dec("deductible_amount").unwrap_or(Decimal::ZERO))
            .bind(s("fax"))
            .bind(s("email"))
            .bind(s("reg_address"))
            .bind(dec("tax_rate").unwrap_or(Decimal::from(9)))
            .bind(s("contract_info"))
            .bind(d("auth_expiry"))
            .bind(format!("由承运商准入审批单 {} 自动生成", app_no))
            .execute(&mut **tx)
            .await?;

            record_user_audit_tx(
                tx,
                actor,
                "CREATE_FROM_FIRST_BUSINESS",
                "carrier",
                Some(entity_id.to_string()),
                None,
                Some(json!({ "app_no": app_no, "code": code, "name": name })),
            )
            .await?;
        }
        _ => return Err(ApiError::BadRequest(format!("未知首营类型: {}", app_type))),
    }

    sqlx::query(
        "UPDATE first_business_applications SET status = 'APPROVED', linked_entity_id = $1, workflow_instance_id = $2, updated_at = NOW() WHERE id = $3",
    )
    .bind(entity_id)
    .bind(instance_id)
    .bind(doc_id)
    .execute(&mut **tx)
    .await?;

    Ok(Some(entity_id))
}
