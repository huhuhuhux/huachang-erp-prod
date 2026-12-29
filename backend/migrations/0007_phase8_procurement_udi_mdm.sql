-- 华畅医疗器械经营 GSP/ERP — Phase 8: 采购全流程 + 价格记忆 + 库存限量 + UDI/条码核销 + 证照对照与税收编码

-- =====================================================================
-- 1. 采购前置与例外单据
-- =====================================================================

-- 1.1 采购计划 (JHJH / PHJH)
CREATE TABLE IF NOT EXISTS purchase_plans (
    id                   UUID PRIMARY KEY,
    plan_no              VARCHAR(60) NOT NULL UNIQUE,
    plan_type            VARCHAR(20) NOT NULL DEFAULT 'REGULAR' CHECK (plan_type IN ('REGULAR', 'TEMP')),
    plan_date            DATE NOT NULL DEFAULT CURRENT_DATE,
    dept_name            VARCHAR(100) NULL,
    planner_name         VARCHAR(60) NOT NULL,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'CONVERTED', 'RETURNED', 'REJECTED', 'VOID')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    remark               TEXT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS purchase_plan_items (
    id                    UUID PRIMARY KEY,
    plan_id               UUID NOT NULL REFERENCES purchase_plans(id) ON DELETE CASCADE,
    product_id            UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    suggested_supplier_id UUID NULL REFERENCES suppliers(id) ON DELETE SET NULL,
    plan_qty              NUMERIC(14, 4) NOT NULL CHECK (plan_qty > 0),
    est_unit_price        NUMERIC(14, 4) NOT NULL DEFAULT 0,
    required_date         DATE NULL,
    converted_qty         NUMERIC(14, 4) NOT NULL DEFAULT 0,
    remark                TEXT NULL
);

-- 1.2 采购询价 (JHXJ)
CREATE TABLE IF NOT EXISTS purchase_inquiries (
    id           UUID PRIMARY KEY,
    inquiry_no   VARCHAR(60) NOT NULL UNIQUE,
    plan_id      UUID NULL REFERENCES purchase_plans(id) ON DELETE SET NULL,
    supplier_id  UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    inquiry_date DATE NOT NULL DEFAULT CURRENT_DATE,
    valid_until  DATE NULL,
    status       VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'QUOTED', 'SELECTED', 'CONVERTED', 'VOID')),
    buyer_name   VARCHAR(60) NULL,
    remark       TEXT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS purchase_inquiry_items (
    id            UUID PRIMARY KEY,
    inquiry_id    UUID NOT NULL REFERENCES purchase_inquiries(id) ON DELETE CASCADE,
    product_id    UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    qty           NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    quoted_price  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    tax_rate      NUMERIC(5, 2) NOT NULL DEFAULT 13.00,
    delivery_days INT NOT NULL DEFAULT 7,
    remark        TEXT NULL
);

-- 1.3 采购合同 (JHHT)
CREATE TABLE IF NOT EXISTS purchase_contracts (
    id                   UUID PRIMARY KEY,
    contract_no          VARCHAR(60) NOT NULL UNIQUE,
    title                VARCHAR(200) NOT NULL,
    supplier_id          UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    sign_date            DATE NOT NULL DEFAULT CURRENT_DATE,
    start_date           DATE NOT NULL,
    end_date             DATE NOT NULL,
    total_amount         NUMERIC(14, 2) NOT NULL DEFAULT 0,
    payment_terms        VARCHAR(200) NULL,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'ACTIVE', 'RETURNED', 'REJECTED', 'EXPIRED', 'TERMINATED')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    owner_name           VARCHAR(60) NULL,
    remark               TEXT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS purchase_contract_items (
    id           UUID PRIMARY KEY,
    contract_id  UUID NOT NULL REFERENCES purchase_contracts(id) ON DELETE CASCADE,
    product_id   UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    contract_qty NUMERIC(14, 4) NOT NULL CHECK (contract_qty > 0),
    ordered_qty  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    unit_price   NUMERIC(14, 4) NOT NULL DEFAULT 0,
    tax_rate     NUMERIC(5, 2) NOT NULL DEFAULT 13.00,
    remark       TEXT NULL
);

-- 1.4 采购拒收报告单 (JSLJ)
CREATE TABLE IF NOT EXISTS purchase_rejections (
    id           UUID PRIMARY KEY,
    reject_no    VARCHAR(60) NOT NULL UNIQUE,
    receipt_id   UUID NULL REFERENCES purchase_receipts(id) ON DELETE SET NULL,
    supplier_id  UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    reject_date  DATE NOT NULL DEFAULT CURRENT_DATE,
    reason       TEXT NOT NULL,
    handler_name VARCHAR(60) NOT NULL,
    status       VARCHAR(20) NOT NULL DEFAULT 'CONFIRMED',
    remark       TEXT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS purchase_rejection_items (
    id            UUID PRIMARY KEY,
    rejection_id  UUID NOT NULL REFERENCES purchase_rejections(id) ON DELETE CASCADE,
    product_id    UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no      VARCHAR(80) NULL,
    expiry_date   DATE NULL,
    reject_qty    NUMERIC(14, 4) NOT NULL CHECK (reject_qty > 0),
    unit_price    NUMERIC(14, 4) NOT NULL DEFAULT 0,
    reject_reason TEXT NULL
);

-- 1.5 采购退回申请 (JTSQ)
CREATE TABLE IF NOT EXISTS purchase_return_applies (
    id                   UUID PRIMARY KEY,
    apply_no             VARCHAR(60) NOT NULL UNIQUE,
    supplier_id          UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    apply_date           DATE NOT NULL DEFAULT CURRENT_DATE,
    reason               TEXT NOT NULL,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'CONVERTED', 'RETURNED', 'REJECTED')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    linked_return_id     UUID NULL REFERENCES purchase_returns(id) ON DELETE SET NULL,
    applicant_name       VARCHAR(60) NOT NULL,
    remark               TEXT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS purchase_return_apply_items (
    id         UUID PRIMARY KEY,
    apply_id   UUID NOT NULL REFERENCES purchase_return_applies(id) ON DELETE CASCADE,
    batch_id   UUID NOT NULL REFERENCES inventory_batches(id) ON DELETE RESTRICT,
    product_id UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no   VARCHAR(80) NOT NULL,
    return_qty NUMERIC(14, 4) NOT NULL CHECK (return_qty > 0),
    reason     TEXT NULL
);

-- 1.6 采购退补单 (JHBT)
CREATE TABLE IF NOT EXISTS purchase_price_adjustments (
    id                UUID PRIMARY KEY,
    adj_no            VARCHAR(60) NOT NULL UNIQUE,
    supplier_id       UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    adj_type          VARCHAR(20) NOT NULL CHECK (adj_type IN ('SUPPLEMENT', 'REBATE')),
    adj_date          DATE NOT NULL DEFAULT CURRENT_DATE,
    total_diff_amount NUMERIC(14, 2) NOT NULL DEFAULT 0,
    status            VARCHAR(20) NOT NULL DEFAULT 'POSTED',
    operator_name     VARCHAR(60) NOT NULL,
    remark            TEXT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS purchase_price_adjustment_items (
    id          UUID PRIMARY KEY,
    adj_id      UUID NOT NULL REFERENCES purchase_price_adjustments(id) ON DELETE CASCADE,
    product_id  UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    ref_po_no   VARCHAR(60) NULL,
    qty         NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    diff_price  NUMERIC(14, 4) NOT NULL,
    diff_amount NUMERIC(14, 2) NOT NULL,
    remark      TEXT NULL
);

-- 1.7 直调医疗器械采购与进货查验记录 (GSPJL209 / GSPJL210)
CREATE TABLE IF NOT EXISTS direct_ship_purchases (
    id             UUID PRIMARY KEY,
    direct_no      VARCHAR(60) NOT NULL UNIQUE,
    supplier_id    UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    customer_id    UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    product_id     UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no       VARCHAR(80) NOT NULL,
    prod_date      DATE NULL,
    expiry_date    DATE NOT NULL,
    udi_code       VARCHAR(160) NULL,
    qty            NUMERIC(14, 4) NOT NULL CHECK (qty > 0),
    purchase_price NUMERIC(14, 4) NOT NULL DEFAULT 0,
    sales_price    NUMERIC(14, 4) NOT NULL DEFAULT 0,
    inspector_name VARCHAR(60) NOT NULL,
    inspect_result VARCHAR(20) NOT NULL DEFAULT 'QUALIFIED' CHECK (inspect_result IN ('QUALIFIED', 'UNQUALIFIED')),
    inspect_date   DATE NOT NULL DEFAULT CURRENT_DATE,
    carrier_name   VARCHAR(150) NULL,
    arrival_temp_c NUMERIC(5, 2) NULL,
    status         VARCHAR(20) NOT NULL DEFAULT 'COMPLETED',
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- =====================================================================
-- 2. 供商业务员授权、委托品种、价格记忆、库存上下限量
-- =====================================================================

CREATE TABLE IF NOT EXISTS supplier_salespersons (
    id               UUID PRIMARY KEY,
    supplier_id      UUID NOT NULL REFERENCES suppliers(id) ON DELETE CASCADE,
    code             VARCHAR(40) NOT NULL,
    name             VARCHAR(80) NOT NULL,
    id_card_no       VARCHAR(40) NULL,
    phone            VARCHAR(40) NULL,
    auth_region      VARCHAR(150) NULL,
    auth_scope       TEXT NULL,
    auth_start_date  DATE NULL,
    auth_expiry_date DATE NULL,
    work_cert_no     VARCHAR(80) NULL,
    work_cert_expiry DATE NULL,
    is_active        BOOLEAN NOT NULL DEFAULT TRUE,
    remark           TEXT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (supplier_id, code)
);

CREATE TABLE IF NOT EXISTS supplier_authorized_products (
    id             UUID PRIMARY KEY,
    supplier_id    UUID NOT NULL REFERENCES suppliers(id) ON DELETE CASCADE,
    salesperson_id UUID NULL REFERENCES supplier_salespersons(id) ON DELETE SET NULL,
    product_id     UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    auth_no        VARCHAR(80) NULL,
    valid_until    DATE NULL,
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS supplier_price_memories (
    id            UUID PRIMARY KEY,
    supplier_id   UUID NOT NULL REFERENCES suppliers(id) ON DELETE CASCADE,
    product_id    UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    last_price    NUMERIC(14, 4) NOT NULL DEFAULT 0,
    lowest_price  NUMERIC(14, 4) NOT NULL DEFAULT 0,
    highest_price NUMERIC(14, 4) NOT NULL DEFAULT 0,
    avg_price     NUMERIC(14, 4) NOT NULL DEFAULT 0,
    last_po_no    VARCHAR(60) NULL,
    last_date     DATE NOT NULL DEFAULT CURRENT_DATE,
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (supplier_id, product_id)
);

CREATE TABLE IF NOT EXISTS inventory_stock_limits (
    id           UUID PRIMARY KEY,
    warehouse_id UUID NOT NULL REFERENCES warehouses(id) ON DELETE CASCADE,
    product_id   UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    min_qty      NUMERIC(14, 4) NOT NULL DEFAULT 0 CHECK (min_qty >= 0),
    max_qty      NUMERIC(14, 4) NOT NULL DEFAULT 0 CHECK (max_qty >= 0),
    reorder_qty  NUMERIC(14, 4) NOT NULL DEFAULT 0 CHECK (reorder_qty >= 0),
    remark       TEXT NULL,
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (warehouse_id, product_id)
);

-- =====================================================================
-- 3. UDI / 器械条码规则、包装层级表、核销与监管码
-- =====================================================================

CREATE TABLE IF NOT EXISTS barcode_udi_rules (
    id            UUID PRIMARY KEY,
    rule_code     VARCHAR(40) NOT NULL UNIQUE,
    rule_name     VARCHAR(120) NOT NULL,
    standard_type VARCHAR(20) NOT NULL DEFAULT 'GS1' CHECK (standard_type IN ('GS1', 'MA', 'HIBC', 'CUSTOM')),
    di_prefix     VARCHAR(20) NULL,
    batch_ai      VARCHAR(10) NOT NULL DEFAULT '10',
    prod_date_ai  VARCHAR(10) NOT NULL DEFAULT '11',
    expiry_ai     VARCHAR(10) NOT NULL DEFAULT '17',
    serial_ai     VARCHAR(10) NOT NULL DEFAULT '21',
    regex_pattern TEXT NULL,
    is_active     BOOLEAN NOT NULL DEFAULT TRUE,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS udi_hierarchies (
    id            UUID PRIMARY KEY,
    product_id    UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    di_code       VARCHAR(100) NOT NULL,
    pack_level    VARCHAR(20) NOT NULL CHECK (pack_level IN ('BASE', 'BOX', 'CASE')),
    next_level_di VARCHAR(100) NULL,
    contains_qty  INT NOT NULL DEFAULT 1 CHECK (contains_qty > 0),
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS udi_verifications (
    id            UUID PRIMARY KEY,
    verify_type   VARCHAR(24) NOT NULL CHECK (verify_type IN ('UDI', 'SERIAL', 'SUPERVISION_CODE')),
    code_value    VARCHAR(200) NOT NULL,
    di_code       VARCHAR(100) NULL,
    batch_no      VARCHAR(80) NULL,
    serial_no     VARCHAR(100) NULL,
    expiry_date   DATE NULL,
    product_id    UUID NULL REFERENCES products(id) ON DELETE SET NULL,
    direction     VARCHAR(20) NOT NULL DEFAULT 'IN' CHECK (direction IN ('IN', 'OUT', 'RETURN', 'CORRECTION')),
    ref_doc_type  VARCHAR(40) NULL,
    ref_doc_no    VARCHAR(80) NULL,
    status        VARCHAR(20) NOT NULL DEFAULT 'VERIFIED' CHECK (status IN ('ACTIVE', 'VERIFIED', 'VOID')),
    operator_name VARCHAR(60) NOT NULL,
    verified_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    remark        TEXT NULL
);
CREATE INDEX IF NOT EXISTS idx_udi_ver_code ON udi_verifications(code_value);
CREATE INDEX IF NOT EXISTS idx_udi_ver_batch ON udi_verifications(batch_no);

-- =====================================================================
-- 4. 证照对照表、税收编码分类及 products.tax_code 扩展
-- =====================================================================

CREATE TABLE IF NOT EXISTS license_check_matrix (
    id            UUID PRIMARY KEY,
    subject_type  VARCHAR(30) NOT NULL CHECK (subject_type IN ('COMPANY', 'SUPPLIER_MFG', 'SUPPLIER_DIST', 'CUSTOMER_HOSP', 'CUSTOMER_DIST', 'CARRIER')),
    device_class  VARCHAR(10) NOT NULL DEFAULT 'ALL' CHECK (device_class IN ('ALL', 'I', 'II', 'III')),
    license_name  VARCHAR(120) NOT NULL,
    is_required   BOOLEAN NOT NULL DEFAULT TRUE,
    block_on_exp  BOOLEAN NOT NULL DEFAULT TRUE,
    warn_days     INT NOT NULL DEFAULT 90,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS tax_codes (
    id               UUID PRIMARY KEY,
    code             VARCHAR(40) NOT NULL UNIQUE,
    name             VARCHAR(150) NOT NULL,
    short_name       VARCHAR(80) NULL,
    default_tax_rate NUMERIC(5, 2) NOT NULL DEFAULT 13.00,
    parent_code      VARCHAR(40) NULL,
    description      TEXT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE products ADD COLUMN IF NOT EXISTS tax_code VARCHAR(40) NULL;

-- =====================================================================
-- 5. 标准规则与基础字典种子（prod / demo 均幂等种入，零业务演示数据！）
-- =====================================================================

INSERT INTO workflow_definitions (id, doc_type, doc_name, qr_code, is_enabled, auto_pass_when_empty, description)
VALUES
    ('00000000-0000-4000-8000-000000000107', 'PURCHASE_PLAN',         '采购计划单 (JHJH)',       'JHJH', TRUE, TRUE, '批准后可下推询价或按供方拆单下推采购订单'),
    ('00000000-0000-4000-8000-000000000108', 'PURCHASE_CONTRACT',     '采购合同 (JHHT)',         'JHHT', TRUE, TRUE, '生效后可按余量下推采购订单'),
    ('00000000-0000-4000-8000-000000000109', 'PURCHASE_RETURN_APPLY', '采购退回申请 (JTSQ)',     'JTSQ', TRUE, TRUE, '批准后可一键下推正式采购退货单扣库存')
ON CONFLICT (doc_type) DO NOTHING;

INSERT INTO barcode_udi_rules (id, rule_code, rule_name, standard_type, di_prefix, batch_ai, prod_date_ai, expiry_ai, serial_ai, remark)
VALUES
    ('00000000-0000-4000-8100-000000000001', 'GS1-STD', 'GS1 国际标准 UDI 解析规则', 'GS1', '01', '10', '11', '17', '21', '支持 (01)DI(11)生产(17)效期(10)批号(21)序列号 及无括号标准串'),
    ('00000000-0000-4000-8100-000000000002', 'MA-STD',  'MA 中国医疗器械标识解析规则', 'MA',  'MA', '10', '11', '17', '21', '适配 MA 编码前缀的医疗器械唯一标识')
ON CONFLICT (rule_code) DO NOTHING;

-- 证照对照表默认规则（幂等）
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM license_check_matrix) THEN
        INSERT INTO license_check_matrix (id, subject_type, device_class, license_name, is_required, block_on_exp, warn_days, remark) VALUES
            (gen_random_uuid(), 'COMPANY',       'ALL', '营业执照',                     TRUE, TRUE,  90, '本企业基础主体资格'),
            (gen_random_uuid(), 'COMPANY',       'II',  '第二类医疗器械经营备案凭证',   TRUE, TRUE,  90, '经营 II 类器械必备'),
            (gen_random_uuid(), 'COMPANY',       'III', '医疗器械经营许可证',           TRUE, TRUE,  90, '经营 III 类器械必备'),
            (gen_random_uuid(), 'SUPPLIER_MFG',  'ALL', '营业执照',                     TRUE, TRUE,  90, '生产厂家主体资质'),
            (gen_random_uuid(), 'SUPPLIER_MFG',  'II',  '医疗器械生产许可证/备案凭证',  TRUE, TRUE,  90, '生产许可'),
            (gen_random_uuid(), 'SUPPLIER_MFG',  'III', '医疗器械生产许可证',           TRUE, TRUE,  90, 'III类必须持有生产许可证'),
            (gen_random_uuid(), 'SUPPLIER_DIST', 'ALL', '营业执照',                     TRUE, TRUE,  90, '经销供商基础资质'),
            (gen_random_uuid(), 'SUPPLIER_DIST', 'II',  '第二类医疗器械经营备案凭证',   TRUE, TRUE,  90, '供商 II 类资质'),
            (gen_random_uuid(), 'SUPPLIER_DIST', 'III', '医疗器械经营许可证',           TRUE, TRUE,  90, '供商 III 类资质'),
            (gen_random_uuid(), 'SUPPLIER_DIST', 'ALL', '法人授权委托书及业务员身份证', TRUE, TRUE,  60, '防止无授权业务员交易'),
            (gen_random_uuid(), 'CUSTOMER_HOSP', 'ALL', '医疗机构执业许可证',           TRUE, TRUE,  90, '医院/诊所购货必备'),
            (gen_random_uuid(), 'CUSTOMER_DIST', 'II',  '第二类医疗器械经营备案凭证',   TRUE, TRUE,  90, '下游经营客户 II 类'),
            (gen_random_uuid(), 'CUSTOMER_DIST', 'III', '医疗器械经营许可证',           TRUE, TRUE,  90, '下游经营客户 III 类'),
            (gen_random_uuid(), 'CARRIER',       'ALL', '营业执照及委托运输质量协议',   TRUE, FALSE, 60, '承运商准入基础文件');
    END IF;
END $$;

-- 22 条标准医疗器械税收分类编码（Ssbh）
INSERT INTO tax_codes (id, code, name, short_name, default_tax_rate, parent_code, description) VALUES
    (gen_random_uuid(), '1090601010000000000', '有源手术器械',             '医疗器械', 13.00, '1090600000000000000', '高频电刀、超声刀等有源手术设备'),
    (gen_random_uuid(), '1090601020000000000', '无源手术器械',             '医疗器械', 13.00, '1090600000000000000', '手术刀、剪、钳、镊等'),
    (gen_random_uuid(), '1090601030000000000', '神经和心血管手术器械',     '医疗器械', 13.00, '1090600000000000000', '介入导管、导丝及配套器械'),
    (gen_random_uuid(), '1090601040000000000', '骨科手术器械',             '医疗器械', 13.00, '1090600000000000000', '骨钻、锯片及植入辅助工具'),
    (gen_random_uuid(), '1090601050000000000', '放射治疗器械',             '医疗器械', 13.00, '1090600000000000000', '放疗定位及配套器械'),
    (gen_random_uuid(), '1090601060000000000', '医用成像器械',             '医疗器械', 13.00, '1090600000000000000', 'X射线、超声、CT/MR 配套'),
    (gen_random_uuid(), '1090601070000000000', '医用诊察和监护器械',       '医疗器械', 13.00, '1090600000000000000', '监护仪、心电图机、血氧仪、体温计'),
    (gen_random_uuid(), '1090601080000000000', '呼吸、麻醉和急救器械',     '医疗器械', 13.00, '1090600000000000000', '呼吸机、麻醉机、除颤仪、吸痰器'),
    (gen_random_uuid(), '1090601090000000000', '物理治疗器械',             '医疗器械', 13.00, '1090600000000000000', '理疗仪、牵引设备等'),
    (gen_random_uuid(), '1090601100000000000', '输血、透析和体外循环器械', '医疗器械', 13.00, '1090600000000000000', '输血器、血透耗材等'),
    (gen_random_uuid(), '1090601110000000000', '医疗器械消毒灭菌器械',     '医疗器械', 13.00, '1090600000000000000', '高压灭菌器、消毒柜等'),
    (gen_random_uuid(), '1090601120000000000', '有源植入器械',             '医疗器械', 13.00, '1090600000000000000', '起搏器等有源植入产品'),
    (gen_random_uuid(), '1090601130000000000', '无源植入器械',             '医疗器械', 13.00, '1090600000000000000', '骨科植入物、支架、人工关节'),
    (gen_random_uuid(), '1090601140000000000', '注输、护理和防护器械',     '医疗器械', 13.00, '1090600000000000000', '注射器、输液器、口罩、手套、敷料'),
    (gen_random_uuid(), '1090601150000000000', '患者承载器械',             '医疗器械', 13.00, '1090600000000000000', '病床、轮椅、担架车'),
    (gen_random_uuid(), '1090601160000000000', '眼科器械',                 '医疗器械', 13.00, '1090600000000000000', '眼科检查及手术耗材'),
    (gen_random_uuid(), '1090601170000000000', '口腔科器械',               '医疗器械', 13.00, '1090600000000000000', '口腔修复及治疗耗材'),
    (gen_random_uuid(), '1090601180000000000', '妇产科、辅助生殖和避孕',   '医疗器械', 13.00, '1090600000000000000', '妇产科耗材与器械'),
    (gen_random_uuid(), '1090601190000000000', '医用康复器械',             '医疗器械', 13.00, '1090600000000000000', '康复训练及辅助支具'),
    (gen_random_uuid(), '1090601200000000000', '中医器械',                 '医疗器械', 13.00, '1090600000000000000', '针灸针、理疗器具'),
    (gen_random_uuid(), '1090601210000000000', '医用软件',                 '医疗软件', 13.00, '1090600000000000000', '影像分析、监护及辅助诊断软件'),
    (gen_random_uuid(), '1090601220000000000', '临床检验器械与体外诊断试剂','体外诊断', 13.00, '1090600000000000000', 'IVD 试剂、检验分析仪及耗材')
ON CONFLICT (code) DO NOTHING;
