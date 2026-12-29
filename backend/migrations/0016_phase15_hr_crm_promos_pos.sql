-- 华畅医疗器械经营 GSP/ERP — Phase 15: 人力资源完整档案与考勤 + CRM + 全套促销/储值卡/POS配置
-- 严格幂等 CREATE TABLE IF NOT EXISTS，prod 严禁写入演示业务数据（演示数据仅放 seed_phase15.rs）

-- =============================================================================
-- 1. 人力资源完整档案与考勤 (WORK_* 9 表 + TimeCard)
-- =============================================================================

CREATE TABLE IF NOT EXISTS hr_employee_profiles (
    id                 UUID PRIMARY KEY,
    user_id            UUID NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
    native_place       VARCHAR(100) NULL,
    ethnicity          VARCHAR(40) NULL,
    marital_status     VARCHAR(20) NULL,
    political_status   VARCHAR(40) NULL,
    education          VARCHAR(40) NULL,
    major              VARCHAR(100) NULL,
    school             VARCHAR(150) NULL,
    job_title          VARCHAR(80) NULL,
    license_cert_no    VARCHAR(100) NULL,
    emergency_contact  VARCHAR(60) NULL,
    emergency_phone    VARCHAR(40) NULL,
    contract_type      VARCHAR(40) NOT NULL DEFAULT '劳动合同',
    contract_start     DATE NULL,
    contract_end       DATE NULL,
    probation_end_date DATE NULL,
    social_security_no VARCHAR(80) NULL,
    housing_fund_no    VARCHAR(80) NULL,
    bank_name          VARCHAR(100) NULL,
    bank_card_no       VARCHAR(60) NULL,
    employment_status  VARCHAR(30) NOT NULL DEFAULT 'ACTIVE' CHECK (employment_status IN ('ACTIVE', 'PROBATION', 'LEAVE', 'RESIGNED')),
    remark             TEXT NULL,
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 统一履历子表覆盖 WORK_FAMILY / WORK_STUDYSTORY / WORK_WORKSTORY / WORK_TRAIN / WORK_ASSESS / WORK_JFJL / WORK_RSCHANGE
CREATE TABLE IF NOT EXISTS hr_employee_records (
    id              UUID PRIMARY KEY,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    record_category VARCHAR(30) NOT NULL CHECK (record_category IN ('FAMILY', 'EDUCATION', 'WORK_HISTORY', 'TRAIN', 'ASSESS', 'REWARD_PUNISH', 'CHANGE')),
    title           VARCHAR(160) NOT NULL,
    org_or_relation VARCHAR(160) NULL,
    role_or_result  VARCHAR(120) NULL,
    start_date      DATE NULL,
    end_date        DATE NULL,
    score_or_amount NUMERIC(12, 2) NULL,
    detail          TEXT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 考勤打卡与请假加班 (WORK_LCQK / TimeCard)
CREATE TABLE IF NOT EXISTS hr_attendance_logs (
    id                UUID PRIMARY KEY,
    user_id           UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    work_date         DATE NOT NULL,
    shift_name        VARCHAR(40) NOT NULL DEFAULT '标准白班(09:00-18:00)',
    clock_in          VARCHAR(10) NULL,
    clock_out         VARCHAR(10) NULL,
    late_minutes      INT NOT NULL DEFAULT 0,
    early_leave_mins  INT NOT NULL DEFAULT 0,
    leave_type        VARCHAR(30) NULL,
    leave_hours       NUMERIC(6, 2) NOT NULL DEFAULT 0,
    overtime_hours    NUMERIC(6, 2) NOT NULL DEFAULT 0,
    attendance_status VARCHAR(30) NOT NULL DEFAULT 'NORMAL' CHECK (attendance_status IN ('NORMAL', 'LATE', 'EARLY', 'ABSENT', 'LEAVE', 'OVERTIME', 'TRIP')),
    approver_name     VARCHAR(60) NULL,
    remark            TEXT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (user_id, work_date)
);

-- =============================================================================
-- 2. 客户关系管理 CRM (XCEXE_CRM)
-- =============================================================================

CREATE TABLE IF NOT EXISTS crm_contacts (
    id            UUID PRIMARY KEY,
    customer_id   UUID NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    contact_name  VARCHAR(60) NOT NULL,
    title         VARCHAR(80) NULL,
    decision_role VARCHAR(40) NULL,
    phone         VARCHAR(40) NULL,
    wechat        VARCHAR(80) NULL,
    email         VARCHAR(120) NULL,
    birthday      DATE NULL,
    preferences   VARCHAR(200) NULL,
    is_primary    BOOLEAN NOT NULL DEFAULT FALSE,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS crm_opportunities (
    id                UUID PRIMARY KEY,
    opp_no            VARCHAR(60) NOT NULL UNIQUE,
    opp_name          VARCHAR(200) NOT NULL,
    customer_id       UUID NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    expected_amount   NUMERIC(14, 2) NOT NULL DEFAULT 0,
    stage             VARCHAR(30) NOT NULL DEFAULT 'LEAD' CHECK (stage IN ('LEAD', 'QUALIFIED', 'PROPOSAL', 'NEGOTIATION', 'WON', 'LOST')),
    win_prob_pct      INT NOT NULL DEFAULT 20,
    expected_close_on DATE NULL,
    owner_name        VARCHAR(60) NOT NULL,
    next_step         VARCHAR(200) NULL,
    remark            TEXT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS crm_followups (
    id             UUID PRIMARY KEY,
    customer_id    UUID NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    opp_id         UUID NULL REFERENCES crm_opportunities(id) ON DELETE SET NULL,
    customer_grade VARCHAR(10) NOT NULL DEFAULT 'B' CHECK (customer_grade IN ('A', 'B', 'C', 'D')),
    follow_method  VARCHAR(30) NOT NULL DEFAULT 'VISIT' CHECK (follow_method IN ('VISIT', 'PHONE', 'WECHAT', 'EMAIL', 'MEETING')),
    follow_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    summary        TEXT NOT NULL,
    next_plan      VARCHAR(200) NULL,
    next_date      DATE NULL,
    operator_name  VARCHAR(60) NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- =============================================================================
-- 3. 全套 8 类促销规则 + 会员积分配置 + 储值卡 + POS 终端配置
-- =============================================================================

CREATE TABLE IF NOT EXISTS promo_rules_ext (
    id             UUID PRIMARY KEY,
    rule_code      VARCHAR(60) NOT NULL UNIQUE,
    rule_name      VARCHAR(160) NOT NULL,
    promo_category VARCHAR(20) NOT NULL CHECK (promo_category IN ('MZCX', 'PSCX', 'PSCJ', 'GMDZ', 'LDCY', 'ZHCX', 'ZHCJ', 'PSZP')),
    store_id       UUID NULL REFERENCES retail_stores(id) ON DELETE SET NULL,
    member_day     VARCHAR(40) NULL,
    time_window    VARCHAR(60) NULL,
    start_date     DATE NOT NULL DEFAULT CURRENT_DATE,
    end_date       DATE NOT NULL,
    rule_json      JSONB NOT NULL DEFAULT '{}'::JSONB,
    is_active      BOOLEAN NOT NULL DEFAULT TRUE,
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS member_point_configs (
    id          UUID PRIMARY KEY,
    config_type VARCHAR(30) NOT NULL CHECK (config_type IN ('POINT_RULE', 'LEVEL_DISCOUNT', 'REDEEM_ITEM', 'DOUBLE_PERIOD')),
    code        VARCHAR(60) NOT NULL UNIQUE,
    name        VARCHAR(160) NOT NULL,
    ratio_value NUMERIC(12, 4) NOT NULL DEFAULT 1,
    points_cost INT NOT NULL DEFAULT 0,
    time_range  VARCHAR(80) NULL,
    detail_json JSONB NOT NULL DEFAULT '{}'::JSONB,
    is_active   BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS member_stored_cards (
    id           UUID PRIMARY KEY,
    card_no      VARCHAR(60) NOT NULL UNIQUE,
    member_id    UUID NULL REFERENCES pos_members(id) ON DELETE SET NULL,
    holder_name  VARCHAR(80) NOT NULL,
    phone        VARCHAR(40) NULL,
    balance      NUMERIC(14, 2) NOT NULL DEFAULT 0 CHECK (balance >= 0),
    total_loaded NUMERIC(14, 2) NOT NULL DEFAULT 0,
    total_spent  NUMERIC(14, 2) NOT NULL DEFAULT 0,
    status       VARCHAR(20) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'FROZEN', 'CLOSED')),
    expiry_date  DATE NULL,
    remark       TEXT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS member_card_txns (
    id            UUID PRIMARY KEY,
    txn_no        VARCHAR(60) NOT NULL UNIQUE,
    card_id       UUID NOT NULL REFERENCES member_stored_cards(id) ON DELETE CASCADE,
    txn_type      VARCHAR(20) NOT NULL CHECK (txn_type IN ('RECHARGE', 'CONSUME', 'REFUND')),
    amount        NUMERIC(14, 2) NOT NULL CHECK (amount > 0),
    balance_after NUMERIC(14, 2) NOT NULL,
    pay_method    VARCHAR(30) NOT NULL DEFAULT 'WECHAT',
    ref_doc_no    VARCHAR(80) NULL,
    operator_name VARCHAR(60) NOT NULL,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS pos_terminal_configs (
    id           UUID PRIMARY KEY,
    config_group VARCHAR(30) NOT NULL CHECK (config_group IN ('POS_INFO', 'GRID_COLUMN', 'USER_GROUP', 'PRINT_TEMPLATE')),
    config_key   VARCHAR(80) NOT NULL UNIQUE,
    config_name  VARCHAR(160) NOT NULL,
    config_value JSONB NOT NULL DEFAULT '{}'::JSONB,
    is_active    BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS pos_cash_in_out (
    id            UUID PRIMARY KEY,
    doc_no        VARCHAR(60) NOT NULL UNIQUE,
    store_id      UUID NULL REFERENCES retail_stores(id) ON DELETE SET NULL,
    entry_type    VARCHAR(30) NOT NULL CHECK (entry_type IN ('PETTY_IN', 'MID_REMIT', 'EXPENSE_OUT', 'OTHER_IN')),
    amount        NUMERIC(14, 2) NOT NULL CHECK (amount > 0),
    cashier_name  VARCHAR(60) NOT NULL,
    entry_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    reason        TEXT NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_hr_records_user ON hr_employee_records(user_id, record_category);
CREATE INDEX IF NOT EXISTS idx_hr_att_date ON hr_attendance_logs(work_date, user_id);
CREATE INDEX IF NOT EXISTS idx_crm_opp_stage ON crm_opportunities(stage);
CREATE INDEX IF NOT EXISTS idx_crm_follow_cust ON crm_followups(customer_id);
CREATE INDEX IF NOT EXISTS idx_card_txns_card ON member_card_txns(card_id, created_at DESC);
