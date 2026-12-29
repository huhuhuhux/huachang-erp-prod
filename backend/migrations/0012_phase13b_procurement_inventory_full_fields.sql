-- 华畅医疗器械经营 GSP/ERP — Phase 13B: 采购订单、收货、进货查验入库、退货与批次库存全字段补齐
-- 全部采用幂等 ADD COLUMN IF NOT EXISTS + 合理默认值/NULL，保证向后兼容原有业务与测试。

-- 1. purchase_orders (对齐金博 JHDD_H)
ALTER TABLE purchase_orders
    ADD COLUMN IF NOT EXISTS warehouse_id      UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS delivery_address  VARCHAR(300) NULL,
    ADD COLUMN IF NOT EXISTS supplier_contact  VARCHAR(60) NULL,
    ADD COLUMN IF NOT EXISTS supplier_phone    VARCHAR(40) NULL,
    ADD COLUMN IF NOT EXISTS pay_method        VARCHAR(40) NOT NULL DEFAULT 'BANK',
    ADD COLUMN IF NOT EXISTS tax_type          VARCHAR(40) NOT NULL DEFAULT '增值税专用发票',
    ADD COLUMN IF NOT EXISTS currency          VARCHAR(10) NOT NULL DEFAULT 'CNY',
    ADD COLUMN IF NOT EXISTS exchange_rate     NUMERIC(10, 4) NOT NULL DEFAULT 1.0,
    ADD COLUMN IF NOT EXISTS prepay_amount     NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_cases       NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_qty         NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS subtotal_excl_tax NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_tax         NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_discount    NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS received_amount   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS linked_so_no      VARCHAR(60) NULL,
    ADD COLUMN IF NOT EXISTS approver_name     VARCHAR(60) NULL,
    ADD COLUMN IF NOT EXISTS period_code       VARCHAR(10) NULL;

-- 2. purchase_order_items (对齐金博 JHDD_B)
ALTER TABLE purchase_order_items
    ADD COLUMN IF NOT EXISTS warehouse_id        UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS case_qty            NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS pack_qty            NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS discount_rate       NUMERIC(6, 2) NOT NULL DEFAULT 100.00,
    ADD COLUMN IF NOT EXISTS discount_amount     NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS tax_rate            NUMERIC(5, 2) NOT NULL DEFAULT 13.00,
    ADD COLUMN IF NOT EXISTS unit_price_excl_tax NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS amount_excl_tax     NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS tax_amount          NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS expected_batch_no   VARCHAR(80) NULL,
    ADD COLUMN IF NOT EXISTS received_amount     NUMERIC(14, 2) NOT NULL DEFAULT 0;

-- 3. purchase_receipts & purchase_receipt_items
ALTER TABLE purchase_receipts
    ADD COLUMN IF NOT EXISTS warehouse_id        UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS supplier_contact    VARCHAR(60) NULL,
    ADD COLUMN IF NOT EXISTS shipper_name        VARCHAR(150) NULL,
    ADD COLUMN IF NOT EXISTS ship_origin         VARCHAR(150) NULL,
    ADD COLUMN IF NOT EXISTS carrier_name        VARCHAR(150) NULL,
    ADD COLUMN IF NOT EXISTS transport_equipment VARCHAR(100) NULL,
    ADD COLUMN IF NOT EXISTS temp_control_mode   VARCHAR(80) NULL,
    ADD COLUMN IF NOT EXISTS ship_depart_time    TIMESTAMPTZ NULL,
    ADD COLUMN IF NOT EXISTS arrive_time         TIMESTAMPTZ NULL,
    ADD COLUMN IF NOT EXISTS transit_temp_note   VARCHAR(200) NULL,
    ADD COLUMN IF NOT EXISTS transit_temp_ok     BOOLEAN NOT NULL DEFAULT TRUE;

ALTER TABLE purchase_receipt_items
    ADD COLUMN IF NOT EXISTS sterilization_batch  VARCHAR(80) NULL,
    ADD COLUMN IF NOT EXISTS sterilization_date   DATE NULL,
    ADD COLUMN IF NOT EXISTS sterilization_expiry DATE NULL,
    ADD COLUMN IF NOT EXISTS orig_reg_cert_no     VARCHAR(120) NULL,
    ADD COLUMN IF NOT EXISTS serial_no            VARCHAR(100) NULL,
    ADD COLUMN IF NOT EXISTS case_qty             NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS tax_rate             NUMERIC(5, 2) NOT NULL DEFAULT 13.00,
    ADD COLUMN IF NOT EXISTS remark               TEXT NULL;

-- 4. incoming_inspections & incoming_inspection_items (对齐金博 JHRK 128 字段 & QR-007)
ALTER TABLE incoming_inspections
    ADD COLUMN IF NOT EXISTS warehouse_id        UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS delivery_note_no    VARCHAR(80) NULL,
    ADD COLUMN IF NOT EXISTS supplier_contact    VARCHAR(60) NULL,
    ADD COLUMN IF NOT EXISTS pay_method          VARCHAR(40) NOT NULL DEFAULT 'BANK',
    ADD COLUMN IF NOT EXISTS due_settle_date     DATE NULL,
    ADD COLUMN IF NOT EXISTS tax_type            VARCHAR(40) NOT NULL DEFAULT '增值税专用发票',
    ADD COLUMN IF NOT EXISTS currency            VARCHAR(10) NOT NULL DEFAULT 'CNY',
    ADD COLUMN IF NOT EXISTS exchange_rate       NUMERIC(10, 4) NOT NULL DEFAULT 1.0,
    ADD COLUMN IF NOT EXISTS cash_paid           NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS invoice_no          VARCHAR(80) NULL,
    ADD COLUMN IF NOT EXISTS shipper_name        VARCHAR(150) NULL,
    ADD COLUMN IF NOT EXISTS ship_origin         VARCHAR(150) NULL,
    ADD COLUMN IF NOT EXISTS transport_equipment VARCHAR(100) NULL,
    ADD COLUMN IF NOT EXISTS temp_control_status VARCHAR(80) NULL,
    ADD COLUMN IF NOT EXISTS ship_temp_c         NUMERIC(5, 2) NULL,
    ADD COLUMN IF NOT EXISTS transit_temp_note   VARCHAR(200) NULL,
    ADD COLUMN IF NOT EXISTS total_cases         NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_qty           NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS subtotal_excl_tax   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_tax           NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_amount        NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS reviewer_name       VARCHAR(60) NULL;

ALTER TABLE incoming_inspection_items
    ADD COLUMN IF NOT EXISTS sterilization_date   DATE NULL,
    ADD COLUMN IF NOT EXISTS sterilization_expiry DATE NULL,
    ADD COLUMN IF NOT EXISTS orig_reg_cert_no     VARCHAR(120) NULL,
    ADD COLUMN IF NOT EXISTS bin_id               UUID NULL,
    ADD COLUMN IF NOT EXISTS bin_code             VARCHAR(40) NULL,
    ADD COLUMN IF NOT EXISTS case_qty             NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS sample_qty           NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS rejected_qty         NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS discount_rate        NUMERIC(6, 2) NOT NULL DEFAULT 100.00,
    ADD COLUMN IF NOT EXISTS tax_rate             NUMERIC(5, 2) NOT NULL DEFAULT 13.00,
    ADD COLUMN IF NOT EXISTS unit_price_excl_tax  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS amount_excl_tax      NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS tax_amount           NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS line_amount          NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS suggested_sale_price NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS delivery_note_ok     BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS disposition          VARCHAR(80) NULL,
    ADD COLUMN IF NOT EXISTS remark               TEXT NULL;

-- 5. inventory_batches (全链路批次属性)
ALTER TABLE inventory_batches
    ADD COLUMN IF NOT EXISTS sterilization_date   DATE NULL,
    ADD COLUMN IF NOT EXISTS sterilization_expiry DATE NULL,
    ADD COLUMN IF NOT EXISTS orig_reg_cert_no     VARCHAR(120) NULL,
    ADD COLUMN IF NOT EXISTS tax_rate             NUMERIC(5, 2) NOT NULL DEFAULT 13.00,
    ADD COLUMN IF NOT EXISTS case_qty             NUMERIC(14, 2) NOT NULL DEFAULT 0;

-- 6. purchase_returns & stocktake_items (对齐 JHTH / KCPD)
ALTER TABLE purchase_returns
    ADD COLUMN IF NOT EXISTS warehouse_id        UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS pay_method          VARCHAR(40) NULL,
    ADD COLUMN IF NOT EXISTS freight_amount      NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS refund_now          NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS reviewer_name       VARCHAR(60) NULL,
    ADD COLUMN IF NOT EXISTS transport_equipment VARCHAR(100) NULL,
    ADD COLUMN IF NOT EXISTS temp_record         VARCHAR(120) NULL;

ALTER TABLE stocktake_items
    ADD COLUMN IF NOT EXISTS unit_cost          NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS book_amount        NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS counted_amount     NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS diff_amount        NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS unqualified_qty    NUMERIC(14, 4) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS unqualified_reason TEXT NULL,
    ADD COLUMN IF NOT EXISTS disposal_action    TEXT NULL;
