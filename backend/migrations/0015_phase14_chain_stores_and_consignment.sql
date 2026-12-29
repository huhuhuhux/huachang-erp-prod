-- 华畅医疗器械经营 GSP/ERP — Phase 14: 多门店连锁配送全栈 + 委托/受托代销全栈
-- 严格幂等 CREATE TABLE IF NOT EXISTS，prod 严禁写入业务数据（演示数据仅放 seed_phase14.rs）

-- =============================================================================
-- 1. 多门店 / 连锁配送管理（INFO_TPOS / LSQH / LSPH / LSFH / LSSH / LSTH / MDPH / MDJG / MDTJ / MDJK / JKHD）
-- =============================================================================

-- 门店档案 (INFO_TPOS)
CREATE TABLE IF NOT EXISTS retail_stores (
    id            UUID PRIMARY KEY,
    store_code    VARCHAR(40) NOT NULL UNIQUE,
    store_name    VARCHAR(160) NOT NULL,
    store_type    VARCHAR(30) NOT NULL DEFAULT 'DIRECT' CHECK (store_type IN ('DIRECT', 'FRANCHISE', 'CLINIC', 'KIOSK')),
    region_name   VARCHAR(100) NULL,
    address       VARCHAR(300) NULL,
    manager_name  VARCHAR(60) NULL,
    phone         VARCHAR(40) NULL,
    warehouse_id  UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    price_tier    VARCHAR(30) NOT NULL DEFAULT 'RETAIL',
    credit_limit  NUMERIC(14, 2) NOT NULL DEFAULT 50000.00,
    is_active     BOOLEAN NOT NULL DEFAULT TRUE,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 门店实时库存台账
CREATE TABLE IF NOT EXISTS store_inventory (
    id                  UUID PRIMARY KEY,
    store_id            UUID NOT NULL REFERENCES retail_stores(id) ON DELETE CASCADE,
    product_id          UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no            VARCHAR(80) NOT NULL,
    expiry_date         DATE NULL,
    sterilization_batch VARCHAR(80) NULL,
    qty_on_hand         NUMERIC(14, 4) NOT NULL DEFAULT 0,
    unit_cost           NUMERIC(14, 4) NOT NULL DEFAULT 0,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (store_id, product_id, batch_no)
);

-- 门店请货单 (LSQH)
CREATE TABLE IF NOT EXISTS store_requisitions (
    id             UUID PRIMARY KEY,
    req_no         VARCHAR(60) NOT NULL UNIQUE,
    store_id       UUID NOT NULL REFERENCES retail_stores(id) ON DELETE RESTRICT,
    req_date       DATE NOT NULL DEFAULT CURRENT_DATE,
    expected_date  DATE NULL,
    status         VARCHAR(30) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'APPROVED', 'ALLOCATED', 'CLOSED', 'VOIDED')),
    total_qty      NUMERIC(14, 4) NOT NULL DEFAULT 0,
    total_amount   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    applicant_name VARCHAR(60) NOT NULL,
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS store_requisition_items (
    id           UUID PRIMARY KEY,
    req_id       UUID NOT NULL REFERENCES store_requisitions(id) ON DELETE CASCADE,
    product_id   UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    req_qty      NUMERIC(14, 4) NOT NULL CHECK (req_qty > 0),
    approved_qty NUMERIC(14, 4) NOT NULL DEFAULT 0,
    unit_price   NUMERIC(14, 4) NOT NULL DEFAULT 0,
    line_amount  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    remark       TEXT NULL
);

-- 总部配货单 (LSPH)
CREATE TABLE IF NOT EXISTS store_allocations (
    id            UUID PRIMARY KEY,
    alloc_no      VARCHAR(60) NOT NULL UNIQUE,
    req_id        UUID NULL REFERENCES store_requisitions(id) ON DELETE SET NULL,
    store_id      UUID NOT NULL REFERENCES retail_stores(id) ON DELETE RESTRICT,
    warehouse_id  UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    alloc_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    status        VARCHAR(30) NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'DISPATCHED', 'CLOSED', 'VOIDED')),
    total_qty     NUMERIC(14, 4) NOT NULL DEFAULT 0,
    total_amount  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    operator_name VARCHAR(60) NOT NULL,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS store_allocation_items (
    id          UUID PRIMARY KEY,
    alloc_id    UUID NOT NULL REFERENCES store_allocations(id) ON DELETE CASCADE,
    product_id  UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_id    UUID NULL REFERENCES inventory_batches(id) ON DELETE SET NULL,
    batch_no    VARCHAR(80) NULL,
    qty         NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    unit_price  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    line_amount NUMERIC(14, 2) NOT NULL DEFAULT 0,
    remark      TEXT NULL
);

-- 门店发货单 (LSFH) — 过账原子调用 stock_out_tx 含过期 422 硬拦截
CREATE TABLE IF NOT EXISTS store_dispatches (
    id              UUID PRIMARY KEY,
    dispatch_no     VARCHAR(60) NOT NULL UNIQUE,
    alloc_id        UUID NULL REFERENCES store_allocations(id) ON DELETE SET NULL,
    store_id        UUID NOT NULL REFERENCES retail_stores(id) ON DELETE RESTRICT,
    warehouse_id    UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    dispatch_date   DATE NOT NULL DEFAULT CURRENT_DATE,
    carrier_name    VARCHAR(120) NULL,
    waybill_no      VARCHAR(80) NULL,
    depart_temp_c   NUMERIC(5, 2) NULL,
    status          VARCHAR(30) NOT NULL DEFAULT 'IN_TRANSIT' CHECK (status IN ('IN_TRANSIT', 'RECEIVED', 'VOIDED')),
    total_qty       NUMERIC(14, 4) NOT NULL DEFAULT 0,
    total_amount    NUMERIC(14, 2) NOT NULL DEFAULT 0,
    dispatcher_name VARCHAR(60) NOT NULL,
    remark          TEXT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS store_dispatch_items (
    id                  UUID PRIMARY KEY,
    dispatch_id         UUID NOT NULL REFERENCES store_dispatches(id) ON DELETE CASCADE,
    product_id          UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_id            UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    batch_no            VARCHAR(80) NOT NULL,
    expiry_date         DATE NOT NULL,
    sterilization_batch VARCHAR(80) NULL,
    qty                 NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    unit_cost           NUMERIC(14, 4) NOT NULL DEFAULT 0,
    unit_price          NUMERIC(14, 4) NOT NULL DEFAULT 0,
    line_amount         NUMERIC(14, 2) NOT NULL DEFAULT 0
);

-- 门店收货单 (LSSH) — 关联发货单签收并累加 store_inventory
CREATE TABLE IF NOT EXISTS store_receipts (
    id              UUID PRIMARY KEY,
    receipt_no      VARCHAR(60) NOT NULL UNIQUE,
    dispatch_id     UUID NOT NULL REFERENCES store_dispatches(id) ON DELETE RESTRICT,
    store_id        UUID NOT NULL REFERENCES retail_stores(id) ON DELETE RESTRICT,
    receipt_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    arrival_temp_c  NUMERIC(5, 2) NULL,
    temp_ok         BOOLEAN NOT NULL DEFAULT TRUE,
    package_ok      BOOLEAN NOT NULL DEFAULT TRUE,
    total_received  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    total_diff      NUMERIC(14, 4) NOT NULL DEFAULT 0,
    receiver_name   VARCHAR(60) NOT NULL,
    remark          TEXT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS store_receipt_items (
    id               UUID PRIMARY KEY,
    receipt_id       UUID NOT NULL REFERENCES store_receipts(id) ON DELETE CASCADE,
    dispatch_item_id UUID NULL REFERENCES store_dispatch_items(id) ON DELETE SET NULL,
    product_id       UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no         VARCHAR(80) NOT NULL,
    expiry_date      DATE NULL,
    shipped_qty      NUMERIC(14, 4) NOT NULL DEFAULT 0,
    received_qty     NUMERIC(14, 4) NOT NULL CHECK (received_qty >= 0),
    diff_qty         NUMERIC(14, 4) NOT NULL DEFAULT 0,
    unit_cost        NUMERIC(14, 4) NOT NULL DEFAULT 0,
    remark           TEXT NULL
);

-- 门店退货申请 (LSTH) — 批准/确认后扣 store_inventory 并回入总部库存
CREATE TABLE IF NOT EXISTS store_return_applies (
    id             UUID PRIMARY KEY,
    return_no      VARCHAR(60) NOT NULL UNIQUE,
    store_id       UUID NOT NULL REFERENCES retail_stores(id) ON DELETE RESTRICT,
    warehouse_id   UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    return_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    reason         TEXT NOT NULL,
    status         VARCHAR(30) NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'POSTED')),
    total_qty      NUMERIC(14, 4) NOT NULL DEFAULT 0,
    total_amount   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    applicant_name VARCHAR(60) NOT NULL,
    approver_name  VARCHAR(60) NULL,
    approved_at    TIMESTAMPTZ NULL,
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS store_return_apply_items (
    id          UUID PRIMARY KEY,
    return_id   UUID NOT NULL REFERENCES store_return_applies(id) ON DELETE CASCADE,
    product_id  UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no    VARCHAR(80) NOT NULL,
    expiry_date DATE NOT NULL,
    qty         NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    unit_cost   NUMERIC(14, 4) NOT NULL DEFAULT 0,
    reason      TEXT NULL
);

-- 门店铺货单 (MDPH) — 总部主动向多家门店批量铺货
CREATE TABLE IF NOT EXISTS store_initial_distributions (
    id            UUID PRIMARY KEY,
    dist_no       VARCHAR(60) NOT NULL UNIQUE,
    dist_date     DATE NOT NULL DEFAULT CURRENT_DATE,
    title         VARCHAR(200) NOT NULL,
    status        VARCHAR(30) NOT NULL DEFAULT 'POSTED' CHECK (status IN ('DRAFT', 'POSTED', 'VOIDED')),
    store_count   INT NOT NULL DEFAULT 0,
    total_qty     NUMERIC(14, 4) NOT NULL DEFAULT 0,
    operator_name VARCHAR(60) NOT NULL,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS store_initial_distribution_items (
    id          UUID PRIMARY KEY,
    dist_id     UUID NOT NULL REFERENCES store_initial_distributions(id) ON DELETE CASCADE,
    store_id    UUID NOT NULL REFERENCES retail_stores(id) ON DELETE RESTRICT,
    product_id  UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_id    UUID NULL REFERENCES inventory_batches(id) ON DELETE SET NULL,
    batch_no    VARCHAR(80) NULL,
    qty         NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    unit_price  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    line_amount NUMERIC(14, 2) NOT NULL DEFAULT 0
);

-- 门店价格信息 (MDJG)
CREATE TABLE IF NOT EXISTS store_prices (
    id           UUID PRIMARY KEY,
    store_id     UUID NOT NULL REFERENCES retail_stores(id) ON DELETE CASCADE,
    product_id   UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    retail_price NUMERIC(14, 4) NOT NULL DEFAULT 0,
    member_price NUMERIC(14, 4) NOT NULL DEFAULT 0,
    min_price    NUMERIC(14, 4) NOT NULL DEFAULT 0,
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (store_id, product_id)
);

-- 门店调价单 (MDTJ) — 过账自动刷新门店执行价
CREATE TABLE IF NOT EXISTS store_price_adjustments (
    id               UUID PRIMARY KEY,
    adj_no           VARCHAR(60) NOT NULL UNIQUE,
    store_id         UUID NOT NULL REFERENCES retail_stores(id) ON DELETE RESTRICT,
    product_id       UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    old_retail_price NUMERIC(14, 4) NOT NULL DEFAULT 0,
    new_retail_price NUMERIC(14, 4) NOT NULL DEFAULT 0,
    old_member_price NUMERIC(14, 4) NOT NULL DEFAULT 0,
    new_member_price NUMERIC(14, 4) NOT NULL DEFAULT 0,
    new_min_price    NUMERIC(14, 4) NOT NULL DEFAULT 0,
    effective_date   DATE NOT NULL DEFAULT CURRENT_DATE,
    reason           TEXT NOT NULL,
    operator_name    VARCHAR(60) NOT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 门店缴款单 (MDJK)
CREATE TABLE IF NOT EXISTS store_remittances (
    id               UUID PRIMARY KEY,
    remit_no         VARCHAR(60) NOT NULL UNIQUE,
    store_id         UUID NOT NULL REFERENCES retail_stores(id) ON DELETE RESTRICT,
    remit_date       DATE NOT NULL DEFAULT CURRENT_DATE,
    pay_method       VARCHAR(30) NOT NULL DEFAULT 'BANK' CHECK (pay_method IN ('CASH', 'BANK', 'WECHAT', 'ALIPAY', 'POS_CARD')),
    amount           NUMERIC(14, 2) NOT NULL CHECK (amount > 0),
    fee_amount       NUMERIC(14, 2) NOT NULL DEFAULT 0,
    net_amount       NUMERIC(14, 2) NOT NULL DEFAULT 0,
    adjusted_amount  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    final_amount     NUMERIC(14, 2) NOT NULL DEFAULT 0,
    bank_ref_no      VARCHAR(100) NULL,
    reconcile_status VARCHAR(30) NOT NULL DEFAULT 'PENDING' CHECK (reconcile_status IN ('PENDING', 'MATCHED', 'ADJUSTED')),
    operator_name    VARCHAR(60) NOT NULL,
    remark           TEXT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 门店缴款调整 (JKHD)
CREATE TABLE IF NOT EXISTS store_remittance_adjustments (
    id            UUID PRIMARY KEY,
    adj_no        VARCHAR(60) NOT NULL UNIQUE,
    remit_id      UUID NOT NULL REFERENCES store_remittances(id) ON DELETE CASCADE,
    store_id      UUID NOT NULL REFERENCES retail_stores(id) ON DELETE RESTRICT,
    diff_amount   NUMERIC(14, 2) NOT NULL,
    reason        TEXT NOT NULL,
    adj_date      DATE NOT NULL DEFAULT CURRENT_DATE,
    operator_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- =============================================================================
-- 2. 委托 / 受托代销管理全栈（GOODSTKC / GOODWTKC + 8 类单据 STSH/STTH/STSB/STJS/WTFH/WTTH/WTSB/WTJS）
-- =============================================================================

-- 受托/委托代销实时库存
CREATE TABLE IF NOT EXISTS consignment_stocks (
    id           UUID PRIMARY KEY,
    consign_type VARCHAR(20) NOT NULL CHECK (consign_type IN ('ENTRUSTED_IN', 'CONSIGNED_OUT')),
    partner_id   UUID NOT NULL,
    partner_name VARCHAR(200) NOT NULL,
    product_id   UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no     VARCHAR(80) NOT NULL,
    expiry_date  DATE NULL,
    qty_on_hand  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    settled_qty  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    unit_price   NUMERIC(14, 4) NOT NULL DEFAULT 0,
    tax_rate     NUMERIC(5, 2) NOT NULL DEFAULT 13.00,
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (consign_type, partner_id, product_id, batch_no)
);

-- 代销业务单据头（统一覆盖 8 类单据）
CREATE TABLE IF NOT EXISTS consignment_docs (
    id            UUID PRIMARY KEY,
    doc_no        VARCHAR(60) NOT NULL UNIQUE,
    doc_type      VARCHAR(10) NOT NULL CHECK (doc_type IN ('STSH', 'STTH', 'STSB', 'STJS', 'WTFH', 'WTTH', 'WTSB', 'WTJS')),
    consign_type  VARCHAR(20) NOT NULL CHECK (consign_type IN ('ENTRUSTED_IN', 'CONSIGNED_OUT')),
    partner_id    UUID NOT NULL,
    partner_name  VARCHAR(200) NOT NULL,
    warehouse_id  UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    doc_date      DATE NOT NULL DEFAULT CURRENT_DATE,
    total_qty     NUMERIC(14, 4) NOT NULL DEFAULT 0,
    total_amount  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    status        VARCHAR(30) NOT NULL DEFAULT 'POSTED',
    finance_ref   VARCHAR(80) NULL,
    operator_name VARCHAR(60) NOT NULL,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS consignment_doc_items (
    id          UUID PRIMARY KEY,
    doc_id      UUID NOT NULL REFERENCES consignment_docs(id) ON DELETE CASCADE,
    product_id  UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_id    UUID NULL REFERENCES inventory_batches(id) ON DELETE SET NULL,
    batch_no    VARCHAR(80) NOT NULL,
    expiry_date DATE NULL,
    qty         NUMERIC(14, 4) NOT NULL DEFAULT 0,
    old_price   NUMERIC(14, 4) NULL,
    unit_price  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    tax_rate    NUMERIC(5, 2) NOT NULL DEFAULT 13.00,
    line_amount NUMERIC(14, 2) NOT NULL DEFAULT 0,
    remark      TEXT NULL
);

CREATE INDEX IF NOT EXISTS idx_store_inv_store ON store_inventory(store_id);
CREATE INDEX IF NOT EXISTS idx_store_req_store ON store_requisitions(store_id);
CREATE INDEX IF NOT EXISTS idx_store_disp_store ON store_dispatches(store_id);
CREATE INDEX IF NOT EXISTS idx_store_prices_store ON store_prices(store_id);
CREATE INDEX IF NOT EXISTS idx_store_remit_store ON store_remittances(store_id);
CREATE INDEX IF NOT EXISTS idx_consign_stock_type ON consignment_stocks(consign_type, partner_id);
CREATE INDEX IF NOT EXISTS idx_consign_docs_type ON consignment_docs(doc_type, created_at DESC);
