use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Serialize;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExpiryStatus {
    Expired,
    NearExpiry,
    Normal,
}

impl ExpiryStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ExpiryStatus::Expired => "EXPIRED",
            ExpiryStatus::NearExpiry => "NEAR_EXPIRY",
            ExpiryStatus::Normal => "NORMAL",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ExpiryEvaluation {
    pub status: ExpiryStatus,
    pub days_remaining: i64,
    pub color: &'static str, // RED | YELLOW | GREEN
    pub label: String,
}

/// 纯领域函数：根据系统参数 near_days（默认 180 天）分类批次效期状态
pub fn classify_batch_expiry(today: NaiveDate, expiry_date: NaiveDate, near_days: i32) -> ExpiryEvaluation {
    let days = (expiry_date - today).num_days();
    if days < 0 {
        ExpiryEvaluation {
            status: ExpiryStatus::Expired,
            days_remaining: days,
            color: "RED",
            label: format!("已过期 {} 天", -days),
        }
    } else if days <= near_days as i64 {
        ExpiryEvaluation {
            status: ExpiryStatus::NearExpiry,
            days_remaining: days,
            color: "YELLOW",
            label: format!("近效期（剩 {} 天）", days),
        }
    } else {
        ExpiryEvaluation {
            status: ExpiryStatus::Normal,
            days_remaining: days,
            color: "GREEN",
            label: format!("正常（剩 {} 天）", days),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FefoCandidate {
    pub batch_id: Uuid,
    pub product_id: Uuid,
    pub batch_no: String,
    pub expiry_date: NaiveDate,
    pub qty_available: Decimal,
    pub status: String,
    pub is_sellable_zone: bool,
    pub expiry_eval: ExpiryEvaluation,
}

/// 纯领域 FEFO（先到期先出）排序：过滤零库存、非可售区、已锁定/不合格及已过期批次，按效期升序
pub fn sort_batches_fefo(today: NaiveDate, near_days: i32, candidates: Vec<FefoCandidate>) -> Vec<FefoCandidate> {
    let mut eligible: Vec<FefoCandidate> = candidates
        .into_iter()
        .filter(|c| {
            c.qty_available > Decimal::ZERO
                && c.is_sellable_zone
                && c.status == "NORMAL"
                && (c.expiry_date - today).num_days() >= 0
                && classify_batch_expiry(today, c.expiry_date, near_days).status != ExpiryStatus::Expired
        })
        .collect();

    eligible.sort_by(|a, b| a.expiry_date.cmp(&b.expiry_date).then_with(|| a.batch_no.cmp(&b.batch_no)));
    eligible
}

/// 校验出库批次：过期且开启硬锁时直接返回中文 422 拒单；近效期返回温和提醒字符串
pub fn validate_outbound_batch(
    today: NaiveDate,
    batch_no: &str,
    expiry_date: NaiveDate,
    near_days: i32,
    block_expired: bool,
    batch_status: &str,
) -> ApiResult<Option<String>> {
    if batch_status != "NORMAL" {
        return Err(ApiError::unprocessable(
            format!("批次「{}」当前状态为 [{}]，禁止出库！请先由质量部复核或解锁。", batch_no, batch_status),
            Some(serde_json::json!({ "batch_no": batch_no, "status": batch_status })),
        ));
    }

    let eval = classify_batch_expiry(today, expiry_date, near_days);
    match eval.status {
        ExpiryStatus::Expired if block_expired => Err(ApiError::unprocessable(
            format!(
                "过期硬拦截：批次「{}」已于 {} 过期（超期 {} 天），系统禁止出库！请移入不合格品区。",
                batch_no,
                expiry_date,
                -eval.days_remaining
            ),
            Some(serde_json::json!({
                "reason": "EXPIRED_BATCH_BLOCKED",
                "batch_no": batch_no,
                "expiry_date": expiry_date,
                "days_overdue": -eval.days_remaining
            })),
        )),
        ExpiryStatus::NearExpiry => Ok(Some(format!(
            "近效期提醒：批次「{}」将于 {} 到期（剩余 {} 天），请优先发运并告知客户。",
            batch_no, expiry_date, eval.days_remaining
        ))),
        _ => Ok(None),
    }
}
