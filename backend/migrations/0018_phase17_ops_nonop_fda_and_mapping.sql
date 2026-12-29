-- 华畅医疗器械经营 GSP/ERP — Phase 17: 营业外收支/市场调查/销售排行/标签打印/站内公告/系统治理/省药监上报/金博692表映射中心
-- 严格幂等 CREATE TABLE IF NOT EXISTS。prod 仅种入基础元数据与 692 表映射，严禁写入任何业务测试单据！

-- 1. 营业外收支与资金调拨 (YYSR / YYZC / SRDB / ZCDB)
CREATE TABLE IF NOT EXISTS non_operating_entries (
    id                UUID PRIMARY KEY,
    entry_no          VARCHAR(60) NOT NULL UNIQUE,
    entry_type        VARCHAR(20) NOT NULL CHECK (entry_type IN ('YYSR', 'YYZC', 'SRDB', 'ZCDB')),
    entry_date        DATE NOT NULL DEFAULT CURRENT_DATE,
    account_code      VARCHAR(40) NOT NULL DEFAULT '1002',
    category_name     VARCHAR(100) NOT NULL,
    amount            NUMERIC(14, 2) NOT NULL CHECK (amount > 0),
    partner_name      VARCHAR(200) NULL,
    linked_voucher_id UUID NULL REFERENCES fin_vouchers(id) ON DELETE SET NULL,
    operator_name     VARCHAR(60) NOT NULL,
    remark            TEXT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 2. 市场调查 (SCDC) / 销售排行 (XSPH) / 标签打印 (BQDY) / 晶体条码规则 (JTTXMSZ)
CREATE TABLE IF NOT EXISTS market_surveys (
    id              UUID PRIMARY KEY,
    survey_no       VARCHAR(60) NOT NULL UNIQUE,
    survey_date     DATE NOT NULL DEFAULT CURRENT_DATE,
    competitor_name VARCHAR(160) NOT NULL,
    product_name    VARCHAR(160) NOT NULL,
    comp_price      NUMERIC(14, 2) NOT NULL DEFAULT 0,
    our_price       NUMERIC(14, 2) NOT NULL DEFAULT 0,
    market_feedback TEXT NOT NULL,
    surveyor_name   VARCHAR(60) NOT NULL,
    remark          TEXT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS sales_rank_configs (
    id            UUID PRIMARY KEY,
    config_code   VARCHAR(60) NOT NULL UNIQUE,
    config_name   VARCHAR(160) NOT NULL,
    sort_by       VARCHAR(20) NOT NULL DEFAULT 'amount' CHECK (sort_by IN ('amount', 'qty', 'profit')),
    top_n         INT NOT NULL DEFAULT 20,
    period_label  VARCHAR(40) NOT NULL DEFAULT '本年度',
    is_active     BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS label_print_jobs (
    id            UUID PRIMARY KEY,
    job_no        VARCHAR(60) NOT NULL UNIQUE,
    label_type    VARCHAR(30) NOT NULL DEFAULT 'DEVICE_BARCODE' CHECK (label_type IN ('DEVICE_BARCODE', 'UDI_LABEL', 'BIN_TAG', 'PRICE_TAG')),
    product_id    UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    product_name  VARCHAR(200) NOT NULL,
    spec_model    VARCHAR(120) NULL,
    batch_no      VARCHAR(80) NULL,
    expiry_date   DATE NULL,
    udi_code      VARCHAR(160) NULL,
    bin_code      VARCHAR(40) NULL,
    copies        INT NOT NULL DEFAULT 1,
    printer_name  VARCHAR(80) NULL,
    operator_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS lens_barcode_rules (
    id            UUID PRIMARY KEY,
    rule_code     VARCHAR(60) NOT NULL UNIQUE,
    rule_name     VARCHAR(160) NOT NULL,
    barcode_prefix VARCHAR(40) NULL,
    di_segment    VARCHAR(40) NULL,
    pi_parser_tpl VARCHAR(120) NULL,
    is_active     BOOLEAN NOT NULL DEFAULT TRUE,
    remark        TEXT NULL,
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 3. 站内消息公告 (MSGBUFF / MSGREADBUFF)
CREATE TABLE IF NOT EXISTS internal_messages (
    id           UUID PRIMARY KEY,
    msg_type     VARCHAR(30) NOT NULL DEFAULT 'NOTICE' CHECK (msg_type IN ('NOTICE', 'ALERT', 'TASK', 'POLICY')),
    title        VARCHAR(200) NOT NULL,
    content      TEXT NOT NULL,
    sender_name  VARCHAR(60) NOT NULL,
    target_scope VARCHAR(80) NOT NULL DEFAULT 'ALL',
    is_pinned    BOOLEAN NOT NULL DEFAULT FALSE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS internal_message_reads (
    message_id UUID NOT NULL REFERENCES internal_messages(id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    read_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (message_id, user_id)
);

-- 4. 系统治理与省药监数据上报中心
CREATE TABLE IF NOT EXISTS bill_type_configs (
    id             UUID PRIMARY KEY,
    bill_code      VARCHAR(30) NOT NULL UNIQUE,
    bill_name      VARCHAR(120) NOT NULL,
    prefix         VARCHAR(20) NOT NULL,
    date_format    VARCHAR(20) NOT NULL DEFAULT 'YYYYMMDD',
    seq_digits     INT NOT NULL DEFAULT 4,
    need_approval  BOOLEAN NOT NULL DEFAULT TRUE,
    module_group   VARCHAR(40) NOT NULL DEFAULT '综合',
    is_enabled     BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS company_profile (
    id              UUID PRIMARY KEY,
    profile_key     VARCHAR(20) NOT NULL UNIQUE DEFAULT 'MAIN',
    company_name    VARCHAR(200) NOT NULL,
    short_name      VARCHAR(80) NULL,
    credit_code     VARCHAR(60) NULL,
    legal_person    VARCHAR(60) NULL,
    quality_leader  VARCHAR(60) NULL,
    business_scope  TEXT NULL,
    license_no      VARCHAR(120) NULL,
    filing_no       VARCHAR(120) NULL,
    address         VARCHAR(300) NULL,
    phone           VARCHAR(60) NULL,
    bank_name       VARCHAR(160) NULL,
    bank_account    VARCHAR(80) NULL,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS code_structure_rules (
    id            UUID PRIMARY KEY,
    entity_type   VARCHAR(40) NOT NULL UNIQUE,
    entity_name   VARCHAR(100) NOT NULL,
    mask_pattern  VARCHAR(60) NOT NULL,
    level_count   INT NOT NULL DEFAULT 3,
    separator     VARCHAR(4) NOT NULL DEFAULT '-',
    example_code  VARCHAR(60) NULL,
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS operator_preferences (
    user_id       UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    theme_color   VARCHAR(20) NOT NULL DEFAULT '#0f6e8c',
    table_density VARCHAR(20) NOT NULL DEFAULT 'small',
    default_page  VARCHAR(80) NOT NULL DEFAULT '/dashboard',
    sidebar_open  BOOLEAN NOT NULL DEFAULT TRUE,
    prefs_json    JSONB NOT NULL DEFAULT '{}'::JSONB,
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS other_aux_infos (
    id          UUID PRIMARY KEY,
    info_group  VARCHAR(40) NOT NULL,
    info_code   VARCHAR(60) NOT NULL UNIQUE,
    info_name   VARCHAR(160) NOT NULL,
    info_value  TEXT NULL,
    sort_order  INT NOT NULL DEFAULT 0,
    is_active   BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS fda_report_records (
    id             UUID PRIMARY KEY,
    report_no      VARCHAR(60) NOT NULL UNIQUE,
    report_type    VARCHAR(40) NOT NULL DEFAULT 'PURCHASE_SALES_TRACE',
    period_start   DATE NOT NULL,
    period_end     DATE NOT NULL,
    record_count   INT NOT NULL DEFAULT 0,
    status         VARCHAR(20) NOT NULL DEFAULT 'GENERATED' CHECK (status IN ('GENERATED', 'SUBMITTED', 'ACCEPTED', 'FAILED')),
    xml_payload    TEXT NOT NULL,
    json_payload   JSONB NOT NULL DEFAULT '{}'::JSONB,
    operator_name  VARCHAR(60) NOT NULL,
    submitted_at   TIMESTAMPTZ NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 金博 6.6 全量 692 表 → 本系统 100% 精确映射对照表
CREATE TABLE IF NOT EXISTS jinbo_table_mappings (
    id             UUID PRIMARY KEY,
    jinbo_table    VARCHAR(100) NOT NULL UNIQUE,
    jinbo_rows     INT NOT NULL DEFAULT 0,
    jinbo_cols     INT NOT NULL DEFAULT 0,
    domain_group   VARCHAR(40) NOT NULL,
    pg_tables      VARCHAR(200) NOT NULL,
    api_prefix     VARCHAR(120) NOT NULL,
    frontend_route VARCHAR(120) NOT NULL,
    status         VARCHAR(20) NOT NULL CHECK (status IN ('MAPPED', 'MODERNIZED', 'LEGACY_EXCLUDED')),
    notes          TEXT NULL
);

CREATE INDEX IF NOT EXISTS idx_jinbo_map_domain ON jinbo_table_mappings(domain_group, status);
CREATE INDEX IF NOT EXISTS idx_nonop_type ON non_operating_entries(entry_type, entry_date DESC);
CREATE INDEX IF NOT EXISTS idx_fda_status ON fda_report_records(status, created_at DESC);
