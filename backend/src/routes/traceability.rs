use axum::{
    extract::{Query, State},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct TraceQuery {
    pub q: String,
}

/// UDI / 批号 / 器械编码 全链路正反向追溯时间轴树
pub async fn trace(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(query): Query<TraceQuery>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["report:trace:view", "warehouse:inventory:view", "dashboard:view"])?;
    let kw = query.q.trim();
    if kw.is_empty() {
        return Err(ApiError::BadRequest("请输入批号、UDI 码或器械编码进行追溯".to_string()));
    }
    let pattern = format!("%{}%", kw);
    let pool = actor.pool(&state);

    // 1. 匹配批次
    let batches: Vec<(Uuid, Uuid, String, String, String, Option<String>, Option<String>, NaiveDate, Decimal, String, Option<String>)> =
        sqlx::query_as(
            r#"SELECT b.id, b.product_id, p.code, p.name, b.batch_no, b.udi_code, s.name, b.expiry_date, b.qty_on_hand, b.status, b.source_doc_no
               FROM inventory_batches b
               INNER JOIN products p ON p.id = b.product_id
               LEFT JOIN suppliers s ON s.id = b.supplier_id
               WHERE b.batch_no ILIKE $1 OR COALESCE(b.udi_code, '') ILIKE $1 OR p.code ILIKE $1 OR p.name ILIKE $1
               ORDER BY b.created_at DESC
               LIMIT 10"#,
        )
        .bind(&pattern)
        .fetch_all(pool)
        .await?;

    let mut nodes: Vec<Value> = Vec::new();
    let batch_ids: Vec<Uuid> = batches.iter().map(|b| b.0).collect();
    let batch_nos: Vec<String> = batches.iter().map(|b| b.4.clone()).collect();

    // 2. 采购查验验收来源
    if !batch_nos.is_empty() {
        let insp_rows: Vec<(String, NaiveDate, Option<String>, Decimal, Decimal, String)> = sqlx::query_as(
            r#"SELECT i.inspect_no, i.inspect_date, s.name, ii.qualified_qty, ii.unqualified_qty, i.inspector_name
               FROM incoming_inspection_items ii
               INNER JOIN incoming_inspections i ON i.id = ii.inspect_id
               LEFT JOIN suppliers s ON s.id = i.supplier_id
               WHERE ii.batch_no = ANY($1) ORDER BY i.inspect_date ASC"#,
        )
        .bind(&batch_nos).fetch_all(pool).await?;
        for (no, dt, sn, qq, uq, ins) in insp_rows {
            nodes.push(json!({
                "stage": "INBOUND_INSPECT", "stage_label": "进货查验验收 (QR-007)", "doc_no": no,
                "date": dt, "summary": format!("供方 {} | 合格 {} / 不合格 {} | 验收员 {}", sn.unwrap_or_default(), qq, uq, ins)
            }));
        }
    }

    // 3. 库存流水
    if !batch_ids.is_empty() {
        let ledger_rows: Vec<(String, String, Decimal, Decimal, Option<String>, DateTime<Utc>)> = sqlx::query_as(
            "SELECT biz_type, biz_doc_no, change_qty, after_qty, operator_name, created_at FROM inventory_ledger WHERE batch_id = ANY($1) ORDER BY created_at ASC",
        )
        .bind(&batch_ids).fetch_all(pool).await?;
        for (bt, doc_no, cq, aq, op, ca) in ledger_rows {
            nodes.push(json!({
                "stage": "LEDGER", "stage_label": format!("库存流水 · {}", bt), "doc_no": doc_no,
                "date": ca.format("%Y-%m-%d").to_string(),
                "summary": format!("变动 {} → 结存 {} | 经办 {}", cq, aq, op.unwrap_or_default())
            }));
        }
    }

    // 4. 销售出库 → 复核 → 随货同行单 → 运输签收
    if !batch_nos.is_empty() {
        let out_rows: Vec<(Uuid, String, NaiveDate, String, Decimal, String, Option<String>, Option<String>)> = sqlx::query_as(
            r#"SELECT o.id, o.outbound_no, o.outbound_date, c.name, i.qty, o.review_status, d.note_no, sh.status
               FROM sales_outbound_items i
               INNER JOIN sales_outbounds o ON o.id = i.outbound_id
               INNER JOIN customers c ON c.id = o.customer_id
               LEFT JOIN delivery_notes d ON d.outbound_id = o.id
               LEFT JOIN shipments sh ON sh.delivery_note_id = d.id
               WHERE i.batch_no = ANY($1) ORDER BY o.outbound_date ASC"#,
        )
        .bind(&batch_nos).fetch_all(pool).await?;
        for (_oid, ob_no, od, cname, qty, rst, dn_no, sh_st) in out_rows {
            nodes.push(json!({
                "stage": "SALES_OUTBOUND", "stage_label": "销售出库 / 复核 / 随货同行", "doc_no": ob_no,
                "date": od,
                "summary": format!("发往 {} | 数量 {} | 复核 {} | 同行单 {} | 运输 {}", cname, qty, rst, dn_no.unwrap_or("-".into()), sh_st.unwrap_or("-".into()))
            }));
        }

        // 5. 召回 / 不良事件 / 报废销毁
        let recalls: Vec<(String, String, String, DateTime<Utc>)> = sqlx::query_as(
            "SELECT recall_no, recall_level, reason, created_at FROM product_recalls WHERE batch_no = ANY($1)",
        ).bind(&batch_nos).fetch_all(pool).await?;
        for (no, lv, r, ca) in recalls {
            nodes.push(json!({ "stage": "RECALL", "stage_label": "召回事件 (QR-020)", "doc_no": no, "date": ca.format("%Y-%m-%d").to_string(), "summary": format!("级别 {} | {}", lv, r) }));
        }

        let disps: Vec<(String, Decimal, String, String, DateTime<Utc>)> = sqlx::query_as(
            "SELECT disposal_no, qty, reason, supervisor_name, created_at FROM product_disposals WHERE batch_no = ANY($1)",
        ).bind(&batch_nos).fetch_all(pool).await?;
        for (no, qty, r, sup, ca) in disps {
            nodes.push(json!({ "stage": "DISPOSAL", "stage_label": "报废销毁 (QR-039)", "doc_no": no, "date": ca.format("%Y-%m-%d").to_string(), "summary": format!("销毁数量 {} | 监销 {} | {}", qty, sup, r) }));
        }

        let holds: Vec<(String, String, String, DateTime<Utc>)> = sqlx::query_as(
            "SELECT hold_no, status, reason, created_at FROM quality_holds WHERE batch_no = ANY($1)",
        ).bind(&batch_nos).fetch_all(pool).await?;
        for (no, st, r, ca) in holds {
            nodes.push(json!({ "stage": "HOLD", "stage_label": "疑问/不合格控制 (QR-008)", "doc_no": no, "date": ca.format("%Y-%m-%d").to_string(), "summary": format!("状态 {} | {}", st, r) }));
        }
    }

    Ok(Json(json!({
        "query": kw,
        "matched_batches": batches.into_iter().map(|(id, pid, pc, pn, bno, udi, sname, ed, qty, st, src)| json!({
            "batch_id": id, "product_id": pid, "product_code": pc, "product_name": pn,
            "batch_no": bno, "udi_code": udi, "supplier_name": sname, "expiry_date": ed,
            "qty_on_hand": qty, "status": st, "source_doc_no": src
        })).collect::<Vec<_>>(),
        "timeline": nodes
    })))
}
