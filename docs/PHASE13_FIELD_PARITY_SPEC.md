# Phase 13 字段级 100% 深度补齐规格书（全面对标金博 6.6 真实业务字段）

> **核心痛点根治目标**：
> 经过逐表核对金博 6.6 `_SYS_PRINT` 真实中文字段（`GOOD` 56 字段、`SUPP` 52 字段、`CLNT` 52 字段、`JHDD` 96 字段、`JHRK` 128 字段、`JHTH` 103 字段、`XSDD` 96 字段、`XSCK` 120 字段、`XSTH` 111 字段、`KCPD` 69 字段、`KCQC` 75 字段等）与我们当前的 PostgreSQL 表和 React 弹窗表单，发现两大问题：
> 1. 很多 PostgreSQL 已有列（如验收的 `production_date`/`sterilization_batch`/`serial_no`/`udi_code`/`appearance_ok`/`label_ok`/`manual_ok`/`cert_ok`，养护的 5 项检查，商品的 `generic_name`/`model`/`registrant_name`/`shelf_life_months`/`purchase_price`/`sale_price`，收货的随货单号与冷链温度）在前端表单中被藏起来了，用户根本没法填！
> 2. 采购订单、验收入库、销售订单、销售出库、主数据档案缺少金博核心商贸与医疗器械 GSP 字段（税率/不含税单价/税额/折扣/件数/包装规格与换算率/结算方式/币别汇率/交货日期地点/供商业务员/灭菌日期与效期/原注册证号/抽样数/拒收数/毛利/温湿度调控前后复测等）。
>
> **UX 设计铁律**：字段 100% 完整，但前端表单采用 **分 Tab / 分折叠卡片（`Divider` / `Tabs` / 多列栅格）+ 自动带出 + 实时算税算合计**，绝不退化成金博那种反人类的密密麻麻单屏表格！所有新增列均保持向后兼容（带合理默认值或 `NULL`），保证原 16 项自动化测试 100% 继续通过。

---

## Sub-Phase 13A：主数据档案 & 首营四表全字段补齐 (`0011_phase13a_mdm_full_fields.sql`)

### 1. 数据库扩列（双库幂等执行）
1. **`products` 扩列（对齐金博 `INFO_GOOD` / `GOOD` 56 字段）**：
   - `pinyin_code VARCHAR(80)`（助记码）
   - `barcode VARCHAR(80)`（条形码）
   - `pack_spec VARCHAR(100)`（包装规格，如 `100支/盒`）
   - `pack_unit VARCHAR(30)`（大包装单位，如 `箱`）
   - `pack_rate NUMERIC(14,4) NOT NULL DEFAULT 1`（包装对换率/单件数量）
   - `pack_discount NUMERIC(6,2) NOT NULL DEFAULT 100`（包装扣率 %）
   - `contract_manufacturer VARCHAR(200)`（受托生产企业）
   - `mfg_license_no VARCHAR(120)`（生产/经营许可证号）
   - `mfg_license_expiry DATE`（生产许可证有效期）
   - `manage_class VARCHAR(20) NOT NULL DEFAULT 'II'`（管理类别：`I`/`II`/`III`）
   - `device_type VARCHAR(40) NOT NULL DEFAULT '普通器械'`（器械类型：无菌/植入/体外诊断/有源/普通器械）
   - `quality_standard VARCHAR(150)`（质量标准/产品技术要求编号）
   - `business_scope VARCHAR(200)`（所属经营范围）
   - `approval_doc_note TEXT`（生产/进口批准证明文件及其附件说明）
   - `inner_pack_material VARCHAR(120)`（内包装材料）
   - `intended_use TEXT`（适用范围/适应症或功能主治）
   - `default_zone_name VARCHAR(80)`（默认库区）
   - `default_bin_code VARCHAR(40)`（默认货位）
   - `reject_days INT NOT NULL DEFAULT 0`（近效期拒收天数）
   - `maintain_cycle_days INT NOT NULL DEFAULT 90`（养护周期天）
   - `maintain_warn_days INT NOT NULL DEFAULT 15`（养护预警天数）
   - `transport_hours NUMERIC(8,2)`（运输时长小时）
   - `udi_rule_code VARCHAR(40)`（UDI 规则编码）
   - `pack_level VARCHAR(30) DEFAULT 'BASE'`（包装级别）
   - `next_pack_qty INT`（包装内含下一级产品标识数量）
   - `next_pack_di VARCHAR(80)`（包装内含下一级包装产品标识）
   - `disable_expiry_offset BOOLEAN NOT NULL DEFAULT FALSE`（不启用效期偏移）
   - `default_tax_rate NUMERIC(5,2) NOT NULL DEFAULT 13.00`（默认税率 %）
   - `retail_price NUMERIC(14,4) NOT NULL DEFAULT 0`（零售指导价）
2. **`suppliers` 扩列（对齐金博 `INFO_SUPP` / `SUPP` 52 字段）**：
   - `pinyin_code VARCHAR(80)`, `category_name VARCHAR(80)`, `company_type VARCHAR(40) DEFAULT '经营企业'`, `legal_rep VARCHAR(60)`, `qa_director VARCHAR(60)`, `warehouse_address VARCHAR(300)`, `fax VARCHAR(60)`, `postal_code VARCHAR(20)`, `credit_code_expiry DATE`, `gsp_cert_no VARCHAR(120)`, `gsp_cert_expiry DATE`, `quality_agreement_expiry DATE`, `has_seal_sample BOOLEAN NOT NULL DEFAULT FALSE`, `has_bank_permit BOOLEAN NOT NULL DEFAULT FALSE`, `bank_account_name VARCHAR(150)`, `proposed_products TEXT`, `sales_rep_phone VARCHAR(40)`, `pay_method VARCHAR(40) DEFAULT 'BANK'`
3. **`customers` 扩列（对齐金博 `INFO_CLNT` / `CLNT` 52 字段）**：
   - `pinyin_code VARCHAR(80)`, `category_name VARCHAR(80)`, `legal_rep VARCHAR(60)`, `qa_director VARCHAR(60)`, `warehouse_address VARCHAR(300)`, `fax VARCHAR(60)`, `postal_code VARCHAR(20)`, `credit_code_expiry DATE`, `gsp_cert_no VARCHAR(120)`, `gsp_cert_expiry DATE`, `medical_inst_license_no VARCHAR(120)`, `medical_inst_license_expiry DATE`, `filing_no VARCHAR(120)`, `buyer_name VARCHAR(60)`, `buyer_phone VARCHAR(40)`, `buyer_id_card VARCHAR(40)`, `buyer_auth_expiry DATE`, `picker_name VARCHAR(60)`, `picker_phone VARCHAR(40)`, `picker_id_card VARCHAR(40)`, `picker_auth_expiry DATE`, `business_scope VARCHAR(300)`, `region_name VARCHAR(100)`, `pay_method VARCHAR(40) DEFAULT 'BANK'`
4. **`carriers` & `manufacturers` 扩列（对齐金博 `CHYS` / `INFO_FACT`）**：
   - `carriers`: `insurance_rate NUMERIC(6,4) DEFAULT 0`, `deductible_amount NUMERIC(14,2) DEFAULT 0`, `fax VARCHAR(60)`, `email VARCHAR(120)`, `reg_address VARCHAR(300)`, `tax_rate NUMERIC(5,2) DEFAULT 9.00`, `contract_info TEXT`, `auth_expiry DATE`
   - `manufacturers`: `credit_code VARCHAR(60)`, `legal_rep VARCHAR(60)`, `filing_no VARCHAR(120)`, `business_scope VARCHAR(300)`, `fax VARCHAR(60)`, `email VARCHAR(120)`

### 2. 后端与前端改造 (13A)
- `routes/mdm.rs`：全量读写上述全部扩展字段；`GET /api/mdm/products` / `suppliers` / `customers` / `carriers` / `manufacturers` 全部返回完整字段（采用 `FromRow` struct 彻底避免 SQLx 元组超 16 列限制！）；
- `services/workflow.rs`：首营审批四表 (`FIRST_BUSINESS_PRODUCT/SUPPLIER/CUSTOMER/CARRIER`) 审批通过写入正式主数据表时，100% 同步映射上述全部字段！
- `ProductsPage.tsx`：编辑/新增弹窗改为 4 个清晰页签（①基础与规格包装 ②注册证与法规资质 ③价格税率与 UDI ④仓储养护与默认货位），列表增加展开详情抽屉查看全部 40+ 字段；
- `MdmOtherPages.tsx`（供应商/客户/厂家/承运商）：全部升级为分组 Tab 弹窗，覆盖金博全部证照/授权人/开户行/经营范围/结算/信用字段；
- `FirstBusinessPage.tsx`：四类首营申报表均补齐全部金博 `GOOD`/`SUPP`/`CLNT`/`CHYS` 核心字段与中文 `Descriptions` 展示；
- `seed.rs`：给 `demo` 账套预置的 6 个器械、供应商、客户、承运商补填真实丰富的医疗器械字段（型号、包装规格、注册人、管理类别、税率、进售价、法人、质量负责人等）。

---

## Sub-Phase 13B：采购订单、收货、进货查验入库、退货与批次库存全字段补齐 (`0012_phase13b_procurement_inventory_full_fields.sql`)

### 1. 数据库扩列（双库幂等执行）
1. **`purchase_orders` 扩列（对齐金博 `JHDD_H`）**：
   - `warehouse_id UUID NULL REFERENCES warehouses(id)`, `delivery_address VARCHAR(300)`, `supplier_contact VARCHAR(60)`, `supplier_phone VARCHAR(40)`, `pay_method VARCHAR(40) DEFAULT 'BANK'`, `tax_type VARCHAR(40) DEFAULT '增值税专用发票'`, `currency VARCHAR(10) DEFAULT 'CNY'`, `exchange_rate NUMERIC(10,4) DEFAULT 1.0`, `prepay_amount NUMERIC(14,2) DEFAULT 0`, `total_cases NUMERIC(14,2) DEFAULT 0`, `total_qty NUMERIC(14,4) DEFAULT 0`, `subtotal_excl_tax NUMERIC(14,2) DEFAULT 0`, `total_tax NUMERIC(14,2) DEFAULT 0`, `total_discount NUMERIC(14,2) DEFAULT 0`, `received_amount NUMERIC(14,2) DEFAULT 0`, `linked_so_no VARCHAR(60)`, `approver_name VARCHAR(60)`, `period_code VARCHAR(10)`
2. **`purchase_order_items` 扩列（对齐金博 `JHDD_B`）**：
   - `warehouse_id UUID NULL`, `case_qty NUMERIC(14,2) DEFAULT 0`, `pack_qty NUMERIC(14,4) DEFAULT 0`, `discount_rate NUMERIC(6,2) DEFAULT 100.00`, `discount_amount NUMERIC(14,2) DEFAULT 0`, `tax_rate NUMERIC(5,2) DEFAULT 13.00`, `unit_price_excl_tax NUMERIC(14,4) DEFAULT 0`, `amount_excl_tax NUMERIC(14,2) DEFAULT 0`, `tax_amount NUMERIC(14,2) DEFAULT 0`, `expected_batch_no VARCHAR(80)`, `received_amount NUMERIC(14,2) DEFAULT 0`
3. **`purchase_receipts` & `purchase_receipt_items` 扩列**：
   - 主表：`warehouse_id UUID NULL`, `supplier_contact VARCHAR(60)`, `shipper_name VARCHAR(150)`, `ship_origin VARCHAR(150)`, `carrier_name VARCHAR(150)`, `transport_equipment VARCHAR(100)`, `temp_control_mode VARCHAR(80)`, `ship_depart_time TIMESTAMPTZ`, `arrive_time TIMESTAMPTZ`, `transit_temp_note VARCHAR(200)`, `transit_temp_ok BOOLEAN DEFAULT TRUE`
   - 明细：`sterilization_batch VARCHAR(80)`, `sterilization_date DATE`, `sterilization_expiry DATE`, `orig_reg_cert_no VARCHAR(120)`, `serial_no VARCHAR(100)`, `case_qty NUMERIC(14,2) DEFAULT 0`, `tax_rate NUMERIC(5,2) DEFAULT 13.00`, `remark TEXT`
4. **`incoming_inspections` & `incoming_inspection_items` 扩列（对齐金博 `JHRK` 128 字段 & `QR-007`）**：
   - 主表：`warehouse_id UUID NULL`, `delivery_note_no VARCHAR(80)`, `supplier_contact VARCHAR(60)`, `pay_method VARCHAR(40) DEFAULT 'BANK'`, `due_settle_date DATE`, `tax_type VARCHAR(40) DEFAULT '增值税专用发票'`, `currency VARCHAR(10) DEFAULT 'CNY'`, `exchange_rate NUMERIC(10,4) DEFAULT 1.0`, `cash_paid NUMERIC(14,2) DEFAULT 0`, `invoice_no VARCHAR(80)`, `shipper_name VARCHAR(150)`, `ship_origin VARCHAR(150)`, `transport_equipment VARCHAR(100)`, `temp_control_status VARCHAR(80)`, `ship_temp_c NUMERIC(5,2)`, `transit_temp_note VARCHAR(200)`, `total_cases NUMERIC(14,2) DEFAULT 0`, `total_qty NUMERIC(14,4) DEFAULT 0`, `subtotal_excl_tax NUMERIC(14,2) DEFAULT 0`, `total_tax NUMERIC(14,2) DEFAULT 0`, `total_amount NUMERIC(14,2) DEFAULT 0`, `reviewer_name VARCHAR(60)`
   - 明细：`sterilization_date DATE`, `sterilization_expiry DATE`, `orig_reg_cert_no VARCHAR(120)`, `bin_id UUID NULL`, `bin_code VARCHAR(40)`, `case_qty NUMERIC(14,2) DEFAULT 0`, `sample_qty NUMERIC(14,4) DEFAULT 0`, `rejected_qty NUMERIC(14,4) DEFAULT 0`, `discount_rate NUMERIC(6,2) DEFAULT 100.00`, `tax_rate NUMERIC(5,2) DEFAULT 13.00`, `unit_price_excl_tax NUMERIC(14,4) DEFAULT 0`, `amount_excl_tax NUMERIC(14,2) DEFAULT 0`, `tax_amount NUMERIC(14,2) DEFAULT 0`, `line_amount NUMERIC(14,2) DEFAULT 0`, `suggested_sale_price NUMERIC(14,4) DEFAULT 0`, `delivery_note_ok BOOLEAN DEFAULT TRUE`, `disposition VARCHAR(80)`, `remark TEXT`
5. **`inventory_batches` 扩列（全链路批次属性）**：
   - `sterilization_date DATE`, `sterilization_expiry DATE`, `orig_reg_cert_no VARCHAR(120)`, `tax_rate NUMERIC(5,2) DEFAULT 13.00`, `case_qty NUMERIC(14,2) DEFAULT 0`
6. **`purchase_returns` & `stocktake_items` 扩列（对齐 `JHTH` / `KCPD`）**：
   - `purchase_returns`: `warehouse_id UUID NULL`, `pay_method VARCHAR(40)`, `freight_amount NUMERIC(14,2) DEFAULT 0`, `refund_now NUMERIC(14,2) DEFAULT 0`, `reviewer_name VARCHAR(60)`, `transport_equipment VARCHAR(100)`, `temp_record VARCHAR(120)`
   - `stocktake_items`: `unit_cost NUMERIC(14,4) DEFAULT 0`, `book_amount NUMERIC(14,2) DEFAULT 0`, `counted_amount NUMERIC(14,2) DEFAULT 0`, `diff_amount NUMERIC(14,2) DEFAULT 0`, `unqualified_qty NUMERIC(14,4) DEFAULT 0`, `unqualified_reason TEXT`, `disposal_action TEXT`

### 2. 后端与前端改造 (13B)
- `routes/purchase.rs` & `services/inventory.rs` & `routes/warehouse.rs`：
  - 采购订单自动计算每行不含税价、税额、折扣、价税合计，并汇总到表头；
  - `push_receipt_from_po` 接收完整收货表单字段（随货同行单号、承运冷链信息、逐行实到/拒收/批号/生产日期/效期/灭菌批号/序列号/UDI）；
  - `create_and_post_inspection` 接收并持久化全部验收明细（抽样数、拒收数、灭菌三字段、原注册证号、UDI、序列号、目标货位、税价、5 项 GSP 查验勾选）并原样写入 `inventory_batches`！
  - `create_opening_stock`、`update_stocktake_counts`、`create_purchase_return` 同步支持全部扩展字段！
- `PurchasePage.tsx`：
  - **新建/编辑采购订单弹窗**（宽版 `1080px`）：完整表头区（供应商、业务员、电话、日期、交货日、仓库、交货地点、结算方式、税种、币别/汇率、预付款、摘要）+ 动态多行明细表（选商品自动带出规格/厂家/注册证/参考进价/默认税率，自动算不含税金额、税额、价税合计、合计件数与总额）！
  - **下推收货弹窗（彻底替换原静默直推）**：打开「采购收货登记」弹窗，录入随货同行单号、冷链发运与到货温控信息、逐行核对到货数/拒收数/批号/生产日期/效期/灭菌批号/UDI！
  - **进货查验验收入库弹窗**（宽版 `1100px`）：完整表头（验收日、仓库、发票号、结算方式、冷链 10 字段）+ 每行卡片/表格完整展示并可编辑 **批号、生产日期、有效期至、灭菌批号/日期/效期、原注册证号、序列号、UDI、货位、抽样数、合格/不合格/拒收数、税率价税合计、5 项 GSP 核对开关（外观/标签/说明书/合格证报告/随货单一致）、不合格原因与处置**！
  - **采购退货弹窗**：支持多行明细 + 运费/现退/复核人/温度记录。
- `InventoryExpiryPage.tsx`：
  - 批次库存列表增加展开详情展示完整批次档案（生产日期、灭菌批号/日期/效期、注册证号、货位、税率、件数、UDI、序列号）；
  - 期初入库弹窗补全仓库/库区/货位、供应商、生产日期、灭菌三字段、序列号、UDI、件数；
  - 盘点实盘弹窗展示账面金额/实盘金额/盈亏金额，并支持填写质量不合格数量、原因与处置措施！

---

## Sub-Phase 13C：销售订单、销售出库、复核随货同行、温湿度养护、质量单据与打印全字段贯通 (`0013_phase13c_sales_quality_gsp_full_fields.sql`)

### 1. 数据库扩列（双库幂等执行）
1. **`sales_orders` & `sales_order_items` 扩列（对齐金博 `XSDD` 96 字段）**：
   - 主表：`warehouse_id UUID NULL`, `shipping_address VARCHAR(300)`, `contact_name VARCHAR(60)`, `contact_phone VARCHAR(40)`, `pay_method VARCHAR(40) DEFAULT 'BANK'`, `tax_type VARCHAR(40) DEFAULT '增值税专用发票'`, `currency VARCHAR(10) DEFAULT 'CNY'`, `exchange_rate NUMERIC(10,4) DEFAULT 1.0`, `pre_receive_amount NUMERIC(14,2) DEFAULT 0`, `has_usage_req BOOLEAN DEFAULT FALSE`, `total_cases NUMERIC(14,2) DEFAULT 0`, `total_qty NUMERIC(14,4) DEFAULT 0`, `subtotal_excl_tax NUMERIC(14,2) DEFAULT 0`, `total_tax NUMERIC(14,2) DEFAULT 0`, `total_discount NUMERIC(14,2) DEFAULT 0`, `approver_name VARCHAR(60)`, `period_code VARCHAR(10)`
   - 明细：`warehouse_id UUID NULL`, `case_qty NUMERIC(14,2) DEFAULT 0`, `discount_rate NUMERIC(6,2) DEFAULT 100.00`, `discount_amount NUMERIC(14,2) DEFAULT 0`, `tax_rate NUMERIC(5,2) DEFAULT 13.00`, `unit_price_excl_tax NUMERIC(14,4) DEFAULT 0`, `amount_excl_tax NUMERIC(14,2) DEFAULT 0`, `tax_amount NUMERIC(14,2) DEFAULT 0`, `preferred_batch_no VARCHAR(80)`
2. **`sales_outbounds` & `sales_outbound_items` 扩列（对齐金博 `XSCK` 120 字段 & `QR-006/009`）**：
   - 主表：`warehouse_id UUID NULL`, `shipping_address VARCHAR(300)`, `contact_name VARCHAR(60)`, `contact_phone VARCHAR(40)`, `pay_method VARCHAR(40) DEFAULT 'BANK'`, `due_settle_date DATE`, `tax_type VARCHAR(40) DEFAULT '增值税专用发票'`, `currency VARCHAR(10) DEFAULT 'CNY'`, `exchange_rate NUMERIC(10,4) DEFAULT 1.0`, `cash_received NUMERIC(14,2) DEFAULT 0`, `invoice_no VARCHAR(80)`, `transport_mode VARCHAR(60)`, `temp_control_mode VARCHAR(80)`, `transport_equipment VARCHAR(100)`, `temp_record VARCHAR(120)`, `has_usage_req BOOLEAN DEFAULT FALSE`, `total_cases NUMERIC(14,2) DEFAULT 0`, `total_qty NUMERIC(14,4) DEFAULT 0`, `subtotal_excl_tax NUMERIC(14,2) DEFAULT 0`, `total_tax NUMERIC(14,2) DEFAULT 0`, `total_discount NUMERIC(14,2) DEFAULT 0`, `total_cost NUMERIC(14,2) DEFAULT 0`, `gross_profit NUMERIC(14,2) DEFAULT 0`, `reviewer_name VARCHAR(60)`
   - 明细：`sterilization_batch VARCHAR(80)`, `sterilization_expiry DATE`, `serial_no VARCHAR(100)`, `orig_reg_cert_no VARCHAR(120)`, `case_qty NUMERIC(14,2) DEFAULT 0`, `discount_rate NUMERIC(6,2) DEFAULT 100.00`, `discount_amount NUMERIC(14,2) DEFAULT 0`, `tax_rate NUMERIC(5,2) DEFAULT 13.00`, `unit_price_excl_tax NUMERIC(14,4) DEFAULT 0`, `amount_excl_tax NUMERIC(14,2) DEFAULT 0`, `tax_amount NUMERIC(14,2) DEFAULT 0`, `cost_amount NUMERIC(14,2) DEFAULT 0`, `profit_amount NUMERIC(14,2) DEFAULT 0`, `pack_status VARCHAR(60) DEFAULT '完好'`, `quality_status VARCHAR(60) DEFAULT '合格'`, `remark TEXT`
3. **`outbound_reviews`、`warehouse_temp_logs`、`stock_inspections`、`sales_return_applies` 扩列**：
   - `outbound_reviews`: `check_qty_ok BOOLEAN DEFAULT TRUE`, `check_batch_ok BOOLEAN DEFAULT TRUE`, `check_cert_ok BOOLEAN DEFAULT TRUE`, `check_pack_ok BOOLEAN DEFAULT TRUE`, `check_temp_ok BOOLEAN DEFAULT TRUE`
   - `warehouse_temp_logs` (`QR-013`): `outdoor_temp_c NUMERIC(5,2)`, `outdoor_humidity_pct NUMERIC(5,2)`, `after_temp_c NUMERIC(5,2)`, `after_humidity_pct NUMERIC(5,2)`, `recheck_time VARCHAR(40)`, `device_code VARCHAR(60)`
   - `stock_inspections` (`QR-014`): `storage_cond_ok BOOLEAN DEFAULT TRUE`, `check_qty NUMERIC(14,4) DEFAULT 0`, `recheck_needed BOOLEAN DEFAULT FALSE`
   - `sales_return_applies` (`XTSQ`/`QR-038`): `warehouse_id UUID NULL`, `pay_method VARCHAR(40)`, `freight_amount NUMERIC(14,2) DEFAULT 0`, `transport_equipment VARCHAR(100)`, `temp_record VARCHAR(120)`

### 2. 后端、前端与打印引擎全面贯通 (13C)
- `SalesPage.tsx` & `routes/sales.rs`：
  - 销售订单弹窗（宽版 `1080px`）：完整表头（客户自动带出收货地址/联系人/电话/结算方式/使用需求标志、日期、交货日、仓库、税种、币别、预收款）+ 多行动态算税算价明细；
  - 销售出库弹窗（宽版 `1100px`）：完整表头（收货地址/联系人、结算/现收、运输与温控设备、发票号）+ 多行选批自动带出注册证/生产日期/灭菌批号/效期/成本价，实时计算不含税金额、税额、价税合计与**毛利**；
  - 出库复核弹窗增加 5 项 GSP 复核勾选项（数量/批号效期/注册证/包装外观/冷链温控）；
- `TempMaintainPage.tsx`：
  - 温湿度记录弹窗补齐室外温湿度、温湿度计编号、调控措施、调控后温湿度与复测时间；
  - 在库养护弹窗完整暴露 6 项 GSP 核对开关（外观/包装/标签/效期/卫生/储运条件）+ 检查数量 + 建议质量复检开关；
- `routes/print.rs`：
  - 全面升级 `QR-006` 随货同行单、`QR-007` 购进验收入库单、`QR-009` 销售出库记录、`QR-012` 出库复核单、`QR-013` 温湿度记录表、`QR-014` 库房养护检查记录、`QR-015` 订货单、`QR-034/035/042/033` 首营四表、`QR-036` 采购订单等打印渲染列，全部输出完整真实扩展字段（规格型号、生产厂家、医疗器械注册人、注册证号、生产日期、灭菌批号、有效期、储运条件、UDI 码、税率与价税合计）！

---

## 验收与回归测试要求 (`backend/tests/phase13_tests.rs`)
1. `cargo test -- --test-threads=1`：原 16 项 + 新增 `phase13_tests`（验证 13A 主数据与首营全字段写入读取、13B 采购订单自动算税 + 完整收货 + 验收灭菌/抽样/5项查验落库并穿透到 `inventory_batches` + 盘点金额/不合格数、13C 销售订单/出库自动算税算毛利 + 5 项复核勾选 + 温湿度调控前后 + 在库养护 6 项勾选 + `QR-006`/`QR-007`/`QR-036` 完整打印字段）全部 PASS！
2. `npm.cmd run build` 0 TS/Vite 错；
3. 双库严格隔离核验 (`prod` 业务表依然 0 脏数据)；
4. 重新编译并重启本地服务，使用真实浏览器打开器械档案、采购订单/收货/验收入库、销售订单/出库、温湿度养护等弹窗逐一核验完整字段显示与提交！
