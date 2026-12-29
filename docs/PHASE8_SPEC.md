# Phase 8 详细工程规格书 — 采购全流程扩展 + 价格记忆 + 库存限量 + UDI/条码核销 + 商品导入 + 证照对照与税收编码

> **对标金博 6.6 模块清单**：
> - 采购计划 (`JHJH` / `PHJH`)、采购询价 (`JHXJ`)、采购合同 (`JHHT`)
> - 采购拒收报告单 (`JSLJ`)、采购退回申请 (`JTSQ`)、采购退补单 (`JHBT`)
> - 直调医疗器械采购记录 (`GSPJL209`) & 直调医疗器械进货查验记录 (`GSPJL210`)
> - 供商业务员授权信息 (`GXRY`) & 供商委托品种管理 (`SUWT`)
> - 供商价格记忆管理 (`iiukws`) & 库存上下限量管理 (`ASDFASDF`)
> - 器械条码规则 (`QXTM`) / UDI 码规则设置 (`UDIQXTM`)、UDI 层级表 (`UDICJB`)、UDI 码核销记录 (`UDIHX`)、序列号核销记录 (`XNOHX`)、监管码查询/更正/导出
> - 电子表/CSV 批量导入商品信息 (`GetExeclToGood`)
> - 证照对照表（本企业/供商/客户：`TreeZzDzb`/`SuppZzDzb`/`ClntZzDzb`）& 税收编码分类 (`Ssbh`)

---

## 一、数据库迁移 (`backend/migrations/0007_phase8_procurement_udi_mdm.sql`)

### 1.1 采购前置与例外单据
1. **`purchase_plans` & `purchase_plan_items`（采购计划 `JHJH` / 临时采购计划 `PHJH`）**：
   - 主表：`id UUID PK`, `plan_no VARCHAR(60) UNIQUE NOT NULL`, `plan_type VARCHAR(20) NOT NULL DEFAULT 'REGULAR' CHECK (plan_type IN ('REGULAR', 'TEMP'))`, `plan_date DATE DEFAULT CURRENT_DATE`, `dept_name VARCHAR(100)`, `planner_name VARCHAR(60) NOT NULL`, `status VARCHAR(20) DEFAULT 'DRAFT' CHECK (status IN ('DRAFT','IN_APPROVAL','APPROVED','CONVERTED','VOID'))`, `workflow_instance_id UUID NULL`, `remark TEXT`, `created_at/updated_at`
   - 明细：`id UUID PK`, `plan_id UUID FK`, `product_id UUID FK`, `suggested_supplier_id UUID NULL FK`, `plan_qty NUMERIC(14,4) CHECK (>0)`, `est_unit_price NUMERIC(14,4) DEFAULT 0`, `required_date DATE NULL`, `converted_qty NUMERIC(14,4) DEFAULT 0`, `remark TEXT`
   - **业务联动**：批准后的采购计划支持**一键生成采购询价单**或**一键按供应商拆单下推采购订单**！
2. **`purchase_inquiries` & `purchase_inquiry_items`（采购询价 `JHXJ`）**：
   - 主表：`id UUID PK`, `inquiry_no VARCHAR(60) UNIQUE NOT NULL`, `plan_id UUID NULL`, `supplier_id UUID FK`, `inquiry_date DATE DEFAULT CURRENT_DATE`, `valid_until DATE NULL`, `status VARCHAR(20) DEFAULT 'DRAFT' CHECK (status IN ('DRAFT','QUOTED','SELECTED','CONVERTED','VOID'))`, `buyer_name VARCHAR(60)`, `remark TEXT`, `created_at/updated_at`
   - 明细：`id UUID PK`, `inquiry_id UUID FK`, `product_id UUID FK`, `qty NUMERIC(14,4)`, `quoted_price NUMERIC(14,4) DEFAULT 0`, `tax_rate NUMERIC(5,2) DEFAULT 13`, `delivery_days INT DEFAULT 7`, `remark TEXT`
   - **业务联动**：中标询价单可**一键下推采购合同或采购订单**，并自动刷新供商价格记忆！
3. **`purchase_contracts` & `purchase_contract_items`（采购合同 `JHHT`）**：
   - 主表：`id UUID PK`, `contract_no VARCHAR(60) UNIQUE NOT NULL`, `title VARCHAR(200) NOT NULL`, `supplier_id UUID FK`, `sign_date DATE DEFAULT CURRENT_DATE`, `start_date DATE NOT NULL`, `end_date DATE NOT NULL`, `total_amount NUMERIC(14,2) DEFAULT 0`, `payment_terms VARCHAR(200)`, `status VARCHAR(20) DEFAULT 'DRAFT' CHECK (status IN ('DRAFT','IN_APPROVAL','ACTIVE','EXPIRED','TERMINATED'))`, `workflow_instance_id UUID NULL`, `owner_name VARCHAR(60)`, `remark TEXT`, `created_at/updated_at`
   - 明细：`id UUID PK`, `contract_id UUID FK`, `product_id UUID FK`, `contract_qty NUMERIC(14,4)`, `ordered_qty NUMERIC(14,4) DEFAULT 0`, `unit_price NUMERIC(14,4)`, `tax_rate NUMERIC(5,2) DEFAULT 13`, `remark TEXT`
   - **业务联动**：生效合同支持**一键下推采购订单**（自动校验剩余合同可执行数量）。
4. **`purchase_rejections` & `purchase_rejection_items`（采购拒收报告单 `JSLJ`）**：
   - 主表：`id UUID PK`, `reject_no VARCHAR(60) UNIQUE NOT NULL`, `receipt_id UUID NULL`, `supplier_id UUID FK`, `reject_date DATE DEFAULT CURRENT_DATE`, `reason TEXT NOT NULL`, `handler_name VARCHAR(60) NOT NULL`, `status VARCHAR(20) DEFAULT 'CONFIRMED'`, `remark TEXT`, `created_at`
   - 明细：`id UUID PK`, `rejection_id UUID FK`, `product_id UUID FK`, `batch_no VARCHAR(80)`, `expiry_date DATE NULL`, `reject_qty NUMERIC(14,4) CHECK (>0)`, `unit_price NUMERIC(14,4) DEFAULT 0`, `reject_reason TEXT`
5. **`purchase_return_applies` & `purchase_return_apply_items`（采购退回申请 `JTSQ`）**：
   - 走 `PURCHASE_RETURN_APPLY` 审批流；批准后支持一键下推正式采购退货单 (`purchase_returns`) 扣减库存！
6. **`purchase_price_adjustments` & `purchase_price_adjustment_items`（采购退补单 `JHBT`）**：
   - 用于采购价差补差/退差（直接调整往来应付账本，不增减物理库存）：`adj_no`, `supplier_id`, `adj_type` (`SUPPLEMENT` 补差加应付 | `REBATE` 退差减应付), `adj_date`, `total_diff_amount`, `status`, `operator_name`, `remark` + 明细行。
7. **`direct_ship_purchases`（直调医疗器械采购与进货查验记录 `GSPJL209 / GSPJL210`）**：
   - 支持 GSP 法规允许的直调模式（供货商直发终极购货方，不入本公司物理仓库，但必须完整留存首营资质、采购记录、直调进货查验记录与直调销售记录）：`direct_no`, `supplier_id`, `customer_id`, `product_id`, `batch_no`, `prod_date`, `expiry_date`, `udi_code`, `qty`, `purchase_price`, `sales_price`, `inspector_name`, `inspect_result`, `inspect_date`, `carrier_name`, `arrival_temp_c`, `status`, `remark`。

### 1.2 供商业务员授权、委托品种、价格记忆、库存上下限量
1. **`supplier_salespersons`（供商业务员授权管理 `GXRY`）**：
   - `id`, `supplier_id`, `code`, `name`, `id_card_no`, `phone`, `auth_region`, `auth_scope`, `auth_start_date`, `auth_expiry_date`, `work_cert_no`, `work_cert_expiry`, `is_active`, `remark`（过期纳入预警！）
2. **`supplier_authorized_products`（供商委托品种管理 `SUWT`）**：
   - `id`, `supplier_id`, `salesperson_id NULL`, `product_id`, `auth_no`, `valid_until`, `remark`
3. **`supplier_price_memories`（供商价格记忆 `iiukws`）**：
   - `UNIQUE (supplier_id, product_id)`：`last_price`, `lowest_price`, `highest_price`, `avg_price`, `last_po_no`, `last_date`, `updated_at`（采购订单/询价自动维护，也支持手工设置协议价，并在采购开单选商品时自动带出参考单价！）
4. **`inventory_stock_limits`（库存上下限量管理 `ASDFASDF`）**：
   - `UNIQUE (warehouse_id, product_id)`：`min_qty`（安全库存下限）, `max_qty`（库存上限）, `reorder_qty`（建议补货量）, `remark`；提供实时**缺货/超储预警视图**并支持一键生成采购计划！

### 1.3 UDI / 器械条码规则、层级表、核销记录与监管码
1. **`barcode_udi_rules`（器械条码 / UDI 解析规则设置 `QXTM` / `UDIQXTM`）**：
   - `id`, `rule_code UNIQUE`, `rule_name`, `standard_type` (`GS1` | `MA` | `HIBC` | `CUSTOM`), `di_prefix`, `batch_ai` (`10`), `prod_date_ai` (`11`), `expiry_ai` (`17`), `serial_ai` (`21`), `regex_pattern`, `is_active`, `remark`
   - 内置预置标准 GS1 UDI `(01)DI(11)生产日期(17)有效期(10)批号(21)序列号` 解析引擎端点 `POST /api/udi/parse`！
2. **`udi_hierarchies`（UDI 包装层级表 `UDICJB`）**：
   - `id`, `product_id`, `di_code`, `pack_level` (`BASE` 最小销售单元 | `BOX` 中包装 | `CASE` 大箱), `next_level_di`, `contains_qty`, `remark`
3. **`udi_verifications`（UDI 码核销记录 `UDIHX` & 序列号核销记录 `XNOHX`）**：
   - `id`, `verify_type` (`UDI` | `SERIAL` | `SUPERVISION_CODE`), `code_value`, `di_code`, `batch_no`, `serial_no`, `expiry_date`, `product_id`, `direction` (`IN` | `OUT` | `RETURN` | `CORRECTION`), `ref_doc_type`, `ref_doc_no`, `status` (`ACTIVE` | `VERIFIED` | `VOID`), `operator_name`, `verified_at`, `remark`
   - 支持扫码解析入库/出库核销、查询、更正、批量导出监管码 CSV！

### 1.4 证照对照表、税收编码分类与商品批量导入
1. **`license_check_matrix`（证照对照表 `TreeZzDzb` / `SuppZzDzb` / `ClntZzDzb`）**：
   - 定义不同主体类型（本企业 / 生产型供商 / 经营型供商 / 医疗机构客户 / 经营企业客户 / 承运商）与器械管理类别（I/II/III类）各自**必须查验的证照清单与强制阻断级别**（可配置，驱动实时资质合规校验引擎！）。
2. **`tax_codes`（税收编码分类 `Ssbh`）**：
   - `id`, `code UNIQUE`, `name`, `short_name`, `default_tax_rate`, `parent_code`, `description`（预置医疗器械核心税收分类编码 20+ 条，并支持新增/编辑与在器械品种档案中关联）。
3. **`POST /api/mdm/products/import-csv`（电子表/CSV 批量导入商品信息 `GetExeclToGood`）**：
   - 支持预检（dry-run 返回成功/冲突/报错行明细）与正式批量导入（幂等 upsert + 事务审计日志），并提供标准 CSV 模板下载。

---

## 二、前端页面与导航规划

1. **升级 `PurchasePage.tsx` 或拆分为专业采购子菜单**：
   - `/purchase/planning` (`PurchasePlanningPage.tsx`)：采购计划 (`JHJH`) + 采购询价 (`JHXJ`) + 采购合同 (`JHHT`) + 库存上下限量与一键补货 (`ASDFASDF`)
   - `/purchase/orders` (`PurchasePage.tsx`)：采购订单 / 收货 / 进货查验（含冷链）/ 采购拒收 (`JSLJ`) / 采购退回申请 (`JTSQ`) / 采购退货 / 采购退补 (`JHBT`) / 直调采购查验 (`GSPJL209/210`) / GSP 台账
   - `/purchase/supplier-ext` (`SupplierExtPage.tsx`)：供商业务员授权 (`GXRY`) + 供商委托品种 (`SUWT`) + 供商价格记忆 (`iiukws`)
2. **新增 `UdiBarcodePage.tsx` (`/warehouse/udi`)**：
   - UDI 实时扫码解析器（输入 GS1/MA 条码即时拆出 DI/批号/效期/序列号）、条码/UDI 规则配置、UDI 包装层级表、UDI 核销台账、序列号核销台账、监管码查询/更正/导出。
3. **增强主数据**：
   - `ProductsPage.tsx`：新增「Excel/CSV 批量导入商品」弹窗（含模板下载、预检预览、确认导入）与税收编码关联；
   - 新增 `MdmCompliancePage.tsx` (`/mdm/compliance-matrix`)：三类证照对照表（公司/供商/客户）与税收编码分类管理。

---

## 三、自动化测试要求

新增至少 6 项后端集成测试：
1. 采购计划审批 → 一键转询价 → 一键转采购订单 → 自动更新供商价格记忆；
2. 采购合同审批 → 下推采购订单（校验不超合同量）；
3. 采购退回申请审批 → 一键下推采购退货扣减库存 + 采购退补单实时影响应付账本；
4. 直调采购查验记录 (`GSPJL209/210`) 全闭环；
5. GS1 UDI 条码解析 + UDI/序列号核销与更正；
6. 商品 CSV 批量导入（预检 + 正式导入）与库存上下限量缺货预警。
