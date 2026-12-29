use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde_json::Value;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;

pub async fn get_expiry_settings_tx(tx: &mut Transaction<'_, Postgres>) -> ApiResult<(i32, bool)> {
    let rows: Vec<(String, Value)> = sqlx::query_as(
        "SELECT key, value FROM system_settings WHERE key IN ('expiry_near_days', 'expiry_block_outbound')",
    )
    .fetch_all(&mut **tx)
    .await?;

    let mut near = 180i32;
    let mut block = true;
    for (k, v) in rows {
        if k == "expiry_near_days" {
            if let Some(n) = v.as_i64() {
                near = n as i32;
            }
        } else if k == "expiry_block_outbound" {
            if let Some(b) = v.as_bool() {
                block = b;
            }
        }
    }
    Ok((near, block))
}

pub async fn get_temp_humidity_settings_tx(
    tx: &mut Transaction<'_, Postgres>,
) -> ApiResult<(Decimal, Decimal, Decimal, Decimal)> {
    let rows: Vec<(String, Value)> = sqlx::query_as(
        "SELECT key, value FROM system_settings WHERE key IN ('temp_min_c', 'temp_max_c', 'humidity_min_pct', 'humidity_max_pct')",
    )
    .fetch_all(&mut **tx)
    .await?;

    let mut tmin = Decimal::from(10);
    let mut tmax = Decimal::from(30);
    let mut hmin = Decimal::from(20);
    let mut hmax = Decimal::from(80);
    for (k, v) in rows {
        let parsed = v
            .as_f64()
            .and_then(|f| Decimal::try_from(f).ok());
        if let Some(val) = parsed {
            match k.as_str() {
                "temp_min_c" => tmin = val,
                "temp_max_c" => tmax = val,
                "humidity_min_pct" => hmin = val,
                "humidity_max_pct" => hmax = val,
                _ => {}
            }
        }
    }
    Ok((tmin, tmax, hmin, hmax))
}

/// 获取默认合格仓合格品区 / 不合格仓不合格品区
pub async fn find_zone_by_type_tx(
    tx: &mut Transaction<'_, Postgres>,
    zone_type: &str,
) -> ApiResult<(Uuid, Uuid)> {
    let row: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT warehouse_id, id FROM warehouse_zones WHERE zone_type = $1 AND is_active = TRUE ORDER BY sort_order ASC LIMIT 1",
    )
    .bind(zone_type)
    .fetch_optional(&mut **tx)
    .await?;
    row.ok_or_else(|| {
        ApiError::Internal(format!("系统未找到类型为 [{}] 的启用库区，请检查仓库分区配置", zone_type))
    })
}

/// 原子入库（存在则累加 qty_on_hand，不存在则新建批次）并写入不可篡改 inventory_ledger
#[allow(clippy::too_many_arguments)]
pub async fn stock_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor: &AuthUser,
    warehouse_id: Uuid,
    zone_id: Uuid,
    product_id: Uuid,
    supplier_id: Option<Uuid>,
    batch_no: &str,
    serial_no: &str,
    sterilization_batch: Option<&str>,
    udi_code: Option<&str>,
    production_date: Option<NaiveDate>,
    expiry_date: NaiveDate,
    unit_cost: Decimal,
    qty: Decimal,
    status: &str, // NORMAL | UNQUALIFIED | LOCKED
    lock_reason: Option<&str>,
    biz_type: &str,
    biz_doc_no: &str,
    biz_doc_id: Option<Uuid>,
    remark: Option<&str>,
) -> ApiResult<Uuid> {
    if qty <= Decimal::ZERO {
        return Err(ApiError::BadRequest("入库数量必须大于 0".to_string()));
    }

    let existing: Option<(Uuid, Decimal)> = sqlx::query_as(
        r#"SELECT id, qty_on_hand FROM inventory_batches
           WHERE warehouse_id=$1 AND zone_id=$2 AND product_id=$3 AND batch_no=$4 AND serial_no=$5
           FOR UPDATE"#,
    )
    .bind(warehouse_id)
    .bind(zone_id)
    .bind(product_id)
    .bind(batch_no)
    .bind(serial_no)
    .fetch_optional(&mut **tx)
    .await?;

    let (batch_id, after_qty) = match existing {
        Some((bid, old_qty)) => {
            let new_qty = old_qty + qty;
            sqlx::query(
                "UPDATE inventory_batches SET qty_on_hand=$1, updated_at=NOW() WHERE id=$2",
            )
            .bind(new_qty)
            .bind(bid)
            .execute(&mut **tx)
            .await?;
            (bid, new_qty)
        }
        None => {
            let bid = Uuid::new_v4();
            let locked_by = if status != "NORMAL" { Some(actor.user_id) } else { None };
            let locked_at = if status != "NORMAL" { Some(chrono::Utc::now()) } else { None };
            sqlx::query(
                r#"INSERT INTO inventory_batches
                    (id, warehouse_id, zone_id, product_id, supplier_id, batch_no, serial_no,
                     sterilization_batch, udi_code, production_date, expiry_date, unit_cost,
                     qty_on_hand, qty_reserved, status, lock_reason, locked_by, locked_at,
                     source_doc_type, source_doc_id, source_doc_no)
                   VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,0,$14,$15,$16,$17,$18,$19,$20)"#,
            )
            .bind(bid)
            .bind(warehouse_id)
            .bind(zone_id)
            .bind(product_id)
            .bind(supplier_id)
            .bind(batch_no)
            .bind(serial_no)
            .bind(sterilization_batch)
            .bind(udi_code)
            .bind(production_date)
            .bind(expiry_date)
            .bind(unit_cost)
            .bind(qty)
            .bind(status)
            .bind(lock_reason)
            .bind(locked_by)
            .bind(locked_at)
            .bind(biz_type)
            .bind(biz_doc_id)
            .bind(biz_doc_no)
            .execute(&mut **tx)
            .await?;
            (bid, qty)
        }
    };

    sqlx::query(
        r#"INSERT INTO inventory_ledger
            (id, batch_id, warehouse_id, zone_id, product_id, batch_no, biz_type, biz_doc_no,
             biz_doc_id, change_qty, after_qty, unit_cost, remark, operator_id, operator_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)"#,
    )
    .bind(Uuid::new_v4())
    .bind(batch_id)
    .bind(warehouse_id)
    .bind(zone_id)
    .bind(product_id)
    .bind(batch_no)
    .bind(biz_type)
    .bind(biz_doc_no)
    .bind(biz_doc_id)
    .bind(qty)
    .bind(after_qty)
    .bind(unit_cost)
    .bind(remark)
    .bind(actor.user_id)
    .bind(&actor.real_name)
    .execute(&mut **tx)
    .await?;

    Ok(batch_id)
}

/// 原子扣减批次库存（行锁防超卖）并写入不可篡改 inventory_ledger
#[allow(clippy::too_many_arguments)]
pub async fn stock_out_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor: &AuthUser,
    batch_id: Uuid,
    qty: Decimal,
    biz_type: &str,
    biz_doc_no: &str,
    biz_doc_id: Option<Uuid>,
    remark: Option<&str>,
) -> ApiResult<(Uuid, Uuid, Uuid, String, Decimal, Decimal)> {
    if qty <= Decimal::ZERO {
        return Err(ApiError::BadRequest("出库数量必须大于 0".to_string()));
    }

    let row: Option<(Uuid, Uuid, Uuid, String, Decimal, Decimal, Decimal)> = sqlx::query_as(
        r#"SELECT warehouse_id, zone_id, product_id, batch_no, qty_on_hand, qty_reserved, unit_cost
           FROM inventory_batches WHERE id = $1 FOR UPDATE"#,
    )
    .bind(batch_id)
    .fetch_optional(&mut **tx)
    .await?;

    let (warehouse_id, zone_id, product_id, batch_no, on_hand, reserved, unit_cost) =
        row.ok_or_else(|| ApiError::NotFound("库存批次不存在".to_string()))?;

    let available = on_hand - reserved;
    if qty > available {
        return Err(ApiError::unprocessable(
            format!(
                "库存不足：批次「{}」当前可用库存 {}，尝试扣减 {}",
                batch_no, available, qty
            ),
            Some(serde_json::json!({ "batch_no": batch_no, "available": available, "requested": qty })),
        ));
    }

    let after_qty = on_hand - qty;
    sqlx::query("UPDATE inventory_batches SET qty_on_hand=$1, updated_at=NOW() WHERE id=$2")
        .bind(after_qty)
        .bind(batch_id)
        .execute(&mut **tx)
        .await?;

    sqlx::query(
        r#"INSERT INTO inventory_ledger
            (id, batch_id, warehouse_id, zone_id, product_id, batch_no, biz_type, biz_doc_no,
             biz_doc_id, change_qty, after_qty, unit_cost, remark, operator_id, operator_name)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)"#,
    )
    .bind(Uuid::new_v4())
    .bind(batch_id)
    .bind(warehouse_id)
    .bind(zone_id)
    .bind(product_id)
    .bind(&batch_no)
    .bind(biz_type)
    .bind(biz_doc_no)
    .bind(biz_doc_id)
    .bind(-qty)
    .bind(after_qty)
    .bind(unit_cost)
    .bind(remark)
    .bind(actor.user_id)
    .bind(&actor.real_name)
    .execute(&mut **tx)
    .await?;

    Ok((warehouse_id, zone_id, product_id, batch_no, unit_cost, after_qty))
}

/// Phase 13B: 原子回填批次扩展属性（灭菌日期/效期、原注册证号、货位、税率、件数），保持 stock_in_tx 签名 100% 兼容
#[allow(clippy::too_many_arguments)]
pub async fn set_batch_extra_attrs_tx(
    tx: &mut Transaction<'_, Postgres>,
    batch_id: Uuid,
    sterilization_date: Option<NaiveDate>,
    sterilization_expiry: Option<NaiveDate>,
    orig_reg_cert_no: Option<&str>,
    bin_id: Option<Uuid>,
    bin_code: Option<&str>,
    tax_rate: Option<Decimal>,
    case_qty: Option<Decimal>,
) -> ApiResult<()> {
    sqlx::query(
        r#"UPDATE inventory_batches
           SET sterilization_date   = COALESCE($1, sterilization_date),
               sterilization_expiry = COALESCE($2, sterilization_expiry),
               orig_reg_cert_no     = COALESCE($3, orig_reg_cert_no),
               bin_id               = COALESCE($4, bin_id),
               bin_code             = COALESCE($5, bin_code),
               tax_rate             = COALESCE($6, tax_rate),
               case_qty             = COALESCE($7, case_qty),
               updated_at           = NOW()
           WHERE id = $8"#,
    )
    .bind(sterilization_date)
    .bind(sterilization_expiry)
    .bind(orig_reg_cert_no)
    .bind(bin_id)
    .bind(bin_code)
    .bind(tax_rate)
    .bind(case_qty)
    .bind(batch_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
