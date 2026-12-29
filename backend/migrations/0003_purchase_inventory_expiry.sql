-- 华畅医疗器械经营 GSP/ERP — Sprint 3: 采购入库全闭环 + 批次/UDI 实时库存账本 + 温湿度养护 + 180 天效期预警

-- 1. 批次/序列号/UDI 实时库存表
CREATE TABLE IF NOT EXISTS inventory_batches (
    id                  UUID PRIMARY KEY,
    warehouse_id        UUID NOT NULL REFERENCES warehouses(id) ON DELETE RESTRICT,
    zone_id             UUID NOT NULL REFERENCES warehouse_zones(id) ON DELETE RESTRICT,
    product_id          UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    supplier_id         UUID NULL REFERENCES suppliers(id) ON DELETE SET NULL,
    batch_no            VARCHAR(80) NOT NULL,
    serial_no           VARCHAR(80) NOT NULL DEFAULT '',
    sterilization_batch VARCHAR(80) NULL,
    udi_code            VARCHAR(160) NULL,
    production_date     DATE NULL,
    expiry_date         DATE NOT NULL,
    unit_cost           NUMERIC(14, 4) NOT NULL DEFAULT 0,
    qty_on_hand         NUMERIC(14, 4) NOT NULL DEFAULT 0 CHECK (qty_on_hand >= 0),
    qty_reserved        NUMERIC(14, 4) NOT NULL DEFAULT 0 CHECK (qty_reserved >= 0),
    status              VARCHAR(20) NOT NULL DEFAULT 'NORMAL' CHECK (status IN ('NORMAL', 'LOCKED', 'EXPIRED', 'UNQUALIFIED')),
    lock_reason         TEXT NULL,
    locked_by           UUID NULL REFERENCES users(id) ON DELETE SET NULL,
    locked_at           TIMESTAMPTZ NULL,
    source_doc_type     VARCHAR(40) NULL,
    source_doc_id       UUID NULL,
    source_doc_no       VARCHAR(80) NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (warehouse_id, zone_id, product_id, batch_no, serial_no)
);

CREATE INDEX IF NOT EXISTS idx_inv_batches_product ON inventory_batches(product_id);
CREATE INDEX IF NOT EXISTS idx_inv_batches_expiry ON inventory_batches(expiry_date);
CREATE INDEX IF NOT EXISTS idx_inv_batches_status ON inventory_batches(status);

-- 2. 不可篡改库存流水账本
CREATE TABLE IF NOT EXISTS inventory_ledger (
    id            UUID PRIMARY KEY,
    batch_id      UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    warehouse_id  UUID NOT NULL REFERENCES warehouses(id) ON DELETE RESTRICT,
    zone_id       UUID NOT NULL REFERENCES warehouse_zones(id) ON DELETE RESTRICT,
    product_id    UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no      VARCHAR(80) NOT NULL,
    biz_type      VARCHAR(40) NOT NULL,
    biz_doc_no    VARCHAR(80) NOT NULL,
    biz_doc_id    UUID NULL,
    change_qty    NUMERIC(14, 4) NOT NULL,
    after_qty     NUMERIC(14, 4) NOT NULL,
    unit_cost     NUMERIC(14, 4) NOT NULL DEFAULT 0,
    remark        TEXT NULL,
    operator_id   UUID NULL REFERENCES users(id) ON DELETE SET NULL,
    operator_name VARCHAR(60) NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_inv_ledger_batch ON inventory_ledger(batch_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_inv_ledger_doc ON inventory_ledger(biz_doc_no);
CREATE INDEX IF NOT EXISTS idx_inv_ledger_product ON inventory_ledger(product_id, created_at DESC);

-- 3. 采购订单（QR-036）
CREATE TABLE IF NOT EXISTS purchase_orders (
    id                   UUID PRIMARY KEY,
    po_no                VARCHAR(60) NOT NULL UNIQUE,
    supplier_id          UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    order_date           DATE NOT NULL DEFAULT CURRENT_DATE,
    expected_date        DATE NULL,
    total_amount         NUMERIC(14, 2) NOT NULL DEFAULT 0,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'RECEIVED', 'RETURNED', 'REJECTED', 'VOID')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    buyer_id             UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    buyer_name           VARCHAR(60) NOT NULL,
    remark               TEXT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS purchase_order_items (
    id          UUID PRIMARY KEY,
    po_id       UUID NOT NULL REFERENCES purchase_orders(id) ON DELETE CASCADE,
    product_id  UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    qty         NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    received_qty NUMERIC(14, 4) NOT NULL DEFAULT 0,
    unit_price  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    line_amount NUMERIC(14, 2) NOT NULL DEFAULT 0,
    remark      TEXT NULL
);

-- 4. 采购收货单
CREATE TABLE IF NOT EXISTS purchase_receipts (
    id                 UUID PRIMARY KEY,
    receipt_no         VARCHAR(60) NOT NULL UNIQUE,
    po_id              UUID NULL REFERENCES purchase_orders(id) ON DELETE SET NULL,
    po_no              VARCHAR(60) NULL,
    supplier_id        UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    receipt_date       DATE NOT NULL DEFAULT CURRENT_DATE,
    delivery_note_no   VARCHAR(100) NULL,
    transport_mode     VARCHAR(60) NULL,
    ship_temp_c        NUMERIC(5, 1) NULL,
    arrival_temp_c     NUMERIC(5, 1) NULL,
    status             VARCHAR(20) NOT NULL DEFAULT 'PENDING_INSPECT' CHECK (status IN ('PENDING_INSPECT', 'INSPECTED', 'REJECTED')),
    receiver_id        UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    receiver_name      VARCHAR(60) NOT NULL,
    remark             TEXT NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS purchase_receipt_items (
    id             UUID PRIMARY KEY,
    receipt_id     UUID NOT NULL REFERENCES purchase_receipts(id) ON DELETE CASCADE,
    po_item_id     UUID NULL REFERENCES purchase_order_items(id) ON DELETE SET NULL,
    product_id     UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    arrived_qty    NUMERIC(14, 4) NOT NULL CHECK (arrived_qty >= 0),
    rejected_qty   NUMERIC(14, 4) NOT NULL DEFAULT 0 CHECK (rejected_qty >= 0),
    reject_reason  TEXT NULL,
    unit_price     NUMERIC(14, 4) NOT NULL DEFAULT 0,
    batch_no       VARCHAR(80) NULL,
    production_date DATE NULL,
    expiry_date    DATE NULL,
    udi_code       VARCHAR(160) NULL
);

-- 5. 进货查验 / 验收单（QR-007）
CREATE TABLE IF NOT EXISTS incoming_inspections (
    id             UUID PRIMARY KEY,
    inspect_no     VARCHAR(60) NOT NULL UNIQUE,
    receipt_id     UUID NOT NULL REFERENCES purchase_receipts(id) ON DELETE RESTRICT,
    receipt_no     VARCHAR(60) NOT NULL,
    po_no          VARCHAR(60) NULL,
    supplier_id    UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    inspect_date   DATE NOT NULL DEFAULT CURRENT_DATE,
    status         VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'POSTED')),
    overall_result VARCHAR(20) NOT NULL DEFAULT 'QUALIFIED' CHECK (overall_result IN ('QUALIFIED', 'PARTIAL', 'REJECTED')),
    inspector_id   UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    inspector_name VARCHAR(60) NOT NULL,
    posted_at      TIMESTAMPTZ NULL,
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS incoming_inspection_items (
    id                  UUID PRIMARY KEY,
    inspect_id          UUID NOT NULL REFERENCES incoming_inspections(id) ON DELETE CASCADE,
    receipt_item_id     UUID NULL REFERENCES purchase_receipt_items(id) ON DELETE SET NULL,
    product_id          UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no            VARCHAR(80) NOT NULL,
    serial_no           VARCHAR(80) NOT NULL DEFAULT '',
    sterilization_batch VARCHAR(80) NULL,
    udi_code            VARCHAR(160) NULL,
    production_date     DATE NULL,
    expiry_date         DATE NOT NULL,
    unit_cost           NUMERIC(14, 4) NOT NULL DEFAULT 0,
    arrived_qty         NUMERIC(14, 4) NOT NULL,
    qualified_qty       NUMERIC(14, 4) NOT NULL DEFAULT 0 CHECK (qualified_qty >= 0),
    unqualified_qty     NUMERIC(14, 4) NOT NULL DEFAULT 0 CHECK (unqualified_qty >= 0),
    returned_qty        NUMERIC(14, 4) NOT NULL DEFAULT 0 CHECK (returned_qty >= 0),
    appearance_ok       BOOLEAN NOT NULL DEFAULT TRUE,
    label_ok            BOOLEAN NOT NULL DEFAULT TRUE,
    manual_ok           BOOLEAN NOT NULL DEFAULT TRUE,
    cert_ok             BOOLEAN NOT NULL DEFAULT TRUE,
    conclusion          VARCHAR(20) NOT NULL DEFAULT 'QUALIFIED' CHECK (conclusion IN ('QUALIFIED', 'PARTIAL', 'REJECTED')),
    is_near_expiry      BOOLEAN NOT NULL DEFAULT FALSE,
    unqualified_reason  TEXT NULL,
    qualified_batch_id  UUID NULL REFERENCES inventory_batches(id) ON DELETE SET NULL,
    unqualified_batch_id UUID NULL REFERENCES inventory_batches(id) ON DELETE SET NULL
);

-- 6. 采购退货单（QR-046）
CREATE TABLE IF NOT EXISTS purchase_returns (
    id            UUID PRIMARY KEY,
    return_no     VARCHAR(60) NOT NULL UNIQUE,
    supplier_id   UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    inspect_id    UUID NULL REFERENCES incoming_inspections(id) ON DELETE SET NULL,
    return_date   DATE NOT NULL DEFAULT CURRENT_DATE,
    reason        TEXT NULL,
    status        VARCHAR(20) NOT NULL DEFAULT 'POSTED',
    total_amount  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    operator_id   UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    operator_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS purchase_return_items (
    id              UUID PRIMARY KEY,
    return_id       UUID NOT NULL REFERENCES purchase_returns(id) ON DELETE CASCADE,
    inspect_item_id UUID NULL REFERENCES incoming_inspection_items(id) ON DELETE SET NULL,
    batch_id        UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id      UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no        VARCHAR(80) NOT NULL,
    return_qty      NUMERIC(14, 4) NOT NULL CHECK (return_qty > 0),
    unit_cost       NUMERIC(14, 4) NOT NULL DEFAULT 0,
    line_amount     NUMERIC(14, 2) NOT NULL DEFAULT 0,
    reason          TEXT NULL
);

-- 7. 库存调拨单
CREATE TABLE IF NOT EXISTS stock_transfers (
    id                   UUID PRIMARY KEY,
    transfer_no          VARCHAR(60) NOT NULL UNIQUE,
    from_warehouse_id    UUID NOT NULL REFERENCES warehouses(id) ON DELETE RESTRICT,
    from_zone_id         UUID NOT NULL REFERENCES warehouse_zones(id) ON DELETE RESTRICT,
    to_warehouse_id      UUID NOT NULL REFERENCES warehouses(id) ON DELETE RESTRICT,
    to_zone_id           UUID NOT NULL REFERENCES warehouse_zones(id) ON DELETE RESTRICT,
    reason               TEXT NULL,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'POSTED', 'REJECTED')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    operator_id          UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    operator_name        VARCHAR(60) NOT NULL,
    posted_at            TIMESTAMPTZ NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS stock_transfer_items (
    id          UUID PRIMARY KEY,
    transfer_id UUID NOT NULL REFERENCES stock_transfers(id) ON DELETE CASCADE,
    batch_id    UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id  UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no    VARCHAR(80) NOT NULL,
    qty         NUMERIC(14, 4) NOT NULL CHECK (qty > 0)
);

-- 8. 其他出入库单
CREATE TABLE IF NOT EXISTS misc_stock_docs (
    id            UUID PRIMARY KEY,
    doc_no        VARCHAR(60) NOT NULL UNIQUE,
    doc_type      VARCHAR(20) NOT NULL CHECK (doc_type IN ('OTHER_IN', 'OTHER_OUT')),
    biz_reason    VARCHAR(100) NOT NULL,
    warehouse_id  UUID NOT NULL REFERENCES warehouses(id) ON DELETE RESTRICT,
    zone_id       UUID NOT NULL REFERENCES warehouse_zones(id) ON DELETE RESTRICT,
    operator_id   UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    operator_name VARCHAR(60) NOT NULL,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS misc_stock_doc_items (
    id              UUID PRIMARY KEY,
    doc_id          UUID NOT NULL REFERENCES misc_stock_docs(id) ON DELETE CASCADE,
    product_id      UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_id        UUID NULL REFERENCES inventory_batches(id) ON DELETE SET NULL,
    batch_no        VARCHAR(80) NOT NULL,
    expiry_date     DATE NOT NULL,
    qty             NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    unit_cost       NUMERIC(14, 4) NOT NULL DEFAULT 0
);

-- 9. 库存盘点单
CREATE TABLE IF NOT EXISTS stocktakes (
    id            UUID PRIMARY KEY,
    stocktake_no  VARCHAR(60) NOT NULL UNIQUE,
    warehouse_id  UUID NOT NULL REFERENCES warehouses(id) ON DELETE RESTRICT,
    status        VARCHAR(20) NOT NULL DEFAULT 'COUNTING' CHECK (status IN ('COUNTING', 'POSTED', 'VOID')),
    creator_id    UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    creator_name  VARCHAR(60) NOT NULL,
    posted_at     TIMESTAMPTZ NULL,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS stocktake_items (
    id           UUID PRIMARY KEY,
    stocktake_id UUID NOT NULL REFERENCES stocktakes(id) ON DELETE CASCADE,
    batch_id     UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    zone_id      UUID NOT NULL REFERENCES warehouse_zones(id) ON DELETE RESTRICT,
    product_id   UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no     VARCHAR(80) NOT NULL,
    book_qty     NUMERIC(14, 4) NOT NULL,
    counted_qty  NUMERIC(14, 4) NULL,
    diff_qty     NUMERIC(14, 4) NULL,
    remark       TEXT NULL
);

-- 10. 库房温湿度记录（QR-013）
CREATE TABLE IF NOT EXISTS temp_humidity_logs (
    id            UUID PRIMARY KEY,
    warehouse_id  UUID NOT NULL REFERENCES warehouses(id) ON DELETE RESTRICT,
    zone_id       UUID NULL REFERENCES warehouse_zones(id) ON DELETE SET NULL,
    log_date      DATE NOT NULL DEFAULT CURRENT_DATE,
    period        VARCHAR(20) NOT NULL DEFAULT 'AM' CHECK (period IN ('AM', 'PM', 'MANUAL', 'AUTO')),
    temp_c        NUMERIC(5, 1) NOT NULL,
    humidity_pct  NUMERIC(5, 1) NOT NULL,
    is_abnormal   BOOLEAN NOT NULL DEFAULT FALSE,
    abnormal_note TEXT NULL,
    action_taken  TEXT NULL,
    resolved      BOOLEAN NOT NULL DEFAULT FALSE,
    recorder_id   UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    recorder_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_temp_logs_date ON temp_humidity_logs(log_date DESC, is_abnormal);

-- 11. 在库检查与养护记录（QR-014）
CREATE TABLE IF NOT EXISTS stock_inspections (
    id              UUID PRIMARY KEY,
    inspect_no      VARCHAR(60) NOT NULL UNIQUE,
    batch_id        UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id      UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no        VARCHAR(80) NOT NULL,
    inspect_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    maintain_type   VARCHAR(20) NOT NULL DEFAULT 'GENERAL' CHECK (maintain_type IN ('GENERAL', 'KEY')),
    appearance_ok   BOOLEAN NOT NULL DEFAULT TRUE,
    packaging_ok    BOOLEAN NOT NULL DEFAULT TRUE,
    label_ok        BOOLEAN NOT NULL DEFAULT TRUE,
    expiry_ok       BOOLEAN NOT NULL DEFAULT TRUE,
    hygiene_ok      BOOLEAN NOT NULL DEFAULT TRUE,
    conclusion      VARCHAR(20) NOT NULL DEFAULT 'QUALIFIED' CHECK (conclusion IN ('QUALIFIED', 'ABNORMAL')),
    action_taken    TEXT NULL,
    batch_locked    BOOLEAN NOT NULL DEFAULT FALSE,
    inspector_id    UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    inspector_name  VARCHAR(60) NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
