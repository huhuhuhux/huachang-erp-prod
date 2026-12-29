-- 华畅医疗器械经营 GSP/ERP — Phase 13C: 销售订单、出库、5项复核、温湿度调控前后、在库养护6项核对与销售退回全字段补齐
-- 全部幂等 ADD COLUMN IF NOT EXISTS + 合理默认值/NULL，保证向后兼容。

-- 1. sales_orders (对齐金博 XSDD 96 字段)
ALTER TABLE sales_orders
    ADD COLUMN IF NOT EXISTS warehouse_id       UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS shipping_address   VARCHAR(300) NULL,
    ADD COLUMN IF NOT EXISTS contact_name       VARCHAR(60) NULL,
    ADD COLUMN IF NOT EXISTS contact_phone      VARCHAR(40) NULL,
    ADD COLUMN IF NOT EXISTS pay_method         VARCHAR(40) NOT NULL DEFAULT 'BANK',
    ADD COLUMN IF NOT EXISTS tax_type           VARCHAR(40) NOT NULL DEFAULT '增值税专用发票',
    ADD COLUMN IF NOT EXISTS currency           VARCHAR(10) NOT NULL DEFAULT 'CNY',
    ADD COLUMN IF NOT EXISTS exchange_rate      NUMERIC(10, 4) NOT NULL DEFAULT 1.0,
    ADD COLUMN IF NOT EXISTS pre_receive_amount NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS has_usage_req      BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS total_cases        NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_qty          NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS subtotal_excl_tax  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_tax          NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_discount     NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS approver_name      VARCHAR(60) NULL,
    ADD COLUMN IF NOT EXISTS period_code        VARCHAR(10) NULL;

-- 2. sales_order_items
ALTER TABLE sales_order_items
    ADD COLUMN IF NOT EXISTS warehouse_id        UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS case_qty            NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS discount_rate       NUMERIC(6, 2) NOT NULL DEFAULT 100.00,
    ADD COLUMN IF NOT EXISTS discount_amount     NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS tax_rate            NUMERIC(5, 2) NOT NULL DEFAULT 13.00,
    ADD COLUMN IF NOT EXISTS unit_price_excl_tax NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS amount_excl_tax     NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS tax_amount          NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS preferred_batch_no  VARCHAR(80) NULL;

-- 3. sales_outbounds (对齐金博 XSCK 120 字段 & QR-006/009)
ALTER TABLE sales_outbounds
    ADD COLUMN IF NOT EXISTS warehouse_id        UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS shipping_address    VARCHAR(300) NULL,
    ADD COLUMN IF NOT EXISTS contact_name        VARCHAR(60) NULL,
    ADD COLUMN IF NOT EXISTS contact_phone       VARCHAR(40) NULL,
    ADD COLUMN IF NOT EXISTS pay_method          VARCHAR(40) NOT NULL DEFAULT 'BANK',
    ADD COLUMN IF NOT EXISTS due_settle_date     DATE NULL,
    ADD COLUMN IF NOT EXISTS tax_type            VARCHAR(40) NOT NULL DEFAULT '增值税专用发票',
    ADD COLUMN IF NOT EXISTS currency            VARCHAR(10) NOT NULL DEFAULT 'CNY',
    ADD COLUMN IF NOT EXISTS exchange_rate       NUMERIC(10, 4) NOT NULL DEFAULT 1.0,
    ADD COLUMN IF NOT EXISTS cash_received       NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS invoice_no          VARCHAR(80) NULL,
    ADD COLUMN IF NOT EXISTS transport_mode      VARCHAR(60) NULL,
    ADD COLUMN IF NOT EXISTS temp_control_mode   VARCHAR(80) NULL,
    ADD COLUMN IF NOT EXISTS transport_equipment VARCHAR(100) NULL,
    ADD COLUMN IF NOT EXISTS temp_record         VARCHAR(120) NULL,
    ADD COLUMN IF NOT EXISTS has_usage_req       BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS total_cases         NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_qty           NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS subtotal_excl_tax   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_tax           NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_discount      NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_cost          NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS gross_profit        NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS reviewer_name       VARCHAR(60) NULL;

-- 4. sales_outbound_items
ALTER TABLE sales_outbound_items
    ADD COLUMN IF NOT EXISTS sterilization_batch  VARCHAR(80) NULL,
    ADD COLUMN IF NOT EXISTS sterilization_expiry DATE NULL,
    ADD COLUMN IF NOT EXISTS serial_no            VARCHAR(100) NULL,
    ADD COLUMN IF NOT EXISTS orig_reg_cert_no     VARCHAR(120) NULL,
    ADD COLUMN IF NOT EXISTS case_qty             NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS discount_rate        NUMERIC(6, 2) NOT NULL DEFAULT 100.00,
    ADD COLUMN IF NOT EXISTS discount_amount      NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS tax_rate             NUMERIC(5, 2) NOT NULL DEFAULT 13.00,
    ADD COLUMN IF NOT EXISTS unit_price_excl_tax  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS amount_excl_tax      NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS tax_amount           NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS cost_amount          NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS profit_amount        NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS pack_status          VARCHAR(60) NOT NULL DEFAULT '完好',
    ADD COLUMN IF NOT EXISTS quality_status       VARCHAR(60) NOT NULL DEFAULT '合格',
    ADD COLUMN IF NOT EXISTS remark               TEXT NULL;

-- 5. outbound_reviews (5 项 GSP 出库复核开关)
ALTER TABLE outbound_reviews
    ADD COLUMN IF NOT EXISTS check_qty_ok   BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS check_batch_ok BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS check_cert_ok  BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS check_pack_ok  BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS check_temp_ok  BOOLEAN NOT NULL DEFAULT TRUE;

-- 6. temp_humidity_logs (QR-013: 实际表名 temp_humidity_logs)
ALTER TABLE temp_humidity_logs
    ADD COLUMN IF NOT EXISTS outdoor_temp_c       NUMERIC(5, 2) NULL,
    ADD COLUMN IF NOT EXISTS outdoor_humidity_pct NUMERIC(5, 2) NULL,
    ADD COLUMN IF NOT EXISTS after_temp_c         NUMERIC(5, 2) NULL,
    ADD COLUMN IF NOT EXISTS after_humidity_pct   NUMERIC(5, 2) NULL,
    ADD COLUMN IF NOT EXISTS recheck_time         VARCHAR(40) NULL,
    ADD COLUMN IF NOT EXISTS device_code          VARCHAR(60) NULL;

-- 7. stock_inspections (QR-014)
ALTER TABLE stock_inspections
    ADD COLUMN IF NOT EXISTS storage_cond_ok BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS check_qty       NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS recheck_needed  BOOLEAN NOT NULL DEFAULT FALSE;

-- 8. sales_return_applies (XTSQ / QR-038)
ALTER TABLE sales_return_applies
    ADD COLUMN IF NOT EXISTS warehouse_id        UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS pay_method          VARCHAR(40) NULL,
    ADD COLUMN IF NOT EXISTS freight_amount      NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS transport_equipment VARCHAR(100) NULL,
    ADD COLUMN IF NOT EXISTS temp_record         VARCHAR(120) NULL;
