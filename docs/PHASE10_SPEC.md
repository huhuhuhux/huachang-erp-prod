# Phase 10 详细工程规格书 — 销售进阶与促销/POS/会员 + 承运全栈 + 质量进阶 + 综合报表与期末结转中心

> **对标金博 6.6 模块清单**：
> 1. **销售进阶 & 促销/POS/会员**：销售合同 (`XSHT`)、销售调价 (`XSJT`)、客户价格记忆 (`oewkxd`)、客户委托品种 (`CLWT`)、批发促销 (`IN_INFO_CXGD`)、赠品设置 (`SetZengSong`)、销售退补单 (`XSBT`)、销售直调 (`XSZD`)、使用出库 & 使用流向报表 (`SYLX`)、销售状态单 (`XSZT`)、POS 前台收银 (`XSPS`) & POS 日结 (`XSRJ`) & 会员/积分/换卡/现金券 (`HYJF`/`HYHK`/`XJJB`)。
> 2. **承运全栈**：承运商资质评估表 (`QR-033` 评分评估)、运输网络信息 (`yslxxx`)、车辆管理 (`CLGL`)、冷藏箱信息 (`LCXH`)、送货地点表 (`SHDDB`)、承运商签收 (`CYQS`)、承运商投诉 (`cystsglrg`)、保险理赔 (`BSLP`)、冷链运输过程温湿度记录 (`GSPJL213`)、承运器械记录查询。
> 3. **质量进阶 (GSP 76 表补全)**：质量查询便函 (`GSP_QualityQueryNote`) & 质量查询记录 (`GSP_QualityQueryRecord`)、质量信息台账与反馈 (`GSP_QualityInfoFeekBack`/`ZLXXTZ`)、质量复检通知单 (`GSP_GOODRECHECK`)、停售通知单 (`GSP_SENDBACK`)、抽样记录 (`GSP_SAMPLE`)、重点养护品种确定表、器械追回信息 (`QXZHGL222`)、年度内审与管理评审报告 (`GSP_YearAudit`/`QualitySystemReport`)。
> 4. **综合报表与系统运维中心**：经理查询报表 (`MANARep`)、各类单据全链路跟踪 (`LookBill`)、各期库存报表 (`KUREPORT`)、各期应付/应收/资金账本 (`FXJieIA`/`FXJieOA`/`SEEZJBILLA`)、器械流向表 (`LIUXIANG`)、器械滞销表 (`XTZXB`)、期末结转与反期末结转 (`JieTerm2`/`JieTermF2`)、库存和资金核算 (`HeAllKu`)、数据备份/导出快照 (`BackAllData`)。

---

## 一、数据库迁移 (`backend/migrations/0009_phase10_sales_carrier_quality_reports.sql`)

### 1.1 销售进阶、价格记忆、促销与 POS/会员
1. **`sales_contracts` & `sales_contract_items`（销售合同 `XSHT`）**：合同号、客户、起止日期、总金额、审批状态（`SALES_CONTRACT` 审批流），生效后支持一键下推销售订单（校验剩余可售数量）。
2. **`sales_price_adjustments`（销售调价 `XSJT`）** & **`customer_price_memories`（客户价格记忆 `oewkxd`）**：记录每个客户×器械的协议价、最近成交价、最高/最低价，销售开单选客户+商品自动带出参考价！
3. **`customer_authorized_products`（客户委托品种管理 `CLWT`）**：记录客户委托采购授权品种、受托人、身份证号、委托有效期。
4. **`promotions`（批发/POS 促销与赠品设置 `IN_INFO_CXGD`/`SetZengSong`/`PSCX`）**：支持买赠、满减、折扣、量大从优、组合促销、生效日期与适用商品/赠品配置。
5. **`sales_price_rebates`（销售退补单 `XSBT`）**：`SUPPLEMENT` 补差加应收 | `REBATE` 退差减应收，实时联动 `finance.rs` 应收账本！
6. **`usage_outbounds` & `usage_outbound_items`（使用出库 & 使用流向 `SYLX`）**：支持院内/跟台/内部领用出库（原子 `stock_out_tx` + 过期硬拦截）并生成器械使用流向报表。
7. **`sales_status_orders`（销售状态单 `XSZT`）**：按客户/区域/品种调整停售、限售、正常可售状态。
8. **`pos_members`、`pos_point_logs`、`pos_vouchers`、`pos_sales`、`pos_sale_items`、`pos_daily_closings`**：
   - 完整会员档案、会员等级折扣、积分增减/换卡 (`HYJF`/`HYHK`)、现金券发放/核销 (`XJJB`)；
   - POS 前台零售收银 (`XSPS`，过账原子 FEFO 扣库存 + 过期硬拦截 + 自动累计会员积分)；
   - POS 日结 (`XSRJ`，按日/收银员汇总现金/微信/支付宝/刷卡/医保收款并锁账)。

### 1.2 承运管理全栈
1. **`carrier_vehicles`（车辆管理 `CLGL`）**：车牌号、承运商/自有、车型、是否冷藏车、温控范围、年检有效期、状态。
2. **`cold_boxes`（冷藏箱信息 `LCXH`）**：编号、名称、容积、温控范围、验证有效期、状态。
3. **`delivery_locations`（送货地点表 `SHDDB`）** & **`transport_routes`（运输网络信息 `yslxxx`）**：始发地、目的地、时效（小时）、运费标准、温控要求。
4. **`carrier_evaluations`（货物运输单位评估表 `QR-033`）**：多维评分（资质、冷链能力、时效、破损率、服务）与合格/整改/淘汰结论。
5. **`carrier_receipts`（承运商签收 `CYQS`）**、**`carrier_complaints`（承运商投诉 `cystsglrg`）**、**`insurance_claims`（保险理赔 `BSLP`）**：含索赔函号、保险金额、索赔/赔付金额、损失明细。
6. **`cold_chain_transit_temps`（冷链运输过程温湿度记录 `GSPJL213`）**：关联运输单/车辆/冷藏箱，记录在途时间点温度与超温预警标记。

### 1.3 质量进阶（GSP 76 表核心补全）
1. **`quality_query_notes`（质量查询便函 & 查询记录）**：查询对象（供方/厂家/内部）、器械批号、查询事由、回复内容、状态。
2. **`quality_info_records`（质量信息台账与传递反馈）**：信息来源、风险等级、反馈部门、处理闭环。
3. **`quality_recheck_notices`（质量复检通知单）** & **`quality_stop_sale_notices`（停售通知单）**：下发停售通知单时可一键自动锁定关联库存批次！
4. **`quality_sampling_records`（抽样记录）**：抽样单号、批次、抽样数量、检验项目与结论。
5. **`key_maintenance_catalog`（重点养护品种确定表）**：确定依据、养护周期（天）、负责人，自动同步 `products.is_key_maintenance = TRUE`。
6. **`device_recoveries`（器械追回信息 `QXZHGL222`）**：区别于法规召回，记录企业主动/错发追回流转。
7. **`annual_quality_reviews`（年度内审与管理评审报告）**：年度、评审主题、输入汇总、改进项与企业负责人批准结论。

### 1.4 会计期间结转与运维核算
1. **`accounting_periods`（业务/会计期间表）**：`period_code` (`2026-12`), `start_date`, `end_date`, `status` (`OPEN` | `CLOSED`), `closed_by`, `closed_at`, `snapshot_json`（保存期末库存与往来余额快照，支撑各期库存/应收/应付/资金账本与反结转 `JieTerm2`/`JieTermF2`！）。
2. **`system_backup_logs`（数据备份与核算记录）**：记录库存和资金核算校验结果 (`HeAllKu`，核对 `inventory_batches` 与 `inventory_ledger` 汇总零差异！) 与 JSON/SQL 快照导出。

---

## 二、后端路由与前端页面规划
- **后端**：
  - `routes/sales_ext.rs`（销售合同/调价/客户价格记忆/委托品种/促销赠品/退补/使用出库/销售状态/POS收银与日结/会员积分现金券）
  - `routes/carrier_ext.rs`（承运商评估/车辆/冷藏箱/送货地点/运输网络/签收/投诉/保险理赔/冷链在途温湿度）
  - `routes/quality_ext.rs`（质量查询便函/信息台账/复检通知/停售通知锁批/抽样/重点养护确定/器械追回/年度管理评审）
  - `routes/reports_ext.rs`（经理查询总览 `MANARep`、单据全链路跟踪 `LookBill`、各期库存/应收/应付/资金账本、器械流向表 `LIUXIANG`、滞销表 `XTZXB`、期末结转与反结转、库存资金核算校验、数据快照导出）
- **前端**：
  - `SalesExtPage.tsx` (`/sales/advanced`)：销售合同 / 调价与价格记忆 / 委托品种 / 促销赠品 / 退补单 / 使用出库与流向 / 销售状态
  - `PosMemberPage.tsx` (`/sales/pos`)：POS 收银台（支持扫码/FEFO/会员积分/现金券）+ POS 日结 + 会员档案/换卡/积分调整/现金券管理
  - `CarrierFullPage.tsx` (`/carrier/full`)：承运评估 (`QR-033`) / 车辆与冷藏箱 / 运输网络与送货点 / 承运签收与冷链在途温湿度 / 承运商投诉 / 保险理赔
  - `QualityExtPage.tsx` (`/quality/advanced`)：质量查询便函 / 质量信息台账 / 复检与停售通知（一键锁批）/ 抽样记录 / 重点养护确定表 / 器械追回 / 年度管理评审
  - `ReportsCenterPage.tsx` (`/reports/center`)：经理驾驶舱报表 / 单据全链路跟踪 / 器械流向表 / 滞销器械表 / 各期库存与往来资金账本 / 期末结转反结转 / 库存资金一致性核算与数据备份导出

---

## 三、自动化测试要求 (`backend/tests/phase10_tests.rs`)
1. 销售合同审批 → 下推销售订单 + 客户价格记忆自动更新 + 销售退补单实时影响应收账本；
2. POS 收银（含会员积分 + 现金券抵扣 + 过期批拦截 + FEFO 扣库存）→ POS 日结汇总；
3. 承运全栈（车辆/冷藏箱/评估 `QR-033`/保险理赔/冷链在途超温告警）；
4. 质量停售通知单自动锁定批次 + 抽样 + 重点养护同步商品标记；
5. 综合报表（经理查询、单据跟踪、器械流向、滞销统计、库存资金一致性核算 `HeAllKu`、期末结转与反结转闭环）。
