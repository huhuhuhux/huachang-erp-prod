-- 华畅医疗器械经营 GSP/ERP — Sprint 5: 退换货/不合格/销毁 + 不良事件/召回/事故/风险会商 + GSP体系保障 + 往来开票 + 追溯

-- 1. 销售退回申请（QR-038，强制关联原出库单防超退）
CREATE TABLE IF NOT EXISTS sales_return_applies (
    id                   UUID PRIMARY KEY,
    return_no            VARCHAR(60) NOT NULL UNIQUE,
    outbound_id          UUID NOT NULL REFERENCES sales_outbounds(id) ON DELETE RESTRICT,
    outbound_no          VARCHAR(60) NOT NULL,
    customer_id          UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    apply_date           DATE NOT NULL DEFAULT CURRENT_DATE,
    reason               TEXT NOT NULL,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'INSPECTED', 'REJECTED')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    applicant_name       VARCHAR(60) NOT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS sales_return_apply_items (
    id               UUID PRIMARY KEY,
    return_apply_id  UUID NOT NULL REFERENCES sales_return_applies(id) ON DELETE CASCADE,
    outbound_item_id UUID NOT NULL REFERENCES sales_outbound_items(id) ON DELETE RESTRICT,
    product_id       UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_id         UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    batch_no         VARCHAR(80) NOT NULL,
    expiry_date      DATE NOT NULL,
    return_qty       NUMERIC(14, 4) NOT NULL CHECK (return_qty > 0),
    qualified_qty    NUMERIC(14, 4) NOT NULL DEFAULT 0,
    unqualified_qty  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    unit_cost        NUMERIC(14, 4) NOT NULL DEFAULT 0,
    reason           TEXT NULL
);

-- 2. 退换货品清洁消毒记录（QR-037）
CREATE TABLE IF NOT EXISTS return_disinfection_logs (
    id              UUID PRIMARY KEY,
    return_apply_id UUID NOT NULL REFERENCES sales_return_applies(id) ON DELETE CASCADE,
    disinfect_date  DATE NOT NULL DEFAULT CURRENT_DATE,
    method          VARCHAR(120) NOT NULL,
    area_name       VARCHAR(100) NOT NULL DEFAULT '退货消毒区',
    operator_name   VARCHAR(60) NOT NULL,
    note            TEXT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 3. 疑问器械控制 / 不合格报告单（QR-008）
CREATE TABLE IF NOT EXISTS quality_holds (
    id                   UUID PRIMARY KEY,
    hold_no              VARCHAR(60) NOT NULL UNIQUE,
    batch_id             UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id           UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no             VARCHAR(80) NOT NULL,
    qty                  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    reason               TEXT NOT NULL,
    disposition          VARCHAR(30) NOT NULL DEFAULT 'HOLD' CHECK (disposition IN ('HOLD', 'RETURN_SUPPLIER', 'DISPOSAL', 'RELEASE')),
    status               VARCHAR(20) NOT NULL DEFAULT 'LOCKED' CHECK (status IN ('LOCKED', 'PENDING_RELEASE', 'RELEASED', 'DISPOSED')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    reporter_name        VARCHAR(60) NOT NULL,
    comment              TEXT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 4. 不合格器械报损与销毁单（QR-039 双人监销）
CREATE TABLE IF NOT EXISTS product_disposals (
    id                   UUID PRIMARY KEY,
    disposal_no          VARCHAR(60) NOT NULL UNIQUE,
    batch_id             UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id           UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no             VARCHAR(80) NOT NULL,
    qty                  NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    reason               TEXT NOT NULL,
    method               VARCHAR(120) NOT NULL DEFAULT '专业医疗废物无害化销毁',
    location             VARCHAR(150) NOT NULL DEFAULT '指定危废处置点',
    destroyer_name       VARCHAR(60) NOT NULL,
    supervisor_name      VARCHAR(60) NOT NULL,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'POSTED', 'REJECTED')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    posted_at            TIMESTAMPTZ NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 5. 不良事件（QR-019）
CREATE TABLE IF NOT EXISTS adverse_events (
    id            UUID PRIMARY KEY,
    event_no      VARCHAR(60) NOT NULL UNIQUE,
    event_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    severity      VARCHAR(20) NOT NULL DEFAULT 'GENERAL' CHECK (severity IN ('GENERAL', 'SERIOUS', 'DEATH')),
    customer_id   UUID NULL REFERENCES customers(id) ON DELETE SET NULL,
    product_id    UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    batch_no      VARCHAR(80) NULL,
    description   TEXT NOT NULL,
    report_status VARCHAR(30) NOT NULL DEFAULT 'PENDING' CHECK (report_status IN ('PENDING', 'REPORTED', 'CLOSED')),
    conclusion    TEXT NULL,
    reporter_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 6. 召回事件（QR-020 / QR-040）
CREATE TABLE IF NOT EXISTS product_recalls (
    id              UUID PRIMARY KEY,
    recall_no       VARCHAR(60) NOT NULL UNIQUE,
    recall_level    VARCHAR(20) NOT NULL DEFAULT 'LEVEL_2' CHECK (recall_level IN ('LEVEL_1', 'LEVEL_2', 'LEVEL_3')),
    product_id      UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no        VARCHAR(80) NOT NULL,
    reason          TEXT NOT NULL,
    status          VARCHAR(20) NOT NULL DEFAULT 'IN_PROGRESS' CHECK (status IN ('IN_PROGRESS', 'COMPLETED')),
    recovered_qty   NUMERIC(14, 4) NOT NULL DEFAULT 0,
    affected_json   JSONB NULL,
    conclusion      TEXT NULL,
    owner_name      VARCHAR(60) NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 7. 质量事故调查（QR-029） & 风险会商（QR-045）
CREATE TABLE IF NOT EXISTS quality_accidents (
    id            UUID PRIMARY KEY,
    accident_no   VARCHAR(60) NOT NULL UNIQUE,
    occur_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    title         VARCHAR(200) NOT NULL,
    description   TEXT NOT NULL,
    root_cause    TEXT NULL,
    capa_plan     TEXT NULL,
    status        VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'CLOSED')),
    owner_name    VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS risk_consultations (
    id            UUID PRIMARY KEY,
    consult_no    VARCHAR(60) NOT NULL UNIQUE,
    consult_date  DATE NOT NULL DEFAULT CURRENT_DATE,
    attendees     TEXT NOT NULL,
    topic         VARCHAR(200) NOT NULL,
    assessment    TEXT NOT NULL,
    decision      TEXT NULL,
    owner_name    VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 8. GSP 体系保障（文件 / 健康 / 培训 / 设备 / 内审）
CREATE TABLE IF NOT EXISTS qms_documents (
    id          UUID PRIMARY KEY,
    doc_no      VARCHAR(60) NOT NULL UNIQUE,
    doc_name    VARCHAR(200) NOT NULL,
    category    VARCHAR(40) NOT NULL DEFAULT 'SOP',
    version     VARCHAR(20) NOT NULL DEFAULT 'A/0',
    is_external BOOLEAN NOT NULL DEFAULT FALSE,
    status      VARCHAR(20) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'OBSOLETE')),
    issue_date  DATE NOT NULL DEFAULT CURRENT_DATE,
    remark      TEXT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS employee_health_records (
    id          UUID PRIMARY KEY,
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    check_date  DATE NOT NULL,
    hospital    VARCHAR(150) NOT NULL,
    result      VARCHAR(20) NOT NULL DEFAULT 'QUALIFIED' CHECK (result IN ('QUALIFIED', 'ABNORMAL')),
    next_date   DATE NULL,
    remark      TEXT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS training_records (
    id           UUID PRIMARY KEY,
    plan_no      VARCHAR(60) NOT NULL UNIQUE,
    title        VARCHAR(200) NOT NULL,
    train_date   DATE NOT NULL DEFAULT CURRENT_DATE,
    trainer      VARCHAR(80) NOT NULL,
    attendees    TEXT NOT NULL,
    hours        NUMERIC(5, 1) NOT NULL DEFAULT 2.0,
    exam_result  VARCHAR(60) NOT NULL DEFAULT '全员考核合格',
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS equipment (
    id             UUID PRIMARY KEY,
    eq_no          VARCHAR(60) NOT NULL UNIQUE,
    name           VARCHAR(150) NOT NULL,
    model          VARCHAR(100) NULL,
    location       VARCHAR(150) NULL,
    last_cal_date  DATE NULL,
    next_cal_date  DATE NULL,
    status         VARCHAR(20) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'MAINTENANCE', 'SCRAPPED')),
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS internal_audits (
    id           UUID PRIMARY KEY,
    audit_no     VARCHAR(60) NOT NULL UNIQUE,
    audit_date   DATE NOT NULL DEFAULT CURRENT_DATE,
    scope        VARCHAR(200) NOT NULL,
    findings     TEXT NOT NULL,
    capa_status  VARCHAR(20) NOT NULL DEFAULT 'CLOSED' CHECK (capa_status IN ('OPEN', 'CLOSED')),
    auditor_name VARCHAR(60) NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 9. 往来收付款 & 发票登记
CREATE TABLE IF NOT EXISTS finance_payments (
    id            UUID PRIMARY KEY,
    pay_no        VARCHAR(60) NOT NULL UNIQUE,
    direction     VARCHAR(20) NOT NULL CHECK (direction IN ('PAYABLE', 'RECEIVABLE')),
    partner_id    UUID NOT NULL,
    partner_name  VARCHAR(200) NOT NULL,
    ref_doc_no    VARCHAR(80) NULL,
    amount        NUMERIC(14, 2) NOT NULL CHECK (amount > 0),
    pay_method    VARCHAR(40) NOT NULL DEFAULT 'BANK',
    pay_date      DATE NOT NULL DEFAULT CURRENT_DATE,
    remark        TEXT NULL,
    operator_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS finance_invoices (
    id            UUID PRIMARY KEY,
    invoice_no    VARCHAR(80) NOT NULL UNIQUE,
    invoice_code  VARCHAR(80) NULL,
    direction     VARCHAR(20) NOT NULL CHECK (direction IN ('PURCHASE', 'SALES')),
    partner_id    UUID NOT NULL,
    partner_name  VARCHAR(200) NOT NULL,
    amount_taxed  NUMERIC(14, 2) NOT NULL CHECK (amount_taxed > 0),
    tax_rate      NUMERIC(5, 2) NOT NULL DEFAULT 13.00,
    invoice_date  DATE NOT NULL DEFAULT CURRENT_DATE,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
