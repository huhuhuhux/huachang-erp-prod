# Phase 7 详细工程规格书 — 现有模块深度返工 + 全流程审批 + 真实数据打印引擎 + 辅助管控

> **QA 验收红线（违反任意一条直接打回重做）**：
> 1. 严禁任何页面保留纯只读表格，所有列表必须具备完整的“新增 / 编辑 / 状态流转 / 详情查看 / 真实打印”能力。
> 2. 严禁任何打印模板使用硬编码假行（如 `多参数病人监护仪`）；打印必须从数据库真实单据渲染，且每个业务模块列表行都必须有一键打印按钮。
> 3. 严禁绕过 `submit_workflow_tx` 硬编码 `APPROVED` 或 `POSTED`；销售退回 (`SALES_RETURN_APPLY`)、不合格锁定/放行 (`QUALITY_HOLD`)、报废销毁 (`DISPOSAL`) 必须全部接入统一审批流（空流程自动直通，配置节点后走真实多级审批）。
> 4. 采购订单、销售订单、销售出库单均必须支持 **`Form.List` 多行动态明细** 与 **表格展开查看明细行**；销售订单批准后必须支持 **一键下推销售出库（自动按 FEFO 选批）**。
> 5. 数据库新增迁移 `0006_phase7_depth_and_aux_controls.sql` 必须同时在 `huachang_erp_prod` 和 `huachang_erp_demo` 幂等执行；`prod` 保持纯净（0 条业务测试数据），`demo` 补齐丰富的 Phase 7 演示数据。

---

## 一、数据库迁移设计 (`backend/migrations/0006_phase7_depth_and_aux_controls.sql`)

### 1.1 GSP 质量体系保障完整子表（补齐 `QR-001~005`, `QR-021~027`, `QR-030~032`, `QR-041`）
1. **`qms_document_distributions`（文件发放/回收记录 `QR-003`）**：
   - `id UUID PK`, `document_id UUID NOT NULL REFERENCES qms_documents(id) ON DELETE CASCADE`, `action_type VARCHAR(20) NOT NULL CHECK (action_type IN ('ISSUE', 'RECALL', 'DESTROY'))`, `recipient_dept VARCHAR(100)`, `recipient_name VARCHAR(60) NOT NULL`, `copy_no VARCHAR(40)`, `qty INT NOT NULL DEFAULT 1`, `action_date DATE NOT NULL DEFAULT CURRENT_DATE`, `operator_name VARCHAR(60) NOT NULL`, `remark TEXT`, `created_at TIMESTAMPTZ DEFAULT NOW()`
2. **`qms_document_change_requests`（文件编制/更改/作废申请单 `QR-004` / `QR-005`）**：
   - `id UUID PK`, `request_no VARCHAR(60) UNIQUE NOT NULL`, `document_id UUID NULL REFERENCES qms_documents(id) ON DELETE SET NULL`, `doc_no VARCHAR(60) NOT NULL`, `doc_name VARCHAR(200) NOT NULL`, `change_type VARCHAR(20) NOT NULL CHECK (change_type IN ('CREATE', 'REVISE', 'OBSOLETE', 'DESTROY'))`, `old_version VARCHAR(20)`, `new_version VARCHAR(20)`, `reason TEXT NOT NULL`, `change_content TEXT NOT NULL`, `status VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'REJECTED'))`, `workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL`, `applicant_name VARCHAR(60) NOT NULL`, `created_at TIMESTAMPTZ DEFAULT NOW()`, `updated_at TIMESTAMPTZ DEFAULT NOW()`
3. **`equipment_calibrations`（设备校准计划与记录 `QR-022`）**：
   - `id UUID PK`, `equipment_id UUID NOT NULL REFERENCES equipment(id) ON DELETE CASCADE`, `plan_date DATE NOT NULL`, `actual_date DATE NULL`, `cal_org VARCHAR(150)`, `cert_no VARCHAR(80)`, `result VARCHAR(20) NOT NULL DEFAULT 'PLANNED' CHECK (result IN ('PLANNED', 'PASS', 'FAIL'))`, `next_due_date DATE NULL`, `operator_name VARCHAR(60) NOT NULL`, `remark TEXT`, `created_at TIMESTAMPTZ DEFAULT NOW()`
4. **`equipment_maintenances`（设施设备维护保养记录 `QR-023`）**：
   - `id UUID PK`, `equipment_id UUID NOT NULL REFERENCES equipment(id) ON DELETE CASCADE`, `maintain_date DATE NOT NULL DEFAULT CURRENT_DATE`, `maintain_type VARCHAR(30) NOT NULL DEFAULT 'ROUTINE' CHECK (maintain_type IN ('ROUTINE', 'REPAIR', 'CLEANING', 'CHECK'))`, `content TEXT NOT NULL`, `result VARCHAR(60) NOT NULL DEFAULT '正常'`, `operator_name VARCHAR(60) NOT NULL`, `remark TEXT`, `created_at TIMESTAMPTZ DEFAULT NOW()`
5. **`equipment_scraps`（设备报废单 `QR-041`）**：
   - `id UUID PK`, `scrap_no VARCHAR(60) UNIQUE NOT NULL`, `equipment_id UUID NOT NULL REFERENCES equipment(id) ON DELETE RESTRICT`, `scrap_date DATE NOT NULL DEFAULT CURRENT_DATE`, `reason TEXT NOT NULL`, `residual_value NUMERIC(14,2) NOT NULL DEFAULT 0`, `status VARCHAR(20) NOT NULL DEFAULT 'APPROVED'`, `applicant_name VARCHAR(60) NOT NULL`, `approver_name VARCHAR(60)`, `created_at TIMESTAMPTZ DEFAULT NOW()`
6. **`training_records` 扩展字段**（`ALTER TABLE training_records ADD COLUMN IF NOT EXISTS`）：
   - `record_type VARCHAR(20) NOT NULL DEFAULT 'RECORD'` (`PLAN` 年度计划 QR-025 | `REQUEST` 培训申请 QR-027 | `RECORD` 培训实施记录 QR-026)
   - `plan_year INT DEFAULT 2026`, `department_name VARCHAR(100)`, `location VARCHAR(120)`, `content TEXT`, `status VARCHAR(20) NOT NULL DEFAULT 'COMPLETED'`
7. **`internal_audits` 扩展字段**（`ALTER TABLE internal_audits ADD COLUMN IF NOT EXISTS`）：
   - `audit_stage VARCHAR(20) NOT NULL DEFAULT 'RECORD'` (`PLANNING` 策划 QR-030 | `PLAN` 计划 QR-032 | `RECORD` 自查记录 QR-031)
   - `audit_year INT DEFAULT 2026`, `dept_scope VARCHAR(200)`, `clause_ref VARCHAR(120)`, `capa_plan TEXT`, `capa_due_date DATE`, `verify_result TEXT`

### 1.2 采购验收冷链扩展 + 财务往来扩展 + 召回实施扩展
1. **`purchase_inspections` 扩展冷链字段（对齐 `GSPLLJL` / `QR-007`）**：
   - `is_cold_chain BOOLEAN NOT NULL DEFAULT FALSE`
   - `transport_mode VARCHAR(60)`, `temp_control_mode VARCHAR(80)`, `ship_depart_time TIMESTAMPTZ`, `arrive_time TIMESTAMPTZ`, `arrival_temp_c NUMERIC(5,2)`, `transit_temp_ok BOOLEAN DEFAULT TRUE`, `carrier_name VARCHAR(150)`
2. **`finance_payments` 扩展**：
   - `pay_kind VARCHAR(20) NOT NULL DEFAULT 'SETTLE'` (`SETTLE` 正常收付款 | `PREPAY` 采购预付/销售预收 | `OPENING` 期初应收/应付)
   - `status VARCHAR(20) NOT NULL DEFAULT 'POSTED'`
3. **`product_recalls` 扩展（对齐 `QR-040` 召回计划实施情况报告）**：
   - `plan_summary TEXT`, `notify_count INT NOT NULL DEFAULT 0`, `actual_recovered_qty NUMERIC(14,4) NOT NULL DEFAULT 0`, `disposal_method TEXT`, `completed_at TIMESTAMPTZ`
4. **`sales_after_sales` & `customer_complaints` 扩展**：支持编辑、结案、质量部处理结论字段 (`qa_conclusion TEXT`, `closed_at TIMESTAMPTZ`)。

### 1.3 辅助管控核心表（对齐金博辅助管理 4 大关键功能）
1. **`doc_change_requests`（单据修改申请单 `XGQS`）**：
   - `id UUID PK`, `request_no VARCHAR(60) UNIQUE NOT NULL`, `target_doc_type VARCHAR(40) NOT NULL`, `target_doc_id UUID NULL`, `target_doc_no VARCHAR(80) NOT NULL`, `field_changes_json JSONB NOT NULL DEFAULT '[]'::jsonb`, `reason TEXT NOT NULL`, `status VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'REJECTED', 'EXECUTED'))`, `workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL`, `applicant_name VARCHAR(60) NOT NULL`, `executor_name VARCHAR(60)`, `executed_at TIMESTAMPTZ`, `created_at TIMESTAMPTZ DEFAULT NOW()`, `updated_at TIMESTAMPTZ DEFAULT NOW()`
2. **`permission_change_requests`（权限修改申请 `PARAXGSQ`）**：
   - `id UUID PK`, `request_no VARCHAR(60) UNIQUE NOT NULL`, `target_user_id UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT`, `target_user_name VARCHAR(60) NOT NULL`, `requested_role_ids JSONB NOT NULL DEFAULT '[]'::jsonb`, `requested_role_names TEXT`, `reason TEXT NOT NULL`, `status VARCHAR(20) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'IN_APPROVAL', 'APPROVED', 'REJECTED', 'EXECUTED'))`, `workflow_instance_id UUID NULL REFERENCES workflow_instances(id) ON DELETE SET NULL`, `applicant_name VARCHAR(60) NOT NULL`, `created_at TIMESTAMPTZ DEFAULT NOW()`, `updated_at TIMESTAMPTZ DEFAULT NOW()`
3. **新增审批流定义种子**（幂等 `ON CONFLICT (doc_type) DO NOTHING`）：
   - `DOC_CHANGE_REQUEST`（单据修改申请单 `XGQS`）
   - `PERM_CHANGE_REQUEST`（权限修改申请 `PARAXGSQ`）
   - `QMS_DOC_CHANGE`（体系文件编制更改/作废申请 `QR-004/005`）
   - 并确认现有 `SALES_RETURN_APPLY`、`QUALITY_HOLD`、`DISPOSAL` 均在 `workflow_definitions` 中并启用 `auto_pass_when_empty = TRUE`。
4. **新增动态打印模板配置表 `print_templates`**：
   - `id UUID PK`, `code VARCHAR(30) UNIQUE NOT NULL`（覆盖全部 `QR-001` ~ `QR-046` 共 46 份及常用业务单据）, `title VARCHAR(150) NOT NULL`, `category VARCHAR(60) NOT NULL`, `source_type VARCHAR(50) NOT NULL`（关联真实数据来源类型）, `version VARCHAR(20) NOT NULL DEFAULT 'A/0'`, `company_title VARCHAR(200) NOT NULL DEFAULT '深圳市华畅医疗创新有限公司'`, `header_note TEXT`, `footer_note TEXT`, `columns_json JSONB NOT NULL`, `signatures_json JSONB NOT NULL`, `updated_at TIMESTAMPTZ DEFAULT NOW()`

---

## 二、后端 API 详细规格

### 2.1 `routes/gsp_system.rs`（全部 5 大域完整 CRUD + 子表 + 告警联动）
- **体系文件 (`QR-001~005`)**:
  - `GET/POST /api/gsp/documents`, `PUT/DELETE /api/gsp/documents/{id}`
  - `GET/POST /api/gsp/documents/{id}/distributions`（发放/回收/销毁记录 `QR-003`）
  - `GET/POST /api/gsp/doc-change-requests` + `POST /api/gsp/doc-change-requests/{id}/submit`（走 `QMS_DOC_CHANGE` 审批流，批准后自动更新文件版本或状态为 `OBSOLETE`！）
- **员工健康档案 (`QR-024`)**:
  - `GET/POST /api/gsp/health-records`, `PUT/DELETE /api/gsp/health-records/{id}`（返回距下次体检剩余天数与到期预警标记）
- **培训管理 (`QR-025/026/027`)**:
  - `GET/POST /api/gsp/trainings`（支持按 `record_type` 筛选计划/申请/记录）, `PUT/DELETE /api/gsp/trainings/{id}`
- **设施设备与校准维保报废 (`QR-021/022/023/041`)**:
  - `GET/POST /api/gsp/equipment`, `PUT/DELETE /api/gsp/equipment/{id}`
  - `GET/POST /api/gsp/equipment/{id}/calibrations`（记录校准后自动回写 `equipment.last_cal_date` 与 `next_cal_date`！）
  - `GET/POST /api/gsp/equipment/{id}/maintenances`（维修/保养记录 `QR-023`）
  - `GET/POST /api/gsp/equipment/{id}/scrap`（设备报废单 `QR-041`，原子更新 `equipment.status = 'SCRAPPED'`）
- **体系自查与内审 (`QR-030/031/032`)**:
  - `GET/POST /api/gsp/internal-audits`（支持策划/计划/记录三阶段）, `PUT/DELETE /api/gsp/internal-audits/{id}`（支持 CAPA 整改闭环更新）

### 2.2 `routes/quality.rs` & `services/workflow.rs`（彻底消除审批流绕过 + 补齐全部质量闭环）
- **销售退回 (`QR-038 / 037 / 043`)**:
  - `POST /api/quality/return-applies`：创建为 `DRAFT`（支持多行明细或关联原单行，带防超退校验），返回 `id` 和 `return_no`；
  - `POST /api/quality/return-applies/{id}/submit`：调用 `submit_workflow_tx(..., "SALES_RETURN_APPLY", ...)`！在 `on_workflow_approved_tx` 中回调更新 `sales_return_applies.status = 'APPROVED'` 并锁定已退数量！
  - `GET /api/quality/return-applies/{id}/disinfections` & `POST /api/quality/return-applies/{id}/disinfect`（清洁消毒记录 `QR-037`）；
  - `POST /api/quality/return-applies/{id}/inspect`：仅允许 `APPROVED` 状态的退货单执行重验入库（`QR-043`）；
  - `GET /api/quality/return-applies` 同时返回 `items` 明细和 `disinfection_count`，便于 UI 展示与打印。
- **不合格/疑问器械控制 (`QR-008`)**:
  - `POST /api/quality/holds`：创建并立即锁定批次，并支持通过 `POST /api/quality/holds/{id}/submit-release` 走 `QUALITY_HOLD` 审批流（审批通过后自动解锁恢复 `NORMAL`），同时保留有权限质量负责人的直接审核解锁并记录完整审计日志。
- **报废销毁 (`QR-039`)**:
  - `POST /api/quality/disposals`：创建为 `DRAFT`（双人监销校验：销毁人与监销人不得为空，不得超库存）；
  - `POST /api/quality/disposals/{id}/submit`：调用 `submit_workflow_tx(..., "DISPOSAL", ...)`！在 `on_workflow_approved_tx` 审批通过时才真正执行 `stock_out_tx` 原子扣减库存并置为 `POSTED`！（如果空流程免审直通，则在 submit 同事务中自动通过并原子过账，兼顾严格合规与便捷演示！）
- **质量事故调查 (`QR-029`)**:
  - `GET/POST /api/quality/accidents`, `PUT /api/quality/accidents/{id}`（含根本原因、CAPA 计划、结案）
- **召回计划实施 (`QR-020 / QR-040`)**:
  - 新增 `PUT /api/quality/recalls/{id}`：录入通知家数、实际召回数量、处置方式、实施结论并可标记 `COMPLETED`（生成 `QR-040` 打印数据）
- **不良事件 (`QR-019`) & 风险会商 (`QR-045`)**:
  - 补充 `PUT /api/quality/adverse-events/{id}`（上报状态流转 `PENDING -> REPORTED -> CLOSED`）与 `PUT /api/quality/risk-consultations/{id}`

### 2.3 `routes/purchase.rs`、`routes/sales.rs`、`routes/warehouse.rs`、`routes/finance.rs` 深度增强
- **采购 (`purchase.rs`)**:
  - `GET /api/purchase/orders` 返回完整 `items` 数组；新增 `PUT /api/purchase/orders/{id}`（编辑草稿多行明细）与 `POST /api/purchase/orders/{id}/void`（订单作废 `CancelDD`）；
  - `POST /api/purchase/receipts/{id}/inspect` 接受冷链验收字段（`is_cold_chain`, `transport_mode`, `temp_control_mode`, `ship_depart_time`, `arrive_time`, `arrival_temp_c`, `transit_temp_ok`, `carrier_name`）并落库；`GET /api/purchase/inspections` 返回完整 `items` 与冷链字段。
- **销售 (`sales.rs`)**:
  - `GET /api/sales/orders` 返回完整 `items` 数组；新增 `PUT /api/sales/orders/{id}`（编辑草稿多行明细）、`POST /api/sales/orders/{id}/void`（订单作废 `CancelDD`）；
  - **新增 `POST /api/sales/orders/{id}/push-outbound`**：审批通过的销售订单一键下推销售出库，自动按 FEFO 算法为每一行商品分配未过期合格批次，遇库存不足或全部过期则返回清晰结构化 422 提示！
  - 新增 `PUT /api/sales/after-sales/{id}` 与 `PUT /api/sales/complaints/{id}`（编辑与闭环结案）。
- **仓储 (`warehouse.rs`)**:
  - 新增 `POST /api/warehouse/other-in`（其它入库 `KCYB`）与 `POST /api/warehouse/other-out`（其它出库 `KCSB`），均写入 `inventory_ledger` 与 `audit_logs`；
  - 确认 `PUT /api/warehouse/stocktakes/{id}/counts` 可被前端直接录入每一行 `actual_qty` 并实时展示盈亏差异后过账。
- **财务往来 (`finance.rs`)**:
  - `POST /api/finance/payments` 支持 `pay_kind`（`SETTLE` 正常收付款 | `PREPAY` 预付/预收 | `OPENING` 期初应收/应付），`ledger_summary` 正确将 `OPENING` 计入期初余额、`PREPAY` 与 `SETTLE` 计入已收/已付；
  - 新增 `DELETE /api/finance/payments/{id}`、`DELETE /api/finance/invoices/{id}`（带审计留痕，供误录冲正）。

### 2.4 新增辅助管控与打印中心路由 (`routes/aux_controls.rs` & `routes/print.rs`)
- **未审核单据总览 (`NOHEBILLLIST`)**：`GET /api/aux/unapproved-bills` — 跨表聚合所有 `DRAFT` / `IN_APPROVAL` 状态的业务单据（首营、采购订单、销售订单、销售退回、报废销毁、单据修改申请、权限修改申请、文件更改申请），返回统一列表并支持一键跳转到对应页面或审批中心。
- **订单作废管理 (`CancelDD`)**：`GET /api/aux/cancellable-orders` + `POST /api/aux/cancel-order`（支持作废未收货采购订单 / 未出库销售订单，带原因与事务审计）。
- **单据修改申请单 (`XGQS`)**：`GET/POST /api/aux/doc-change-requests` + `POST /api/aux/doc-change-requests/{id}/submit`（走 `DOC_CHANGE_REQUEST` 审批流）+ `POST /api/aux/doc-change-requests/{id}/execute`（批准后标记已执行并留痕）。
- **权限修改申请 (`PARAXGSQ`)**：`GET/POST /api/aux/perm-change-requests` + `POST /api/aux/perm-change-requests/{id}/submit`（走 `PERM_CHANGE_REQUEST` 审批流；批准回调自动将申请的角色授予目标员工并失效其旧权限缓存！）。
- **真实数据动态打印引擎 & 批量打印 (`routes/print.rs`)**：
  - `GET /api/print/templates`：返回数据库全部 46+ 份模板配置（覆盖 `QR-001` ~ `QR-046`）；
  - `PUT /api/print/templates/{code}`：在线修改抬头、版本号、页眉页脚说明、签名栏配置（即时落库，零重启生效）；
  - `GET /api/print/render/{code}?doc_id=...`：根据真实业务表查询真实单据数据，返回标准 `PrintDocData` JSON（包括真实表头、真实明细行、真实审批签名人）；若为台账类模板（如 `QR-001`, `QR-010`, `QR-017`, `QR-021`, `QR-024`）则直接渲染全量或筛选后的真实台账行；
  - `POST /api/print/batch-render`（`BatchPrint`）：接收 `{ template_code, doc_ids: [...] }`，返回多张单据的连续打印分页渲染数据包（`@media print { .hc-page-break { page-break-after: always; } }`）。

---

## 三、前端页面详细改造要求

1. **`GspSystemPage.tsx`**（从 28 行彻底重写）：
   - 5 个深度子工作台，全部支持新增、编辑、删除、搜索、状态筛选、子记录抽屉（发放回收/更改申请/校准记录/维保记录/报废单）、真实数据打印按钮（对应 `QR-001~005`, `QR-021~027`, `QR-030~032`, `QR-041`）。
2. **`QualityPage.tsx`**：
   - 7 个完整页签：销售退回闭环（含新建防超退申请、提交审批、清洁消毒 `QR-037`、重验入库 `QR-043`、打印 `QR-038`/`QR-037`/`QR-043`）、不合格/疑问控制（`QR-008` 锁批/解锁/打印）、报废销毁（`QR-039` 新建/提交审批/双人监销/打印）、召回与实施报告（`QR-020`/`QR-040` 反查客户 + 录入实施情况 + 打印）、不良事件（`QR-019` 上报/状态流转/打印）、质量事故调查（`QR-029` 新建/CAPA 结案/打印）、风险会商（`QR-045` 新建/编辑/打印）。
3. **`PurchasePage.tsx` & `SalesPage.tsx`**：
   - 采购订单、销售订单、销售出库均升级为 **`Form.List` 动态增删多行商品**，自动实时汇总总金额；
   - 列表支持 **展开查看明细行**；草稿支持 **编辑** 和 **作废**；
   - 采购进货查验验收弹窗增加 **冷链运输查验区块**（是否冷链、启运/到货时间、到货温度、温控状况、承运单位）；
   - 销售订单审批通过后提供 **「一键下推 FEFO 出库」** 按钮；
   - 采购订单 (`QR-036`)、采购验收 (`QR-007`)、采购退货 (`QR-046`)、销售订单 (`QR-015`)、销售出库 (`QR-009`)、出库复核 (`QR-012`)、随货同行 (`QR-006`) 全部接入真实数据打印预览按钮。
4. **`InventoryExpiryPage.tsx`**：
   - 盘点管理新增 **「录入实盘数量」抽屉/弹窗**，逐批填写实盘数并实时高亮盘盈/盘亏数量，保存后再执行过账调整；
   - 新增 **「其它入库」** 与 **「其它出库」** 按钮及弹窗；
   - 效期报告/库存台账接入打印按钮。
5. **`FirstBusinessPage.tsx`、`SupplierEvaluationsPage.tsx`、`QualifiedDirectoryPage.tsx`**：
   - 首营详情抽屉改为中文标签 `Descriptions` 结构化渲染（彻底移除原始 `<pre>JSON</pre>`）；
   - 支持编辑 `DRAFT`/`RETURNED` 首营申请；
   - 全部接入真实数据打印（`QR-034`, `QR-035`, `QR-042`, `QR-033`, `QR-011`, `QR-010`, `QR-017`）。
6. **`FinancePage.tsx`**（从 49 行彻底重写）：
   - 增加「新建付款/预付/期初应付」「新建收款/预收/期初应收」「登记进项收票/销项开票」完整弹窗与删除冲正；
   - 支持按往来单位筛选、账龄明细查看与 CSV 导出。
7. **`PrintTemplatesPage.tsx` + `PrintPreviewModal.tsx`**：
   - 从后端加载全部 **46 份 `QR-*` 模板**（按分类分组：体系文件/首营准入/采购验收/仓储养护/销售物流/质量退换/人员设备/内审风控）；
   - 在线编辑任意模板的抬头、版本号、页脚说明并持久化保存；
   - 选择任意模板后弹出**真实单据选择器**（列出数据库中的真实单据），支持单张预览打印与**勾选多张单据批量连续打印 (`BatchPrint`)**；严禁出现硬编码假数据！
8. **新增 `AuxControlsPage.tsx`（辅助管控中心）**：
   - 4 个页签：`未审核单据总览 (NOHEBILLLIST)`、`订单作废管理 (CancelDD)`、`单据修改申请单 (XGQS)`、`权限修改申请 (PARAXGSQ)`，并挂载到侧边栏菜单与 `CommandPalette`（同时移除 `AppLayout.tsx` 中过时的 `S5` 角标）。
9. **`TraceabilityPage.tsx` & `ShippingAftersalesPage.tsx` & `TempMaintainPage.tsx`**：
   - `TraceabilityPage.tsx` 仅在 `accountSet === 'demo'` 时显示 `DEMO-*` 快捷标签，正式账套动态显示真实最新批号；
   - `ShippingAftersalesPage.tsx` 补充售后/投诉编辑结案弹窗与 `QR-016`/`QR-018` 打印；
   - `TempMaintainPage.tsx` 补充 `QR-013`/`QR-014` 真实打印按钮。

---

## 四、测试与验收清单（`cargo test` + 实时端到端验收）

1. `cargo test` 全部通过，且新增 Phase 7 自动化测试：
   - 销售退回申请走审批流 → 防超退拦截 → 清洁消毒 → 重验入库闭环测试；
   - 报废销毁单走审批流 → 审批通过后才扣减库存测试；
   - 销售订单多行明细 → 审批 → 一键下推 FEFO 出库测试；
   - 盘点单录入实盘差异 → 过账调整库存测试；
   - 权限修改申请 (`PARAXGSQ`) 审批通过自动赋予角色测试；
   - 打印中心真实单据渲染 (`GET /api/print/render/QR-036?doc_id=...`) 与批量渲染测试。
2. `npm.cmd run build` 0 TypeScript 错误，bundle 保持按路由懒加载。
3. 双账套迁移全部成功：`huachang_erp_prod` 零业务脏数据，`huachang_erp_demo` 预置完整 Phase 7 演示数据。
