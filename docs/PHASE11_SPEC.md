# Phase 11 详细工程规格书 — 完整财务总账会计系统（科目/凭证/报表/出纳/固定资产/工资）+ 生产 BOM 与外协管理全栈

> **对标金博 6.6 模块清单**：
> 1. **财务总账与凭证系统**：币种信息 (`BIZHONG`)、会计科目树 (`EditKemuInfo` 预置中国企业会计准则核心科目)、财务期初余额试算平衡与结束初始化 (`CWInitData`/`CWEndInit`)、凭证类别 (`TFk12d`) 与摘要维护 (`TFksdd`)、**财务凭证录入/查询/审核/反审核/过账 (`CWPZ`)**、**业务单据一键自动生成财务凭证 (`SetCV_PZ`)**、结转业务成本、结转损益、期末结账；
> 2. **法定财务账簿与三大报表**：总分类账、明细分类账、科目汇总表、科目余额表、试算平衡表、资产负债表、利润表、现金流量表（全部从真实已过账凭证动态计算，可导出 CSV & 打印！）；
> 3. **出纳、固定资产与工资管理**：出纳凭证类别与录入 (`CWCN`) / 结余查看 / 账本输出；固定资产类别与卡片 (`GDZC`) / 资产增减 / 工作量录入 / 月度计提折旧 / 一键转记账凭证；工资类别 / 员工月度工资录入与计件工资 / 工资费用分配一键转凭证；
> 4. **生产 BOM 与外协管理**：BOM 录入/明细/汇总/**多级递归展开树 (`DATA_BOM`)**、生产分析 (`DoCKFX` 缺料计算)、物料分解 (`WLFJ`)、生产制令 (`SCZL`)、生产领料 (`SCLL` 原子扣原料库存)、生产入库 (`SCRK` 原子入成品批次)、生产验收 (`SCYS`)、外协出库 (`GWCK`) / 外协入库 (`GWRK`) / 外协退货 (`GWTH`) 及全套报表。

---

## 一、数据库迁移 (`backend/migrations/0010_phase11_accounting_and_production.sql`)

### 1.1 完整财务总账、出纳、固定资产与工资
1. **`fin_currencies`（币种信息）**：默认预置 `CNY (人民币, 1.0)`、`USD (美元)`、`EUR (欧元)`。
2. **`fin_accounts`（会计科目表 `INFO_KEMU`）**：
   - `id`, `code UNIQUE`, `name`, `category` (`ASSET` 资产 | `LIABILITY` 负债 | `EQUITY` 所有者权益 | `COST` 成本 | `INCOME` 损益收入 | `EXPENSE` 损益费用), `balance_direction` (`DEBIT` 借 | `CREDIT` 贷), `parent_code`, `level_no`, `aux_type` (往来/部门/员工/项目), `opening_balance NUMERIC(16,2) DEFAULT 0`, `is_active BOOLEAN DEFAULT TRUE`；
   - **幂等预置 45+ 个标准医疗器械商贸/生产会计科目**（`1001` 库存现金、`1002` 银行存款、`1122` 应收账款、`1123` 预付账款、`1403` 原材料、`1405` 库存商品、`1601` 固定资产、`1602` 累计折旧、`2202` 应付账款、`2203` 预收账款、`2211` 应付职工薪酬、`2221` 应交税费、`4001` 实收资本、`4103` 本年利润、`4104` 利润分配、`5001` 生产成本、`6001` 主营业务收入、`6401` 主营业务成本、`6601` 销售费用、`6602` 管理费用、`6603` 财务费用等）。
3. **`fin_vouchers` & `fin_voucher_lines`（财务凭证 `CWPZ`）**：
   - 主表：`id`, `voucher_no UNIQUE`, `period_code VARCHAR(10)`, `voucher_type VARCHAR(10) DEFAULT '记'`, `voucher_date DATE`, `attachment_count INT DEFAULT 0`, `total_debit NUMERIC(16,2)`, `total_credit NUMERIC(16,2)`, `status` (`DRAFT` | `REVIEWED` | `POSTED` | `VOID`), `source_doc_type`, `source_doc_no`, `maker_name`, `reviewer_name`, `poster_name`, `created_at`
   - 分录：`id`, `voucher_id FK`, `line_no INT`, `summary VARCHAR(200)`, `account_code VARCHAR(30) REFERENCES fin_accounts(code)`, `debit_amount NUMERIC(16,2) DEFAULT 0`, `credit_amount NUMERIC(16,2) DEFAULT 0`, `partner_name`, `dept_name`
   - **硬规则**：借贷必须绝对平衡 (`SUM(debit) == SUM(credit) && SUM(debit) > 0`) 才允许保存与过账！审核人与制单人允许配置分离提示，支持反审核（仅未过账凭证）与过账登账！
4. **`fin_cashier_entries`（出纳日记账凭证 `CWCN`）**：`entry_no`, `entry_date`, `account_code` (`1001`/`1002`), `category`, `summary`, `income_amount`, `expense_amount`, `balance_after`, `operator_name`, `linked_voucher_id`。
5. **`fin_fixed_assets` & `fin_depreciation_logs`（固定资产卡片与折旧 `GDZC`）**：
   - `asset_code UNIQUE`, `name`, `category`, `location`, `purchase_date`, `original_value`, `residual_rate`, `useful_months`, `accumulated_depreciation`, `net_value`, `depreciation_method` (`STRAIGHT_LINE`), `status` (`ACTIVE` | `DISPOSED`), 月度计提折旧自动计算月折旧额并支持一键生成记账凭证（借：管理费用/销售费用，贷：累计折旧）！
6. **`fin_payroll_sheets` & `fin_payroll_items`（工资表与计件工资 `GZ`）**：
   - 月度工资表：`period_code`, `title`, `status`, 关联华畅 9 位真实员工的岗位工资、绩效、计件工资、社保公积金扣除、实发工资，支持一键生成工资计提记账凭证（借：管理费用/销售费用，贷：应付职工薪酬）！

### 1.2 生产 BOM、生产制造与外协加工全栈
1. **`bom_headers` & `bom_items`（物料清单 `DATA_BOM`）**：
   - `bom_code UNIQUE`, `product_id`（成品）, `version`, `base_qty`, `status` (`ACTIVE`/`INACTIVE`), `remark`；
   - 明细支持多级嵌套（子件本身也可以有自己的 BOM），提供 **PostgreSQL `WITH RECURSIVE` 递归多级 BOM 展开树 API (`GET /api/production/boms/{id}/explode?qty=...`)** 与 **齐套缺料生产分析 (`POST /api/production/mrp-analyze`)**！
2. **`production_orders`（生产制令 `SCZL`）** & **`material_decompositions`（物料分解 `WLFJ`）**：
   - 制令号、成品、BOM、计划数量、已完工数量、计划起止日期、车间、状态 (`DRAFT` | `RELEASED` | `IN_PROGRESS` | `COMPLETED` | `CLOSED`)；一键按 BOM 展开生成物料分解需求表。
3. **`production_material_issues` & `items`（生产领料 `SCLL`）**：
   - 关联生产制令，按批号原子 `stock_out_tx` 扣减原材料库存（严格过期拦截！）。
4. **`production_receipts` & `production_inspections`（生产入库 `SCRK` & 生产验收 `SCYS`）**：
   - 完工入库生成成品新批号（含生产日期、效期、UDI、单位成本），验收合格原子 `stock_in_tx` 进入成品合格品区并回写制令 `completed_qty`。
5. **`outsource_orders` & `outsource_order_items`（外协管理：`GWCK` 外协出库 / `GWRK` 外协入库 / `GWTH` 外协退货）**：
   - 关联外协加工供应商，外协发料 (`GWCK`) 原子扣料、外协成品入库 (`GWRK`) 原子入成品并记录加工费、外协退货 (`GWTH`) 原子冲减。

---

## 二、后端路由与前端页面规划
- **后端**：
  - `routes/accounting.rs`（科目树 CRUD + 期初试算 + 凭证录入/审核/反审核/过账 + 业务单据一键转凭证 + 结转损益 + 总账/明细账/科目余额表/试算平衡表/资产负债表/利润表/现金流量表 + 出纳日记账 + 固定资产卡片与月度计提折旧转凭证 + 工资管理与转凭证）
  - `routes/production.rs`（BOM 录入与递归展开树 + 齐套缺料生产分析 + 物料分解 + 生产制令 + 生产领料 + 生产验收与入库 + 外协出库/入库/退货）
- **前端**：
  - `AccountingPage.tsx` (`/finance/accounting`)：会计科目与期初平衡 / 凭证录入（多行借贷动态平衡实时校验！）与审过账 / 业务一键转凭证与结转损益 / 账簿与三大财务报表（总账、明细账、科目余额、试算平衡、资产负债表、利润表、现金流量表，支持打印与 CSV 导出）
  - `CashierAssetsPayrollPage.tsx` (`/finance/cashier-assets`)：出纳日记账 / 固定资产卡片与月度计提折旧 / 工资表与计件工资核算（均支持一键转凭证）
  - `ProductionPage.tsx` (`/production/bom-mrp`)：BOM 管理与可视化多级展开树 / 缺料生产分析 (`DoCKFX`) / 生产制令与物料分解 / 生产领料 / 生产验收与完工入库 / 外协加工（出库/入库/退货）

---

## 三、自动化测试要求 (`backend/tests/phase11_tests.rs`)
1. 借贷不平凭证被 HTTP 422 拦截；借贷平衡凭证录入 → 审核 → 过账 → 试算平衡表借贷相等 + 资产负债表“资产 = 负债 + 所有者权益”绝对平衡 + 利润表准确核算净利润；
2. 业务单据一键转财务凭证 + 结转损益自动生成结转凭证；
3. 出纳日记账余额连算 + 固定资产计提折旧一键转凭证 + 工资计提一键转凭证；
4. 多级 BOM 递归展开树 + 缺料分析 + 生产制令 → 生产领料扣料 → 生产验收完工入库成品批次全闭环；
5. 外协出库发料 → 外协入库成品 → 外协退货全闭环。
