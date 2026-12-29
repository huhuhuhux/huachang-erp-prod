-- 华畅医疗器械经营 GSP/ERP — Phase 16: 全部剩余 GSP_* 质量表 + 企业文档柜 + 批号出厂检验报告单
-- 严格幂等 CREATE TABLE IF NOT EXISTS，prod 严禁写入业务数据（演示数据仅放 seed_phase16.rs）

-- 1. 人员与培训专项
CREATE TABLE IF NOT EXISTS gsp_employee_files (
    id                UUID PRIMARY KEY,
    user_id           UUID NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
    education         VARCHAR(40) NULL,
    major             VARCHAR(100) NULL,
    post_cert_no      VARCHAR(100) NULL,
    training_status   VARCHAR(30) NOT NULL DEFAULT 'QUALIFIED',
    health_conclusion VARCHAR(30) NOT NULL DEFAULT 'QUALIFIED',
    on_duty_status    VARCHAR(30) NOT NULL DEFAULT 'ON_DUTY',
    remark            TEXT NULL,
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS gsp_training_signins (
    id             UUID PRIMARY KEY,
    plan_no        VARCHAR(60) NOT NULL,
    user_id        UUID NULL REFERENCES users(id) ON DELETE SET NULL,
    employee_name  VARCHAR(60) NOT NULL,
    signin_time    VARCHAR(40) NULL,
    exam_score     NUMERIC(6, 2) NULL,
    exam_result    VARCHAR(30) NOT NULL DEFAULT 'PASS',
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 2. 设备与计量器具专项
CREATE TABLE IF NOT EXISTS gsp_device_acceptances (
    id              UUID PRIMARY KEY,
    accept_no       VARCHAR(60) NOT NULL UNIQUE,
    device_name     VARCHAR(160) NOT NULL,
    model           VARCHAR(100) NULL,
    manufacturer    VARCHAR(160) NULL,
    serial_no       VARCHAR(100) NULL,
    arrival_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    install_result  TEXT NULL,
    conclusion      VARCHAR(30) NOT NULL DEFAULT 'QUALIFIED',
    acceptor_name   VARCHAR(60) NOT NULL,
    remark          TEXT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS gsp_gauge_records (
    id               UUID PRIMARY KEY,
    gauge_no         VARCHAR(60) NOT NULL UNIQUE,
    gauge_name       VARCHAR(160) NOT NULL,
    is_mandatory     BOOLEAN NOT NULL DEFAULT TRUE,
    measure_range    VARCHAR(100) NULL,
    accuracy_grade   VARCHAR(60) NULL,
    cal_cycle_months INT NOT NULL DEFAULT 12,
    last_cal_date    DATE NULL,
    next_cal_date    DATE NULL,
    internal_error   VARCHAR(80) NULL,
    conclusion       VARCHAR(30) NOT NULL DEFAULT 'PASS',
    custodian_name   VARCHAR(60) NULL,
    remark           TEXT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS gsp_warehouse_facility_configs (
    id            UUID PRIMARY KEY,
    warehouse_id  UUID NULL REFERENCES warehouses(id) ON DELETE SET NULL,
    facility_name VARCHAR(160) NOT NULL,
    model         VARCHAR(100) NULL,
    qty           INT NOT NULL DEFAULT 1,
    location      VARCHAR(160) NULL,
    run_status    VARCHAR(30) NOT NULL DEFAULT 'NORMAL',
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 3. 文件借阅、企业文档柜与检验报告档案
CREATE TABLE IF NOT EXISTS gsp_doc_borrow_logs (
    id            UUID PRIMARY KEY,
    borrow_no     VARCHAR(60) NOT NULL UNIQUE,
    doc_no        VARCHAR(80) NOT NULL,
    doc_name      VARCHAR(200) NOT NULL,
    borrower_name VARCHAR(60) NOT NULL,
    borrow_dept   VARCHAR(80) NULL,
    borrow_date   DATE NOT NULL DEFAULT CURRENT_DATE,
    due_date      DATE NULL,
    return_date   DATE NULL,
    status        VARCHAR(20) NOT NULL DEFAULT 'BORROWED' CHECK (status IN ('BORROWED', 'RETURNED')),
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS enterprise_doc_folders (
    id          UUID PRIMARY KEY,
    folder_code VARCHAR(60) NOT NULL UNIQUE,
    folder_name VARCHAR(160) NOT NULL,
    parent_id   UUID NULL REFERENCES enterprise_doc_folders(id) ON DELETE SET NULL,
    sort_order  INT NOT NULL DEFAULT 0,
    remark      TEXT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS enterprise_doc_files (
    id             UUID PRIMARY KEY,
    folder_id      UUID NOT NULL REFERENCES enterprise_doc_folders(id) ON DELETE CASCADE,
    file_title     VARCHAR(200) NOT NULL,
    security_level VARCHAR(20) NOT NULL DEFAULT 'INTERNAL',
    version        VARCHAR(20) NOT NULL DEFAULT 'V1.0',
    uploader_name  VARCHAR(60) NOT NULL,
    tags           VARCHAR(200) NULL,
    attachment_id  UUID NULL,
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS batch_inspection_reports (
    id             UUID PRIMARY KEY,
    report_no      VARCHAR(80) NOT NULL UNIQUE,
    product_id     UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    batch_no       VARCHAR(80) NOT NULL,
    inspect_org    VARCHAR(160) NOT NULL,
    inspect_date   DATE NOT NULL DEFAULT CURRENT_DATE,
    conclusion     VARCHAR(30) NOT NULL DEFAULT 'QUALIFIED',
    summary        TEXT NULL,
    attachment_id  UUID NULL,
    operator_name  VARCHAR(60) NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 4. 质量管控与评审专项
CREATE TABLE IF NOT EXISTS gsp_voucher_handovers (
    id             UUID PRIMARY KEY,
    handover_no    VARCHAR(60) NOT NULL UNIQUE,
    handover_date  DATE NOT NULL DEFAULT CURRENT_DATE,
    voucher_type   VARCHAR(80) NOT NULL,
    voucher_count  INT NOT NULL DEFAULT 1,
    from_user      VARCHAR(60) NOT NULL,
    to_user        VARCHAR(60) NOT NULL,
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS gsp_customer_satisfactions (
    id             UUID PRIMARY KEY,
    survey_no      VARCHAR(60) NOT NULL UNIQUE,
    customer_id    UUID NULL REFERENCES customers(id) ON DELETE SET NULL,
    customer_name  VARCHAR(200) NOT NULL,
    survey_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    quality_score  INT NOT NULL DEFAULT 95,
    delivery_score INT NOT NULL DEFAULT 95,
    service_score  INT NOT NULL DEFAULT 95,
    total_score    NUMERIC(6, 2) NOT NULL DEFAULT 95.00,
    suggestion     TEXT NULL,
    operator_name  VARCHAR(60) NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS gsp_quality_service_feedbacks (
    id             UUID PRIMARY KEY,
    feedback_no    VARCHAR(60) NOT NULL UNIQUE,
    customer_name  VARCHAR(200) NOT NULL,
    product_name   VARCHAR(200) NULL,
    feedback_date  DATE NOT NULL DEFAULT CURRENT_DATE,
    feedback_type  VARCHAR(40) NOT NULL DEFAULT 'QUALITY',
    content        TEXT NOT NULL,
    reply_action   TEXT NULL,
    status         VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'CLOSED')),
    operator_name  VARCHAR(60) NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS gsp_capa_orders (
    id              UUID PRIMARY KEY,
    capa_no         VARCHAR(60) NOT NULL UNIQUE,
    source_type     VARCHAR(60) NOT NULL DEFAULT '内审/自查',
    nonconformity   TEXT NOT NULL,
    root_cause      TEXT NULL,
    correct_action  TEXT NULL,
    prevent_action  TEXT NULL,
    owner_name      VARCHAR(60) NOT NULL,
    due_date        DATE NULL,
    verify_result   TEXT NULL,
    status          VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'VERIFYING', 'CLOSED')),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS gsp_policy_checks (
    id            UUID PRIMARY KEY,
    check_no      VARCHAR(60) NOT NULL UNIQUE,
    check_type    VARCHAR(30) NOT NULL DEFAULT 'POLICY_CHECK' CHECK (check_type IN ('POLICY_CHECK', 'SYSTEM_ASSESS')),
    check_year    INT NOT NULL DEFAULT 2026,
    target_item   VARCHAR(200) NOT NULL,
    target_value  VARCHAR(120) NULL,
    actual_value  VARCHAR(120) NULL,
    result        VARCHAR(30) NOT NULL DEFAULT 'PASS',
    checker_name  VARCHAR(60) NOT NULL,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS gsp_device_quality_archives (
    id               UUID PRIMARY KEY,
    archive_no       VARCHAR(60) NOT NULL UNIQUE,
    product_id       UUID NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    reg_cert_no      VARCHAR(120) NULL,
    manufacturer     VARCHAR(160) NULL,
    quality_standard VARCHAR(200) NULL,
    storage_cond     VARCHAR(100) NULL,
    risk_summary     TEXT NULL,
    maintainer_name  VARCHAR(60) NOT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS gsp_quality_deal_notices (
    id            UUID PRIMARY KEY,
    notice_no     VARCHAR(60) NOT NULL UNIQUE,
    product_name  VARCHAR(200) NOT NULL,
    batch_no      VARCHAR(80) NOT NULL,
    qty           NUMERIC(14, 4) NOT NULL DEFAULT 0,
    issue_desc    TEXT NOT NULL,
    deal_measure  TEXT NOT NULL,
    owner_name    VARCHAR(60) NOT NULL,
    status        VARCHAR(20) NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'DONE')),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS gsp_info_trans_feedbacks (
    id            UUID PRIMARY KEY,
    trans_no      VARCHAR(60) NOT NULL UNIQUE,
    trans_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    from_dept     VARCHAR(80) NOT NULL,
    to_dept       VARCHAR(80) NOT NULL,
    subject       VARCHAR(200) NOT NULL,
    content       TEXT NOT NULL,
    feedback_note TEXT NULL,
    status        VARCHAR(20) NOT NULL DEFAULT 'SENT' CHECK (status IN ('SENT', 'REPLIED')),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS gsp_special_records (
    id            UUID PRIMARY KEY,
    record_no     VARCHAR(60) NOT NULL UNIQUE,
    record_type   VARCHAR(30) NOT NULL CHECK (record_type IN ('CLARITY', 'DIVIDE', 'SPECIMEN')),
    item_name     VARCHAR(200) NOT NULL,
    batch_no      VARCHAR(80) NULL,
    qty           NUMERIC(14, 4) NULL,
    check_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    conclusion    VARCHAR(60) NOT NULL DEFAULT '合格',
    operator_name VARCHAR(60) NOT NULL,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
