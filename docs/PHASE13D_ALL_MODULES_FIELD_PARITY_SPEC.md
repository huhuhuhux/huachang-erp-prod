# Sub-Phase 13D 详细工程规格书 — 其余全模块（采购进阶/借货/承运/质量与GSP体系/销售进阶与POS/财务资产工资/生产外协）字段 100% 补齐

> **目标**：确保**不只是入库和出库**，而是整个 ERP **所有业务模块** 的每一张单据和档案都具备与金博 6.6 和国家医疗器械 GSP 法规 100% 对齐的完整业务字段，并在前端弹窗/详情抽屉中分组清晰呈现、全量可录入可保存可查看！

---

## 数据库迁移 (`backend/migrations/0014_phase13d_all_modules_full_fields.sql`，双库幂等执行)

### 1. 采购进阶 & 借货管理全字段
1. **`purchase_plans` & `purchase_plan_items` (`JHJH`)**：
   - 主表扩列：`warehouse_id UUID NULL`, `total_qty NUMERIC(14,4) DEFAULT 0`, `total_amount NUMERIC(14,2) DEFAULT 0`, `approver_name VARCHAR(60)`
   - 明细扩列：`ref_sales_qty NUMERIC(14,4) DEFAULT 0`（参考销量）, `min_stock_qty NUMERIC(14,4) DEFAULT 0`（最低库存）, `cur_stock_qty NUMERIC(14,4) DEFAULT 0`（当前库存）, `shortage_qty NUMERIC(14,4) DEFAULT 0`（短缺数量）, `agreed_price NUMERIC(14,4) DEFAULT 0`（协议价）
2. **`purchase_contracts` & `purchase_contract_items` (`JHHT`)**：
   - 主表扩列：`pay_method VARCHAR(40) DEFAULT 'BANK'`, `delivery_address VARCHAR(300)`, `quality_clause TEXT`, `currency VARCHAR(10) DEFAULT 'CNY'`, `subtotal_excl_tax NUMERIC(14,2) DEFAULT 0`, `total_tax NUMERIC(14,2) DEFAULT 0`
   - 明细扩列：`discount_rate NUMERIC(6,2) DEFAULT 100`, `amount_excl_tax NUMERIC(14,2) DEFAULT 0`, `tax_amount NUMERIC(14,2) DEFAULT 0`, `line_amount NUMERIC(14,2) DEFAULT 0`
3. **`purchase_rejections` & `purchase_rejection_items` (`JSLJ`)** & **`direct_ship_purchases` (`GSPJL209/210`)**：
   - `purchase_rejections`: `inspector_name VARCHAR(60)`, `po_no VARCHAR(60)`, `disposal_suggestion VARCHAR(120)`
   - `purchase_rejection_items`: `production_date DATE`, `sterilization_batch VARCHAR(80)`, `reg_cert_no VARCHAR(120)`
   - `direct_ship_purchases`: `sterilization_batch VARCHAR(80)`, `reg_cert_no VARCHAR(120)`, `manufacturer_name VARCHAR(200)`, `ship_depart_time TIMESTAMPTZ`, `ship_temp_c NUMERIC(5,2)`, `temp_control_mode VARCHAR(80)`, `shipping_address VARCHAR(300)`, `signer_name VARCHAR(60)`
4. **`borrowing_orders` & `borrowing_order_items` (`KHJC` / `GSJR` 全字段)**：
   - 主表扩列：`warehouse_id UUID NULL`, `dept_name VARCHAR(80)`, `deposit_amount NUMERIC(14,2) DEFAULT 0`, `total_qty NUMERIC(14,4) DEFAULT 0`, `total_amount NUMERIC(14,2) DEFAULT 0`, `shipper_name VARCHAR(150)`, `ship_origin VARCHAR(150)`, `ship_depart_time TIMESTAMPTZ`, `transport_mode VARCHAR(60)`, `temp_control_mode VARCHAR(80)`, `temp_control_status VARCHAR(80)`, `carrier_name VARCHAR(150)`, `transit_temp_note VARCHAR(200)`, `transit_temp_ok BOOLEAN DEFAULT TRUE`
   - 明细扩列：`production_date DATE`, `sterilization_batch VARCHAR(80)`, `reg_cert_no VARCHAR(120)`, `bin_code VARCHAR(40)`, `tax_rate NUMERIC(5,2) DEFAULT 13`, `line_amount NUMERIC(14,2) DEFAULT 0`

### 2. 承运与物流运输全字段 (`YSJL` / `CYDD` / `CYQS` / `BSLP`)
1. **`shipments` (`YSJL`/`CYDD`)**：扩列 `vehicle_plate VARCHAR(30)`, `cold_box_code VARCHAR(40)`, `entrust_no VARCHAR(80)`, `ship_address VARCHAR(300)`, `receive_address VARCHAR(300)`, `receiver_contact VARCHAR(60)`, `receiver_phone VARCHAR(40)`, `required_arrive_at TIMESTAMPTZ`, `transit_hours NUMERIC(8,2)`, `max_temp_c NUMERIC(5,2)`, `min_temp_c NUMERIC(5,2)`, `avg_temp_c NUMERIC(5,2)`, `ambient_temp_c NUMERIC(5,2)`, `distance_km NUMERIC(10,2)`
2. **`insurance_claims` (`BSLP`)**：扩列 `claim_letter_no VARCHAR(80)`, `letter_sent_at DATE`, `insured_person VARCHAR(120)`, `deductible_amt NUMERIC(14,2) DEFAULT 0`, `origin_city VARCHAR(80)`, `dest_city VARCHAR(80)`, `abnormal_type VARCHAR(60)`, `loss_qty NUMERIC(14,4) DEFAULT 0`, `loss_weight_kg NUMERIC(10,2) DEFAULT 0`, `confirmed_at DATE`
3. **`carrier_receipts` (`CYQS`)**：扩列 `freight_fee NUMERIC(14,2) DEFAULT 0`, `insurance_fee NUMERIC(14,2) DEFAULT 0`, `region_name VARCHAR(100)`, `pricing_type VARCHAR(40)`, `volume_m3 NUMERIC(10,3) DEFAULT 0`, `weight_kg NUMERIC(10,2) DEFAULT 0`, `pay_method VARCHAR(40) DEFAULT 'BANK'`

### 3. 质量事件 & GSP 体系保障全字段 (`QR-001~045`)
1. **`quality_holds` (`QR-008`/`BSSQ`)**：扩列 `warehouse_name VARCHAR(100)`, `source_supplier VARCHAR(200)`, `production_date DATE`, `sterilization_batch VARCHAR(80)`, `expiry_date DATE`, `unit_cost NUMERIC(14,4) DEFAULT 0`, `loss_amount NUMERIC(14,2) DEFAULT 0`, `investigation_result TEXT`, `corrective_action TEXT`
2. **`product_disposals` (`QR-039`)**：扩列 `disposal_date DATE DEFAULT CURRENT_DATE`, `loss_amount NUMERIC(14,2) DEFAULT 0`, `disposal_org VARCHAR(200)`, `supervisor_dept VARCHAR(100)`, `approver_name VARCHAR(60)`, `evidence_no VARCHAR(100)`
3. **`adverse_events` (`QR-019`)**：扩列 `use_unit_name VARCHAR(200)`, `occur_place VARCHAR(200)`, `reg_cert_no VARCHAR(120)`, `manufacturer_name VARCHAR(200)`, `injury_level VARCHAR(60)`, `national_report_no VARCHAR(100)`, `reported_date DATE`, `follow_up_action TEXT`
4. **`product_recalls` (`QR-020`/`QR-040`)**：扩列 `initiator VARCHAR(60) DEFAULT '企业主动'`, `notify_date DATE`, `plan_complete_date DATE`, `authority_filing_no VARCHAR(100)`, `notify_method VARCHAR(120)`
5. **`equipment` (`QR-021`)**：扩列 `eq_category VARCHAR(40) DEFAULT '计量器具'`, `serial_no VARCHAR(80)`, `manufacturer VARCHAR(200)`, `purchase_date DATE`, `enable_date DATE`, `original_value NUMERIC(14,2) DEFAULT 0`, `cal_cycle_months INT DEFAULT 12`, `is_mandatory_cal BOOLEAN DEFAULT TRUE`, `custodian_name VARCHAR(60)`
6. **`employee_health_records` (`QR-024`)**：扩列 `position_name VARCHAR(80)`, `check_items VARCHAR(200) DEFAULT '常规内科、肝功能、胸透、皮肤病及传染病筛查'`, `health_cert_no VARCHAR(80)`, `issue_date DATE`, `transfer_record TEXT`
7. **`qms_documents` (`QR-001~005`)**：扩列 `drafter_name VARCHAR(60)`, `reviewer_name VARCHAR(60)`, `approver_name VARCHAR(60)`, `effective_date DATE`, `owner_dept VARCHAR(100)`, `controlled_copies INT DEFAULT 1`

### 4. 销售进阶/POS、财务资产工资与生产外协全字段
1. **`sales_contracts` (`XSHT`)**：扩列 `title VARCHAR(200)`, `sign_date DATE DEFAULT CURRENT_DATE`, `pay_method VARCHAR(40) DEFAULT 'BANK'`, `delivery_address VARCHAR(300)`, `quality_clause TEXT`, `subtotal_excl_tax NUMERIC(14,2) DEFAULT 0`, `total_tax NUMERIC(14,2) DEFAULT 0`
2. **`pos_members`**：扩列 `gender VARCHAR(10)`, `birthday DATE`, `id_card_no VARCHAR(40)`, `med_insurance_no VARCHAR(60)`, `address VARCHAR(200)`, `referrer_name VARCHAR(60)`, `valid_until DATE`
3. **`fin_fixed_assets` (`GDZC`)**：扩列 `spec_model VARCHAR(120)`, `use_dept VARCHAR(100)`, `custodian_name VARCHAR(60)`, `add_method VARCHAR(40) DEFAULT '外购'`, `usage_status VARCHAR(40) DEFAULT '在用'`, `supplier_name VARCHAR(200)`, `start_dep_date DATE`, `monthly_dep NUMERIC(14,2) DEFAULT 0`
4. **`fin_payroll_items` (`GZ`)**：扩列 `position_allowance NUMERIC(14,2) DEFAULT 0`, `overtime_pay NUMERIC(14,2) DEFAULT 0`, `leave_deduction NUMERIC(14,2) DEFAULT 0`, `tax_deduction NUMERIC(14,2) DEFAULT 0`, `bank_card_no VARCHAR(60)`, `remark TEXT`
5. **`fin_voucher_lines` (`CWPZ`)**：扩列 `currency VARCHAR(10) DEFAULT 'CNY'`, `exchange_rate NUMERIC(10,4) DEFAULT 1.0`, `pay_method VARCHAR(40)`, `project_name VARCHAR(100)`, `aux_qty NUMERIC(14,4) DEFAULT 0`, `aux_price NUMERIC(14,4) DEFAULT 0`
6. **`production_orders` / `production_receipts` / `outsource_orders`**：
   - `production_orders`: `linked_so_no VARCHAR(60)`, `planned_batch_no VARCHAR(80)`, `supervisor_name VARCHAR(60)`
   - `production_receipts`: `sterilization_batch VARCHAR(80)`, `qualified_qty NUMERIC(14,4) DEFAULT 0`, `scrap_qty NUMERIC(14,4) DEFAULT 0`, `remark TEXT`
   - `outsource_orders`: `contract_no VARCHAR(80)`, `pay_method VARCHAR(40) DEFAULT 'BANK'`, `expected_return_date DATE`, `quality_standard VARCHAR(150)`

---

## 后端与前端全面暴露要求
1. 所有对应后端路由 (`purchase_ext.rs`, `borrowing.rs`, `carrier_ext.rs`, `sales.rs`, `sales_ext.rs`, `quality.rs`, `gsp_system.rs`, `accounting.rs`, `production.rs`) 均使用 `FromRow` struct 完整读写上述新增列（向后兼容默认值/NULL）；
2. 所有对应前端页面 (`PurchasePlanningPage`, `BorrowingPage`, `ShippingAftersalesPage`, `CarrierFullPage`, `QualityPage`, `GspSystemPage`, `SalesExtPage`, `PosMemberPage`, `AccountingPage`, `CashierAssetsPayrollPage`, `ProductionPage`) 全部把新增字段暴露到新建/编辑弹窗（分组清晰）与详情抽屉/展开行！
3. `backend/tests/phase13_tests.rs` 同步覆盖 13A + 13B + 13C + 13D 全域字段端到端读写验证！
