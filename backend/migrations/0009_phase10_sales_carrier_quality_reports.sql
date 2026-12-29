-- 华畅医疗器械经营 GSP/ERP — Phase 10: 销售进阶/促销/POS/会员 + 承运全栈 + 质量进阶 + 综合报表与期末结转

-- =====================================================================
-- 1. 销售进阶、价格记忆、促销与 POS/会员
-- =====================================================================

CREATE TABLE IF NOT EXISTS sales_contracts (
    id                   UUID PRIMARY KEY,
    contract_no          VARCHAR(60) NOT NULL UNIQUE,
    customer_id          UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    start_date           DATE NOT NULL DEFAULT CURRENT_DATE,
    end_date             DATE NOT NULL DEFAULT CURRENT_DATE,
    total_amount         NUMERIC(14, 2) NOT NULL DEFAULT 0,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'ACTIVE', 'RETURNED', 'REJECTED', 'CLOSED')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    sales_rep_name       VARCHAR(60) NOT NULL,
    remark               TEXT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS sales_contract_items (
    id            UUID PRIMARY KEY,
    contract_id   UUID NOT NULL REFERENCES sales_contracts(id) ON DELETE CASCADE,
    product_id    UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    qty           NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    ordered_qty   NUMERIC(14, 4) NOT NULL DEFAULT 0,
    unit_price    NUMERIC(14, 4) NOT NULL DEFAULT 0,
    line_amount   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    remark        TEXT NULL
);

CREATE TABLE IF NOT EXISTS sales_price_adjustments (
    id             UUID PRIMARY KEY,
    adj_no         VARCHAR(60) NOT NULL UNIQUE,
    customer_id    UUID NULL REFERENCES customers(id) ON DELETE SET NULL,
    product_id     UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    old_price      NUMERIC(14, 4) NOT NULL DEFAULT 0,
    new_price      NUMERIC(14, 4) NOT NULL DEFAULT 0,
    effective_date DATE NOT NULL DEFAULT CURRENT_DATE,
    reason         TEXT NOT NULL,
    operator_name  VARCHAR(60) NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS customer_price_memories (
    id          UUID PRIMARY KEY,
    customer_id UUID NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    product_id  UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    agreed_price NUMERIC(14, 4) NULL,
    last_price  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    lowest_price NUMERIC(14, 4) NOT NULL DEFAULT 0,
    highest_price NUMERIC(14, 4) NOT NULL DEFAULT 0,
    avg_price   NUMERIC(14, 4) NOT NULL DEFAULT 0,
    last_so_no  VARCHAR(60) NULL,
    last_date   DATE NOT NULL DEFAULT CURRENT_DATE,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (customer_id, product_id)
);

CREATE TABLE IF NOT EXISTS customer_authorized_products (
    id             UUID PRIMARY KEY,
    customer_id    UUID NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    product_id     UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    delegate_name  VARCHAR(60) NOT NULL,
    delegate_id_no VARCHAR(40) NULL,
    auth_start     DATE NOT NULL DEFAULT CURRENT_DATE,
    auth_expiry    DATE NOT NULL,
    is_active      BOOLEAN NOT NULL DEFAULT TRUE,
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS promotions (
    id              UUID PRIMARY KEY,
    promo_code      VARCHAR(60) NOT NULL UNIQUE,
    promo_name      VARCHAR(120) NOT NULL,
    channel         VARCHAR(20) NOT NULL DEFAULT 'WHOLESALE' CHECK (channel IN ('WHOLESALE', 'POS', 'ALL')),
    promo_type      VARCHAR(30) NOT NULL CHECK (promo_type IN ('BUY_GIFT', 'FULL_REDUCE', 'DISCOUNT', 'BULK_TIER', 'BUNDLE')),
    product_id      UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    gift_product_id UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    gift_qty        NUMERIC(14, 4) NOT NULL DEFAULT 0,
    threshold_amt   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    reduce_amt      NUMERIC(14, 2) NOT NULL DEFAULT 0,
    discount_rate   NUMERIC(5, 4) NOT NULL DEFAULT 1.0000,
    start_date      DATE NOT NULL DEFAULT CURRENT_DATE,
    end_date        DATE NOT NULL,
    is_active       BOOLEAN NOT NULL DEFAULT TRUE,
    remark          TEXT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS sales_price_rebates (
    id                UUID PRIMARY KEY,
    rebate_no         VARCHAR(60) NOT NULL UNIQUE,
    customer_id       UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    ref_outbound_no   VARCHAR(60) NULL,
    adj_type          VARCHAR(20) NOT NULL CHECK (adj_type IN ('SUPPLEMENT', 'REBATE')),
    total_diff_amount NUMERIC(14, 2) NOT NULL CHECK (total_diff_amount > 0),
    adj_date          DATE NOT NULL DEFAULT CURRENT_DATE,
    status            VARCHAR(20) NOT NULL DEFAULT 'POSTED',
    reason            TEXT NOT NULL,
    operator_name     VARCHAR(60) NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS usage_outbounds (
    id             UUID PRIMARY KEY,
    usage_no       VARCHAR(60) NOT NULL UNIQUE,
    customer_id    UUID NULL REFERENCES customers(id) ON DELETE SET NULL,
    department_name VARCHAR(80) NOT NULL,
    usage_type     VARCHAR(30) NOT NULL DEFAULT 'HOSPITAL' CHECK (usage_type IN ('HOSPITAL', 'SURGERY_SUPPORT', 'INTERNAL', 'TRIAL')),
    usage_date     DATE NOT NULL DEFAULT CURRENT_DATE,
    operator_name  VARCHAR(60) NOT NULL,
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS usage_outbound_items (
    id          UUID PRIMARY KEY,
    usage_id    UUID NOT NULL REFERENCES usage_outbounds(id) ON DELETE CASCADE,
    batch_id    UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id  UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no    VARCHAR(80) NOT NULL,
    expiry_date DATE NOT NULL,
    qty         NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    unit_cost   NUMERIC(14, 4) NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS sales_status_orders (
    id            UUID PRIMARY KEY,
    order_no      VARCHAR(60) NOT NULL UNIQUE,
    customer_id   UUID NULL REFERENCES customers(id) ON DELETE SET NULL,
    product_id    UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    region_name   VARCHAR(80) NULL,
    sale_status   VARCHAR(20) NOT NULL CHECK (sale_status IN ('NORMAL', 'LIMITED', 'STOPPED')),
    reason        TEXT NOT NULL,
    operator_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- POS 与会员体系
CREATE TABLE IF NOT EXISTS pos_members (
    id            UUID PRIMARY KEY,
    card_no       VARCHAR(60) NOT NULL UNIQUE,
    member_name   VARCHAR(80) NOT NULL,
    phone         VARCHAR(30) NULL,
    level_name    VARCHAR(30) NOT NULL DEFAULT 'SILVER' CHECK (level_name IN ('NORMAL', 'SILVER', 'GOLD', 'VIP')),
    discount_rate NUMERIC(5, 4) NOT NULL DEFAULT 0.9500,
    points        NUMERIC(14, 2) NOT NULL DEFAULT 0,
    total_spent   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    status        VARCHAR(20) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'FROZEN', 'REPLACED')),
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS pos_point_logs (
    id            UUID PRIMARY KEY,
    member_id     UUID NOT NULL REFERENCES pos_members(id) ON DELETE CASCADE,
    change_type   VARCHAR(24) NOT NULL CHECK (change_type IN ('EARN', 'REDEEM', 'ADJUST', 'CARD_REPLACE')),
    delta_points  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    after_points  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    ref_doc_no    VARCHAR(60) NULL,
    remark        TEXT NULL,
    operator_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS pos_vouchers (
    id           UUID PRIMARY KEY,
    voucher_code VARCHAR(60) NOT NULL UNIQUE,
    member_id    UUID NULL REFERENCES pos_members(id) ON DELETE SET NULL,
    face_value   NUMERIC(14, 2) NOT NULL CHECK (face_value > 0),
    min_spend    NUMERIC(14, 2) NOT NULL DEFAULT 0,
    expiry_date  DATE NOT NULL,
    status       VARCHAR(20) NOT NULL DEFAULT 'UNUSED' CHECK (status IN ('UNUSED', 'USED', 'EXPIRED')),
    used_sale_no VARCHAR(60) NULL,
    used_at      TIMESTAMPTZ NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS pos_sales (
    id               UUID PRIMARY KEY,
    sale_no          VARCHAR(60) NOT NULL UNIQUE,
    member_id        UUID NULL REFERENCES pos_members(id) ON DELETE SET NULL,
    sale_date        DATE NOT NULL DEFAULT CURRENT_DATE,
    cashier_name     VARCHAR(60) NOT NULL,
    gross_amount     NUMERIC(14, 2) NOT NULL DEFAULT 0,
    discount_amount  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    voucher_code     VARCHAR(60) NULL,
    voucher_deduct   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    payable_amount   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    pay_method       VARCHAR(20) NOT NULL DEFAULT 'WECHAT' CHECK (pay_method IN ('CASH', 'WECHAT', 'ALIPAY', 'CARD', 'MEDICAL_INS')),
    points_earned    NUMERIC(14, 2) NOT NULL DEFAULT 0,
    is_closed        BOOLEAN NOT NULL DEFAULT FALSE,
    remark           TEXT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS pos_sale_items (
    id          UUID PRIMARY KEY,
    sale_id     UUID NOT NULL REFERENCES pos_sales(id) ON DELETE CASCADE,
    batch_id    UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id  UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no    VARCHAR(80) NOT NULL,
    expiry_date DATE NOT NULL,
    qty         NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    unit_price  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    line_amount NUMERIC(14, 2) NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS pos_daily_closings (
    id             UUID PRIMARY KEY,
    close_no       VARCHAR(60) NOT NULL UNIQUE,
    close_date     DATE NOT NULL,
    cashier_name   VARCHAR(60) NOT NULL,
    order_count    INT NOT NULL DEFAULT 0,
    total_amount   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    cash_amount    NUMERIC(14, 2) NOT NULL DEFAULT 0,
    wechat_amount  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    alipay_amount  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    card_amount    NUMERIC(14, 2) NOT NULL DEFAULT 0,
    med_ins_amount NUMERIC(14, 2) NOT NULL DEFAULT 0,
    voucher_total  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- =====================================================================
-- 2. 承运管理全栈
-- =====================================================================

CREATE TABLE IF NOT EXISTS carrier_vehicles (
    id                UUID PRIMARY KEY,
    plate_no          VARCHAR(30) NOT NULL UNIQUE,
    carrier_id        UUID NULL REFERENCES carriers(id) ON DELETE SET NULL,
    vehicle_type      VARCHAR(40) NOT NULL DEFAULT 'VAN',
    is_refrigerated   BOOLEAN NOT NULL DEFAULT FALSE,
    temp_range        VARCHAR(40) NULL,
    inspection_expiry DATE NULL,
    status            VARCHAR(20) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'MAINTENANCE', 'DISABLED')),
    remark            TEXT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS cold_boxes (
    id                UUID PRIMARY KEY,
    box_code          VARCHAR(40) NOT NULL UNIQUE,
    box_name          VARCHAR(80) NOT NULL,
    volume_l          NUMERIC(10, 2) NOT NULL DEFAULT 0,
    temp_range        VARCHAR(40) NOT NULL DEFAULT '2~8℃',
    validation_expiry DATE NULL,
    status            VARCHAR(20) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'CALIBRATING', 'DISABLED')),
    remark            TEXT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS delivery_locations (
    id            UUID PRIMARY KEY,
    location_code VARCHAR(40) NOT NULL UNIQUE,
    location_name VARCHAR(120) NOT NULL,
    customer_id   UUID NULL REFERENCES customers(id) ON DELETE SET NULL,
    province_city VARCHAR(80) NULL,
    address       TEXT NULL,
    contact_name  VARCHAR(60) NULL,
    contact_phone VARCHAR(40) NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS transport_routes (
    id             UUID PRIMARY KEY,
    route_code     VARCHAR(40) NOT NULL UNIQUE,
    route_name     VARCHAR(100) NOT NULL,
    origin_city    VARCHAR(60) NOT NULL,
    dest_city      VARCHAR(60) NOT NULL,
    carrier_id     UUID NULL REFERENCES carriers(id) ON DELETE SET NULL,
    transit_hours  INT NOT NULL DEFAULT 24,
    standard_fee   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    temp_req       VARCHAR(40) NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS carrier_evaluations (
    id                UUID PRIMARY KEY,
    eval_no           VARCHAR(60) NOT NULL UNIQUE,
    carrier_id        UUID NOT NULL REFERENCES carriers(id) ON DELETE CASCADE,
    eval_date         DATE NOT NULL DEFAULT CURRENT_DATE,
    qual_score        INT NOT NULL DEFAULT 20,
    cold_chain_score  INT NOT NULL DEFAULT 20,
    timeliness_score  INT NOT NULL DEFAULT 20,
    damage_rate_score INT NOT NULL DEFAULT 20,
    service_score     INT NOT NULL DEFAULT 20,
    total_score       INT NOT NULL DEFAULT 100,
    conclusion        VARCHAR(20) NOT NULL DEFAULT 'QUALIFIED' CHECK (conclusion IN ('QUALIFIED', 'RECTIFY', 'ELIMINATED')),
    evaluator_name    VARCHAR(60) NOT NULL,
    remark            TEXT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS carrier_receipts (
    id              UUID PRIMARY KEY,
    receipt_no      VARCHAR(60) NOT NULL UNIQUE,
    carrier_id      UUID NULL REFERENCES carriers(id) ON DELETE SET NULL,
    waybill_no      VARCHAR(80) NULL,
    customer_id     UUID NULL REFERENCES customers(id) ON DELETE SET NULL,
    signed_by       VARCHAR(60) NOT NULL,
    signed_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    temp_ok         BOOLEAN NOT NULL DEFAULT TRUE,
    package_ok      BOOLEAN NOT NULL DEFAULT TRUE,
    remark          TEXT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS carrier_complaints (
    id              UUID PRIMARY KEY,
    complaint_no    VARCHAR(60) NOT NULL UNIQUE,
    carrier_id      UUID NOT NULL REFERENCES carriers(id) ON DELETE CASCADE,
    waybill_no      VARCHAR(80) NULL,
    complaint_type  VARCHAR(40) NOT NULL,
    description     TEXT NOT NULL,
    status          VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'RESOLVED')),
    resolution      TEXT NULL,
    handler_name    VARCHAR(60) NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS insurance_claims (
    id            UUID PRIMARY KEY,
    claim_no      VARCHAR(60) NOT NULL UNIQUE,
    carrier_id    UUID NULL REFERENCES carriers(id) ON DELETE SET NULL,
    waybill_no    VARCHAR(80) NULL,
    insured_amt   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    claim_amt     NUMERIC(14, 2) NOT NULL DEFAULT 0,
    payout_amt    NUMERIC(14, 2) NOT NULL DEFAULT 0,
    loss_detail   TEXT NOT NULL,
    status        VARCHAR(20) NOT NULL DEFAULT 'FILED' CHECK (status IN ('FILED', 'APPROVED', 'SETTLED', 'REJECTED')),
    operator_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS cold_chain_transit_temps (
    id           UUID PRIMARY KEY,
    waybill_no   VARCHAR(80) NOT NULL,
    vehicle_id   UUID NULL REFERENCES carrier_vehicles(id) ON DELETE SET NULL,
    cold_box_id  UUID NULL REFERENCES cold_boxes(id) ON DELETE SET NULL,
    recorded_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    temp_c       NUMERIC(5, 2) NOT NULL,
    humidity_pct NUMERIC(5, 2) NULL,
    temp_min_c   NUMERIC(5, 2) NOT NULL DEFAULT 2.00,
    temp_max_c   NUMERIC(5, 2) NOT NULL DEFAULT 8.00,
    is_alarm     BOOLEAN NOT NULL DEFAULT FALSE,
    remark       TEXT NULL
);

-- =====================================================================
-- 3. 质量进阶（GSP 76 表核心补全）
-- =====================================================================

CREATE TABLE IF NOT EXISTS quality_query_notes (
    id             UUID PRIMARY KEY,
    query_no       VARCHAR(60) NOT NULL UNIQUE,
    target_type    VARCHAR(20) NOT NULL DEFAULT 'SUPPLIER' CHECK (target_type IN ('SUPPLIER', 'MANUFACTURER', 'INTERNAL')),
    target_name    VARCHAR(160) NOT NULL,
    product_id     UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    batch_no       VARCHAR(80) NULL,
    query_reason   TEXT NOT NULL,
    reply_content  TEXT NULL,
    status         VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'REPLIED', 'CLOSED')),
    operator_name  VARCHAR(60) NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS quality_info_records (
    id            UUID PRIMARY KEY,
    info_no       VARCHAR(60) NOT NULL UNIQUE,
    source_name   VARCHAR(120) NOT NULL,
    risk_level    VARCHAR(20) NOT NULL DEFAULT 'MEDIUM' CHECK (risk_level IN ('LOW', 'MEDIUM', 'HIGH')),
    title         VARCHAR(200) NOT NULL,
    feedback_dept VARCHAR(80) NULL,
    feedback_note TEXT NULL,
    status        VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'CLOSED')),
    operator_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS quality_recheck_notices (
    id            UUID PRIMARY KEY,
    notice_no     VARCHAR(60) NOT NULL UNIQUE,
    batch_id      UUID NULL REFERENCES inventory_batches(id) ON DELETE SET NULL,
    product_id    UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    batch_no      VARCHAR(80) NOT NULL,
    reason        TEXT NOT NULL,
    result        TEXT NULL,
    status        VARCHAR(20) NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'PASSED', 'FAILED')),
    operator_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS quality_stop_sale_notices (
    id            UUID PRIMARY KEY,
    notice_no     VARCHAR(60) NOT NULL UNIQUE,
    batch_id      UUID NULL REFERENCES inventory_batches(id) ON DELETE SET NULL,
    product_id    UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    batch_no      VARCHAR(80) NOT NULL,
    reason        TEXT NOT NULL,
    auto_locked   BOOLEAN NOT NULL DEFAULT TRUE,
    status        VARCHAR(20) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'LIFTED')),
    issuer_name   VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS quality_sampling_records (
    id           UUID PRIMARY KEY,
    sample_no    VARCHAR(60) NOT NULL UNIQUE,
    batch_id     UUID NULL REFERENCES inventory_batches(id) ON DELETE SET NULL,
    product_id   UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    batch_no     VARCHAR(80) NOT NULL,
    sample_qty   NUMERIC(14, 4) NOT NULL CHECK (sample_qty > 0),
    test_items   TEXT NOT NULL,
    conclusion   VARCHAR(20) NOT NULL DEFAULT 'QUALIFIED' CHECK (conclusion IN ('QUALIFIED', 'UNQUALIFIED', 'PENDING')),
    sampler_name VARCHAR(60) NOT NULL,
    sample_date  DATE NOT NULL DEFAULT CURRENT_DATE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS key_maintenance_catalog (
    id              UUID PRIMARY KEY,
    product_id      UUID NOT NULL UNIQUE REFERENCES products(id) ON DELETE CASCADE,
    basis_reason    TEXT NOT NULL,
    cycle_days      INT NOT NULL DEFAULT 30,
    owner_name      VARCHAR(60) NOT NULL,
    effective_date  DATE NOT NULL DEFAULT CURRENT_DATE,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS device_recoveries (
    id             UUID PRIMARY KEY,
    recovery_no    VARCHAR(60) NOT NULL UNIQUE,
    product_id     UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    batch_no       VARCHAR(80) NOT NULL,
    customer_id    UUID NULL REFERENCES customers(id) ON DELETE SET NULL,
    recovery_qty   NUMERIC(14, 4) NOT NULL DEFAULT 0,
    reason         TEXT NOT NULL,
    disposition    TEXT NULL,
    status         VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'COMPLETED')),
    operator_name  VARCHAR(60) NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS annual_quality_reviews (
    id            UUID PRIMARY KEY,
    review_no     VARCHAR(60) NOT NULL UNIQUE,
    review_year   INT NOT NULL,
    topic         VARCHAR(200) NOT NULL,
    input_summary TEXT NOT NULL,
    action_items  TEXT NULL,
    conclusion    TEXT NULL,
    approver_name VARCHAR(60) NOT NULL,
    status        VARCHAR(20) NOT NULL DEFAULT 'APPROVED',
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- =====================================================================
-- 4. 会计期间结转与运维核算
-- =====================================================================

CREATE TABLE IF NOT EXISTS accounting_periods (
    id            UUID PRIMARY KEY,
    period_code   VARCHAR(20) NOT NULL UNIQUE,
    start_date    DATE NOT NULL,
    end_date      DATE NOT NULL,
    status        VARCHAR(16) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'CLOSED')),
    closed_by     VARCHAR(60) NULL,
    closed_at     TIMESTAMPTZ NULL,
    snapshot_json JSONB NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO accounting_periods (id, period_code, start_date, end_date, status)
VALUES ('00000000-0000-4000-8300-000000002612', '2026-12', '2026-12-01', '2026-12-31', 'OPEN')
ON CONFLICT (period_code) DO NOTHING;

CREATE TABLE IF NOT EXISTS system_backup_logs (
    id            UUID PRIMARY KEY,
    log_no        VARCHAR(60) NOT NULL UNIQUE,
    log_type      VARCHAR(24) NOT NULL CHECK (log_type IN ('RECONCILE', 'BACKUP_EXPORT')),
    status        VARCHAR(20) NOT NULL DEFAULT 'OK',
    summary_json  JSONB NOT NULL,
    operator_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- =====================================================================
-- 5. 审批流定义补充（prod / demo 均幂等种入，零业务演示数据）
-- =====================================================================

INSERT INTO workflow_definitions (id, doc_type, doc_name, qr_code, is_enabled, auto_pass_when_empty, description)
VALUES
    ('00000000-0000-4000-8000-000000000111', 'SALES_CONTRACT', '销售合同审批 (XSHT)', 'XSHT', TRUE, TRUE, '批准后可按余量一键下推销售订单')
ON CONFLICT (doc_type) DO NOTHING;
