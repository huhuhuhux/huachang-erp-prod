# 华畅医疗器械 GSP/ERP 系统 — 产品设计 V2.0 重构方案（PRD & Design System）

> **版本**：V2.0 Enterprise Experience Redesign
> **核心铁律**：**业务逻辑 100% 不变（Zero Logic Regression）**——不删减任何一张数据库表（248 表 / 3,196 字段）、不删减任何一个后端接口与校验规则（180 天效期预警、过期出库 422 硬拦截、FEFO 推荐、15 套审批流 32 节点、复式记账借贷平衡、双账套隔离）、不隐藏或删除任何一个金博对齐的业务字段。
> **设计目标**：将"按开发 Sprint 堆砌出的 50 页工程化后台"，重构为**以岗位任务、端到端业务流、渐进式信息披露为核心的现代医疗合规 B2B SaaS 产品**，方便用户系统学习医疗器械 GSP 业务流与现代企业级产品设计。

---

## 一、现状产品体验诊断（V1.0 核心痛点）

通过对现有 50 个前端页面与壳层代码的全面体验审计，定位出 6 大典型"研发导向而非产品导向"的结构性问题：

| 痛点编号 | 现状问题 | 对最终用户与业务学习的伤害 | V2.0 产品级解法 |
| :--- | :--- | :--- | :--- |
| **P1. 信息架构过载（IA Overload）** | 50 个页面塞进单个 252px 扁平左侧树，且"质量事件/体系/财务追溯"一个分组硬塞了 13 个毫不相干的模块（质量+GSP+总账+出纳+生产BOM+报表+打印+辅助管控）。 | 用户找不到功能，业务域边界模糊，无法建立清晰的 ERP 模块心智模型。 | **双轨域导航（Double-Rail Workspace）**：最左侧 72px 图标轨划分 **7 大标准业务域** + 次级子菜单按业务子分组折叠展示。 |
| **P2. 工作台残留开发期占位** | `DashboardPage` 仍显示写死为 `0` 的"Sprint 2~3 接入后自动点亮"假占位条与占满半屏的"Sprint 路线图"；`LoginPage` 仍挂着 `Sprint 1` 标签；`CommandPalette` 仍显示 `规划于 Sprint X`。 | 像半成品 Demo，未能将已接通的实时经营数据与合规预警转化为可行动的工作台。 | **角色智能工作台（Role-Aware Workbench）**：直连 `/api/dashboard/summary` + `/api/alerts/summary` + `/api/reports/manager-overview`，按岗位生成专属快捷入口 + **可点击的 GSP 端到端全景业务流图** + 实时红黄灯行动清单。 |
| **P3. 高频多单据切换效率低** | 每次在"采购订单 → 批次库存 → 审批中心 → 打印模板"间来回跳转都要重新翻左侧菜单。 | 财务、质量、库管日常多单据核对时来回折腾，操作成本高。 | **工作区多标签栏（Workspace Tabs）+ 面包屑 + 收藏夹 + 升级版 `Ctrl+K` 命令面板**（支持页面、常用新建动作、最近访问、表号/单据代号搜索）。 |
| **P4. 业务链路隐蔽不直观** | 采购、销售、仓储、质量、财务等核心页都是孤立的 Tabs，新用户看不出单据上下游流转顺序（比如：订单→收货→查验入库→应付）。 | 不利于理解医疗器械经营核心流程，容易跳步操作。 | **可视化业务流程条（`FlowStepper`）**：在 8 大核心业务中枢顶部置入带实时单据计数的端到端流水线步骤条，点一下步骤即切换对应视图。 |
| **P5. 重字段单据表单压迫感强** | 采购订单、进货查验、销售订单、销售出库、器械档案等拥有 30~45 个完整金博字段，全部堆在固定高度的居中 Modal 中，滚动条长、视觉拥挤。 | 高频字段与低频合规/财务扩展字段混在一起，视觉疲劳，易漏填关键项。 | **渐进式披露 + 全高侧滑单据抽屉（`DocumentDrawer`）+ 吸底实时合计栏**：默认展开核心高频字段，低频扩展/辅助字段收进清晰分组卡片/可折叠区，底部固定展示数量/件数/不含税/税额/价税合计/毛利。 |
| **P6. 视觉层次与框架告警** | 表格数字未开启等宽对齐（`tabular-nums`）；158 处 `destroyOnClose`、2 处非嵌套 `Spin tip`、静态 `message` 触发 Ant Design v5 控制台警告；缺乏统一页面头与密度切换。 | 缺乏医疗级专业克制感，金额列不对齐，开发控制台告警多。 | **V2.0 医疗级设计系统（Design Tokens + `ui/` 原子组件 + `<App>` Context）**：统一视觉韵律、等宽财务数字、支持舒适/紧凑表格密度切换，实现控制台 **0 警告 / 0 报错**。 |

---

## 二、V2.0 视觉与交互设计系统（Design System）

### 2.1 品牌色彩与语义色板（Medical-Grade Slate & Deep Ocean）
- **品牌主色**：深海医疗蓝 `#0D5C75`（Hover `#0A4A5E`，Active `#083A4A`，极浅底 `#EDF7FA`），传递医疗合规的专业、严谨与信任。
- **辅色 / 强调色**：医疗青 `#0D9488`，用于合规通过、正向流转。
- **画布与层次（Surface Elevation）**：
  - 应用底色：`#F5F7FA`（清透冷灰白）
  - 一级卡片面：`#FFFFFF` + `1px solid #E5E9F0` + 轻柔阴影 `0 1px 2px rgba(15, 23, 42, 0.04)`
  - 图标主轨（Left Rail）：深海午夜蓝 `#0B2535`（正式账套）/ 暖深琥珀棕 `#3B1F0B`（演示账套），一眼区分双账套且降低视觉噪音！
- **语义状态色（严格对齐 GSP 红黄绿分区原则）**：
  - 🟢 合格 / 已审 / 正常：`#059669`（底 `#ECFDF5` / 框 `#A7F3D0`）
  - 🟡 临期 / 待验 / 预警：`#D97706`（底 `#FFFBEB` / 框 `#FDE68A`）
  - 🔴 过期 / 不合格 / 阻断：`#DC2626`（底 `#FEF2F2` / 框 `#FECACA`）
  - 🔵 审批中 / 进行中：`#0284C7`（底 `#F0F9FF` / 框 `#BAE6FD`）

### 2.2 排版与数字规范
- 全站所有金额、数量、批号、单号、日期、KPI 统计数字统一启用 CSS `font-variant-numeric: tabular-nums;`，确保列表纵向严格对齐。
- 提供顶部一键 **界面密度切换（舒适 / 紧凑）**（持久化到 `localStorage`，并通过 Ant Design `ConfigProvider` 的 `componentSize` 实时驱动全站表格与表单密度，满足 ERP 重度用户的“一屏多看”诉求）。

### 2.3 统一复用的 UI 基础组件库（`frontend/src/components/ui/`）
1. `PageHeader.tsx`：统一页面头部组件（标题、副标题/GSP 体系依据标签、右侧主操作按钮组、可选面包屑/辅助说明），告别各页面五花八门的卡片头部写法。
2. `KpiStrip.tsx`：统一指标卡片条（支持色调指示条、等宽数字、点击筛选/跳转、副指标说明）。
3. `FlowStepper.tsx`：可视化端到端业务流程条（展示业务链路的各个节点、实时单据数量徽章、箭头连线、当前激活态高亮，点击即切换页面内 Tab 或跳转关联页面）。
4. `DocumentDrawer.tsx`：全高宽屏单据编辑抽屉（支持 `width={1020~1200}`、顶部标题+单据状态徽标、中部滚动分区表单、底部吸底汇总统计与主操作按钮栏），替代逼仄的居中大 Modal。
5. `SectionCard.tsx`：表单内清晰分组容器（支持可选折叠，用于渐进式披露“扩展/合规/财务高级字段”，保持 100% 字段可编辑同时降低初始认知负担）。

---

## 三、信息架构重构：7 大业务域（Double-Rail Workspace IA）

彻底重构 `frontend/src/config/navigation.tsx`，保留全部 50 个路由与所有权限判定（`permission` / `anyPermissions` 100% 不变），将导航升级为 **7 大清晰业务域 + 域内逻辑分组**：

| 域 ID | 图标轨简称 | 完整域名 | 域内二级分组与涵盖页面（全部 50 页一个不少） |
| :--- | :--- | :--- | :--- |
| `workbench` | **工作台** | 工作台与审批中枢 | **日常处理**：智能工作台总览 (`/dashboard`)、我的审批与待办 (`/workflow/tasks`)、辅助管控中心 (`/aux/controls`)<br>**追溯与配置**：UDI/批号全链路追溯 (`/reports/traceability`)、审批流程可视化配置 (`/workflow/config`) |
| `purchase` | **采购** | 采购与供应链 | **准入管理**：首营审批四表 (`/first-business/applications`)、合格供/购方目录 (`/first-business/qualified`)、供方年度质量评价 (`/first-business/evaluations`)<br>**采供执行**：采购计划/询价/合同/补货 (`/purchase/planning`)、采购订单/收货/查验入库/退货 (`/purchase/orders`)、供商业务员/委托品种/价格记忆 (`/purchase/supplier-ext`) |
| `warehouse` | **仓储** | 仓储与冷链物流 | **库存与效期**：批次库存/盘点/效期 (`/warehouse/inventory`)、温湿度与在库养护 (`/warehouse/temp-maintain`)、UDI 条码解析与核销 (`/warehouse/udi`)<br>**作业与调度**：货位/拣货/装箱送货结算 (`/warehouse/picking`)、调拨/调价/组装/点仓/批号 (`/warehouse/advanced`)、借货管理 (`/warehouse/borrowing`)<br>**承运物流**：承运管理全栈 (`/carrier/full`) |
| `sales` | **销售** | 销售、门店与 CRM | **批发与交付**：销售订单/FEFO出库/复核打印 (`/sales/outbounds`)、销售合同/促销/退补/使用出库 (`/sales/advanced`)、运输签收与售后投诉 (`/sales/shipping-aftersales`)<br>**零售与渠道**：POS 前台收银/日结/会员 (`/sales/pos`)、8类促销/储值卡/POS配置 (`/sales/promo-pos-config`)、多门店连锁配送 (`/chain/stores`)、委托/受托代销 (`/chain/consignment`)<br>**客户与市场**：客户关系 CRM (`/sales/crm`)、营业外/排行/标签/公告 (`/sales/extra-biz`) |
| `quality` | **质量** | 质量合规 (GSP) | **质量控制**：退换货/不合格/销毁/召回 (`/quality/events`)、质量进阶（停售/复检/追回/评审） (`/quality/advanced`)<br>**体系与档案**：GSP 体系保障 `QR-001~032` (`/gsp/system`)、GSP 76表归档/文档柜/检验报告 (`/gsp/full-archives`)、46份真实打印模板中心 (`/print/templates`) |
| `finance` | **财务** | 财务总账与生产 | **核算与总账**：往来账款与开票 (`/finance/ledger`)、财务总账（科目/凭证/三大报表） (`/finance/accounting`)、出纳日记账/固定资产/工资 (`/finance/cashier-assets`)<br>**经营与制造**：综合报表与期末结转 (`/reports/center`)、生产 BOM 递归/缺料/外协 (`/production/bom-mrp`) |
| `system` | **基础** | 基础资料与系统治理 | **基础主数据**：本企业证照 (`/mdm/company-licenses`)、器械品种档案 (`/mdm/products`)、生产厂家 (`/mdm/manufacturers`)、供应商 (`/mdm/suppliers`)、购货者/客户 (`/mdm/customers`)、承运商 (`/mdm/carriers`)、仓库与红黄绿分区 (`/mdm/warehouses`)、数据字典 (`/mdm/dicts`)、证照对照与税收编码 (`/mdm/compliance-matrix`)<br>**组织与人力**：组织架构与岗位 (`/system/departments`)、人员与账号管理 (`/system/users`)、角色与白名单权限 (`/system/roles`)、人力资源档案与考勤 (`/hr/management`)<br>**系统治理**：系统参数中心 (`/system/settings`)、系统治理/向导/省药监上报 (`/system/ops-fda`)、金博 692 表映射中心 (`/system/jinbo-mapping`)、不可篡改审计日志 (`/system/audit-logs`) |

---

## 四、分波次实施计划（严格 QA 门禁）

### Wave 1：设计系统底座 + 双轨工作区壳层 + 登录页 + 角色智能工作台
1. **全局主题与 Context (`main.tsx` + `index.css` + `stores/uiStore.ts`)**：
   - 使用 Ant Design `<App>` 包裹根应用，并在 `api/client.ts` / 全局桥接 `antd` 的 `App.useApp()`（或保持兼容并消除 `Static function can not consume context` 警告）。
   - 新建 `stores/uiStore.ts`（Zustand + persist）：管理 **多标签页列表 (`openTabs`)、收藏页面 (`pinnedPaths`)、最近访问 (`recentPaths`)、表格密度 (`density: 'middle' | 'small'`)、子侧栏收起态 (`subSiderCollapsed`)**。
   - 新建 `components/ui/`：`PageHeader.tsx`、`KpiStrip.tsx`、`FlowStepper.tsx`、`DocumentDrawer.tsx`、`SectionCard.tsx`。
2. **双轨域导航壳层 (`config/navigation.tsx` + `layouts/AppLayout.tsx` + `components/CommandPalette.tsx`)**：
   - 左侧 72px 深色域图标轨（按 7 大域自动随路由高亮，且仅展示当前账号有权限的域）+ 224px 域内分组子菜单（支持一键收起腾出最大工作区视野）。
   - 顶部紧凑工具条：面包屑路径 + 账套徽标（正式/演示一目了然）+ `Ctrl+K` 快捷搜索触发器 + 密度切换按钮（舒适/紧凑）+ 实时合规预警红黄灯胶囊（点击直接展开 5 类预警抽屉）+ 个人中心菜单。
   - 顶部下方 36px **工作区多标签栏（Workspace Tab Bar）**：自动记录已打开页面，支持一键切换、单关闭、关闭其他、星标收藏常用页。
   - 升级 `CommandPalette.tsx`：移除所有 `Sprint X` 过时文字，显示所属业务域 + 体系表号 + 最近访问置顶 + 高频业务直达动作（如"前往新建采购订单"、"前往效期库存预警"、"前往销售 FEFO 出库"、"前往 46 份打印中心"）。
3. **全新登录页 (`pages/LoginPage.tsx`)**：
   - 移除 `Sprint 1 · 底座与认证权限` 标签，替换为 `V2.0 医疗器械 GSP 全域经营平台`。
   - 左侧品牌区升级为“华畅医疗 GSP 合规能力全景卡片”（双账套物理隔离、15 套审批流、180 天效期+过期硬拦截、46 份真实打印、692 表全覆盖）。
   - 右侧保留下拉/手动切换与双账套切换，快捷填充区清晰按**业务角色**展示华畅真实组织成员（管理员、企业负责人李喆洋 `0011`、质量负责人黄铖荣 `0012`、采购员陈佩芝 `0016`、储运员胡佳纬 `0015`、人事行政陈淑娟 `0019`），帮助用户 1 秒切换角色体验完整跨岗位审批流！
4. **角色智能工作台 (`pages/DashboardPage.tsx`)**：
   - **彻底清除**写死的 `0` 预警占位条与开发期 Sprint 路线图。
   - 并行拉取 `/api/dashboard/summary`、`/api/alerts/summary`、`/api/reports/manager-overview`（均静默容错）。
   - **模块 A — 岗位定制欢迎栏**：根据当前登录人岗位（企业负责人/质量/采购/仓储/销售/财务/管理员）自动推荐 4 个最高频的一键业务入口。
   - **模块 B — 实时合规与经营 KPI 矩阵（6 张核心卡，全部真实数据+可点击钻取）**：待我审批单据、已过期批次（红警）、近效期 ≤180 天批次（黄警）、证照到期/过期预警、当前在库货值（元）与件数、累计销售与毛利概览。
   - **模块 C — 医疗器械 GSP 端到端全景业务流程图（Interactive Process Map）**：横向可视化展示 `① 首营准入 → ② 采购计划/订单 → ③ 收货查验入库 → ④ 在库养护/效期 → ⑤ 销售 FEFO/复核 → ⑥ 运输签收/售后 → ⑦ 质量退换/召回 → ⑧ 财务总账/报表`，每个节点标注对应体系表号与 1 键直达入口，点击即可跳转学习！
   - **模块 D — 实时风险行动清单（左）+ 核心 GSP 合规策略条与最近审计动态（右）**：直接列出过期批次、近效期批次、温湿度异常、待审批单据并带"立即处置"按钮。
   - 同时清理 `DepartmentsPage.tsx` 和 `SettingsPage.tsx` 中残留的 3 处 `Sprint X` 开发期措辞。

### Wave 2：8 大核心业务中枢接入统一布局与可视化业务流程条 (`FlowStepper`)
在不改动任何字段、接口与状态机的前提下，全面升级以下 8 个最高频业务页面的信息结构与视觉呈现：
1. `pages/Purchase/PurchasePage.tsx`：接入 `PageHeader` + 端到端采购流程条（`采购订单 → 采购收货 → 进货查验入库 → 拒收/退货/退补 → 直调 → GSP 购进台账`，实时显示各环节单据数，点击步骤条即切换受控 Tab）+ 顶部关键采购 KPI 汇总条。
2. `pages/Sales/SalesPage.tsx`：接入 `PageHeader` + 端到端销售交付流程条（`销售订单 → FEFO 出库(过期硬拦截) → 出库复核 → 随货同行单打印 → GSP 销售台账`，实时显示各环节数量与一键切换）+ KPI 条。
3. `pages/Warehouse/InventoryExpiryPage.tsx`：接入 `PageHeader` + 顶部 4 色效期健康 KPI 卡（总批次数 / 正常批次 / 🟡 近效期 ≤180天 / 🔴 已过期锁定，点击卡片即一键联动过滤库存列表！）+ 流程化仓储导航条（批次库存 → 效期预警 → 盘点 → 调拨 → 出入库台账）。
4. `pages/Warehouse/WarehousePickingPage.tsx`：接入 `PageHeader` + 出库履约流水线步骤条（`货位分配 → 优先拣货 → 复核异常 → 装箱 → 送货签到 → 出货结算`）。
5. `pages/Quality/QualityPage.tsx`：接入 `PageHeader` + 质量事件闭环流程条（`销后退货/消毒 → 不合格品控制 → 销毁处理 → 不良事件/召回/风险会商`）。
6. `pages/GspSystem/GspSystemPage.tsx`：接入 `PageHeader` + GSP 体系保障 KPI 与清晰的 5 大合规维度分组视图。
7. `pages/Finance/AccountingPage.tsx`：接入 `PageHeader` + 财务核算月结闭环流程条（`会计科目 → 记账凭证录入/过账 → 期末损益结转 → 试算平衡/总账明细账 → 三大财务报表`）。
8. `pages/FirstBusiness/FirstBusinessPage.tsx`：接入 `PageHeader` + 首营准入流程引导条（`提交首营四表 → 质管部审核 → 质量负责人审批 → 自动转入合格名录`）。

### Wave 3：重字段单据抽屉化（Progressive Disclosure）+ 全站 Ant Design v5 零警告治理
1. **核心重字段表单升级为全高 `DocumentDrawer` + 清晰分组卡片 + 吸底实时合计栏**：
   - `PurchasePage.tsx`：采购订单编辑器、采购收货单、进货查验入库单升级为宽屏 `DocumentDrawer`（顶部核心信息区 + 明细表格区 + 可折叠"商务/税务/物流/合规扩展字段"区 + 吸底实时汇总栏，100% 保留原有 40+ 字段与全部提交校验逻辑）。
   - `SalesPage.tsx`：销售订单编辑器、FEFO 销售出库单升级为宽屏 `DocumentDrawer`（同样吸底实时汇总+毛利预览+过期硬拦截醒目警示，100% 保留全部字段）。
   - `ProductsPage.tsx`：器械品种档案新建/编辑升级为宽屏 `DocumentDrawer`，按"基础标识与分类 / 注册证与生产合规 / 储运冷链与效期 / 价格税务与辅助" 4 个清晰分组呈现，告别密密麻麻的长弹窗。
2. **全站 Ant Design v5 控制台零警告清理**：
   - 全局将全部 158 处 `destroyOnClose` 升级为 `destroyOnHidden`。
   - 修复 `App.tsx:179` 与 `components/DocFlowDrawer.tsx:93` 的非嵌套 `<Spin tip=...>`（改为包裹内容或分离文字展示）。
   - 确认所有页面 0 TypeScript 错误、0 Vite 构建警告异常、0 控制台运行期警告。

---

## 五、严格验收标准（QA Gate）
1. **零逻辑回归**：`cargo test -- --test-threads=1` 全部 21/21 用例保持 100% PASS；正式账套 (`huachang_erp_prod`) 0 条测试污染数据。
2. **前端零错误构建**：`npm.cmd run build` 0 TypeScript 编译错误、0 Vite 打包失败。
3. **浏览器实测全通过**：
   - 登录页（双账套切换 + 华畅角色快捷填充 + 无 Sprint 字样）；
   - 新版双轨导航（7 大业务域切换 + 子菜单收起 + 顶部多标签页切换/关闭 + 密度切换 + `Ctrl+K` 面板）；
   - 角色智能工作台（真实 KPI 数字 + 可点击 GSP 全景流程图 + 实时风险清单，无任何 0 占位符）；
   - Wave 2 全部 8 大核心业务页流程条渲染正常、点击流畅；
   - Wave 3 重字段 `DocumentDrawer` 打开/分区展示/吸底合计正常；
   - 全流程 **0 未捕获 JS 错误、0 Ant Design 废弃属性控制台警告、0 HTTP ≥ 400 请求**。
