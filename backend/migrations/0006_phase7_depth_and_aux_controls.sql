-- 华畅医疗器械经营 GSP/ERP — Phase 7: 体系保障子表 + 冷链验收/财务往来/召回扩展 + 辅助管控 + 全量46份打印模板

-- =====================================================================
-- 1. GSP 质量体系保障子表（QR-001~005, QR-021~027, QR-030~032, QR-041）
-- =====================================================================

-- 1.1 体系文件发放/回收/销毁记录（QR-003）
CREATE TABLE IF NOT EXISTS qms_document_distributions (
    id             UUID PRIMARY KEY,
    document_id    UUID NOT NULL REFERENCES qms_documents(id) ON DELETE CASCADE,
    action_type    VARCHAR(20) NOT NULL CHECK (action_type IN ('ISSUE', 'RECALL', 'DESTROY')),
    recipient_dept VARCHAR(100) NULL,
    recipient_name VARCHAR(60) NOT NULL,
    copy_no        VARCHAR(40) NULL,
    qty            INT NOT NULL DEFAULT 1 CHECK (qty > 0),
    action_date    DATE NOT NULL DEFAULT CURRENT_DATE,
    operator_name  VARCHAR(60) NOT NULL,
    remark         TEXT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_qms_dist_doc ON qms_document_distributions(document_id, action_date DESC);

-- 1.2 体系文件编制/更改/作废/销毁申请单（QR-004 / QR-005）
CREATE TABLE IF NOT EXISTS qms_document_change_requests (
    id                   UUID PRIMARY KEY,
    request_no           VARCHAR(60) NOT NULL UNIQUE,
    document_id          UUID NULL REFERENCES qms_documents(id) ON DELETE SET NULL,
    doc_no               VARCHAR(60) NOT NULL,
    doc_name             VARCHAR(200) NOT NULL,
    change_type          VARCHAR(20) NOT NULL CHECK (change_type IN ('CREATE', 'REVISE', 'OBSOLETE', 'DESTROY')),
    old_version          VARCHAR(20) NULL,
    new_version          VARCHAR(20) NULL,
    reason               TEXT NOT NULL,
    change_content       TEXT NOT NULL,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'RETURNED', 'REJECTED')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    applicant_name       VARCHAR(60) NOT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 1.3 设施设备校准计划与记录（QR-022）
CREATE TABLE IF NOT EXISTS equipment_calibrations (
    id            UUID PRIMARY KEY,
    equipment_id  UUID NOT NULL REFERENCES equipment(id) ON DELETE CASCADE,
    plan_date     DATE NOT NULL,
    actual_date   DATE NULL,
    cal_org       VARCHAR(150) NULL,
    cert_no       VARCHAR(80) NULL,
    result        VARCHAR(20) NOT NULL DEFAULT 'PLANNED' CHECK (result IN ('PLANNED', 'PASS', 'FAIL')),
    next_due_date DATE NULL,
    operator_name VARCHAR(60) NOT NULL,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_eq_cal_eq ON equipment_calibrations(equipment_id, plan_date DESC);

-- 1.4 设施设备维护保养记录（QR-023）
CREATE TABLE IF NOT EXISTS equipment_maintenances (
    id            UUID PRIMARY KEY,
    equipment_id  UUID NOT NULL REFERENCES equipment(id) ON DELETE CASCADE,
    maintain_date DATE NOT NULL DEFAULT CURRENT_DATE,
    maintain_type VARCHAR(30) NOT NULL DEFAULT 'ROUTINE' CHECK (maintain_type IN ('ROUTINE', 'REPAIR', 'CLEANING', 'CHECK')),
    content       TEXT NOT NULL,
    result        VARCHAR(60) NOT NULL DEFAULT '正常',
    operator_name VARCHAR(60) NOT NULL,
    remark        TEXT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_eq_mnt_eq ON equipment_maintenances(equipment_id, maintain_date DESC);

-- 1.5 设备报废单（QR-041）
CREATE TABLE IF NOT EXISTS equipment_scraps (
    id             UUID PRIMARY KEY,
    scrap_no       VARCHAR(60) NOT NULL UNIQUE,
    equipment_id   UUID NOT NULL REFERENCES equipment(id) ON DELETE RESTRICT,
    scrap_date     DATE NOT NULL DEFAULT CURRENT_DATE,
    reason         TEXT NOT NULL,
    residual_value NUMERIC(14, 2) NOT NULL DEFAULT 0,
    status         VARCHAR(20) NOT NULL DEFAULT 'APPROVED',
    applicant_name VARCHAR(60) NOT NULL,
    approver_name  VARCHAR(60) NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 1.6 扩展 training_records（PLAN QR-025 | REQUEST QR-027 | RECORD QR-026）
ALTER TABLE training_records ADD COLUMN IF NOT EXISTS record_type VARCHAR(20) NOT NULL DEFAULT 'RECORD';
ALTER TABLE training_records ADD COLUMN IF NOT EXISTS plan_year INT NOT NULL DEFAULT 2026;
ALTER TABLE training_records ADD COLUMN IF NOT EXISTS department_name VARCHAR(100) NULL;
ALTER TABLE training_records ADD COLUMN IF NOT EXISTS location VARCHAR(120) NULL;
ALTER TABLE training_records ADD COLUMN IF NOT EXISTS content TEXT NULL;
ALTER TABLE training_records ADD COLUMN IF NOT EXISTS status VARCHAR(20) NOT NULL DEFAULT 'COMPLETED';

-- 1.7 扩展 internal_audits（PLANNING QR-030 | PLAN QR-032 | RECORD QR-031）
ALTER TABLE internal_audits ADD COLUMN IF NOT EXISTS audit_stage VARCHAR(20) NOT NULL DEFAULT 'RECORD';
ALTER TABLE internal_audits ADD COLUMN IF NOT EXISTS audit_year INT NOT NULL DEFAULT 2026;
ALTER TABLE internal_audits ADD COLUMN IF NOT EXISTS dept_scope VARCHAR(200) NULL;
ALTER TABLE internal_audits ADD COLUMN IF NOT EXISTS clause_ref VARCHAR(120) NULL;
ALTER TABLE internal_audits ADD COLUMN IF NOT EXISTS capa_plan TEXT NULL;
ALTER TABLE internal_audits ADD COLUMN IF NOT EXISTS capa_due_date DATE NULL;
ALTER TABLE internal_audits ADD COLUMN IF NOT EXISTS verify_result TEXT NULL;

-- =====================================================================
-- 2. 现有业务表扩展（冷链验收 / 财务预付期初 / 召回实施 / 售后投诉 / 退回&销毁状态）
-- =====================================================================

-- 2.1 进货查验冷链字段（实际表名为 incoming_inspections，对齐 GSPLLJL / QR-007）
ALTER TABLE incoming_inspections ADD COLUMN IF NOT EXISTS is_cold_chain BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE incoming_inspections ADD COLUMN IF NOT EXISTS transport_mode VARCHAR(60) NULL;
ALTER TABLE incoming_inspections ADD COLUMN IF NOT EXISTS temp_control_mode VARCHAR(80) NULL;
ALTER TABLE incoming_inspections ADD COLUMN IF NOT EXISTS ship_depart_time TIMESTAMPTZ NULL;
ALTER TABLE incoming_inspections ADD COLUMN IF NOT EXISTS arrive_time TIMESTAMPTZ NULL;
ALTER TABLE incoming_inspections ADD COLUMN IF NOT EXISTS arrival_temp_c NUMERIC(5, 2) NULL;
ALTER TABLE incoming_inspections ADD COLUMN IF NOT EXISTS transit_temp_ok BOOLEAN NOT NULL DEFAULT TRUE;
ALTER TABLE incoming_inspections ADD COLUMN IF NOT EXISTS carrier_name VARCHAR(150) NULL;

-- 2.2 财务往来扩展
ALTER TABLE finance_payments ADD COLUMN IF NOT EXISTS pay_kind VARCHAR(20) NOT NULL DEFAULT 'SETTLE';
ALTER TABLE finance_payments ADD COLUMN IF NOT EXISTS status VARCHAR(20) NOT NULL DEFAULT 'POSTED';

-- 2.3 召回计划实施报告扩展（QR-040）
ALTER TABLE product_recalls ADD COLUMN IF NOT EXISTS plan_summary TEXT NULL;
ALTER TABLE product_recalls ADD COLUMN IF NOT EXISTS notify_count INT NOT NULL DEFAULT 0;
ALTER TABLE product_recalls ADD COLUMN IF NOT EXISTS actual_recovered_qty NUMERIC(14, 4) NOT NULL DEFAULT 0;
ALTER TABLE product_recalls ADD COLUMN IF NOT EXISTS disposal_method TEXT NULL;
ALTER TABLE product_recalls ADD COLUMN IF NOT EXISTS completed_at TIMESTAMPTZ NULL;

-- 2.4 售后档案 & 客户投诉扩展（实际表名为 after_sales_records & customer_complaints）
ALTER TABLE after_sales_records ADD COLUMN IF NOT EXISTS qa_conclusion TEXT NULL;
ALTER TABLE after_sales_records ADD COLUMN IF NOT EXISTS closed_at TIMESTAMPTZ NULL;
ALTER TABLE customer_complaints ADD COLUMN IF NOT EXISTS qa_conclusion TEXT NULL;
ALTER TABLE customer_complaints ADD COLUMN IF NOT EXISTS closed_at TIMESTAMPTZ NULL;

-- 2.5 确保 sales_return_applies & product_disposals 支持 RETURNED 状态（驳回修改重提）
ALTER TABLE sales_return_applies DROP CONSTRAINT IF EXISTS sales_return_applies_status_check;
ALTER TABLE sales_return_applies ADD CONSTRAINT sales_return_applies_status_check
    CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'INSPECTED', 'RETURNED', 'REJECTED'));

ALTER TABLE product_disposals DROP CONSTRAINT IF EXISTS product_disposals_status_check;
ALTER TABLE product_disposals ADD CONSTRAINT product_disposals_status_check
    CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'POSTED', 'RETURNED', 'REJECTED'));

-- 2.6 确保 quality_holds 支持 RETURNED 状态与释放意见
ALTER TABLE quality_holds DROP CONSTRAINT IF EXISTS quality_holds_status_check;
ALTER TABLE quality_holds ADD CONSTRAINT quality_holds_status_check
    CHECK (status IN ('LOCKED', 'PENDING_RELEASE', 'RELEASED', 'DISPOSED', 'RETURNED'));

-- =====================================================================
-- 3. 辅助管控核心表（XGQS 单据修改申请 & PARAXGSQ 权限修改申请）
-- =====================================================================

CREATE TABLE IF NOT EXISTS doc_change_requests (
    id                   UUID PRIMARY KEY,
    request_no           VARCHAR(60) NOT NULL UNIQUE,
    target_doc_type      VARCHAR(40) NOT NULL,
    target_doc_id        UUID NULL,
    target_doc_no        VARCHAR(80) NOT NULL,
    field_changes_json   JSONB NOT NULL DEFAULT '[]'::jsonb,
    reason               TEXT NOT NULL,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'RETURNED', 'REJECTED', 'EXECUTED')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    applicant_name       VARCHAR(60) NOT NULL,
    executor_name        VARCHAR(60) NULL,
    executed_at          TIMESTAMPTZ NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS permission_change_requests (
    id                   UUID PRIMARY KEY,
    request_no           VARCHAR(60) NOT NULL UNIQUE,
    target_user_id       UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    target_user_name     VARCHAR(60) NOT NULL,
    requested_role_ids   JSONB NOT NULL DEFAULT '[]'::jsonb,
    requested_role_names TEXT NULL,
    reason               TEXT NOT NULL,
    status               VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'RETURNED', 'REJECTED', 'EXECUTED')),
    workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL,
    applicant_name       VARCHAR(60) NOT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- =====================================================================
-- 4. 审批流定义补充（全部默认启用 auto_pass_when_empty = TRUE）
-- =====================================================================
INSERT INTO workflow_definitions (id, doc_type, doc_name, qr_code, is_enabled, auto_pass_when_empty, description)
VALUES
    ('00000000-0000-4000-8000-000000000101', 'DOC_CHANGE_REQUEST',  '单据修改申请单 (XGQS)',       'XGQS',     TRUE, TRUE, '已提交/已生效单据修改申请审批'),
    ('00000000-0000-4000-8000-000000000102', 'PERM_CHANGE_REQUEST', '权限修改申请 (PARAXGSQ)',     'PARAXGSQ', TRUE, TRUE, '员工角色权限变更审批，通过后自动生效'),
    ('00000000-0000-4000-8000-000000000103', 'QMS_DOC_CHANGE',      '体系文件编制更改/作废申请',   'QR-004',   TRUE, TRUE, 'QMS/SOP 文件新增、升版、作废、销毁审批'),
    ('00000000-0000-4000-8000-000000000104', 'SALES_RETURN_APPLY',  '销售退回申请单',              'QR-038',   TRUE, TRUE, '关联原出库单防超退审批'),
    ('00000000-0000-4000-8000-000000000105', 'QUALITY_HOLD',        '疑问/不合格器械解锁放行审批', 'QR-008',   TRUE, TRUE, '质量负责人审核解锁恢复可售'),
    ('00000000-0000-4000-8000-000000000106', 'DISPOSAL',            '不合格器械报废销毁审批',      'QR-039',   TRUE, TRUE, '审批通过后原子扣减库存')
ON CONFLICT (doc_type) DO NOTHING;

-- =====================================================================
-- 5. 动态打印模板配置表（覆盖全部 QR-001 ~ QR-046 共 46 份标准模板）
-- =====================================================================
CREATE TABLE IF NOT EXISTS print_templates (
    id              UUID PRIMARY KEY,
    code            VARCHAR(30) NOT NULL UNIQUE,
    title           VARCHAR(150) NOT NULL,
    category        VARCHAR(60) NOT NULL,
    source_type     VARCHAR(50) NOT NULL,
    version         VARCHAR(20) NOT NULL DEFAULT 'A/0',
    company_title   VARCHAR(200) NOT NULL DEFAULT '深圳市华畅医疗创新有限公司',
    header_note     TEXT NULL,
    footer_note     TEXT NULL,
    columns_json    JSONB NOT NULL DEFAULT '[]'::jsonb,
    signatures_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO print_templates (id, code, title, category, source_type, version, columns_json, signatures_json, footer_note)
VALUES
  (gen_random_uuid(), 'QR-001', '体系文件清单', '体系文件', 'qms_documents', 'A/0', '[{"title":"文件编号","key":"doc_no"},{"title":"文件名称","key":"doc_name"},{"title":"分类","key":"category"},{"title":"版本","key":"version"},{"title":"发布日期","key":"issue_date"},{"title":"状态","key":"status"}]'::jsonb, '[{"label":"编制","value":""},{"label":"审核","value":""},{"label":"批准","value":""}]'::jsonb, '华畅医疗受控体系文件清单，未经许可不得外传'),
  (gen_random_uuid(), 'QR-002', '外来文件清单', '体系文件', 'qms_external_documents', 'A/0', '[{"title":"文件编号","key":"doc_no"},{"title":"法规/文件名称","key":"doc_name"},{"title":"版本","key":"version"},{"title":"接收日期","key":"issue_date"},{"title":"状态","key":"status"}]'::jsonb, '[{"label":"收集人","value":""},{"label":"质量负责人","value":""}]'::jsonb, '外来法律法规及标准受控清单'),
  (gen_random_uuid(), 'QR-003', '文件发放回收记录表', '体系文件', 'qms_distributions', 'A/0', '[{"title":"文件编号","key":"doc_no"},{"title":"文件名称","key":"doc_name"},{"title":"动作","key":"action_type"},{"title":"份号","key":"copy_no"},{"title":"领用/退回人","key":"recipient_name"},{"title":"日期","key":"action_date"}]'::jsonb, '[{"label":"经办人","value":""},{"label":"领用/交回人","value":""}]'::jsonb, '文件受控发放、回收、销毁全程留痕'),
  (gen_random_uuid(), 'QR-004', '文件编制更改申请单', '体系文件', 'qms_doc_change', 'A/0', '[{"title":"申请单号","key":"request_no"},{"title":"文件编号","key":"doc_no"},{"title":"类型","key":"change_type"},{"title":"旧版","key":"old_version"},{"title":"新版","key":"new_version"},{"title":"原因/内容","key":"change_content"}]'::jsonb, '[{"label":"申请人","value":""},{"label":"质量负责人审核","value":""},{"label":"企业负责人批准","value":""}]'::jsonb, '体系文件新增/升版审批单'),
  (gen_random_uuid(), 'QR-005', '文件作废销毁清单', '体系文件', 'qms_obsolete_documents', 'A/0', '[{"title":"文件编号","key":"doc_no"},{"title":"文件名称","key":"doc_name"},{"title":"版本","key":"version"},{"title":"状态","key":"status"},{"title":"日期","key":"issue_date"}]'::jsonb, '[{"label":"销毁人","value":""},{"label":"监销人","value":""}]'::jsonb, '过期作废受控文件销毁台账'),
  (gen_random_uuid(), 'QR-006', '医疗器械随货同行单', '销售物流', 'delivery_note', 'A/0', '[{"title":"器械名称","key":"product_name"},{"title":"规格型号","key":"spec"},{"title":"注册证号","key":"reg_cert_no"},{"title":"生产企业","key":"manufacturer_name"},{"title":"批号","key":"batch_no"},{"title":"有效期至","key":"expiry_date"},{"title":"数量","key":"qty"}]'::jsonb, '[{"label":"制单人","value":""},{"label":"复核人","value":""},{"label":"收货单位签收","value":""}]'::jsonb, '随货同行单，收货单位核对无误后签收留存'),
  (gen_random_uuid(), 'QR-007', '购进(退)验收入库单', '采购验收', 'incoming_inspection', 'A/0', '[{"title":"器械名称","key":"product_name"},{"title":"批号","key":"batch_no"},{"title":"生产日期","key":"production_date"},{"title":"有效期至","key":"expiry_date"},{"title":"到货","key":"arrived_qty"},{"title":"合格","key":"qualified_qty"},{"title":"不合格","key":"unqualified_qty"},{"title":"结论","key":"conclusion"}]'::jsonb, '[{"label":"验收员","value":""},{"label":"保管员","value":""},{"label":"质量负责人","value":""}]'::jsonb, '含冷链温度查验记录'),
  (gen_random_uuid(), 'QR-008', '不合格报告单', '质量退换', 'quality_hold', 'A/0', '[{"title":"报告单号","key":"hold_no"},{"title":"器械名称","key":"product_name"},{"title":"批号","key":"batch_no"},{"title":"数量","key":"qty"},{"title":"原因","key":"reason"},{"title":"处置","key":"disposition"},{"title":"状态","key":"status"}]'::jsonb, '[{"label":"报告人","value":""},{"label":"质量负责人意见","value":""}]'::jsonb, '不合格/疑问器械锁定隔离与放行审批单'),
  (gen_random_uuid(), 'QR-009', '销售出库记录', '销售物流', 'sales_outbound', 'A/0', '[{"title":"器械名称","key":"product_name"},{"title":"规格","key":"spec"},{"title":"批号","key":"batch_no"},{"title":"UDI","key":"udi_code"},{"title":"有效期至","key":"expiry_date"},{"title":"数量","key":"qty"},{"title":"单价","key":"unit_price"}]'::jsonb, '[{"label":"制单人","value":""},{"label":"复核人","value":""}]'::jsonb, '符合 GSP 要求的医疗器械销售出库记录'),
  (gen_random_uuid(), 'QR-010', '合格供方目录', '首营准入', 'qualified_suppliers', 'A/0', '[{"title":"编码","key":"code"},{"title":"供方名称","key":"name"},{"title":"经营许可","key":"med_license_no"},{"title":"许可效期","key":"med_license_expiry"},{"title":"联系人","key":"contact_name"},{"title":"电话","key":"contact_phone"}]'::jsonb, '[{"label":"采购部","value":""},{"label":"质量负责人","value":""}]'::jsonb, '经首营审核通过的合格供应商名录'),
  (gen_random_uuid(), 'QR-011', '供方年度评价表', '首营准入', 'supplier_evaluation', 'A/0', '[{"title":"供方名称","key":"supplier_name"},{"title":"评价年度","key":"eval_year"},{"title":"资质合规","key":"license_score"},{"title":"交货质量","key":"quality_score"},{"title":"总评结论","key":"conclusion"},{"title":"评价人","key":"evaluator_name"}]'::jsonb, '[{"label":"评价人","value":""},{"label":"质量负责人","value":""}]'::jsonb, '年度合格供方再评价记录'),
  (gen_random_uuid(), 'QR-012', '出库复核记录', '销售物流', 'outbound_review', 'A/0', '[{"title":"复核单号","key":"review_no"},{"title":"出库单号","key":"outbound_no"},{"title":"复核日期","key":"review_date"},{"title":"复核结论","key":"result"},{"title":"复核员","key":"reviewer_name"},{"title":"备注","key":"comment"}]'::jsonb, '[{"label":"复核员","value":""},{"label":"质量部抽查","value":""}]'::jsonb, '双人复核确认货票相符、批号效期一致'),
  (gen_random_uuid(), 'QR-013', '库房温湿度记录表', '仓储养护', 'temp_humidity_logs', 'A/0', '[{"title":"仓库","key":"warehouse_name"},{"title":"记录时间","key":"recorded_at"},{"title":"温度(℃)","key":"temperature_c"},{"title":"湿度(%)","key":"humidity_pct"},{"title":"是否越界","key":"is_abnormal"},{"title":"记录人","key":"operator_name"}]'::jsonb, '[{"label":"保管/养护员","value":""},{"label":"质量负责人抽查","value":""}]'::jsonb, '常温库标准：温度 10~30℃，湿度 20~80%'),
  (gen_random_uuid(), 'QR-014', '经营库房检查与养护记录', '仓储养护', 'stock_inspections', 'A/0', '[{"title":"检查日期","key":"inspect_date"},{"title":"器械名称","key":"product_name"},{"title":"批号","key":"batch_no"},{"title":"类型","key":"inspect_type"},{"title":"检查结论","key":"result"},{"title":"养护员","key":"inspector_name"}]'::jsonb, '[{"label":"养护员","value":""},{"label":"质量负责人","value":""}]'::jsonb, '在库医疗器械定期外观与效期养护检查'),
  (gen_random_uuid(), 'QR-015', '医用耗材订货单', '销售物流', 'sales_order', 'A/0', '[{"title":"器械名称","key":"product_name"},{"title":"规格","key":"spec"},{"title":"单位","key":"unit"},{"title":"订货数量","key":"qty"},{"title":"含税单价","key":"unit_price"},{"title":"金额","key":"line_amount"}]'::jsonb, '[{"label":"销售经办","value":""},{"label":"审批人","value":""},{"label":"客户确认","value":""}]'::jsonb, '医用耗材/器械销售订货单'),
  (gen_random_uuid(), 'QR-016', '客户投诉记录表', '销售物流', 'customer_complaint', 'A/0', '[{"title":"投诉单号","key":"complaint_no"},{"title":"客户名称","key":"customer_name"},{"title":"器械/批号","key":"product_batch"},{"title":"严重度","key":"severity"},{"title":"投诉内容","key":"content"},{"title":"状态","key":"status"}]'::jsonb, '[{"label":"受理人","value":""},{"label":"质量负责人","value":""}]'::jsonb, '客户质量投诉调查与纠正预防记录'),
  (gen_random_uuid(), 'QR-017', '合格购方名录', '首营准入', 'qualified_customers', 'A/0', '[{"title":"编码","key":"code"},{"title":"客户名称","key":"name"},{"title":"类型","key":"customer_type"},{"title":"许可/执业证","key":"med_license_no"},{"title":"证照效期","key":"med_license_expiry"},{"title":"联系人","key":"contact_name"}]'::jsonb, '[{"label":"销售部","value":""},{"label":"质量负责人","value":""}]'::jsonb, '经资质审核通过的合格购货单位名录'),
  (gen_random_uuid(), 'QR-018', '售后服务管理档案', '销售物流', 'after_sale', 'A/0', '[{"title":"服务单号","key":"service_no"},{"title":"客户名称","key":"customer_name"},{"title":"器械名称","key":"product_name"},{"title":"服务类型","key":"service_type"},{"title":"服务内容","key":"description"},{"title":"结果","key":"result"}]'::jsonb, '[{"label":"服务人员","value":""},{"label":"客户确认","value":""}]'::jsonb, '医疗器械安装、培训、维修与回访档案'),
  (gen_random_uuid(), 'QR-019', '不良事件信息单', '质量退换', 'adverse_event', 'A/0', '[{"title":"事件单号","key":"event_no"},{"title":"严重度","key":"severity"},{"title":"器械名称","key":"product_name"},{"title":"批号","key":"batch_no"},{"title":"事件描述","key":"description"},{"title":"上报状态","key":"report_status"}]'::jsonb, '[{"label":"报告人","value":""},{"label":"质量负责人","value":""}]'::jsonb, '按医疗器械不良事件监测规定时限上报'),
  (gen_random_uuid(), 'QR-020', '召回事件报告单', '质量退换', 'product_recall', 'A/0', '[{"title":"召回单号","key":"recall_no"},{"title":"级别","key":"recall_level"},{"title":"器械名称","key":"product_name"},{"title":"批号","key":"batch_no"},{"title":"原因","key":"reason"},{"title":"受影响客户","key":"affected_summary"}]'::jsonb, '[{"label":"负责人","value":""},{"label":"企业负责人","value":""}]'::jsonb, '医疗器械召回启动与流向反查报告'),
  (gen_random_uuid(), 'QR-021', '设施设备台账', '人员设备', 'equipment_list', 'A/0', '[{"title":"设备编号","key":"eq_no"},{"title":"设备名称","key":"name"},{"title":"型号","key":"model"},{"title":"位置","key":"location"},{"title":"上次校准","key":"last_cal_date"},{"title":"下次校准","key":"next_cal_date"},{"title":"状态","key":"status"}]'::jsonb, '[{"label":"设备管理员","value":""},{"label":"质量负责人","value":""}]'::jsonb, '经营场所仓储、冷链、温湿度监测设备总台账'),
  (gen_random_uuid(), 'QR-022', '设施设备校准计划与记录', '人员设备', 'equipment_calibrations', 'A/0', '[{"title":"设备名称","key":"equipment_name"},{"title":"计划日期","key":"plan_date"},{"title":"实际日期","key":"actual_date"},{"title":"校准机构","key":"cal_org"},{"title":"证书号","key":"cert_no"},{"title":"结论","key":"result"}]'::jsonb, '[{"label":"管理员","value":""},{"label":"质量负责人","value":""}]'::jsonb, '温湿度计及冷藏设备年度校准溯源'),
  (gen_random_uuid(), 'QR-023', '设备维护保养记录表', '人员设备', 'equipment_maintenances', 'A/0', '[{"title":"设备名称","key":"equipment_name"},{"title":"保养日期","key":"maintain_date"},{"title":"类型","key":"maintain_type"},{"title":"维护内容","key":"content"},{"title":"结果","key":"result"},{"title":"操作人","key":"operator_name"}]'::jsonb, '[{"label":"维护人","value":""},{"label":"复核人","value":""}]'::jsonb, '日常清洁、检查、预防性维保及维修记录'),
  (gen_random_uuid(), 'QR-024', '员工健康档案', '人员设备', 'health_records', 'A/0', '[{"title":"员工姓名","key":"real_name"},{"title":"体检日期","key":"check_date"},{"title":"体检机构","key":"hospital"},{"title":"体检结论","key":"result"},{"title":"下次体检日","key":"next_date"}]'::jsonb, '[{"label":"人事行政","value":""},{"label":"质量负责人","value":""}]'::jsonb, '直接接触医疗器械岗位人员年度体检记录'),
  (gen_random_uuid(), 'QR-025', '年度培训计划', '人员设备', 'training_plans', 'A/0', '[{"title":"编号","key":"plan_no"},{"title":"年度","key":"plan_year"},{"title":"培训主题","key":"title"},{"title":"计划日期","key":"train_date"},{"title":"讲师","key":"trainer"},{"title":"学时","key":"hours"}]'::jsonb, '[{"label":"编制人","value":""},{"label":"质量负责人批准","value":""}]'::jsonb, '年度法律法规与岗位技能培训计划'),
  (gen_random_uuid(), 'QR-026', '培训记录表', '人员设备', 'training_records', 'A/0', '[{"title":"编号","key":"plan_no"},{"title":"主题","key":"title"},{"title":"日期","key":"train_date"},{"title":"讲师","key":"trainer"},{"title":"参训人","key":"attendees"},{"title":"考核结果","key":"exam_result"}]'::jsonb, '[{"label":"讲师","value":""},{"label":"质量负责人","value":""}]'::jsonb, '培训实施与考核效果评价表'),
  (gen_random_uuid(), 'QR-027', '培训申请表', '人员设备', 'training_requests', 'A/0', '[{"title":"编号","key":"plan_no"},{"title":"申请主题","key":"title"},{"title":"部门","key":"department_name"},{"title":"日期","key":"train_date"},{"title":"内容","key":"content"},{"title":"状态","key":"status"}]'::jsonb, '[{"label":"申请人","value":""},{"label":"部门审批","value":""}]'::jsonb, '内外部专项培训申请表'),
  (gen_random_uuid(), 'QR-028', '质量管理记录清单', '体系文件', 'qms_documents', 'A/0', '[{"title":"编号","key":"doc_no"},{"title":"记录名称","key":"doc_name"},{"title":"分类","key":"category"},{"title":"版本","key":"version"},{"title":"状态","key":"status"}]'::jsonb, '[{"label":"整理人","value":""},{"label":"质量负责人","value":""}]'::jsonb, '受控质量管理记录汇总'),
  (gen_random_uuid(), 'QR-029', '质量事故调查报告记录表', '质量退换', 'quality_accident', 'A/0', '[{"title":"事故单号","key":"accident_no"},{"title":"发生日期","key":"occur_date"},{"title":"标题","key":"title"},{"title":"原因分析","key":"root_cause"},{"title":"CAPA措施","key":"capa_plan"},{"title":"状态","key":"status"}]'::jsonb, '[{"label":"调查人","value":""},{"label":"质量负责人","value":""},{"label":"企业负责人","value":""}]'::jsonb, '重大质量事故原因剖析与整改闭环'),
  (gen_random_uuid(), 'QR-030', '质量体系自查策划表', '内审风控', 'internal_audit_plannings', 'A/0', '[{"title":"编号","key":"audit_no"},{"title":"年度","key":"audit_year"},{"title":"范围","key":"scope"},{"title":"部门","key":"dept_scope"},{"title":"审核人","key":"auditor_name"}]'::jsonb, '[{"label":"质量负责人","value":""},{"label":"企业负责人","value":""}]'::jsonb, '年度质量体系内部自查策划'),
  (gen_random_uuid(), 'QR-031', '质量体系自查记录', '内审风控', 'internal_audit_records', 'A/0', '[{"title":"编号","key":"audit_no"},{"title":"日期","key":"audit_date"},{"title":"条款","key":"clause_ref"},{"title":"发现项","key":"findings"},{"title":"CAPA整改","key":"capa_plan"},{"title":"状态","key":"capa_status"}]'::jsonb, '[{"label":"内审员","value":""},{"label":"被审部门","value":""},{"label":"质量负责人","value":""}]'::jsonb, '内审发现项及整改验证记录'),
  (gen_random_uuid(), 'QR-032', '质量体系自查计划表', '内审风控', 'internal_audit_plans', 'A/0', '[{"title":"编号","key":"audit_no"},{"title":"计划日期","key":"audit_date"},{"title":"范围","key":"scope"},{"title":"部门","key":"dept_scope"},{"title":"内审员","key":"auditor_name"}]'::jsonb, '[{"label":"编制人","value":""},{"label":"批准人","value":""}]'::jsonb, '内部审核实施日程计划表'),
  (gen_random_uuid(), 'QR-033', '货物运输单位评估表', '首营准入', 'first_business_carrier', 'A/0', '[{"title":"申报单号","key":"app_no"},{"title":"字段","key":"field"},{"title":"内容","key":"value"}]'::jsonb, '[{"label":"物流经办","value":""},{"label":"质量负责人","value":""},{"label":"企业负责人","value":""}]'::jsonb, '承运商运输资质与冷链能力准入评估'),
  (gen_random_uuid(), 'QR-034', '首营产品审批表', '首营准入', 'first_business_product', 'A/0', '[{"title":"申报单号","key":"app_no"},{"title":"字段","key":"field"},{"title":"内容","key":"value"}]'::jsonb, '[{"label":"申报人","value":""},{"label":"质量负责人","value":""},{"label":"企业负责人","value":""}]'::jsonb, '首次经营医疗器械注册证与技术资料审核'),
  (gen_random_uuid(), 'QR-035', '供货者首营审批表', '首营准入', 'first_business_supplier', 'A/0', '[{"title":"申报单号","key":"app_no"},{"title":"字段","key":"field"},{"title":"内容","key":"value"}]'::jsonb, '[{"label":"申报人","value":""},{"label":"质量负责人","value":""},{"label":"企业负责人","value":""}]'::jsonb, '首次合作供货单位合法资质审核'),
  (gen_random_uuid(), 'QR-036', '采购订单', '采购验收', 'purchase_order', 'A/0', '[{"title":"器械编码","key":"product_code"},{"title":"器械名称","key":"product_name"},{"title":"规格","key":"spec"},{"title":"单位","key":"unit"},{"title":"数量","key":"qty"},{"title":"单价","key":"unit_price"},{"title":"金额","key":"line_amount"}]'::jsonb, '[{"label":"采购员","value":""},{"label":"审批人","value":""},{"label":"供方确认","value":""}]'::jsonb, '华畅医疗标准采购订货单'),
  (gen_random_uuid(), 'QR-037', '退换货品清洁消毒记录', '质量退换', 'return_disinfections', 'A/0', '[{"title":"退回单号","key":"return_no"},{"title":"消毒日期","key":"disinfect_date"},{"title":"消毒方法","key":"method"},{"title":"区域","key":"area_name"},{"title":"操作人","key":"operator_name"},{"title":"备注","key":"note"}]'::jsonb, '[{"label":"操作人","value":""},{"label":"复核人","value":""}]'::jsonb, '退回器械入区前外包装清洁消毒留痕'),
  (gen_random_uuid(), 'QR-038', '退(换)货申请表', '质量退换', 'sales_return_apply', 'A/0', '[{"title":"器械名称","key":"product_name"},{"title":"批号","key":"batch_no"},{"title":"有效期","key":"expiry_date"},{"title":"退货数量","key":"return_qty"},{"title":"合格","key":"qualified_qty"},{"title":"不合格","key":"unqualified_qty"},{"title":"原因","key":"reason"}]'::jsonb, '[{"label":"申请人","value":""},{"label":"质量负责人","value":""},{"label":"企业负责人","value":""}]'::jsonb, '必须关联原出库单防止超退与混批'),
  (gen_random_uuid(), 'QR-039', '产品报废销毁单', '质量退换', 'product_disposal', 'A/0', '[{"title":"销毁单号","key":"disposal_no"},{"title":"器械名称","key":"product_name"},{"title":"批号","key":"batch_no"},{"title":"数量","key":"qty"},{"title":"销毁方式","key":"method"},{"title":"销毁地点","key":"location"},{"title":"原因","key":"reason"}]'::jsonb, '[{"label":"销毁人","value":""},{"label":"监销人","value":""},{"label":"质量负责人批准","value":""}]'::jsonb, 'GSP 要求双人现场监销并留存影像附件'),
  (gen_random_uuid(), 'QR-040', '召回计划实施情况报告', '质量退换', 'product_recall_report', 'A/0', '[{"title":"召回单号","key":"recall_no"},{"title":"器械/批号","key":"product_batch"},{"title":"通知客户数","key":"notify_count"},{"title":"实收数量","key":"actual_recovered_qty"},{"title":"处置方式","key":"disposal_method"},{"title":"实施总结","key":"plan_summary"}]'::jsonb, '[{"label":"负责人","value":""},{"label":"质量负责人","value":""},{"label":"药监报备","value":""}]'::jsonb, '召回过程进度与结果汇总报告'),
  (gen_random_uuid(), 'QR-041', '设施设备报废单', '人员设备', 'equipment_scraps', 'A/0', '[{"title":"报废单号","key":"scrap_no"},{"title":"设备编号","key":"eq_no"},{"title":"设备名称","key":"equipment_name"},{"title":"报废日期","key":"scrap_date"},{"title":"残值","key":"residual_value"},{"title":"原因","key":"reason"}]'::jsonb, '[{"label":"申请人","value":""},{"label":"批准人","value":""}]'::jsonb, '设施设备淘汰报废核销审批记录'),
  (gen_random_uuid(), 'QR-042', '购货者资质审批表', '首营准入', 'first_business_customer', 'A/0', '[{"title":"申报单号","key":"app_no"},{"title":"字段","key":"field"},{"title":"内容","key":"value"}]'::jsonb, '[{"label":"销售经办","value":""},{"label":"质量负责人","value":""},{"label":"企业负责人","value":""}]'::jsonb, '购货客户执业/经营资格审核准入表'),
  (gen_random_uuid(), 'QR-043', '退(换)货信息单', '质量退换', 'sales_return_apply', 'A/0', '[{"title":"器械名称","key":"product_name"},{"title":"批号","key":"batch_no"},{"title":"有效期","key":"expiry_date"},{"title":"退回数量","key":"return_qty"},{"title":"验收合格","key":"qualified_qty"},{"title":"验收不合格","key":"unqualified_qty"}]'::jsonb, '[{"label":"验收员","value":""},{"label":"保管员","value":""},{"label":"质量负责人","value":""}]'::jsonb, '退回器械重验入库流转信息单'),
  (gen_random_uuid(), 'QR-044', '质量信息反馈汇总表', '内审风控', 'risk_consultations', 'A/0', '[{"title":"单号","key":"consult_no"},{"title":"日期","key":"consult_date"},{"title":"议题","key":"topic"},{"title":"评估","key":"assessment"},{"title":"决策","key":"decision"}]'::jsonb, '[{"label":"记录人","value":""},{"label":"质量负责人","value":""}]'::jsonb, '外部质量反馈与风险信息汇总'),
  (gen_random_uuid(), 'QR-045', '质量安全风险会商控制记录', '内审风控', 'risk_consultations', 'A/0', '[{"title":"会商单号","key":"consult_no"},{"title":"日期","key":"consult_date"},{"title":"参会人","key":"attendees"},{"title":"议题","key":"topic"},{"title":"风险评估","key":"assessment"},{"title":"决策","key":"decision"}]'::jsonb, '[{"label":"主持人","value":""},{"label":"参会签名","value":""}]'::jsonb, '定期质量安全风险会商与控制措施记录'),
  (gen_random_uuid(), 'QR-046', '退货返回厂家签收单', '采购验收', 'purchase_return', 'A/0', '[{"title":"器械名称","key":"product_name"},{"title":"批号","key":"batch_no"},{"title":"有效期","key":"expiry_date"},{"title":"退货数量","key":"return_qty"},{"title":"原因","key":"reason"}]'::jsonb, '[{"label":"退货经办","value":""},{"label":"承运人","value":""},{"label":"供方/厂家签收","value":""}]'::jsonb, '采购退货发回供应商/厂家确认签收单')
ON CONFLICT (code) DO NOTHING;
