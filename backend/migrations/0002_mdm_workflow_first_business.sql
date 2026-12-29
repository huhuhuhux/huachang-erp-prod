-- 华畅医疗器械经营 GSP/ERP — Sprint 2: 基础主数据与资质 + 统一审批引擎 + 首营全闭环

-- 1. 数据字典
CREATE TABLE IF NOT EXISTS dicts (
    id          UUID PRIMARY KEY,
    code        VARCHAR(60) NOT NULL UNIQUE,
    name        VARCHAR(100) NOT NULL,
    description TEXT NULL,
    is_system   BOOLEAN NOT NULL DEFAULT FALSE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS dict_items (
    id          UUID PRIMARY KEY,
    dict_id     UUID NOT NULL REFERENCES dicts(id) ON DELETE CASCADE,
    item_code   VARCHAR(60) NOT NULL,
    item_label  VARCHAR(120) NOT NULL,
    sort_order  INT NOT NULL DEFAULT 0,
    extra_json  JSONB NULL,
    is_active   BOOLEAN NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (dict_id, item_code)
);

CREATE INDEX IF NOT EXISTS idx_dict_items_dict ON dict_items(dict_id, sort_order);

-- 2. 本企业证照
CREATE TABLE IF NOT EXISTS company_licenses (
    id            UUID PRIMARY KEY,
    license_type  VARCHAR(60) NOT NULL,
    license_name  VARCHAR(150) NOT NULL,
    license_no    VARCHAR(120) NOT NULL,
    issuer        VARCHAR(150) NULL,
    issue_date    DATE NULL,
    expiry_date   DATE NULL,
    warn_days     INT NOT NULL DEFAULT 90,
    scope_text    TEXT NULL,
    status        VARCHAR(20) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'EXPIRED', 'INACTIVE')),
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 3. 生产厂家
CREATE TABLE IF NOT EXISTS manufacturers (
    id                    UUID PRIMARY KEY,
    code                  VARCHAR(50) NOT NULL UNIQUE,
    name                  VARCHAR(200) NOT NULL,
    short_name            VARCHAR(100) NULL,
    address               TEXT NULL,
    contact_name          VARCHAR(80) NULL,
    contact_phone         VARCHAR(50) NULL,
    license_no            VARCHAR(120) NULL,
    license_expiry        DATE NULL,
    license_warn_days     INT NOT NULL DEFAULT 90,
    first_business_status VARCHAR(20) NOT NULL DEFAULT 'APPROVED' CHECK (first_business_status IN ('APPROVED', 'PENDING', 'REJECTED', 'STOPPED')),
    remark                TEXT NULL,
    is_active             BOOLEAN NOT NULL DEFAULT TRUE,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 4. 器械品种档案（纯医疗器械 GSP 建模，零无关垃圾字段）
CREATE TABLE IF NOT EXISTS products (
    id                    UUID PRIMARY KEY,
    code                  VARCHAR(50) NOT NULL UNIQUE,
    name                  VARCHAR(200) NOT NULL,
    generic_name          VARCHAR(200) NULL,
    spec                  VARCHAR(150) NULL,
    model                 VARCHAR(150) NULL,
    unit                  VARCHAR(30) NOT NULL DEFAULT '盒',
    category_code         VARCHAR(60) NULL,
    manufacturer_id       UUID NULL REFERENCES manufacturers(id) ON DELETE RESTRICT,
    registrant_name       VARCHAR(200) NULL,
    reg_cert_no           VARCHAR(120) NULL,
    reg_cert_expiry       DATE NULL,
    reg_cert_warn_days    INT NOT NULL DEFAULT 90,
    di_code               VARCHAR(100) NULL,
    storage_condition     VARCHAR(40) NOT NULL DEFAULT 'NORMAL',
    is_cold_chain         BOOLEAN NOT NULL DEFAULT FALSE,
    is_key_maintenance    BOOLEAN NOT NULL DEFAULT FALSE,
    is_implantable        BOOLEAN NOT NULL DEFAULT FALSE,
    shelf_life_months     INT NULL,
    expiry_near_days      INT NOT NULL DEFAULT 180,
    purchase_price        NUMERIC(14, 2) NULL,
    sale_price            NUMERIC(14, 2) NULL,
    first_business_status VARCHAR(20) NOT NULL DEFAULT 'APPROVED' CHECK (first_business_status IN ('APPROVED', 'PENDING', 'REJECTED')),
    remark                TEXT NULL,
    is_active             BOOLEAN NOT NULL DEFAULT TRUE,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_products_name ON products(name);
CREATE INDEX IF NOT EXISTS idx_products_reg_cert ON products(reg_cert_no);
CREATE INDEX IF NOT EXISTS idx_products_manufacturer ON products(manufacturer_id);

-- 5. 供应商档案
CREATE TABLE IF NOT EXISTS suppliers (
    id                    UUID PRIMARY KEY,
    code                  VARCHAR(50) NOT NULL UNIQUE,
    name                  VARCHAR(200) NOT NULL,
    credit_code           VARCHAR(80) NULL,
    address               TEXT NULL,
    contact_name          VARCHAR(80) NULL,
    contact_phone         VARCHAR(50) NULL,
    bank_name             VARCHAR(150) NULL,
    bank_account          VARCHAR(80) NULL,
    biz_license_no        VARCHAR(120) NULL,
    biz_license_expiry    DATE NULL,
    med_license_no        VARCHAR(120) NULL,
    med_license_expiry    DATE NULL,
    license_warn_days     INT NOT NULL DEFAULT 90,
    has_delivery_note_sample BOOLEAN NOT NULL DEFAULT FALSE,
    sales_rep_name        VARCHAR(80) NULL,
    sales_rep_id_card     VARCHAR(40) NULL,
    sales_rep_auth_expiry DATE NULL,
    quality_rating        VARCHAR(20) NOT NULL DEFAULT 'A',
    first_business_status VARCHAR(20) NOT NULL DEFAULT 'APPROVED' CHECK (first_business_status IN ('APPROVED', 'PENDING', 'REJECTED')),
    business_scope        TEXT NULL,
    remark                TEXT NULL,
    is_active             BOOLEAN NOT NULL DEFAULT TRUE,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 6. 购货者 / 客户档案
CREATE TABLE IF NOT EXISTS customers (
    id                    UUID PRIMARY KEY,
    code                  VARCHAR(50) NOT NULL UNIQUE,
    name                  VARCHAR(200) NOT NULL,
    customer_type         VARCHAR(40) NOT NULL DEFAULT 'HOSPITAL' CHECK (customer_type IN ('HOSPITAL', 'DISTRIBUTOR', 'MANUFACTURER', 'RESEARCH', 'OTHER')),
    credit_code           VARCHAR(80) NULL,
    address               TEXT NULL,
    shipping_address      TEXT NULL,
    invoice_info          TEXT NULL,
    contact_name          VARCHAR(80) NULL,
    contact_phone         VARCHAR(50) NULL,
    biz_license_no        VARCHAR(120) NULL,
    biz_license_expiry    DATE NULL,
    med_license_no        VARCHAR(120) NULL,
    med_license_expiry    DATE NULL,
    license_warn_days     INT NOT NULL DEFAULT 90,
    usage_requirement     TEXT NULL,
    credit_limit          NUMERIC(14, 2) NOT NULL DEFAULT 0,
    payment_days          INT NOT NULL DEFAULT 30,
    first_business_status VARCHAR(20) NOT NULL DEFAULT 'APPROVED' CHECK (first_business_status IN ('APPROVED', 'PENDING', 'REJECTED')),
    remark                TEXT NULL,
    is_active             BOOLEAN NOT NULL DEFAULT TRUE,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 7. 承运商档案
CREATE TABLE IF NOT EXISTS carriers (
    id                      UUID PRIMARY KEY,
    code                    VARCHAR(50) NOT NULL UNIQUE,
    name                    VARCHAR(200) NOT NULL,
    contact_name            VARCHAR(80) NULL,
    contact_phone           VARCHAR(50) NULL,
    biz_license_no          VARCHAR(120) NULL,
    biz_license_expiry      DATE NULL,
    transport_license_no    VARCHAR(120) NULL,
    transport_license_expiry DATE NULL,
    license_warn_days       INT NOT NULL DEFAULT 90,
    transport_mode          VARCHAR(60) NOT NULL DEFAULT 'NORMAL',
    first_business_status   VARCHAR(20) NOT NULL DEFAULT 'APPROVED' CHECK (first_business_status IN ('APPROVED', 'PENDING', 'REJECTED')),
    remark                  TEXT NULL,
    is_active               BOOLEAN NOT NULL DEFAULT TRUE,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 8. 仓库与质量分区（黄/绿/红三色标识）
CREATE TABLE IF NOT EXISTS warehouses (
    id          UUID PRIMARY KEY,
    code        VARCHAR(30) NOT NULL UNIQUE,
    name        VARCHAR(100) NOT NULL,
    address     TEXT NULL,
    manager_id  UUID NULL REFERENCES users(id) ON DELETE SET NULL,
    is_active   BOOLEAN NOT NULL DEFAULT TRUE,
    remark      TEXT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS warehouse_zones (
    id            UUID PRIMARY KEY,
    warehouse_id  UUID NOT NULL REFERENCES warehouses(id) ON DELETE CASCADE,
    code          VARCHAR(40) NOT NULL,
    name          VARCHAR(100) NOT NULL,
    zone_type     VARCHAR(30) NOT NULL CHECK (zone_type IN ('PENDING_INSPECT', 'QUALIFIED', 'SHIPPING', 'RETURN', 'UNQUALIFIED')),
    color_label   VARCHAR(16) NOT NULL CHECK (color_label IN ('GREEN', 'YELLOW', 'RED')),
    is_sellable   BOOLEAN NOT NULL DEFAULT FALSE,
    temp_min_c    NUMERIC(5, 1) NULL,
    temp_max_c    NUMERIC(5, 1) NULL,
    sort_order    INT NOT NULL DEFAULT 0,
    is_active     BOOLEAN NOT NULL DEFAULT TRUE,
    remark        TEXT NULL,
    UNIQUE (warehouse_id, code)
);

-- 9. 统一电子附件表
CREATE TABLE IF NOT EXISTS attachments (
    id               UUID PRIMARY KEY,
    entity_type      VARCHAR(40) NOT NULL,
    entity_id        UUID NOT NULL,
    attach_type_code VARCHAR(60) NOT NULL,
    original_name    VARCHAR(255) NOT NULL,
    stored_path      TEXT NOT NULL,
    mime_type        VARCHAR(120) NULL,
    file_size        BIGINT NOT NULL DEFAULT 0,
    uploaded_by      UUID NULL REFERENCES users(id) ON DELETE SET NULL,
    uploaded_by_name VARCHAR(60) NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_attachments_entity ON attachments(entity_type, entity_id);

-- 10. 统一可视化审批引擎
CREATE TABLE IF NOT EXISTS workflow_definitions (
    id                   UUID PRIMARY KEY,
    doc_type             VARCHAR(60) NOT NULL UNIQUE,
    doc_name             VARCHAR(120) NOT NULL,
    qr_code              VARCHAR(40) NULL,
    is_enabled           BOOLEAN NOT NULL DEFAULT TRUE,
    auto_pass_when_empty BOOLEAN NOT NULL DEFAULT TRUE,
    description          TEXT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS workflow_nodes (
    id             UUID PRIMARY KEY,
    definition_id  UUID NOT NULL REFERENCES workflow_definitions(id) ON DELETE CASCADE,
    step_order     INT NOT NULL,
    node_name      VARCHAR(120) NOT NULL,
    approver_type  VARCHAR(20) NOT NULL CHECK (approver_type IN ('POSITION', 'ROLE', 'USER')),
    approver_id    UUID NOT NULL,
    condition_json JSONB NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_workflow_nodes_def ON workflow_nodes(definition_id, step_order);

CREATE TABLE IF NOT EXISTS workflow_instances (
    id                UUID PRIMARY KEY,
    doc_type          VARCHAR(60) NOT NULL,
    doc_id            UUID NOT NULL,
    doc_no            VARCHAR(80) NOT NULL,
    title             VARCHAR(200) NOT NULL,
    applicant_id      UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    applicant_name    VARCHAR(60) NOT NULL,
    applicant_dept_id UUID NULL,
    status            VARCHAR(20) NOT NULL CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'REJECTED', 'RETURNED', 'VOID')),
    current_step      INT NOT NULL DEFAULT 0,
    total_steps       INT NOT NULL DEFAULT 0,
    auto_passed       BOOLEAN NOT NULL DEFAULT FALSE,
    submitted_at      TIMESTAMPTZ NULL,
    finished_at       TIMESTAMPTZ NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_wf_instances_doc ON workflow_instances(doc_type, doc_id);
CREATE INDEX IF NOT EXISTS idx_wf_instances_status ON workflow_instances(status);
CREATE INDEX IF NOT EXISTS idx_wf_instances_applicant ON workflow_instances(applicant_id);

CREATE TABLE IF NOT EXISTS workflow_tasks (
    id               UUID PRIMARY KEY,
    instance_id      UUID NOT NULL REFERENCES workflow_instances(id) ON DELETE CASCADE,
    step_order       INT NOT NULL,
    node_name        VARCHAR(120) NOT NULL,
    assignee_user_id UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    status           VARCHAR(20) NOT NULL CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'RETURNED', 'SKIPPED', 'CANCELLED')),
    comment          TEXT NULL,
    acted_at         TIMESTAMPTZ NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_wf_tasks_assignee_status ON workflow_tasks(assignee_user_id, status);
CREATE INDEX IF NOT EXISTS idx_wf_tasks_instance ON workflow_tasks(instance_id, step_order);

-- 11. 统一首营申请表（QR-033 / 034 / 035 / 042）
CREATE TABLE IF NOT EXISTS first_business_applications (
    id                   UUID PRIMARY KEY,
    app_no               VARCHAR(60) NOT NULL UNIQUE,
    app_type             VARCHAR(20) NOT NULL CHECK (app_type IN ('SUPPLIER', 'PRODUCT', 'CUSTOMER', 'CARRIER')),
    title                VARCHAR(200) NOT NULL,
    applicant_id         UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    applicant_name       VARCHAR(60) NOT NULL,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'REJECTED', 'RETURNED', 'VOID')),
    payload_json         JSONB NOT NULL,
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    linked_entity_id     UUID NULL,
    remark               TEXT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_fb_apps_type_status ON first_business_applications(app_type, status);

-- 12. 供方年度质量评价表（QR-011）
CREATE TABLE IF NOT EXISTS supplier_evaluations (
    id                    UUID PRIMARY KEY,
    eval_no               VARCHAR(60) NOT NULL UNIQUE,
    supplier_id           UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    eval_year             INT NOT NULL,
    accept_rate_score     NUMERIC(5, 2) NOT NULL DEFAULT 20,
    delivery_score        NUMERIC(5, 2) NOT NULL DEFAULT 15,
    quality_score         NUMERIC(5, 2) NOT NULL DEFAULT 20,
    price_score           NUMERIC(5, 2) NOT NULL DEFAULT 15,
    service_score         NUMERIC(5, 2) NOT NULL DEFAULT 15,
    license_change_score  NUMERIC(5, 2) NOT NULL DEFAULT 10,
    adverse_event_score   NUMERIC(5, 2) NOT NULL DEFAULT 5,
    total_score           NUMERIC(5, 2) NOT NULL,
    conclusion            VARCHAR(30) NOT NULL CHECK (conclusion IN ('QUALIFIED', 'RECTIFY', 'DISQUALIFIED')),
    evaluator_id          UUID NULL REFERENCES users(id) ON DELETE SET NULL,
    evaluator_name        VARCHAR(60) NULL,
    eval_date             DATE NOT NULL DEFAULT CURRENT_DATE,
    comment               TEXT NULL,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
