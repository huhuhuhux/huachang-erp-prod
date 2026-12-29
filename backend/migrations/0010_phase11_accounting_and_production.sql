-- 华畅医疗器械经营 GSP/ERP — Phase 11: 完整财务总账会计系统 + 生产 BOM 与外协全栈

-- =====================================================================
-- 1. 币种、会计科目表、常用摘要、财务凭证
-- =====================================================================

CREATE TABLE IF NOT EXISTS fin_currencies (
    id            UUID PRIMARY KEY,
    code          VARCHAR(10) NOT NULL UNIQUE,
    name          VARCHAR(40) NOT NULL,
    exchange_rate NUMERIC(12, 6) NOT NULL DEFAULT 1.000000,
    is_base       BOOLEAN NOT NULL DEFAULT FALSE,
    is_active     BOOLEAN NOT NULL DEFAULT TRUE
);

INSERT INTO fin_currencies (id, code, name, exchange_rate, is_base)
VALUES
    ('00000000-0000-4000-8400-000000000001', 'CNY', '人民币', 1.000000, TRUE),
    ('00000000-0000-4000-8400-000000000002', 'USD', '美元', 7.200000, FALSE),
    ('00000000-0000-4000-8400-000000000003', 'EUR', '欧元', 7.800000, FALSE)
ON CONFLICT (code) DO NOTHING;

CREATE TABLE IF NOT EXISTS fin_accounts (
    id                UUID PRIMARY KEY,
    code              VARCHAR(30) NOT NULL UNIQUE,
    name              VARCHAR(100) NOT NULL,
    category          VARCHAR(20) NOT NULL CHECK (category IN ('ASSET', 'LIABILITY', 'EQUITY', 'COST', 'INCOME', 'EXPENSE')),
    balance_direction VARCHAR(10) NOT NULL CHECK (balance_direction IN ('DEBIT', 'CREDIT')),
    parent_code       VARCHAR(30) NULL,
    level_no          INT NOT NULL DEFAULT 1,
    aux_type          VARCHAR(40) NULL,
    opening_balance   NUMERIC(16, 2) NOT NULL DEFAULT 0.00,
    is_active         BOOLEAN NOT NULL DEFAULT TRUE,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 幂等预置 48 个中国企业会计准则标准科目（prod / demo 均仅含基础科目定义，期初余额均为 0）
INSERT INTO fin_accounts (id, code, name, category, balance_direction, parent_code, level_no, aux_type)
VALUES
    -- 资产类 (ASSET)
    ('00000000-0000-4000-8500-000000001001', '1001', '库存现金', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001002', '1002', '银行存款', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001012', '1012', '其他货币资金', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001101', '1101', '交易性金融资产', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001121', '1121', '应收票据', 'ASSET', 'DEBIT', NULL, 1, 'CUSTOMER'),
    ('00000000-0000-4000-8500-000000001122', '1122', '应收账款', 'ASSET', 'DEBIT', NULL, 1, 'CUSTOMER'),
    ('00000000-0000-4000-8500-000000001123', '1123', '预付账款', 'ASSET', 'DEBIT', NULL, 1, 'SUPPLIER'),
    ('00000000-0000-4000-8500-000000001221', '1221', '其他应收款', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001231', '1231', '坏账准备', 'ASSET', 'CREDIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001401', '1401', '材料采购', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001402', '1402', '在途物资', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001403', '1403', '原材料', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001405', '1405', '库存商品', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001406', '1406', '发出商品', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001408', '1408', '委托加工物资', 'ASSET', 'DEBIT', NULL, 1, 'SUPPLIER'),
    ('00000000-0000-4000-8500-000000001411', '1411', '周转材料', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001601', '1601', '固定资产', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001602', '1602', '累计折旧', 'ASSET', 'CREDIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001606', '1606', '固定资产清理', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001701', '1701', '无形资产', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001801', '1801', '长期待摊费用', 'ASSET', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000001901', '1901', '待处理财产损溢', 'ASSET', 'DEBIT', NULL, 1, NULL),
    -- 负债类 (LIABILITY)
    ('00000000-0000-4000-8500-000000002001', '2001', '短期借款', 'LIABILITY', 'CREDIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000002201', '2201', '应付票据', 'LIABILITY', 'CREDIT', NULL, 1, 'SUPPLIER'),
    ('00000000-0000-4000-8500-000000002202', '2202', '应付账款', 'LIABILITY', 'CREDIT', NULL, 1, 'SUPPLIER'),
    ('00000000-0000-4000-8500-000000002203', '2203', '预收账款', 'LIABILITY', 'CREDIT', NULL, 1, 'CUSTOMER'),
    ('00000000-0000-4000-8500-000000002211', '2211', '应付职工薪酬', 'LIABILITY', 'CREDIT', NULL, 1, 'EMPLOYEE'),
    ('00000000-0000-4000-8500-000000002221', '2221', '应交税费', 'LIABILITY', 'CREDIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000222101', '2221.01', '应交增值税(进项税额)', 'LIABILITY', 'DEBIT', '2221', 2, NULL),
    ('00000000-0000-4000-8500-000000222102', '2221.02', '应交增值税(销项税额)', 'LIABILITY', 'CREDIT', '2221', 2, NULL),
    ('00000000-0000-4000-8500-000000002231', '2231', '应付利息', 'LIABILITY', 'CREDIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000002241', '2241', '其他应付款', 'LIABILITY', 'CREDIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000002501', '2501', '长期借款', 'LIABILITY', 'CREDIT', NULL, 1, NULL),
    -- 所有者权益类 (EQUITY)
    ('00000000-0000-4000-8500-000000004001', '4001', '实收资本', 'EQUITY', 'CREDIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000004002', '4002', '资本公积', 'EQUITY', 'CREDIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000004101', '4101', '盈余公积', 'EQUITY', 'CREDIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000004103', '4103', '本年利润', 'EQUITY', 'CREDIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000004104', '4104', '利润分配', 'EQUITY', 'CREDIT', NULL, 1, NULL),
    -- 成本类 (COST)
    ('00000000-0000-4000-8500-000000005001', '5001', '生产成本', 'COST', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000005101', '5101', '制造费用', 'COST', 'DEBIT', NULL, 1, NULL),
    -- 损益收入类 (INCOME)
    ('00000000-0000-4000-8500-000000006001', '6001', '主营业务收入', 'INCOME', 'CREDIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000006051', '6051', '其他业务收入', 'INCOME', 'CREDIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000006111', '6111', '投资收益', 'INCOME', 'CREDIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000006301', '6301', '营业外收入', 'INCOME', 'CREDIT', NULL, 1, NULL),
    -- 损益费用类 (EXPENSE)
    ('00000000-0000-4000-8500-000000006401', '6401', '主营业务成本', 'EXPENSE', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000006402', '6402', '其他业务成本', 'EXPENSE', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000006403', '6403', '税金及附加', 'EXPENSE', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000006601', '6601', '销售费用', 'EXPENSE', 'DEBIT', NULL, 1, 'DEPT'),
    ('00000000-0000-4000-8500-000000006602', '6602', '管理费用', 'EXPENSE', 'DEBIT', NULL, 1, 'DEPT'),
    ('00000000-0000-4000-8500-000000006603', '6603', '财务费用', 'EXPENSE', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000006711', '6711', '营业外支出', 'EXPENSE', 'DEBIT', NULL, 1, NULL),
    ('00000000-0000-4000-8500-000000006801', '6801', '所得税费用', 'EXPENSE', 'DEBIT', NULL, 1, NULL)
ON CONFLICT (code) DO NOTHING;

CREATE TABLE IF NOT EXISTS fin_voucher_summaries (
    id         UUID PRIMARY KEY,
    text       VARCHAR(200) NOT NULL UNIQUE,
    sort_order INT NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS fin_vouchers (
    id               UUID PRIMARY KEY,
    voucher_no       VARCHAR(60) NOT NULL UNIQUE,
    period_code      VARCHAR(10) NOT NULL DEFAULT '2026-12',
    voucher_type     VARCHAR(10) NOT NULL DEFAULT '记',
    voucher_date     DATE NOT NULL DEFAULT CURRENT_DATE,
    attachment_count INT NOT NULL DEFAULT 0,
    total_debit      NUMERIC(16, 2) NOT NULL DEFAULT 0,
    total_credit     NUMERIC(16, 2) NOT NULL DEFAULT 0,
    status           VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'REVIEWED', 'POSTED', 'VOID')),
    source_doc_type  VARCHAR(40) NULL,
    source_doc_no    VARCHAR(60) NULL,
    maker_name       VARCHAR(60) NOT NULL,
    reviewer_name    VARCHAR(60) NULL,
    poster_name      VARCHAR(60) NULL,
    reviewed_at      TIMESTAMPTZ NULL,
    posted_at        TIMESTAMPTZ NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS fin_voucher_lines (
    id            UUID PRIMARY KEY,
    voucher_id    UUID NOT NULL REFERENCES fin_vouchers(id) ON DELETE CASCADE,
    line_no       INT NOT NULL,
    summary       VARCHAR(200) NOT NULL,
    account_code  VARCHAR(30) NOT NULL REFERENCES fin_accounts(code) ON DELETE RESTRICT,
    debit_amount  NUMERIC(16, 2) NOT NULL DEFAULT 0,
    credit_amount NUMERIC(16, 2) NOT NULL DEFAULT 0,
    partner_name  VARCHAR(160) NULL,
    dept_name     VARCHAR(80) NULL
);

-- =====================================================================
-- 2. 出纳日记账、固定资产与折旧、工资管理
-- =====================================================================

CREATE TABLE IF NOT EXISTS fin_cashier_entries (
    id                UUID PRIMARY KEY,
    entry_no          VARCHAR(60) NOT NULL UNIQUE,
    entry_date        DATE NOT NULL DEFAULT CURRENT_DATE,
    account_code      VARCHAR(30) NOT NULL DEFAULT '1002' REFERENCES fin_accounts(code),
    category          VARCHAR(60) NOT NULL DEFAULT '日常收支',
    summary           VARCHAR(200) NOT NULL,
    income_amount     NUMERIC(16, 2) NOT NULL DEFAULT 0,
    expense_amount    NUMERIC(16, 2) NOT NULL DEFAULT 0,
    balance_after     NUMERIC(16, 2) NOT NULL DEFAULT 0,
    operator_name     VARCHAR(60) NOT NULL,
    linked_voucher_id UUID NULL REFERENCES fin_vouchers(id) ON DELETE SET NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS fin_fixed_assets (
    id                       UUID PRIMARY KEY,
    asset_code               VARCHAR(40) NOT NULL UNIQUE,
    name                     VARCHAR(120) NOT NULL,
    category                 VARCHAR(60) NOT NULL DEFAULT '电子与冷链设备',
    location                 VARCHAR(80) NULL,
    purchase_date            DATE NOT NULL DEFAULT CURRENT_DATE,
    original_value           NUMERIC(16, 2) NOT NULL CHECK (original_value > 0),
    residual_rate            NUMERIC(5, 4) NOT NULL DEFAULT 0.0500,
    useful_months            INT NOT NULL DEFAULT 60 CHECK (useful_months > 0),
    accumulated_depreciation NUMERIC(16, 2) NOT NULL DEFAULT 0,
    net_value                NUMERIC(16, 2) NOT NULL DEFAULT 0,
    expense_account_code     VARCHAR(30) NOT NULL DEFAULT '6602',
    depreciation_method      VARCHAR(24) NOT NULL DEFAULT 'STRAIGHT_LINE',
    status                   VARCHAR(20) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'DISPOSED')),
    created_at               TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS fin_depreciation_logs (
    id                UUID PRIMARY KEY,
    asset_id          UUID NOT NULL REFERENCES fin_fixed_assets(id) ON DELETE CASCADE,
    period_code       VARCHAR(10) NOT NULL,
    amount            NUMERIC(16, 2) NOT NULL,
    after_accumulated NUMERIC(16, 2) NOT NULL,
    after_net         NUMERIC(16, 2) NOT NULL,
    linked_voucher_id UUID NULL REFERENCES fin_vouchers(id) ON DELETE SET NULL,
    operator_name     VARCHAR(60) NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS fin_payroll_sheets (
    id                UUID PRIMARY KEY,
    sheet_no          VARCHAR(60) NOT NULL UNIQUE,
    period_code       VARCHAR(10) NOT NULL,
    title             VARCHAR(120) NOT NULL,
    total_gross       NUMERIC(16, 2) NOT NULL DEFAULT 0,
    total_deduction   NUMERIC(16, 2) NOT NULL DEFAULT 0,
    total_net         NUMERIC(16, 2) NOT NULL DEFAULT 0,
    status            VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'VOUCHERED')),
    linked_voucher_id UUID NULL REFERENCES fin_vouchers(id) ON DELETE SET NULL,
    operator_name     VARCHAR(60) NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS fin_payroll_items (
    id               UUID PRIMARY KEY,
    sheet_id         UUID NOT NULL REFERENCES fin_payroll_sheets(id) ON DELETE CASCADE,
    user_id          UUID NULL REFERENCES users(id) ON DELETE SET NULL,
    employee_name    VARCHAR(60) NOT NULL,
    dept_name        VARCHAR(80) NULL,
    base_salary      NUMERIC(14, 2) NOT NULL DEFAULT 0,
    performance_pay  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    piece_rate_pay   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    social_deduction NUMERIC(14, 2) NOT NULL DEFAULT 0,
    gross_pay        NUMERIC(14, 2) NOT NULL DEFAULT 0,
    net_pay          NUMERIC(14, 2) NOT NULL DEFAULT 0
);

-- =====================================================================
-- 3. 生产 BOM 递归树、制造与外协全栈
-- =====================================================================

CREATE TABLE IF NOT EXISTS bom_headers (
    id         UUID PRIMARY KEY,
    bom_code   VARCHAR(40) NOT NULL UNIQUE,
    product_id UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    version    VARCHAR(20) NOT NULL DEFAULT 'V1.0',
    base_qty   NUMERIC(14, 4) NOT NULL DEFAULT 1.0000 CHECK (base_qty > 0),
    status     VARCHAR(20) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    remark     TEXT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS bom_items (
    id                   UUID PRIMARY KEY,
    bom_id               UUID NOT NULL REFERENCES bom_headers(id) ON DELETE CASCADE,
    component_product_id UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    qty_per_base         NUMERIC(14, 4) NOT NULL CHECK (qty_per_base > 0),
    scrap_rate           NUMERIC(6, 4) NOT NULL DEFAULT 0.0000,
    remark               TEXT NULL
);

CREATE TABLE IF NOT EXISTS production_orders (
    id            UUID PRIMARY KEY,
    order_no      VARCHAR(60) NOT NULL UNIQUE,
    product_id    UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    bom_id        UUID NULL REFERENCES bom_headers(id) ON DELETE SET NULL,
    plan_qty      NUMERIC(14, 4) NOT NULL CHECK (plan_qty > 0),
    completed_qty NUMERIC(14, 4) NOT NULL DEFAULT 0,
    workshop      VARCHAR(80) NOT NULL DEFAULT '装配一车间',
    start_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    due_date      DATE NULL,
    status        VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'RELEASED', 'IN_PROGRESS', 'COMPLETED', 'CLOSED')),
    creator_name  VARCHAR(60) NOT NULL,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS material_decompositions (
    id            UUID PRIMARY KEY,
    decomp_no     VARCHAR(60) NOT NULL UNIQUE,
    order_id      UUID NOT NULL REFERENCES production_orders(id) ON DELETE CASCADE,
    bom_id        UUID NULL REFERENCES bom_headers(id) ON DELETE SET NULL,
    items_json    JSONB NOT NULL,
    operator_name VARCHAR(60) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS production_material_issues (
    id            UUID PRIMARY KEY,
    issue_no      VARCHAR(60) NOT NULL UNIQUE,
    order_id      UUID NOT NULL REFERENCES production_orders(id) ON DELETE RESTRICT,
    issue_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    operator_name VARCHAR(60) NOT NULL,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS production_material_issue_items (
    id          UUID PRIMARY KEY,
    issue_id    UUID NOT NULL REFERENCES production_material_issues(id) ON DELETE CASCADE,
    batch_id    UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id  UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no    VARCHAR(80) NOT NULL,
    expiry_date DATE NOT NULL,
    qty         NUMERIC(14, 4) NOT NULL CHECK (qty > 0)
);

CREATE TABLE IF NOT EXISTS production_receipts (
    id              UUID PRIMARY KEY,
    receipt_no      VARCHAR(60) NOT NULL UNIQUE,
    order_id        UUID NOT NULL REFERENCES production_orders(id) ON DELETE RESTRICT,
    product_id      UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_id        UUID NULL REFERENCES inventory_batches(id) ON DELETE SET NULL,
    batch_no        VARCHAR(80) NOT NULL,
    production_date DATE NOT NULL DEFAULT CURRENT_DATE,
    expiry_date     DATE NOT NULL,
    udi_code        VARCHAR(120) NULL,
    qty             NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    unit_cost       NUMERIC(14, 4) NOT NULL DEFAULT 0,
    inspect_result  VARCHAR(20) NOT NULL DEFAULT 'QUALIFIED' CHECK (inspect_result IN ('QUALIFIED', 'UNQUALIFIED')),
    inspector_name  VARCHAR(60) NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS outsource_orders (
    id             UUID PRIMARY KEY,
    doc_no         VARCHAR(60) NOT NULL UNIQUE,
    doc_type       VARCHAR(20) NOT NULL CHECK (doc_type IN ('ISSUE', 'RECEIPT', 'RETURN')),
    supplier_id    UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    processing_fee NUMERIC(14, 2) NOT NULL DEFAULT 0,
    doc_date       DATE NOT NULL DEFAULT CURRENT_DATE,
    operator_name  VARCHAR(60) NOT NULL,
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS outsource_order_items (
    id           UUID PRIMARY KEY,
    outsource_id UUID NOT NULL REFERENCES outsource_orders(id) ON DELETE CASCADE,
    batch_id     UUID NULL REFERENCES inventory_batches(id) ON DELETE SET NULL,
    product_id   UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no     VARCHAR(80) NOT NULL,
    expiry_date  DATE NOT NULL,
    qty          NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    unit_cost    NUMERIC(14, 4) NOT NULL DEFAULT 0
);
