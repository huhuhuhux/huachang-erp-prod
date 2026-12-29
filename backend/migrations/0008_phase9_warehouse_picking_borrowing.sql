-- 华畅医疗器械经营 GSP/ERP — Phase 9: 货位/精细拣货/装箱送货结算 + 调拨申请/调价/组装拆散 + 点仓漏盘 + 批号停用修改 + 借货管理全栈

-- =====================================================================
-- 1. 货位与精细拣货/复核异常/装箱/送货/结算
-- =====================================================================

CREATE TABLE IF NOT EXISTS warehouse_bins (
    id           UUID PRIMARY KEY,
    warehouse_id UUID NOT NULL REFERENCES warehouses(id) ON DELETE CASCADE,
    zone_id      UUID NOT NULL REFERENCES warehouse_zones(id) ON DELETE CASCADE,
    bin_code     VARCHAR(40) NOT NULL,
    bin_name     VARCHAR(80) NOT NULL,
    aisle        VARCHAR(20) NULL,
    shelf        VARCHAR(20) NULL,
    level_no     VARCHAR(20) NULL,
    max_capacity NUMERIC(14, 2) NOT NULL DEFAULT 9999.00,
    is_active    BOOLEAN NOT NULL DEFAULT TRUE,
    remark       TEXT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (warehouse_id, bin_code)
);

ALTER TABLE inventory_batches ADD COLUMN IF NOT EXISTS bin_id UUID NULL REFERENCES warehouse_bins(id) ON DELETE SET NULL;
ALTER TABLE inventory_batches ADD COLUMN IF NOT EXISTS bin_code VARCHAR(40) NULL;

CREATE TABLE IF NOT EXISTS picking_config (
    id                     UUID PRIMARY KEY,
    enforce_fefo_bin       BOOLEAN NOT NULL DEFAULT TRUE,
    max_wave_orders        INT NOT NULL DEFAULT 10,
    allow_over_review      BOOLEAN NOT NULL DEFAULT FALSE,
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO picking_config (id, enforce_fefo_bin, max_wave_orders, allow_over_review)
VALUES ('00000000-0000-4000-8200-000000000001', TRUE, 10, FALSE)
ON CONFLICT (id) DO NOTHING;

CREATE TABLE IF NOT EXISTS picking_unallowed_times (
    id          UUID PRIMARY KEY,
    rule_name   VARCHAR(100) NOT NULL,
    start_time  VARCHAR(10) NOT NULL,
    end_time    VARCHAR(10) NOT NULL,
    weekdays    VARCHAR(40) NOT NULL DEFAULT '1,2,3,4,5,6,7',
    reason      TEXT NULL,
    is_active   BOOLEAN NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS warehouse_worker_checkins (
    id            UUID PRIMARY KEY,
    worker_id     UUID NULL REFERENCES users(id) ON DELETE SET NULL,
    worker_name   VARCHAR(60) NOT NULL,
    checkin_date  DATE NOT NULL DEFAULT CURRENT_DATE,
    shift_type    VARCHAR(20) NOT NULL DEFAULT 'DAY' CHECK (shift_type IN ('DAY', 'NIGHT', 'OVERTIME')),
    clock_in_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    clock_out_at  TIMESTAMPTZ NULL,
    remark        TEXT NULL
);

CREATE TABLE IF NOT EXISTS picking_orders (
    id             UUID PRIMARY KEY,
    pick_no        VARCHAR(60) NOT NULL UNIQUE,
    sales_order_id UUID NULL REFERENCES sales_orders(id) ON DELETE SET NULL,
    outbound_id    UUID NULL REFERENCES sales_outbounds(id) ON DELETE SET NULL,
    customer_id    UUID NULL REFERENCES customers(id) ON DELETE SET NULL,
    priority       INT NOT NULL DEFAULT 0,
    picker_name    VARCHAR(60) NULL,
    reviewer_name  VARCHAR(60) NULL,
    status         VARCHAR(20) NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'PICKING', 'PICKED', 'REVIEWED', 'EXCEPTION', 'PACKED')),
    started_at     TIMESTAMPTZ NULL,
    finished_at    TIMESTAMPTZ NULL,
    reviewed_at    TIMESTAMPTZ NULL,
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS picking_order_items (
    id           UUID PRIMARY KEY,
    pick_id      UUID NOT NULL REFERENCES picking_orders(id) ON DELETE CASCADE,
    product_id   UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_id     UUID NULL REFERENCES inventory_batches(id) ON DELETE SET NULL,
    batch_no     VARCHAR(80) NOT NULL,
    bin_code     VARCHAR(40) NULL,
    plan_qty     NUMERIC(14, 4) NOT NULL CHECK (plan_qty > 0),
    picked_qty   NUMERIC(14, 4) NOT NULL DEFAULT 0,
    reviewed_qty NUMERIC(14, 4) NOT NULL DEFAULT 0,
    diff_qty     NUMERIC(14, 4) NOT NULL DEFAULT 0,
    remark       TEXT NULL
);

CREATE TABLE IF NOT EXISTS review_exceptions (
    id            UUID PRIMARY KEY,
    exc_no        VARCHAR(60) NOT NULL UNIQUE,
    pick_id       UUID NULL REFERENCES picking_orders(id) ON DELETE SET NULL,
    pick_no       VARCHAR(60) NULL,
    exc_type      VARCHAR(30) NOT NULL DEFAULT 'SHORTAGE' CHECK (exc_type IN ('SHORTAGE', 'OVERAGE', 'BATCH_MISMATCH', 'DAMAGED')),
    status        VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'RESOLVED')),
    handler_name  VARCHAR(60) NULL,
    resolution    TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    resolved_at   TIMESTAMPTZ NULL
);

CREATE TABLE IF NOT EXISTS review_exception_items (
    id            UUID PRIMARY KEY,
    exc_id        UUID NOT NULL REFERENCES review_exceptions(id) ON DELETE CASCADE,
    product_id    UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no      VARCHAR(80) NULL,
    expected_qty  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    actual_qty    NUMERIC(14, 4) NOT NULL DEFAULT 0,
    diff_qty      NUMERIC(14, 4) NOT NULL DEFAULT 0,
    action_note   TEXT NULL
);

CREATE TABLE IF NOT EXISTS shipping_packings (
    id          UUID PRIMARY KEY,
    pack_no     VARCHAR(60) NOT NULL UNIQUE,
    pick_id     UUID NULL REFERENCES picking_orders(id) ON DELETE SET NULL,
    outbound_id UUID NULL REFERENCES sales_outbounds(id) ON DELETE SET NULL,
    customer_id UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    box_count   INT NOT NULL DEFAULT 1,
    loose_count INT NOT NULL DEFAULT 0,
    packer_name VARCHAR(60) NOT NULL,
    pack_date   DATE NOT NULL DEFAULT CURRENT_DATE,
    status      VARCHAR(20) NOT NULL DEFAULT 'PACKED' CHECK (status IN ('PACKED', 'DISPATCHED')),
    remark      TEXT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS shipping_packing_items (
    id         UUID PRIMARY KEY,
    pack_id    UUID NOT NULL REFERENCES shipping_packings(id) ON DELETE CASCADE,
    box_no     VARCHAR(40) NOT NULL,
    product_id UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no   VARCHAR(80) NOT NULL,
    qty        NUMERIC(14, 4) NOT NULL CHECK (qty > 0)
);

CREATE TABLE IF NOT EXISTS shipping_dispatches (
    id            UUID PRIMARY KEY,
    dispatch_no   VARCHAR(60) NOT NULL UNIQUE,
    route_name    VARCHAR(100) NULL,
    vehicle_no    VARCHAR(40) NULL,
    driver_name   VARCHAR(60) NULL,
    dispatch_date DATE NOT NULL DEFAULT CURRENT_DATE,
    total_boxes   INT NOT NULL DEFAULT 0,
    status        VARCHAR(20) NOT NULL DEFAULT 'DISPATCHED' CHECK (status IN ('DISPATCHED', 'DELIVERED', 'SETTLED')),
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS shipping_dispatch_items (
    id                UUID PRIMARY KEY,
    dispatch_id       UUID NOT NULL REFERENCES shipping_dispatches(id) ON DELETE CASCADE,
    pack_id           UUID NULL REFERENCES shipping_packings(id) ON DELETE SET NULL,
    outbound_id       UUID NULL REFERENCES sales_outbounds(id) ON DELETE SET NULL,
    customer_id       UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    receivable_amount NUMERIC(14, 2) NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS shipping_settlements (
    id               UUID PRIMARY KEY,
    settle_no        VARCHAR(60) NOT NULL UNIQUE,
    dispatch_id      UUID NULL REFERENCES shipping_dispatches(id) ON DELETE SET NULL,
    settle_date      DATE NOT NULL DEFAULT CURRENT_DATE,
    operator_name    VARCHAR(60) NOT NULL,
    total_amount     NUMERIC(14, 2) NOT NULL DEFAULT 0,
    collected_amount NUMERIC(14, 2) NOT NULL DEFAULT 0,
    status           VARCHAR(20) NOT NULL DEFAULT 'POSTED',
    remark           TEXT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS shipping_settlement_items (
    id             UUID PRIMARY KEY,
    settle_id      UUID NOT NULL REFERENCES shipping_settlements(id) ON DELETE CASCADE,
    customer_id    UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    customer_name  VARCHAR(200) NOT NULL,
    amount         NUMERIC(14, 2) NOT NULL DEFAULT 0,
    payment_id     UUID NULL
);

-- =====================================================================
-- 2. 调拨申请、库存调价、组装拆散、点仓漏盘、批号停用与修改
-- =====================================================================

CREATE TABLE IF NOT EXISTS transfer_applies (
    id                   UUID PRIMARY KEY,
    apply_no             VARCHAR(60) NOT NULL UNIQUE,
    to_warehouse_id      UUID NOT NULL REFERENCES warehouses(id) ON DELETE RESTRICT,
    to_zone_id           UUID NOT NULL REFERENCES warehouse_zones(id) ON DELETE RESTRICT,
    to_bin_code          VARCHAR(40) NULL,
    reason               TEXT NOT NULL,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'EXECUTED', 'RETURNED', 'REJECTED')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    applicant_name       VARCHAR(60) NOT NULL,
    executed_at          TIMESTAMPTZ NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS transfer_apply_items (
    id         UUID PRIMARY KEY,
    apply_id   UUID NOT NULL REFERENCES transfer_applies(id) ON DELETE CASCADE,
    batch_id   UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no   VARCHAR(80) NOT NULL,
    qty        NUMERIC(14, 4) NOT NULL CHECK (qty > 0)
);

CREATE TABLE IF NOT EXISTS inventory_cost_adjustments (
    id            UUID PRIMARY KEY,
    adj_no        VARCHAR(60) NOT NULL UNIQUE,
    adj_date      DATE NOT NULL DEFAULT CURRENT_DATE,
    reason        TEXT NOT NULL,
    operator_name VARCHAR(60) NOT NULL,
    total_diff    NUMERIC(14, 2) NOT NULL DEFAULT 0,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS inventory_cost_adjustment_items (
    id          UUID PRIMARY KEY,
    adj_id      UUID NOT NULL REFERENCES inventory_cost_adjustments(id) ON DELETE CASCADE,
    batch_id    UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    batch_no    VARCHAR(80) NOT NULL,
    qty         NUMERIC(14, 4) NOT NULL DEFAULT 0,
    old_cost    NUMERIC(14, 4) NOT NULL DEFAULT 0,
    new_cost    NUMERIC(14, 4) NOT NULL DEFAULT 0,
    diff_amount NUMERIC(14, 2) NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS inventory_assemblies (
    id                UUID PRIMARY KEY,
    doc_no            VARCHAR(60) NOT NULL UNIQUE,
    doc_type          VARCHAR(20) NOT NULL CHECK (doc_type IN ('ASSEMBLE', 'DISASSEMBLE')),
    parent_product_id UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    parent_batch_no   VARCHAR(80) NOT NULL,
    parent_expiry     DATE NOT NULL,
    parent_qty        NUMERIC(14, 4) NOT NULL CHECK (parent_qty > 0),
    parent_unit_cost  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    operator_name     VARCHAR(60) NOT NULL,
    remark            TEXT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS inventory_assembly_items (
    id             UUID PRIMARY KEY,
    assembly_id    UUID NOT NULL REFERENCES inventory_assemblies(id) ON DELETE CASCADE,
    child_batch_id UUID NULL REFERENCES inventory_batches(id) ON DELETE SET NULL,
    product_id     UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no       VARCHAR(80) NOT NULL,
    qty            NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    unit_cost      NUMERIC(14, 4) NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS spot_check_sheets (
    id           UUID PRIMARY KEY,
    sheet_no     VARCHAR(60) NOT NULL UNIQUE,
    sheet_type   VARCHAR(20) NOT NULL DEFAULT 'WAREHOUSE' CHECK (sheet_type IN ('WAREHOUSE', 'PRODUCT')),
    warehouse_id UUID NOT NULL REFERENCES warehouses(id) ON DELETE RESTRICT,
    stocktake_id UUID NULL REFERENCES stocktakes(id) ON DELETE SET NULL,
    checker_name VARCHAR(60) NOT NULL,
    check_date   DATE NOT NULL DEFAULT CURRENT_DATE,
    status       VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'SUBMITTED')),
    remark       TEXT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS spot_check_items (
    id          UUID PRIMARY KEY,
    sheet_id    UUID NOT NULL REFERENCES spot_check_sheets(id) ON DELETE CASCADE,
    batch_id    UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id  UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no    VARCHAR(80) NOT NULL,
    book_qty    NUMERIC(14, 4) NOT NULL DEFAULT 0,
    counted_qty NUMERIC(14, 4) NOT NULL DEFAULT 0,
    diff_qty    NUMERIC(14, 4) NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS batch_disable_orders (
    id            UUID PRIMARY KEY,
    order_no      VARCHAR(60) NOT NULL UNIQUE,
    batch_id      UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    batch_no      VARCHAR(80) NOT NULL,
    action_type   VARCHAR(20) NOT NULL DEFAULT 'DISABLE' CHECK (action_type IN ('DISABLE', 'ENABLE')),
    reason        TEXT NOT NULL,
    operator_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS batch_modify_orders (
    id            UUID PRIMARY KEY,
    order_no      VARCHAR(60) NOT NULL UNIQUE,
    batch_id      UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    before_json   JSONB NOT NULL,
    after_json    JSONB NOT NULL,
    reason        TEXT NOT NULL,
    operator_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- =====================================================================
-- 3. 借货管理全栈（KHJC / KHGH / GSJR / GSGH）
-- =====================================================================

CREATE TABLE IF NOT EXISTS borrowing_orders (
    id              UUID PRIMARY KEY,
    borrow_no       VARCHAR(60) NOT NULL UNIQUE,
    direction       VARCHAR(20) NOT NULL CHECK (direction IN ('CUSTOMER_OUT', 'COMPANY_IN')),
    partner_id      UUID NOT NULL,
    partner_name    VARCHAR(200) NOT NULL,
    borrow_date     DATE NOT NULL DEFAULT CURRENT_DATE,
    due_return_date DATE NULL,
    status          VARCHAR(24) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'PARTIAL_RETURNED', 'CLOSED')),
    is_cold_chain   BOOLEAN NOT NULL DEFAULT FALSE,
    arrival_temp_c  NUMERIC(5, 2) NULL,
    operator_name   VARCHAR(60) NOT NULL,
    remark          TEXT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS borrowing_order_items (
    id           UUID PRIMARY KEY,
    borrow_id    UUID NOT NULL REFERENCES borrowing_orders(id) ON DELETE CASCADE,
    batch_id     UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id   UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no     VARCHAR(80) NOT NULL,
    expiry_date  DATE NOT NULL,
    qty          NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    returned_qty NUMERIC(14, 4) NOT NULL DEFAULT 0,
    unit_cost    NUMERIC(14, 4) NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS borrowing_returns (
    id            UUID PRIMARY KEY,
    return_no     VARCHAR(60) NOT NULL UNIQUE,
    borrow_id     UUID NOT NULL REFERENCES borrowing_orders(id) ON DELETE RESTRICT,
    borrow_no     VARCHAR(60) NOT NULL,
    direction     VARCHAR(24) NOT NULL CHECK (direction IN ('CUSTOMER_RETURN', 'COMPANY_RETURN')),
    partner_name  VARCHAR(200) NOT NULL,
    return_date   DATE NOT NULL DEFAULT CURRENT_DATE,
    operator_name VARCHAR(60) NOT NULL,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS borrowing_return_items (
    id             UUID PRIMARY KEY,
    return_id      UUID NOT NULL REFERENCES borrowing_returns(id) ON DELETE CASCADE,
    borrow_item_id UUID NOT NULL REFERENCES borrowing_order_items(id) ON DELETE RESTRICT,
    batch_id       UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id     UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no       VARCHAR(80) NOT NULL,
    qty            NUMERIC(14, 4) NOT NULL CHECK (qty > 0)
);

-- =====================================================================
-- 4. 审批流定义补充（prod / demo 均幂等种入，零业务演示数据）
-- =====================================================================

INSERT INTO workflow_definitions (id, doc_type, doc_name, qr_code, is_enabled, auto_pass_when_empty, description)
VALUES
    ('00000000-0000-4000-8000-000000000110', 'TRANSFER_APPLY', '库存调拨申请 (DBSQ)', 'DBSQ', TRUE, TRUE, '批准后可执行跨库区/跨货位原子调拨')
ON CONFLICT (doc_type) DO NOTHING;
