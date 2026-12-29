-- 华畅医疗器械经营 GSP/ERP — Sprint 4: 销售出库(FEFO+过期硬拦截) + 复核 + 随货同行单 + 运输冷链 + 售后投诉

-- 1. 销售订单 / 医用耗材订货单（QR-015）
CREATE TABLE IF NOT EXISTS sales_orders (
    id                   UUID PRIMARY KEY,
    so_no                VARCHAR(60) NOT NULL UNIQUE,
    customer_id          UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    order_date           DATE NOT NULL DEFAULT CURRENT_DATE,
    expected_ship_date   DATE NULL,
    total_amount         NUMERIC(14, 2) NOT NULL DEFAULT 0,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'SHIPPED', 'RETURNED', 'REJECTED', 'VOID')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    usage_requirement    TEXT NULL,
    sales_rep_id         UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    sales_rep_name       VARCHAR(60) NOT NULL,
    remark               TEXT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS sales_order_items (
    id          UUID PRIMARY KEY,
    so_id       UUID NOT NULL REFERENCES sales_orders(id) ON DELETE CASCADE,
    product_id  UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    qty         NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    shipped_qty NUMERIC(14, 4) NOT NULL DEFAULT 0,
    unit_price  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    line_amount NUMERIC(14, 2) NOT NULL DEFAULT 0,
    remark      TEXT NULL
);

-- 2. 销售出库单（QR-009）
CREATE TABLE IF NOT EXISTS sales_outbounds (
    id               UUID PRIMARY KEY,
    outbound_no      VARCHAR(60) NOT NULL UNIQUE,
    so_id            UUID NULL REFERENCES sales_orders(id) ON DELETE SET NULL,
    so_no            VARCHAR(60) NULL,
    customer_id      UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    outbound_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    total_amount     NUMERIC(14, 2) NOT NULL DEFAULT 0,
    status           VARCHAR(20) NOT NULL DEFAULT 'POSTED' CHECK (status IN ('POSTED', 'REVIEWED', 'REVIEW_FAILED', 'VOID')),
    review_status    VARCHAR(20) NOT NULL DEFAULT 'PENDING' CHECK (review_status IN ('PENDING', 'PASS', 'FAIL')),
    is_direct_ship   BOOLEAN NOT NULL DEFAULT FALSE,
    direct_supplier_id UUID NULL REFERENCES suppliers(id) ON DELETE SET NULL,
    has_near_expiry  BOOLEAN NOT NULL DEFAULT FALSE,
    warnings_json    JSONB NULL,
    operator_id      UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    operator_name    VARCHAR(60) NOT NULL,
    remark           TEXT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS sales_outbound_items (
    id                UUID PRIMARY KEY,
    outbound_id       UUID NOT NULL REFERENCES sales_outbounds(id) ON DELETE CASCADE,
    so_item_id        UUID NULL REFERENCES sales_order_items(id) ON DELETE SET NULL,
    batch_id          UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id        UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no          VARCHAR(80) NOT NULL,
    udi_code          VARCHAR(160) NULL,
    production_date   DATE NULL,
    expiry_date       DATE NOT NULL,
    qty               NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    returned_qty      NUMERIC(14, 4) NOT NULL DEFAULT 0 CHECK (returned_qty >= 0),
    unit_price        NUMERIC(14, 4) NOT NULL DEFAULT 0,
    unit_cost         NUMERIC(14, 4) NOT NULL DEFAULT 0,
    line_amount       NUMERIC(14, 2) NOT NULL DEFAULT 0,
    is_near_expiry    BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE INDEX IF NOT EXISTS idx_so_outbound_batch ON sales_outbound_items(batch_id);

-- 3. 出库复核单（QR-012）
CREATE TABLE IF NOT EXISTS outbound_reviews (
    id             UUID PRIMARY KEY,
    review_no      VARCHAR(60) NOT NULL UNIQUE,
    outbound_id    UUID NOT NULL REFERENCES sales_outbounds(id) ON DELETE RESTRICT,
    outbound_no    VARCHAR(60) NOT NULL,
    review_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    result         VARCHAR(20) NOT NULL CHECK (result IN ('PASS', 'FAIL')),
    reviewer_id    UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    reviewer_name  VARCHAR(60) NOT NULL,
    same_as_maker  BOOLEAN NOT NULL DEFAULT FALSE,
    comment        TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS outbound_review_items (
    id               UUID PRIMARY KEY,
    review_id        UUID NOT NULL REFERENCES outbound_reviews(id) ON DELETE CASCADE,
    outbound_item_id UUID NOT NULL REFERENCES sales_outbound_items(id) ON DELETE CASCADE,
    batch_id         UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    info_ok          BOOLEAN NOT NULL DEFAULT TRUE,
    packaging_ok     BOOLEAN NOT NULL DEFAULT TRUE,
    label_ok         BOOLEAN NOT NULL DEFAULT TRUE,
    expiry_ok        BOOLEAN NOT NULL DEFAULT TRUE,
    qty_ok           BOOLEAN NOT NULL DEFAULT TRUE,
    result           VARCHAR(20) NOT NULL DEFAULT 'PASS',
    note             TEXT NULL
);

-- 4. 随货同行单（QR-006）
CREATE TABLE IF NOT EXISTS delivery_notes (
    id               UUID PRIMARY KEY,
    note_no          VARCHAR(60) NOT NULL UNIQUE,
    outbound_id      UUID NOT NULL REFERENCES sales_outbounds(id) ON DELETE RESTRICT,
    outbound_no      VARCHAR(60) NOT NULL,
    review_id        UUID NULL REFERENCES outbound_reviews(id) ON DELETE SET NULL,
    customer_id      UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    ship_date        DATE NOT NULL DEFAULT CURRENT_DATE,
    shipping_address TEXT NULL,
    contact_name     VARCHAR(80) NULL,
    contact_phone    VARCHAR(50) NULL,
    company_name     VARCHAR(200) NOT NULL,
    maker_name       VARCHAR(60) NULL,
    reviewer_name    VARCHAR(60) NULL,
    remark           TEXT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 5. 运输承运与冷链签收
CREATE TABLE IF NOT EXISTS shipments (
    id                 UUID PRIMARY KEY,
    shipment_no        VARCHAR(60) NOT NULL UNIQUE,
    delivery_note_id   UUID NOT NULL REFERENCES delivery_notes(id) ON DELETE RESTRICT,
    delivery_note_no   VARCHAR(60) NOT NULL,
    carrier_id         UUID NOT NULL REFERENCES carriers(id) ON DELETE RESTRICT,
    tracking_no        VARCHAR(100) NULL,
    transport_mode     VARCHAR(40) NOT NULL DEFAULT 'NORMAL',
    shipped_at         TIMESTAMPTZ NULL,
    depart_temp_c      NUMERIC(5, 1) NULL,
    arrived_at         TIMESTAMPTZ NULL,
    arrival_temp_c     NUMERIC(5, 1) NULL,
    temp_abnormal      BOOLEAN NOT NULL DEFAULT FALSE,
    signer_name        VARCHAR(80) NULL,
    signed_at          TIMESTAMPTZ NULL,
    status             VARCHAR(20) NOT NULL DEFAULT 'IN_TRANSIT' CHECK (status IN ('IN_TRANSIT', 'SIGNED', 'ABNORMAL')),
    remark             TEXT NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 6. 售后服务档案（QR-018）
CREATE TABLE IF NOT EXISTS after_sales_records (
    id            UUID PRIMARY KEY,
    service_no    VARCHAR(60) NOT NULL UNIQUE,
    customer_id   UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    product_id    UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    outbound_id   UUID NULL REFERENCES sales_outbounds(id) ON DELETE SET NULL,
    batch_no      VARCHAR(80) NULL,
    service_type  VARCHAR(40) NOT NULL DEFAULT 'FOLLOW_UP' CHECK (service_type IN ('INSTALL', 'TRAINING', 'REPAIR', 'FOLLOW_UP', 'CONSULT')),
    service_date  DATE NOT NULL DEFAULT CURRENT_DATE,
    description   TEXT NOT NULL,
    action_taken  TEXT NULL,
    result        TEXT NULL,
    next_visit    DATE NULL,
    status        VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'CLOSED')),
    handler_name  VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 7. 客户投诉记录表（QR-016）
CREATE TABLE IF NOT EXISTS customer_complaints (
    id              UUID PRIMARY KEY,
    complaint_no    VARCHAR(60) NOT NULL UNIQUE,
    customer_id     UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    product_id      UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    batch_no        VARCHAR(80) NULL,
    complaint_date  DATE NOT NULL DEFAULT CURRENT_DATE,
    severity        VARCHAR(20) NOT NULL DEFAULT 'MEDIUM' CHECK (severity IN ('LOW', 'MEDIUM', 'HIGH', 'CRITICAL')),
    content         TEXT NOT NULL,
    investigation   TEXT NULL,
    corrective_plan TEXT NULL,
    need_qa         BOOLEAN NOT NULL DEFAULT FALSE,
    status          VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'INVESTIGATING', 'CLOSED')),
    handler_name    VARCHAR(60) NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
