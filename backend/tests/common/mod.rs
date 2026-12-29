use reqwest::Client;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

/// 如果提交后因已配置真实审批节点而返回 `IN_APPROVAL`，自动按当前 PENDING 任务的处理人逐级登录审批通过，
/// 兼容「空审批流免审直通」与「金博 15 套真实多节点审批流」两种账套状态。
pub async fn approve_if_pending(
    client: &Client,
    base: &str,
    pool: &PgPool,
    submit_res: Value,
) -> Value {
    let mut cur = submit_res;
    for _ in 0..8 {
        if cur["status"] != "IN_APPROVAL" {
            return cur;
        }
        let inst_id = if let Some(s) = cur["instance_id"].as_str().or_else(|| cur["workflow_instance_id"].as_str()) {
            Uuid::parse_str(s).expect("valid instance_id uuid")
        } else {
            let doc_id_str = cur["id"]
                .as_str()
                .unwrap_or_else(|| panic!("IN_APPROVAL response must contain instance_id or doc id, got: {}", cur));
            let doc_id = Uuid::parse_str(doc_id_str).expect("valid doc_id uuid");
            sqlx::query_scalar::<_, Uuid>(
                "SELECT id FROM workflow_instances WHERE doc_id = $1 ORDER BY created_at DESC LIMIT 1",
            )
            .bind(doc_id)
            .fetch_one(pool)
            .await
            .unwrap_or_else(|e| panic!("lookup workflow_instance by doc_id={} failed: {}", doc_id, e))
        };

        let next_user: Option<(String,)> = sqlx::query_as(
            r#"SELECT u.username
               FROM workflow_tasks t
               JOIN users u ON u.id = t.assignee_user_id
               WHERE t.instance_id = $1 AND t.status = 'PENDING'
               ORDER BY t.step_order ASC, t.created_at ASC
               LIMIT 1"#,
        )
        .bind(inst_id)
        .fetch_optional(pool)
        .await
        .expect("query pending workflow task");

        let Some((username,)) = next_user else {
            return cur;
        };
        let password = if username == "admin" { "admin123" } else { "123456" };
        let login: Value = client
            .post(format!("{}/api/auth/login", base))
            .json(&json!({ "username": username, "password": password, "account_set": "demo" }))
            .send()
            .await
            .expect("login approver")
            .json()
            .await
            .expect("login approver json");
        let tok = login["token"].as_str().expect("approver token");

        let resp = client
            .post(format!("{}/api/workflow/instances/{}/action", base, inst_id))
            .bearer_auth(tok)
            .json(&json!({ "action": "approve", "comment": "测试自动逐级审批通过" }))
            .send()
            .await
            .expect("approve action");
        assert!(
            resp.status().is_success(),
            "approver {} failed on {}: {:?}",
            username,
            inst_id,
            resp.text().await
        );
        cur = resp.json().await.expect("approve json");
    }
    cur
}
