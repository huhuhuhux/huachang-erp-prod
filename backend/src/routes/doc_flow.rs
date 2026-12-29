use axum::{
    extract::{Query, State},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::error::ApiResult;
use crate::middleware::auth::AuthUser;
use crate::services::workflow::resolve_node_assignees;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct DocFlowQuery {
    pub doc_type: String,
    pub doc_id: Option<Uuid>,
    pub doc_no: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct ChainNode {
    pub step: i32,
    pub stage_name: String,
    pub doc_type: String,
    pub doc_id: Option<Uuid>,
    pub doc_no: Option<String>,
    pub status: String, // DONE | IN_PROGRESS | PENDING | REJECTED | NOT_STARTED | VOID
    pub status_label: String,
    pub biz_date: Option<String>,
    pub operator_name: Option<String>,
    pub note: Option<String>,
    pub is_current: bool,
}

#[derive(Debug, FromRow, Serialize)]
struct WfInstanceRow {
    id: Uuid,
    doc_type: String,
    doc_id: Uuid,
    doc_no: String,
    title: String,
    applicant_name: String,
    status: String,
    current_step: i32,
    created_at: DateTime<Utc>,
    finished_at: Option<DateTime<Utc>>,
}

#[derive(Debug, FromRow, Serialize)]
struct WfTaskRow {
    id: Uuid,
    step_order: i32,
    node_name: String,
    assignee_user_id: Uuid,
    assignee_name: Option<String>,
    status: String,
    comment: Option<String>,
    acted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, FromRow, Serialize)]
struct AuditLogRow {
    id: Uuid,
    action: String,
    resource: String,
    real_name: Option<String>,
    created_at: DateTime<Utc>,
    after_json: Option<Value>,
}

fn norm_doc_type(raw: &str) -> String {
    match raw.trim().to_uppercase().as_str() {
        "PO" => "PURCHASE_ORDER",
        "PR" => "PURCHASE_RECEIPT",
        "II" | "INSPECT" => "PURCHASE_INSPECTION",
        "PRET" => "PURCHASE_RETURN",
        "SO" => "SALES_ORDER",
        "OB" => "SALES_OUTBOUND",
        "REV" => "OUTBOUND_REVIEW",
        "DN" => "DELIVERY_NOTE",
        "SH" | "SHIP" => "SHIPMENT",
        "SRA" => "SALES_RETURN_APPLY",
        "LSQH" => "STORE_REQUISITION",
        "LSPH" => "STORE_ALLOCATION",
        "LSFH" => "STORE_DISPATCH",
        "LSSH" => "STORE_RECEIPT",
        "LSTH" => "STORE_RETURN",
        "SCZL" => "PRODUCTION_ORDER",
        "CWPZ" => "FIN_VOUCHER",
        other => other,
    }
    .to_string()
}

fn status_zh(st: &str) -> String {
    match st {
        "DRAFT" => "草稿待提交",
        "IN_APPROVAL" => "审批中",
        "APPROVED" => "已批准",
        "REJECTED" => "已驳回",
        "RETURNED" => "已退回修改",
        "VOID" | "VOIDED" => "已作废",
        "PENDING_INSPECT" => "待查验验收",
        "INSPECTED" => "已验收入库",
        "RECEIVED" => "已收货完成",
        "PARTIAL" => "部分完成",
        "PASS" => "复核通过",
        "FAIL" => "复核不通过",
        "PENDING" => "待处理",
        "ALLOCATED" => "已下推配货",
        "DISPATCHED" | "SHIPPED" => "已发货",
        "IN_TRANSIT" => "在途运输",
        "SIGNED" => "已签收",
        "POSTED" => "已过账生效",
        "REVIEWED" => "已审核待过账",
        "COMPLETED" | "DONE" => "已完成",
        "EXECUTED" => "已执行",
        "CLOSED" => "已结案",
        "OPEN" => "处理中",
        "LOCKED" => "已锁定",
        "RELEASED" => "已解锁放行",
        "DISPOSED" => "已销毁",
        "ACTIVE" => "生效中",
        "VOUCHERED" => "已转凭证",
        "SUBMITTED" => "已上报",
        "GENERATED" => "已生成",
        "BORROWED" => "借出中",
        "NOT_STARTED" => "尚未流转到此步",
        _ => st,
    }
    .to_string()
}

fn node_state(st: &str) -> &'static str {
    match st {
        "APPROVED" | "INSPECTED" | "RECEIVED" | "PASS" | "SIGNED" | "POSTED" | "COMPLETED"
        | "CLOSED" | "RELEASED" | "DISPOSED" | "ALLOCATED" | "DISPATCHED" | "SHIPPED"
        | "DONE" | "EXECUTED" | "VOUCHERED" | "SUBMITTED" | "ACTIVE" | "REVIEWED" => "DONE",
        "IN_APPROVAL" | "PENDING" | "PENDING_INSPECT" | "IN_TRANSIT" | "OPEN" | "PARTIAL"
        | "BORROWED" | "GENERATED" | "DRAFT" | "VERIFYING" => "IN_PROGRESS",
        "REJECTED" | "FAIL" | "VOID" | "VOIDED" | "RETURNED" | "LOCKED" => "REJECTED",
        "NOT_STARTED" => "NOT_STARTED",
        _ => "IN_PROGRESS",
    }
}

async fn trace_purchase_chain(
    pool: &PgPool,
    doc_type: &str,
    doc_id: Option<Uuid>,
    doc_no: Option<&str>,
) -> ApiResult<Vec<ChainNode>> {
    // 1. Resolve PO id / no
    let mut po_row: Option<(Uuid, String, String, NaiveDate, Option<String>)> = None;
    let mut pr_row: Option<(Uuid, String, String, NaiveDate, Option<String>)> = None;
    let mut ii_row: Option<(Uuid, String, String, NaiveDate, Option<String>)> = None;

    if doc_type == "PURCHASE_ORDER" {
        po_row = sqlx::query_as(
            "SELECT id, po_no, status, order_date, buyer_name FROM purchase_orders WHERE ($1::UUID IS NOT NULL AND id=$1) OR ($2::VARCHAR IS NOT NULL AND po_no=$2) LIMIT 1",
        ).bind(doc_id).bind(doc_no).fetch_optional(pool).await?;
    } else if doc_type == "PURCHASE_RECEIPT" {
        let r: Option<(Uuid, String, String, NaiveDate, Option<String>, Option<Uuid>)> = sqlx::query_as(
            "SELECT id, receipt_no, status, receipt_date, receiver_name, po_id FROM purchase_receipts WHERE ($1::UUID IS NOT NULL AND id=$1) OR ($2::VARCHAR IS NOT NULL AND receipt_no=$2) LIMIT 1",
        ).bind(doc_id).bind(doc_no).fetch_optional(pool).await?;
        if let Some((id, no, st, dt, op, poid)) = r {
            pr_row = Some((id, no, st, dt, op));
            if let Some(pid) = poid {
                po_row = sqlx::query_as("SELECT id, po_no, status, order_date, buyer_name FROM purchase_orders WHERE id=$1")
                    .bind(pid).fetch_optional(pool).await?;
            }
        }
    } else if doc_type == "PURCHASE_INSPECTION" {
        let r: Option<(Uuid, String, String, NaiveDate, Option<String>, Option<Uuid>, Option<String>)> = sqlx::query_as(
            "SELECT id, inspect_no, status, inspect_date, inspector_name, receipt_id, po_no FROM incoming_inspections WHERE ($1::UUID IS NOT NULL AND id=$1) OR ($2::VARCHAR IS NOT NULL AND inspect_no=$2) LIMIT 1",
        ).bind(doc_id).bind(doc_no).fetch_optional(pool).await?;
        if let Some((id, no, st, dt, op, rid, pno)) = r {
            ii_row = Some((id, no, st, dt, op));
            if let Some(r_id) = rid {
                let pr: Option<(Uuid, String, String, NaiveDate, Option<String>, Option<Uuid>)> = sqlx::query_as(
                    "SELECT id, receipt_no, status, receipt_date, receiver_name, po_id FROM purchase_receipts WHERE id=$1",
                ).bind(r_id).fetch_optional(pool).await?;
                if let Some((pid2, pno2, pst, pdt, pop, poid)) = pr {
                    pr_row = Some((pid2, pno2, pst, pdt, pop));
                    if let Some(p_id) = poid {
                        po_row = sqlx::query_as("SELECT id, po_no, status, order_date, buyer_name FROM purchase_orders WHERE id=$1")
                            .bind(p_id).fetch_optional(pool).await?;
                    }
                }
            } else if let Some(pn) = pno {
                po_row = sqlx::query_as("SELECT id, po_no, status, order_date, buyer_name FROM purchase_orders WHERE po_no=$1")
                    .bind(pn).fetch_optional(pool).await?;
            }
        }
    }

    if pr_row.is_none() {
        if let Some((pid, _, _, _, _)) = &po_row {
            pr_row = sqlx::query_as(
                "SELECT id, receipt_no, status, receipt_date, receiver_name FROM purchase_receipts WHERE po_id=$1 ORDER BY created_at DESC LIMIT 1",
            ).bind(pid).fetch_optional(pool).await?;
        }
    }
    if ii_row.is_none() {
        if let Some((rid, _, _, _, _)) = &pr_row {
            ii_row = sqlx::query_as(
                "SELECT id, inspect_no, status, inspect_date, inspector_name FROM incoming_inspections WHERE receipt_id=$1 ORDER BY created_at DESC LIMIT 1",
            ).bind(rid).fetch_optional(pool).await?;
        }
    }

    let mut nodes = Vec::new();
    // Step 1: PO
    if let Some((id, no, st, dt, op)) = po_row {
        let lbl = if st == "DRAFT" {
            "草稿 → 请先提交审批".to_string()
        } else if st == "IN_APPROVAL" {
            "审批中 → 待审批中心批准".to_string()
        } else if st == "APPROVED" && pr_row.is_none() {
            "已批准 → 可点击「收货登记」".to_string()
        } else {
            status_zh(&st)
        };
        nodes.push(ChainNode {
            step: 1, stage_name: "采购订单".into(), doc_type: "PURCHASE_ORDER".into(),
            doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(),
            status_label: lbl, biz_date: Some(dt.to_string()), operator_name: op,
            note: None, is_current: doc_type == "PURCHASE_ORDER",
        });
    }
    // Step 2: Receipt
    if let Some((id, no, st, dt, op)) = pr_row {
        let lbl = if st == "PENDING_INSPECT" { "待查验验收 → 请到「采购收货」点击验收".into() } else { status_zh(&st) };
        nodes.push(ChainNode {
            step: 2, stage_name: "采购收货".into(), doc_type: "PURCHASE_RECEIPT".into(),
            doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(),
            status_label: lbl, biz_date: Some(dt.to_string()), operator_name: op,
            note: None, is_current: doc_type == "PURCHASE_RECEIPT",
        });
    } else {
        nodes.push(ChainNode {
            step: 2, stage_name: "采购收货".into(), doc_type: "PURCHASE_RECEIPT".into(),
            doc_id: None, doc_no: None, status: "NOT_STARTED".into(),
            status_label: "未收货（采购单 APPROVED 后点击「收货登记」）".into(),
            biz_date: None, operator_name: None, note: None, is_current: false,
        });
    }
    // Step 3: Inspection & Inbound
    if let Some((id, no, st, dt, op)) = ii_row {
        nodes.push(ChainNode {
            step: 3, stage_name: "进货查验验收入库".into(), doc_type: "PURCHASE_INSPECTION".into(),
            doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(),
            status_label: status_zh(&st), biz_date: Some(dt.to_string()), operator_name: op,
            note: Some("合格批自动入合格品区，不合格批隔离至不合格品区".into()),
            is_current: doc_type == "PURCHASE_INSPECTION",
        });
    } else {
        nodes.push(ChainNode {
            step: 3, stage_name: "进货查验验收入库".into(), doc_type: "PURCHASE_INSPECTION".into(),
            doc_id: None, doc_no: None, status: "NOT_STARTED".into(),
            status_label: "尚未验收（收货单生成后在「采购收货」执行验收）".into(),
            biz_date: None, operator_name: None, note: None, is_current: false,
        });
    }
    Ok(nodes)
}

async fn trace_sales_chain(
    pool: &PgPool,
    doc_type: &str,
    doc_id: Option<Uuid>,
    doc_no: Option<&str>,
) -> ApiResult<Vec<ChainNode>> {
    let mut so_row: Option<(Uuid, String, String, NaiveDate, Option<String>)> = None;
    let mut ob_row: Option<(Uuid, String, String, NaiveDate, Option<String>)> = None;
    let mut rev_row: Option<(Uuid, String, String, NaiveDate, Option<String>)> = None;
    let mut dn_row: Option<(Uuid, String, String, NaiveDate, Option<String>)> = None;
    let mut sh_row: Option<(Uuid, String, String, Option<NaiveDate>, Option<String>)> = None;

    if doc_type == "SALES_ORDER" {
        so_row = sqlx::query_as(
            "SELECT id, so_no, status, order_date, sales_rep_name FROM sales_orders WHERE ($1::UUID IS NOT NULL AND id=$1) OR ($2::VARCHAR IS NOT NULL AND so_no=$2) LIMIT 1",
        ).bind(doc_id).bind(doc_no).fetch_optional(pool).await?;
    } else if doc_type == "SALES_OUTBOUND" {
        let r: Option<(Uuid, String, String, NaiveDate, Option<String>, Option<Uuid>)> = sqlx::query_as(
            "SELECT id, outbound_no, status, outbound_date, operator_name, so_id FROM sales_outbounds WHERE ($1::UUID IS NOT NULL AND id=$1) OR ($2::VARCHAR IS NOT NULL AND outbound_no=$2) LIMIT 1",
        ).bind(doc_id).bind(doc_no).fetch_optional(pool).await?;
        if let Some((id, no, st, dt, op, soid)) = r {
            ob_row = Some((id, no, st, dt, op));
            if let Some(sid) = soid {
                so_row = sqlx::query_as("SELECT id, so_no, status, order_date, sales_rep_name FROM sales_orders WHERE id=$1")
                    .bind(sid).fetch_optional(pool).await?;
            }
        }
    } else if doc_type == "DELIVERY_NOTE" {
        let r: Option<(Uuid, String, NaiveDate, Option<String>, Uuid)> = sqlx::query_as(
            "SELECT id, note_no, ship_date, maker_name, outbound_id FROM delivery_notes WHERE ($1::UUID IS NOT NULL AND id=$1) OR ($2::VARCHAR IS NOT NULL AND note_no=$2) LIMIT 1",
        ).bind(doc_id).bind(doc_no).fetch_optional(pool).await?;
        if let Some((dnid, no, dt, op, obid)) = r {
            dn_row = Some((dnid, no, "DONE".into(), dt, op));
            let ob: Option<(Uuid, String, String, NaiveDate, Option<String>, Option<Uuid>)> = sqlx::query_as(
                "SELECT id, outbound_no, status, outbound_date, operator_name, so_id FROM sales_outbounds WHERE id=$1",
            ).bind(obid).fetch_optional(pool).await?;
            if let Some((oid, ono, ost, odt, oop, soid)) = ob {
                ob_row = Some((oid, ono, ost, odt, oop));
                if let Some(sid) = soid {
                    so_row = sqlx::query_as("SELECT id, so_no, status, order_date, sales_rep_name FROM sales_orders WHERE id=$1")
                        .bind(sid).fetch_optional(pool).await?;
                }
            }
        }
    } else if doc_type == "SHIPMENT" {
        let r: Option<(Uuid, String, String, Option<NaiveDate>, Option<String>, Option<Uuid>)> = sqlx::query_as(
            "SELECT id, shipment_no, status, shipped_at::DATE, signer_name, delivery_note_id FROM shipments WHERE ($1::UUID IS NOT NULL AND id=$1) OR ($2::VARCHAR IS NOT NULL AND shipment_no=$2) LIMIT 1",
        ).bind(doc_id).bind(doc_no).fetch_optional(pool).await?;
        if let Some((shid, no, st, dt, op, dnid_opt)) = r {
            sh_row = Some((shid, no, st, dt, op));
            if let Some(dnid) = dnid_opt {
                let dn: Option<(Uuid, String, NaiveDate, Option<String>, Uuid)> = sqlx::query_as(
                    "SELECT id, note_no, ship_date, maker_name, outbound_id FROM delivery_notes WHERE id=$1",
                ).bind(dnid).fetch_optional(pool).await?;
                if let Some((dnid2, dno, ddt, dop, obid)) = dn {
                    dn_row = Some((dnid2, dno, "DONE".into(), ddt, dop));
                    let ob: Option<(Uuid, String, String, NaiveDate, Option<String>, Option<Uuid>)> = sqlx::query_as(
                        "SELECT id, outbound_no, status, outbound_date, operator_name, so_id FROM sales_outbounds WHERE id=$1",
                    ).bind(obid).fetch_optional(pool).await?;
                    if let Some((oid, ono, ost, odt, oop, soid)) = ob {
                        ob_row = Some((oid, ono, ost, odt, oop));
                        if let Some(sid) = soid {
                            so_row = sqlx::query_as("SELECT id, so_no, status, order_date, sales_rep_name FROM sales_orders WHERE id=$1")
                                .bind(sid).fetch_optional(pool).await?;
                        }
                    }
                }
            }
        }
    } else if doc_type == "SALES_RETURN_APPLY" {
        let r: Option<(Uuid, String, String, NaiveDate, Option<String>, Uuid)> = sqlx::query_as(
            "SELECT id, return_no, status, apply_date, applicant_name, outbound_id FROM sales_return_applies WHERE ($1::UUID IS NOT NULL AND id=$1) OR ($2::VARCHAR IS NOT NULL AND return_no=$2) LIMIT 1",
        ).bind(doc_id).bind(doc_no).fetch_optional(pool).await?;
        if let Some((id, no, st, dt, op, obid)) = r {
            let ob: Option<(Uuid, String, String, NaiveDate, Option<String>, Option<Uuid>)> = sqlx::query_as(
                "SELECT id, outbound_no, status, outbound_date, operator_name, so_id FROM sales_outbounds WHERE id=$1",
            ).bind(obid).fetch_optional(pool).await?;
            if let Some((oid, ono, ost, odt, oop, soid)) = ob {
                ob_row = Some((oid, ono, ost, odt, oop));
                if let Some(sid) = soid {
                    so_row = sqlx::query_as("SELECT id, so_no, status, order_date, sales_rep_name FROM sales_orders WHERE id=$1")
                        .bind(sid).fetch_optional(pool).await?;
                }
            }
            let mut ret_nodes = Vec::new();
            let mut step_n = 1;
            if let Some((sid, sno, sst, sdt, sop)) = so_row {
                ret_nodes.push(ChainNode {
                    step: step_n, stage_name: "销售订单".into(), doc_type: "SALES_ORDER".into(),
                    doc_id: Some(sid), doc_no: Some(sno), status: node_state(&sst).into(),
                    status_label: status_zh(&sst), biz_date: Some(sdt.to_string()), operator_name: sop,
                    note: None, is_current: false,
                });
                step_n += 1;
            }
            ret_nodes.push(ChainNode {
                step: step_n, stage_name: "原销售出库单".into(), doc_type: "SALES_OUTBOUND".into(),
                doc_id: ob_row.as_ref().map(|x| x.0), doc_no: ob_row.as_ref().map(|x| x.1.clone()),
                status: ob_row.as_ref().map(|x| node_state(&x.2).to_string()).unwrap_or_else(|| "DONE".into()),
                status_label: ob_row.as_ref().map(|x| status_zh(&x.2)).unwrap_or_else(|| "已完成".into()),
                biz_date: ob_row.as_ref().map(|x| x.3.to_string()), operator_name: ob_row.and_then(|x| x.4),
                note: None, is_current: false,
            });
            step_n += 1;
            ret_nodes.push(ChainNode {
                step: step_n, stage_name: "销售退回申请".into(), doc_type: "SALES_RETURN_APPLY".into(),
                doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(),
                status_label: status_zh(&st), biz_date: Some(dt.to_string()), operator_name: op,
                note: None, is_current: true,
            });
            return Ok(ret_nodes);
        }
    }

    if ob_row.is_none() {
        if let Some((sid, _, _, _, _)) = &so_row {
            ob_row = sqlx::query_as(
                "SELECT id, outbound_no, status, outbound_date, operator_name FROM sales_outbounds WHERE so_id=$1 ORDER BY created_at DESC LIMIT 1",
            ).bind(sid).fetch_optional(pool).await?;
        }
    }
    if let Some((oid, _, _, _, _)) = &ob_row {
        rev_row = sqlx::query_as(
            "SELECT id, review_no, result, review_date, reviewer_name FROM outbound_reviews WHERE outbound_id=$1 ORDER BY created_at DESC LIMIT 1",
        ).bind(oid).fetch_optional(pool).await?;
        dn_row = sqlx::query_as(
            "SELECT id, note_no, 'DONE'::VARCHAR, ship_date, maker_name FROM delivery_notes WHERE outbound_id=$1 ORDER BY created_at DESC LIMIT 1",
        ).bind(oid).fetch_optional(pool).await?;
        if let Some((dnid, _, _, _, _)) = &dn_row {
            sh_row = sqlx::query_as(
                "SELECT id, shipment_no, status, shipped_at::DATE, signer_name FROM shipments WHERE delivery_note_id=$1 ORDER BY created_at DESC LIMIT 1",
            ).bind(dnid).fetch_optional(pool).await?;
        }
    }

    let mut nodes = Vec::new();
    if let Some((id, no, st, dt, op)) = so_row {
        nodes.push(ChainNode {
            step: 1, stage_name: "销售订单".into(), doc_type: "SALES_ORDER".into(),
            doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(),
            status_label: status_zh(&st), biz_date: Some(dt.to_string()), operator_name: op,
            note: None, is_current: doc_type == "SALES_ORDER",
        });
    }
    if let Some((id, no, st, dt, op)) = ob_row {
        nodes.push(ChainNode {
            step: 2, stage_name: "销售出库".into(), doc_type: "SALES_OUTBOUND".into(),
            doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(),
            status_label: status_zh(&st), biz_date: Some(dt.to_string()), operator_name: op,
            note: None, is_current: doc_type == "SALES_OUTBOUND",
        });
    } else {
        nodes.push(ChainNode {
            step: 2, stage_name: "销售出库".into(), doc_type: "SALES_OUTBOUND".into(),
            doc_id: None, doc_no: None, status: "NOT_STARTED".into(),
            status_label: "尚未出库（订单批准后可一键 FEFO 出库）".into(),
            biz_date: None, operator_name: None, note: None, is_current: false,
        });
    }
    if let Some((id, no, st, dt, op)) = rev_row {
        nodes.push(ChainNode {
            step: 3, stage_name: "出库 5 项复核".into(), doc_type: "OUTBOUND_REVIEW".into(),
            doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(),
            status_label: status_zh(&st), biz_date: Some(dt.to_string()), operator_name: op,
            note: None, is_current: doc_type == "OUTBOUND_REVIEW",
        });
    } else {
        nodes.push(ChainNode {
            step: 3, stage_name: "出库 5 项复核".into(), doc_type: "OUTBOUND_REVIEW".into(),
            doc_id: None, doc_no: None, status: "NOT_STARTED".into(),
            status_label: "尚未复核".into(), biz_date: None, operator_name: None, note: None, is_current: false,
        });
    }
    if let Some((id, no, st, dt, op)) = dn_row {
        nodes.push(ChainNode {
            step: 4, stage_name: "随货同行单".into(), doc_type: "DELIVERY_NOTE".into(),
            doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(),
            status_label: status_zh(&st), biz_date: Some(dt.to_string()), operator_name: op,
            note: None, is_current: doc_type == "DELIVERY_NOTE",
        });
    }
    if let Some((id, no, st, dt, op)) = sh_row {
        nodes.push(ChainNode {
            step: 5, stage_name: "物流运输签收".into(), doc_type: "SHIPMENT".into(),
            doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(),
            status_label: status_zh(&st), biz_date: dt.map(|d| d.to_string()), operator_name: op,
            note: None, is_current: doc_type == "SHIPMENT",
        });
    }
    Ok(nodes)
}

async fn trace_store_chain(
    pool: &PgPool,
    doc_type: &str,
    doc_id: Option<Uuid>,
) -> ApiResult<Vec<ChainNode>> {
    let mut req_row: Option<(Uuid, String, String, NaiveDate, String)> = None;
    let mut alloc_row: Option<(Uuid, String, String, NaiveDate, String)> = None;
    let mut disp_row: Option<(Uuid, String, String, NaiveDate, String)> = None;
    let mut rec_row: Option<(Uuid, String, NaiveDate, String)> = None;

    if let Some(id) = doc_id {
        if doc_type == "STORE_REQUISITION" {
            req_row = sqlx::query_as("SELECT id, req_no, status, req_date, applicant_name FROM store_requisitions WHERE id=$1")
                .bind(id).fetch_optional(pool).await?;
        } else if doc_type == "STORE_ALLOCATION" {
            let r: Option<(Uuid, String, String, NaiveDate, String, Option<Uuid>)> = sqlx::query_as("SELECT id, alloc_no, status, alloc_date, operator_name, req_id FROM store_allocations WHERE id=$1")
                .bind(id).fetch_optional(pool).await?;
            if let Some((aid, no, st, dt, op, rid)) = r {
                alloc_row = Some((aid, no, st, dt, op));
                if let Some(req_id) = rid {
                    req_row = sqlx::query_as("SELECT id, req_no, status, req_date, applicant_name FROM store_requisitions WHERE id=$1")
                        .bind(req_id).fetch_optional(pool).await?;
                }
            }
        } else if doc_type == "STORE_DISPATCH" {
            let r: Option<(Uuid, String, String, NaiveDate, String, Option<Uuid>)> = sqlx::query_as("SELECT id, dispatch_no, status, dispatch_date, dispatcher_name, alloc_id FROM store_dispatches WHERE id=$1")
                .bind(id).fetch_optional(pool).await?;
            if let Some((did, no, st, dt, op, aid)) = r {
                disp_row = Some((did, no, st, dt, op));
                if let Some(a_id) = aid {
                    alloc_row = sqlx::query_as("SELECT id, alloc_no, status, alloc_date, operator_name FROM store_allocations WHERE id=$1")
                        .bind(a_id).fetch_optional(pool).await?;
                }
            }
        } else if doc_type == "STORE_RECEIPT" {
            let r: Option<(Uuid, String, NaiveDate, String, Uuid)> = sqlx::query_as("SELECT id, receipt_no, receipt_date, receiver_name, dispatch_id FROM store_receipts WHERE id=$1")
                .bind(id).fetch_optional(pool).await?;
            if let Some((rcid, no, dt, op, did)) = r {
                rec_row = Some((rcid, no, dt, op));
                disp_row = sqlx::query_as("SELECT id, dispatch_no, status, dispatch_date, dispatcher_name FROM store_dispatches WHERE id=$1")
                    .bind(did).fetch_optional(pool).await?;
            }
        }
    }
    if alloc_row.is_none() {
        if let Some((rid, _, _, _, _)) = &req_row {
            alloc_row = sqlx::query_as("SELECT id, alloc_no, status, alloc_date, operator_name FROM store_allocations WHERE req_id=$1 ORDER BY created_at DESC LIMIT 1")
                .bind(rid).fetch_optional(pool).await?;
        }
    }
    if disp_row.is_none() {
        if let Some((aid, _, _, _, _)) = &alloc_row {
            disp_row = sqlx::query_as("SELECT id, dispatch_no, status, dispatch_date, dispatcher_name FROM store_dispatches WHERE alloc_id=$1 ORDER BY created_at DESC LIMIT 1")
                .bind(aid).fetch_optional(pool).await?;
        }
    }
    if rec_row.is_none() {
        if let Some((did, _, _, _, _)) = &disp_row {
            rec_row = sqlx::query_as("SELECT id, receipt_no, receipt_date, receiver_name FROM store_receipts WHERE dispatch_id=$1 ORDER BY created_at DESC LIMIT 1")
                .bind(did).fetch_optional(pool).await?;
        }
    }

    let mut nodes = Vec::new();
    if let Some((id, no, st, dt, op)) = req_row {
        nodes.push(ChainNode { step: 1, stage_name: "门店请货 (LSQH)".into(), doc_type: "STORE_REQUISITION".into(), doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(), status_label: status_zh(&st), biz_date: Some(dt.to_string()), operator_name: Some(op), note: None, is_current: doc_type == "STORE_REQUISITION" });
    }
    if let Some((id, no, st, dt, op)) = alloc_row {
        nodes.push(ChainNode { step: 2, stage_name: "总部配货 (LSPH)".into(), doc_type: "STORE_ALLOCATION".into(), doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(), status_label: status_zh(&st), biz_date: Some(dt.to_string()), operator_name: Some(op), note: None, is_current: doc_type == "STORE_ALLOCATION" });
    } else {
        nodes.push(ChainNode { step: 2, stage_name: "总部配货 (LSPH)".into(), doc_type: "STORE_ALLOCATION".into(), doc_id: None, doc_no: None, status: "NOT_STARTED".into(), status_label: "未下推配货".into(), biz_date: None, operator_name: None, note: None, is_current: false });
    }
    if let Some((id, no, st, dt, op)) = disp_row {
        nodes.push(ChainNode { step: 3, stage_name: "门店发货 (LSFH)".into(), doc_type: "STORE_DISPATCH".into(), doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(), status_label: status_zh(&st), biz_date: Some(dt.to_string()), operator_name: Some(op), note: None, is_current: doc_type == "STORE_DISPATCH" });
    } else {
        nodes.push(ChainNode { step: 3, stage_name: "门店发货 (LSFH)".into(), doc_type: "STORE_DISPATCH".into(), doc_id: None, doc_no: None, status: "NOT_STARTED".into(), status_label: "未发货".into(), biz_date: None, operator_name: None, note: None, is_current: false });
    }
    if let Some((id, no, dt, op)) = rec_row {
        nodes.push(ChainNode { step: 4, stage_name: "门店收货签收 (LSSH)".into(), doc_type: "STORE_RECEIPT".into(), doc_id: Some(id), doc_no: Some(no), status: "DONE".into(), status_label: "已签收入门店库存".into(), biz_date: Some(dt.to_string()), operator_name: Some(op), note: None, is_current: doc_type == "STORE_RECEIPT" });
    } else {
        nodes.push(ChainNode { step: 4, stage_name: "门店收货签收 (LSSH)".into(), doc_type: "STORE_RECEIPT".into(), doc_id: None, doc_no: None, status: "NOT_STARTED".into(), status_label: "未签收".into(), biz_date: None, operator_name: None, note: None, is_current: false });
    }
    Ok(nodes)
}

async fn trace_production_chain(pool: &PgPool, doc_id: Option<Uuid>) -> ApiResult<Vec<ChainNode>> {
    let mut nodes = Vec::new();
    let Some(oid) = doc_id else { return Ok(nodes); };
    if let Some((id, no, st, op)) = sqlx::query_as::<_, (Uuid, String, String, String)>(
        "SELECT id, order_no, status, creator_name FROM production_orders WHERE id=$1",
    ).bind(oid).fetch_optional(pool).await? {
        nodes.push(ChainNode { step: 1, stage_name: "生产制令 (SCZL)".into(), doc_type: "PRODUCTION_ORDER".into(), doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(), status_label: status_zh(&st), biz_date: None, operator_name: Some(op), note: None, is_current: true });
    }
    if let Some((id, no, op)) = sqlx::query_as::<_, (Uuid, String, String)>(
        "SELECT id, issue_no, operator_name FROM production_material_issues WHERE order_id=$1 ORDER BY created_at DESC LIMIT 1",
    ).bind(oid).fetch_optional(pool).await? {
        nodes.push(ChainNode { step: 2, stage_name: "生产领料 (SCLL)".into(), doc_type: "PRODUCTION_ISSUE".into(), doc_id: Some(id), doc_no: Some(no), status: "DONE".into(), status_label: "已领料扣库".into(), biz_date: None, operator_name: Some(op), note: None, is_current: false });
    } else {
        nodes.push(ChainNode { step: 2, stage_name: "生产领料 (SCLL)".into(), doc_type: "PRODUCTION_ISSUE".into(), doc_id: None, doc_no: None, status: "NOT_STARTED".into(), status_label: "尚未领料".into(), biz_date: None, operator_name: None, note: None, is_current: false });
    }
    if let Some((id, no, op)) = sqlx::query_as::<_, (Uuid, String, Option<String>)>(
        "SELECT id, receipt_no, inspector_name FROM production_receipts WHERE order_id=$1 ORDER BY created_at DESC LIMIT 1",
    ).bind(oid).fetch_optional(pool).await? {
        nodes.push(ChainNode { step: 3, stage_name: "完工入库 (SCRK)".into(), doc_type: "PRODUCTION_RECEIPT".into(), doc_id: Some(id), doc_no: Some(no), status: "DONE".into(), status_label: "已验收入库".into(), biz_date: None, operator_name: op, note: None, is_current: false });
    } else {
        nodes.push(ChainNode { step: 3, stage_name: "完工入库 (SCRK)".into(), doc_type: "PRODUCTION_RECEIPT".into(), doc_id: None, doc_no: None, status: "NOT_STARTED".into(), status_label: "尚未完工入库".into(), biz_date: None, operator_name: None, note: None, is_current: false });
    }
    Ok(nodes)
}

pub async fn get_doc_flow(
    State(state): State<AppState>,
    actor: AuthUser,
    Query(q): Query<DocFlowQuery>,
) -> ApiResult<Json<Value>> {
    actor.require_any_perm(&["dashboard:view", "workflow:task:view"])?;
    let pool = actor.pool(&state);
    let doc_type = norm_doc_type(&q.doc_type);

    // 1. Approval workflow definition & configured nodes
    let def: Option<(Uuid, String, bool, bool)> = sqlx::query_as(
        "SELECT id, doc_name, is_enabled, auto_pass_when_empty FROM workflow_definitions WHERE doc_type = $1",
    ).bind(&doc_type).fetch_optional(pool).await?;

    let mut configured_nodes = Vec::new();
    let (def_name, wf_enabled, auto_pass) = if let Some((did, dname, en, ap)) = def {
        let raw_nodes: Vec<(i32, String, String, Uuid)> = sqlx::query_as(
            "SELECT step_order, node_name, approver_type, approver_id FROM workflow_nodes WHERE definition_id=$1 ORDER BY step_order ASC",
        ).bind(did).fetch_all(pool).await?;
        let mut tx = pool.begin().await?;
        for (step, nname, atype, aid) in raw_nodes {
            let (assignees, label) = resolve_node_assignees(&mut tx, &atype, aid).await?;
            configured_nodes.push(json!({
                "step_order": step,
                "node_name": nname,
                "approver_label": label,
                "active_user_count": assignees.len(),
            }));
        }
        tx.commit().await?;
        (dname, en, ap)
    } else {
        (doc_type.clone(), false, true)
    };

    // 2. Latest workflow instance + tasks
    let instance: Option<WfInstanceRow> = sqlx::query_as(
        r#"SELECT id, doc_type, doc_id, doc_no, title, applicant_name, status, current_step, created_at, finished_at
           FROM workflow_instances
           WHERE ($1::UUID IS NOT NULL AND doc_id = $1)
              OR ($2::VARCHAR IS NOT NULL AND doc_no = $2 AND doc_type = $3)
           ORDER BY created_at DESC LIMIT 1"#,
    )
    .bind(q.doc_id).bind(q.doc_no.as_deref()).bind(&doc_type)
    .fetch_optional(pool).await?;

    let tasks: Vec<WfTaskRow> = if let Some(inst) = &instance {
        sqlx::query_as(
            r#"SELECT t.id, t.step_order, t.node_name, t.assignee_user_id, u.real_name AS assignee_name,
                      t.status, t.comment, t.acted_at
               FROM workflow_tasks t
               LEFT JOIN users u ON u.id = t.assignee_user_id
               WHERE t.instance_id = $1
               ORDER BY t.step_order ASC, t.created_at ASC"#,
        ).bind(inst.id).fetch_all(pool).await?
    } else {
        Vec::new()
    };

    // 3. Upstream / downstream business chain
    let chain = match doc_type.as_str() {
        "PURCHASE_ORDER" | "PURCHASE_RECEIPT" | "PURCHASE_INSPECTION" => {
            trace_purchase_chain(pool, &doc_type, q.doc_id, q.doc_no.as_deref()).await?
        }
        "SALES_ORDER" | "SALES_OUTBOUND" | "DELIVERY_NOTE" | "SHIPMENT" | "SALES_RETURN_APPLY" => {
            trace_sales_chain(pool, &doc_type, q.doc_id, q.doc_no.as_deref()).await?
        }
        "STORE_REQUISITION" | "STORE_ALLOCATION" | "STORE_DISPATCH" | "STORE_RECEIPT" => {
            trace_store_chain(pool, &doc_type, q.doc_id).await?
        }
        "PRODUCTION_ORDER" => {
            trace_production_chain(pool, q.doc_id).await?
        }
        "CONSIGNMENT_DOC" => {
            let mut v = Vec::new();
            if let Some(id) = q.doc_id {
                if let Some((no, dt_code, st, op, fref)) = sqlx::query_as::<_, (String, String, String, String, Option<String>)>(
                    "SELECT doc_no, doc_type, status, operator_name, finance_ref FROM consignment_docs WHERE id=$1",
                ).bind(id).fetch_optional(pool).await? {
                    v.push(ChainNode { step: 1, stage_name: format!("代销单据 ({})", dt_code), doc_type: "CONSIGNMENT_DOC".into(), doc_id: Some(id), doc_no: Some(no), status: node_state(&st).into(), status_label: status_zh(&st), biz_date: None, operator_name: Some(op), note: None, is_current: true });
                    if let Some(fr) = fref {
                        v.push(ChainNode { step: 2, stage_name: "自动生成往来收付款".into(), doc_type: "FINANCE_PAYMENT".into(), doc_id: None, doc_no: Some(fr), status: "DONE".into(), status_label: "已生成往来记录".into(), biz_date: None, operator_name: None, note: None, is_current: false });
                    }
                }
            }
            v
        }
        "FIN_VOUCHER" => {
            let mut v = Vec::new();
            if let Some(id) = q.doc_id {
                if let Some((no, st, mk, rv, ps)) = sqlx::query_as::<_, (String, String, Option<String>, Option<String>, Option<String>)>(
                    "SELECT voucher_no, status, maker_name, reviewer_name, poster_name FROM fin_vouchers WHERE id=$1",
                ).bind(id).fetch_optional(pool).await? {
                    v.push(ChainNode { step: 1, stage_name: "制单录入".into(), doc_type: "FIN_VOUCHER".into(), doc_id: Some(id), doc_no: Some(no.clone()), status: "DONE".into(), status_label: "已制单".into(), biz_date: None, operator_name: mk, note: None, is_current: st == "DRAFT" });
                    v.push(ChainNode { step: 2, stage_name: "审核".into(), doc_type: "FIN_VOUCHER".into(), doc_id: Some(id), doc_no: Some(no.clone()), status: if matches!(st.as_str(), "REVIEWED" | "POSTED") { "DONE" } else { "NOT_STARTED" }.into(), status_label: if matches!(st.as_str(), "REVIEWED" | "POSTED") { "已审核" } else { "待审核" }.into(), biz_date: None, operator_name: rv, note: None, is_current: st == "REVIEWED" });
                    v.push(ChainNode { step: 3, stage_name: "过账登账".into(), doc_type: "FIN_VOUCHER".into(), doc_id: Some(id), doc_no: Some(no), status: if st == "POSTED" { "DONE" } else { "NOT_STARTED" }.into(), status_label: if st == "POSTED" { "已过账入总账" } else { "待过账" }.into(), biz_date: None, operator_name: ps, note: None, is_current: st == "POSTED" });
                }
            }
            v
        }
        _ => Vec::new(),
    };

    // 4. Real audit logs for this document
    let id_str = q.doc_id.map(|u| u.to_string());
    let audits: Vec<AuditLogRow> = sqlx::query_as(
        r#"SELECT id, action, resource, real_name, created_at, after_json
           FROM audit_logs
           WHERE ($1::VARCHAR IS NOT NULL AND resource_id = $1)
              OR ($2::VARCHAR IS NOT NULL AND after_json::TEXT LIKE '%' || $2 || '%')
           ORDER BY created_at DESC LIMIT 15"#,
    )
    .bind(id_str.as_deref()).bind(q.doc_no.as_deref())
    .fetch_all(pool).await?;

    Ok(Json(json!({
        "doc_type": doc_type,
        "doc_name": def_name,
        "doc_id": q.doc_id,
        "doc_no": q.doc_no,
        "approval": {
            "is_enabled": wf_enabled,
            "auto_pass_when_empty": auto_pass,
            "configured_nodes": configured_nodes,
            "instance": instance,
            "tasks": tasks,
        },
        "chain": chain,
        "audit_logs": audits,
    })))
}
