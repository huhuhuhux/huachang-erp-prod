# Phases 14–17 全量 100% 金博 6.6 终极对齐规格书（全部剩余业务域 + 全 692 表无遗漏映射）

> **绝对零遗漏铁律**：
> 1. 覆盖金博 6.6 全部 116 对 `*_H/*_B` 单据、全部 76 张 `GSP_*` 表、全部 `WORK_*` 人事考勤、CRM、全套促销与储值卡、多门店连锁配送、委托/受托代销、营业外收支、标签打印、省药监上报仿真、单据类型规则、站内消息公告及 692 表全量对照注册表；
> 2. 每一张新增表都必须字段完整、后端使用 `FromRow` struct 完整 CRUD + 关键业务流转/过账事务、前端完整交互弹窗（零只读凑数页、零占位符）；
> 3. 双库严格物理隔离：所有新增迁移 `0015`–`0018` 幂等应用到 `prod` 与 `demo`；`prod` 仅种入基础规则/单据类型/692表对照元数据，**严禁写入任何业务测试数据**；`demo` 补齐完整演示数据；
> 4. 每完成一个 Phase 都必须新增端到端集成测试（`phase14_tests.rs` ~ `phase17_tests.rs`）并清理测试临时残留。

---

## Phase 14：多门店连锁配送全栈 + 委托/受托代销全栈 (`0015_phase14_chain_stores_and_consignment.sql`)

### 1. 多门店/连锁配送管理（11 个子功能）
- **`retail_stores`（门店档案 `INFO_TPOS`）**：`store_code UNIQUE`, `store_name`, `store_type`, `region_name`, `address`, `manager_name`, `phone`, `warehouse_id NULL`, `price_tier`, `credit_limit`, `is_active`, `remark`
- **`store_requisitions` & `_items`（门店请货单 `LSQH`）**：门店向总部请货（`req_no`, `store_id`, `req_date`, `expected_date`, `status`, `applicant_name`, 明细含 `product_id`, `req_qty`, `approved_qty`, `unit_price`, `remark`），支持一键下推配货单！
- **`store_allocations` & `_items`（总部配货单 `LSPH`）** & **`store_dispatches` & `_items`（门店发货单 `LSFH`）**：从总部库存按批次扣库发货 (`stock_out_tx` 含过期拦截！)，生成在途发货单；
- **`store_receipts` & `_items`（门店收货单 `LSSH`）**：关联发货单签收，记录实收/差异/到货温度，自动累加门店库存 `store_inventory`！
- **`store_return_applies` & `_items`（门店退货申请 `LSTH`）**：门店退回总部，批准后扣减门店库存并回入总部库存！
- **`store_initial_distributions` & `_items`（门店铺货单 `MDPH`）**：总部主动向多家门店批量铺货！
- **`store_prices` & `store_price_adjustments`（门店价格信息 `MDJG` & 门店调价单 `MDTJ`）**：按门店设置零售价/会员价/最低限价，调价单过账自动刷新门店执行价！
- **`store_remittances` & `store_remittance_adjustments`（门店缴款单 `MDJK` & 门店缴款调整 `JKHD`）**：记录门店现金/银行缴款金额、手续费、差异调整与对账状态！

### 2. 委托/受托代销管理全栈（8 张单据 + 2 套独立代销库存）
- **`consignment_stocks`（受托代销库存 `GOODSTKC` & 委托代销库存 `GOODWTKC`）**：`consign_type` (`ENTRUSTED_IN` 受托代销入库 | `CONSIGNED_OUT` 委托代销发出), `partner_id`, `partner_name`, `product_id`, `batch_no`, `expiry_date`, `qty_on_hand`, `settled_qty`, `unit_price`, `tax_rate`
- **`consignment_docs` & `_items`（完整 8 类代销单据）**：
  - 受托方向（供应商放货到我司代卖）：`STSH` 受托收货（加受托库存）、`STTH` 受托退货（减受托库存）、`STSB` 受托调价（调整受托单价）、`STJS` 受托结算（核销已售受托数量并自动写入应付/往来记录！）；
  - 委托方向（我司放货到客户/医院代卖）：`WTFH` 委托发货（扣我司正式库存 `stock_out_tx` 含过期拦截，加委托库存！）、`WTTH` 委托退货（减委托库存，回入我司库存）、`WTSB` 委托调价、`WTJS` 委托结算（核销客户实耗数量并自动写入应收记录！）。

### 3. 前端与测试 (Phase 14)
- 新增 `ChainStorePage.tsx` (`/chain/stores`)：门店档案、请货/配货/发货/收货/退货/铺货、门店价格与调价、门店缴款与调整全页签；
- 新增 `ConsignmentPage.tsx` (`/chain/consignment`)：受托代销（收货/退货/调价/结算/受托库存）+ 委托代销（发货/退货/调价/结算/委托库存）全页签；
- 新增 `backend/tests/phase14_tests.rs` 覆盖完整请货→配货→发货→收货→退货→缴款闭环 + 受托收货→调价→结算 & 委托发货(过期422拦截)→结算全闭环！

---

## Phase 15：人力资源完整档案与考勤 + 客户关系 CRM + 全套促销规则/储值卡/POS 配置 (`0016_phase15_hr_crm_promos_pos.sql`)

### 1. 人力资源完整档案与考勤 (`WORK_*` 9 表 + `TimeCard`)
- **`hr_employee_profiles`**（`WORK_BASE` 扩展员工人事档案：籍贯、民族、婚姻、政治面貌、学历、专业、毕业院校、职称/执业资格证号、紧急联系人、合同类型/起止日、社保/公积金号、银行卡号、试用期满日、在职状态）
- **`hr_employee_records`**（统一子表覆盖 `WORK_FAMILY` 家庭成员、`WORK_STUDYSTORY` 教育经历、`WORK_WORKSTORY` 工作经历、`WORK_TRAIN` 外部培训、`WORK_ASSESS` 绩效考核、`WORK_JFJL` 奖惩记录、`WORK_RSCHANGE` 人事变动/调岗/晋升/离职，用 `record_category` 区分 + 完整结构化列）
- **`hr_attendance_logs`**（`WORK_LCQK` / `TimeCard`：员工每日上下班打卡时间、班次、迟到/早退分钟、请假类型与时长、加班时长、出勤状态、月度考勤统计汇总 API！）

### 2. 客户关系管理 CRM (`XCEXE_CRM`)
- **`crm_contacts`**（客户多联系人档案：职务、决策角色、手机、微信、邮箱、生日、偏好）
- **`crm_opportunities`**（销售商机漏斗：商机名、客户、预计金额、阶段 `LEAD/QUALIFIED/PROPOSAL/NEGOTIATION/WON/LOST`、赢率%、预计成交日、负责人）
- **`crm_followups`**（客户拜访/电话/回访跟进记录：方式、时间、内容摘要、下次跟进计划、客户分级 `A/B/C/D`）

### 3. 全套促销规则 + 会员储值卡 + POS 全套配置
- **`promo_rules_ext`**（补齐金博全部 8 种促销：`MZCX` AB买赠、`PSCX` 门店促销、`PSCJ` 超额奖励、`GMDZ` 高买低赠、`LDCY` 量大从优、`ZHCX` 组合促销、`ZHCJ` 组合超量奖励、`PSZP` 经营类别赠品，含适用门店、会员日 `HYDate`、时段限制、阶梯条件 JSON 与启用状态）
- **`member_point_configs`**（积分规则 `HYJFGZSZ`、等级折扣 `HYJFDJZK`、积分兑换目录 `HYDHJFInfo`、时段积分加倍 `sdhyjfjb`）+ **`POST /api/pos/members/batch-cards`**（会员卡批量制卡 `BatchHYCard`！）
- **`member_stored_cards` & `member_card_txns`**（储值卡档案与余额 `CARD_BALANCE`、充值/消费/退款流水 `CARD_BALANCE_MX`/`CARD_LOG`，支持 POS 储值卡支付扣款！）
- **`pos_terminal_configs`**（POS 终端基础设置 `SetPosInfo`、前台网格列参数 `SetPosColumnPara`、POS 权限组 `setPosUserGroup`、小票打印模板 `SetPosPrint`）+ **`pos_cash_in_out`**（POS 备用金/中途缴款/收支流水 `POS_INOUTMONEY`）

### 4. 前端与测试 (Phase 15)
- 新增 `HrAttendancePage.tsx` (`/hr/management`)：员工完整人事档案 + 7 类履历/考核/奖惩/调动抽屉 + 考勤打卡/请假加班与月度考勤统计表；
- 新增 `CrmPage.tsx` (`/sales/crm`)：客户联系人、商机漏斗看板、拜访跟进记录与客户分级；
- 新增 `PromoPosConfigPage.tsx` (`/sales/promo-pos-config`)：8 类促销规则、会员积分规则/等级/兑换/时段加倍/批量制卡、储值卡充值消费流水、POS 终端/小票/权限组/备用金设置；
- 新增 `backend/tests/phase15_tests.rs`。

---

## Phase 16：全部剩余 `GSP_*` 76 张质量表 100% 落地 (`0017_phase16_all_remaining_gsp_tables.sql`)

补齐金博 `13_gsp_tables.csv` 中所有尚未单独建表与成型的全部 GSP 法规记录：
1. **人员与培训专项**：`gsp_employee_files`（GSP 质量人员档案表 `GSP_GSPEMPLFILE`，含学历/专业/上岗资格/健康结论）、`gsp_training_signins`（培训签到与个人培训档案 `GSP_TRAINING`/`GSP_TRAINWORK`）
2. **设备与计量器具专项**：`gsp_device_acceptances`（设备仪器验收单 `GSP_DEVICECHECK`）、`gsp_gauge_records`（强检/非强检计量器具档案与历史检定/内校记录卡 `GSP_GAUGEFILE`/`GSP_JLQJGL`）、`gsp_warehouse_facility_configs`（仓库设备设施配置单 `GSP_CKSBSS`）
3. **文件借阅、企业文档柜与检验报告档案**：`gsp_doc_borrow_logs`（文件借阅/归还记录 `GSP_FILEINREC`/`GSP_FILEOUTREC`）、`enterprise_doc_folders` & `enterprise_doc_files`（企业树形文件柜 `DOCFOLDER`/`DOCFILE`）、`batch_inspection_reports`（器械批号出厂检验报告单档案 `GOODJYBG`，关联批号支持扫描件附件！）
4. **质量管控与评审专项**：`gsp_voucher_handovers`（凭证交接记录 `GSP_PZJJRC`）、`gsp_customer_satisfactions`（顾客满意度调查表 `GSP_SATISFACTION`）、`gsp_quality_service_feedbacks`（器械质量与服务情况反馈表 `GSP_FEEDBACK`）、`gsp_capa_orders`（纠正和预防措施处理单 `GSP_CorrectDefent`）、`gsp_policy_checks`（年质量方针目标实施检查表 `GSP_QualityActCheck` & 管理制度考核记录 `GSP_QualitySystemCheckRecord`）、`gsp_device_quality_archives`（器械质量档案 `GSP_QualityArchives`）、`gsp_quality_deal_notices`（器械质量处理通知单 `GSP_QualityDealNotify`）、`gsp_info_trans_feedbacks`（信息传递反馈单 `GSP_InfoTransFeekBack`）、`gsp_special_records`（专项检验澄清度/分装/标本管理台账 `GSP_InjectionClear`/`GSP_MEDICINEDIVIDE`/`GSP_ZYBB`）
5. 前端新增 `GspFullArchivePage.tsx` (`/gsp/full-archives`)（按业务分组 6 大页签，全 CRUD + 打印 + 导出）与 `backend/tests/phase16_tests.rs`。

---

## Phase 17：营业外收支 + 市场调查 + 销售排行 + 标签打印 + 站内消息 + 系统治理/省药监上报 + 金博 692 表 100% 映射中心 (`0018_phase17_ops_nonop_fda_and_mapping.sql`)

1. **营业外收支与资金流水**：
   - `non_operating_entries`（`YYSR` 营业外收入、`YYZC` 营业外支出、`SRDB` 收入调拨、`ZCDB` 支出调拨，支持一键转财务凭证！）
   - `fund_ledger_entries`（企业资金总账与收支流水 `ZJ_HZ`/`ZJ_MX`，自动聚合收付款、出纳、门店缴款、营业外收支）
2. **市场调查、销售排行、标签打印与晶体条码**：
   - `market_surveys`（市场调查单 `SCDC`：竞品名称、竞品价格、市场反馈、调研人）
   - `sales_rank_configs` & 实时排行榜查询（销售排行设置 `XSPH` + 按金额/销量/毛利动态排行）
   - `label_print_jobs`（标签打印 `BQDY`：支持选择器械/批号生成真实可打印的货位签/器械条码标签/UDI 标签排版！）
   - `lens_barcode_rules`（人工晶体等高值耗材特殊条形码规则 `JTTXMSZ`）
3. **站内消息公告 & 系统治理 & 省药监数据上报中心**：
   - `internal_messages` & `internal_message_reads`（站内消息/公告通知 `MSGBUFF`/`MSGREADBUFF` + 已读回执）
   - `bill_type_configs`（单据类型与编号规则可视化管理 `SetBillType`，预置全部 35+ 单据类型的前缀、日期格式、流水位数、是否启用审批）
   - `company_profile`（企业基本与证照信息配置 `SetUserCompInfo`）、`code_structure_rules`（编码结构设置 `ModStrus`）、`operator_preferences`（操作员个性化配置与主题色 `SetOpePara`/`SetMCC`）、`other_aux_infos`（其它辅助信息 `OtherInfoSet`）
   - **数据维护工具箱**：`POST /api/system/ops/recount-orders`（重算订单已收/已发数量 `ReCountDD`）、`POST /api/system/ops/tidy-data`（清理孤立临时记录与刷新缓存 `TidyData`/`FreshInfo`）、`POST /api/system/ops/archive-history`（历史数据归档快照 `CopyHisData`）、`GET /api/system/ops/init-wizard-status`（业务初始化向导检查 `StartWizard`）
   - **`fda_report_records`（省药监数据上报接口中心 `YJJXXGL` / `BILL_JXFDA`）**：自动从采/验/销/存抽取合标上报数据包，生成标准 XML/JSON 报文预览、状态跟踪与一键导出！
   - **`jinbo_table_mappings`（金博 692 表 → 本系统 100% 映射对照中心）**：将 `KingboxQXW66` 全量 692 张表及其分类（业务单据/GSP/主数据/财务/生产/HR/门店/系统）与本系统对应 PostgreSQL 表、API 路由、前端页面路径全部入库，提供可搜索、可筛选、可导出的可视化对照表，方便用户深度对照学习！
4. 前端新增 `OpsAndFdaPage.tsx` (`/system/ops-fda`)、`ExtraBizPage.tsx` (`/sales/extra-biz` 含营业外收支/市场调查/销售排行/标签打印/站内公告) 及 `JinboMappingPage.tsx` (`/system/jinbo-mapping`)，并新增 `backend/tests/phase17_tests.rs`。
