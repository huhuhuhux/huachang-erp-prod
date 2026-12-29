# 华畅医疗器械经营 GSP/ERP 自研系统 — 深度学习与业务设计导读

> 这份文档面向**想通过一个真实医疗器械 GSP/ERP 全栈项目（183 张真实数据表、40+ 懒加载路由页面、46 份真实动态 `QR-*` 打印模板、16 项自动化集成测试），深入学习 Rust + React 19 + PostgreSQL 17 + Redis 8 + 复式记账 + 递归 BOM 的工程同学**。所有结论均直接引用本仓库真实文件路径。

---

## 一、系统全景分层架构

```text
浏览器 (React 19 + Ant Design 5 + TanStack Query + Zustand + Vite 6)
        │  HTTP JSON + Bearer JWT + X-Account-Set: prod|demo
        ▼
后端 API (Rust + Axum 0.8 + Tokio)
  ├── routes/       HTTP 路由、参数提取、权限守卫 (AuthUser.require_perm)
  ├── middleware/   JWT+Redis 强会话鉴权、跨账套防串库、事务级审计日志
  ├── services/     跨表事务编排（统一审批引擎回调、库存行锁过账）
  ├── domain/       纯领域规则与算法（效期判定、FEFO 排序、证照校验、RBAC）
  └── migrations/   PostgreSQL 17 演进式 Schema（0001 ~ 0010，共 183 张表）
        ├──▶ PostgreSQL 17.12  双物理数据库 (huachang_erp_prod / huachang_erp_demo)
        └──▶ Redis 8.12.2      会话、黑名单、权限缓存、原子单号、60s 预警快照
```

为什么这样分层？
- **`domain/` 无 IO**：效期分类、FEFO 排序、过期拦截、证照评估都是纯函数，毫秒级可测，规则单一真相源。
- **`services/` 管事务**：如库存入出库 (`stock_in_tx`/`stock_out_tx`) 与审批流回调 (`submit_workflow_tx`) 统一接收 `&mut Transaction<'_, Postgres>`，保证“业务单据 + 库存流水 + 财务分录 + 审计日志”原子成功或回滚。
- **`routes/` 薄接口**：按业务域拆分为 `purchase`/`purchase_ext`、`udi`、`warehouse`/`warehouse_picking`/`warehouse_ext`、`borrowing`、`sales`/`sales_ext`、`carrier_ext`、`quality`/`quality_ext`、`gsp_system`、`aux_controls`、`print`、`finance`、`accounting`、`reports_ext`、`production`、`traceability`。

---

## 二、核心工程基石（Sprint 1–6）

### 2.1 Axum 0.8 提取器与双账套防串库
- 路由注册中心：[backend/src/routes/mod.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/routes/mod.rs)（Axum 0.8 使用 `/{id}` 路径参数语法）。
- 强会话提取器：[backend/src/middleware/auth.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/middleware/auth.rs)：验签 JWT → 校验 `X-Account-Set` 与 JWT `account_set` 一致（防跨账套越权 `403`）→ 查 Redis 黑名单与在线会话 → 回源检查 `users.is_active` → 读取 Redis 白名单权限缓存。

### 2.2 行锁并发防超卖与过期硬拦截
- 库存原子入出库：[backend/src/services/inventory.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/services/inventory.rs) 使用 `SELECT ... FOR UPDATE` 悲观行锁防并发超卖，同时写入不可篡改的 `inventory_ledger`。
- 效期领域规则：[backend/src/domain/expiry.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/domain/expiry.rs) 统一判定红（过期）/黄（180 天近效期）/绿（正常），对销售、借出、使用出库、POS 收银、生产领料全部执行 **HTTP 422 事务级过期硬拦截**。

### 2.3 Vite 6 Windows 路径归一化与懒加载分包
- [frontend/vite.config.ts](file:///D:/file/hujiawei/huachang-erp/frontend/vite.config.ts)：在 `manualChunks` 中将 Windows 反斜杠 `.replace(/\\/g, '/')` 归一化，稳定拆出 `vendor-react`、`vendor-query`、`vendor-antd` 三个无循环依赖的基础块；[frontend/src/App.tsx](file:///D:/file/hujiawei/huachang-erp/frontend/src/App.tsx) 对全部 40+ 个非首屏页面采用 `React.lazy` + `<Suspense>` 按需加载。

---

## 三、深度技术专题详解（Phase 7–11）

### 3.1 46 份真实数据动态打印与批量连续分页（Phase 7）
- 后端：[backend/src/routes/print.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/routes/print.rs)
- 前端：[frontend/src/components/PrintPreviewModal.tsx](file:///D:/file/hujiawei/huachang-erp/frontend/src/components/PrintPreviewModal.tsx)、[frontend/src/pages/Print/PrintTemplatesPage.tsx](file:///D:/file/hujiawei/huachang-erp/frontend/src/pages/Print/PrintTemplatesPage.tsx)
- **技术要点**：
  1. 彻底告别静态假行与重启改模板，46 份 `QR-001~046` 全部绑定真实业务表查询（`/api/print/templates/{code}/docs` 获取可选单据，`/api/print/render/{code}?doc_id=...` 实时渲染）。
  2. 支持 `POST /api/print/batch-render` 一次渲染多张单据，使用 CSS `@media print { page-break-after: always; }` 实现连续分页套打。
  3. 所有动态字段拼接 HTML 前强制经过 `escapeHtml()` 转义，彻底杜绝备注/名称中的 XSS 注入。

### 3.2 审批回调状态机与辅助管控（Phase 7–8）
- 核心文件：[backend/src/services/workflow.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/services/workflow.rs)
- 目前统一编排 **18 类业务单据**审批（首营四表、采购/销售订单、调拨单/调拨申请 `TRANSFER_APPLY`、销退申请、疑问放行 `QUALITY_HOLD`、报废销毁 `DISPOSAL`、体系文件/单据/权限变更、采购计划/合同/采退申请、销售合同 `SALES_CONTRACT`）。
- 亮点：审批通过回调与流程状态更新在同一数据库事务内执行；`PERM_CHANGE_REQUEST` 通过后直接更新 `user_roles` 并主动失效 Redis 权限缓存；无审批节点时自动免审直通，杜绝流程卡死。

### 3.3 GS1 / UDI 条码解析器与核销闭环（Phase 8）
- 后端：[backend/src/routes/udi.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/routes/udi.rs)
- 前端：[frontend/src/pages/Warehouse/UdiBarcodePage.tsx](file:///D:/file/hujiawei/huachang-erp/frontend/src/pages/Warehouse/UdiBarcodePage.tsx)
- 按 GS1 AI（应用标识符）解析 `(01)` DI、`(11)` 生产日期、`(17)` 有效期、`(10)` 批号、`(21)` 序列号，支持大/中/小三级包装关联与扫码核销台账导出 CSV；同时默认扫码示例仅在 `demo` 账套预填，保证 `prod` 界面清爽干净。

### 3.4 货位拣货、复核异常状态机与自动应收结算（Phase 9）
- 后端：[backend/src/routes/warehouse_picking.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/routes/warehouse_picking.rs)
- 状态机：`PENDING` →（优先置顶 `priority + 10`）→ `PICKED`（拣货完成）→ 复核：
  - 若 `reviewed_qty == plan_qty` → `REVIEWED` → 可下推出货装箱 `CHZX` → `PACKED`；
  - 若 `reviewed_qty != plan_qty` → 自动生成**复核异常单 `FHYC`** 并置为 `EXCEPTION`，闭环处理后自动恢复 `REVIEWED`。
- 业财一体：出货结算 `CHJS` 过账时，在**同一事务**内按客户自动生成 `finance_payments`（`RECEIVABLE`/`SETTLE`）核销记录并更新送货单状态为 `SETTLED`。

### 3.5 借货防超还事务与过期硬拦截（Phase 9）
- 后端：[backend/src/routes/borrowing.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/routes/borrowing.rs)
- 覆盖 4 单（客户借出 `KHJC`、借出归还 `KHGH`、公司借入 `GSJR`、借入归还 `GSGH`）+ 4 张实时报表（含逾期天数计算与 CSV 导出）。
- 关键事务防线：客户借出调用 `validate_outbound_batch` 严防过期批借出（`422`）；归还时加 `FOR UPDATE` 行锁校验 `qty <= (total_qty - returned_qty)`，超量归还直接 `422` 回滚，并自动将原单状态刷新为 `PARTIAL_RETURNED` 或 `CLOSED`。

### 3.6 POS 零售收银、冷链在途监测与期末结转核算（Phase 10）
- **POS 收银与日结**：[backend/src/routes/sales_ext.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/routes/sales_ext.rs) 实现 FEFO/指定批扣库、过期批 `422` 拦截、会员等级折扣、现金券门槛核销、积分自动累计，并支持按日按支付方式汇总锁账（`XSRJ`）。
- **客户价格记忆联动**：`sales.rs` 开单自动刷新 `customer_price_memories`，`SalesPage.tsx` 选客户+器械时自动查询带出历史参考价；销售退补单 `XSBT` 实时并入 `finance.rs` 应收账本。
- **冷链在途温湿度告警**：[backend/src/routes/carrier_ext.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/routes/carrier_ext.rs) 自动按温区（默认 `2~8℃`）标记 `is_alarm` 并写入审计。
- **一致性核算与期末结转**：[backend/src/routes/reports_ext.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/routes/reports_ext.rs) 提供 `HeAllKu`（SQL 对比 `inventory_batches.qty_on_hand` 与 `SUM(inventory_ledger.change_qty)` 零差异核验）与 `JieTerm2`/`JieTermF2`（生成期末快照 JSON、关账并自动开启下一期间，支持反结转重开）。

### 3.7 复式记账借贷平衡与三大财务报表动态核算（Phase 11）
- 后端：[backend/src/routes/accounting.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/routes/accounting.rs)
- 前端：[frontend/src/pages/Finance/AccountingPage.tsx](file:///D:/file/hujiawei/huachang-erp/frontend/src/pages/Finance/AccountingPage.tsx)、[frontend/src/pages/Finance/CashierAssetsPayrollPage.tsx](file:///D:/file/hujiawei/huachang-erp/frontend/src/pages/Finance/CashierAssetsPayrollPage.tsx)
- **核心设计**：
  1. 预置 **52 个中国企业会计准则标准科目**（`fin_accounts`）与 3 种币种（`CNY`/`USD`/`EUR`）。
  2. `validate_voucher_balance` 在服务端强制校验 `SUM(debit) == SUM(credit) && SUM(debit) > 0`，借贷不平直接返回 **HTTP 422**；状态严格遵循 `DRAFT` → `REVIEWED`（支持反审核回退 `DRAFT`）→ `POSTED`。
  3. 试算平衡表、总分类账、明细分类账、**资产负债表**（将未结转损益实时折入所有者权益，保证任意时刻 `资产总计 == 负债合计 + 所有者权益合计`）、**利润表**、**现金流量表**全部基于「期初余额 + `POSTED` 凭证」动态聚合，全部支持 `?format=csv` 导出。
  4. **业财一体化转换**：业务单据转凭证（`convert-business`）、一键结转损益至 `4103` 本年利润（`close-profit-loss`）、出纳日记账连算转凭证、固定资产直线法月度计提折旧转凭证、工资表按在职员工生成并一键转计提凭证。

### 3.8 PostgreSQL `WITH RECURSIVE` 多级递归 BOM 展开与防环保护（Phase 11）
- 后端：[backend/src/routes/production.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/routes/production.rs)
- 前端：[frontend/src/pages/Production/ProductionPage.tsx](file:///D:/file/hujiawei/huachang-erp/frontend/src/pages/Production/ProductionPage.tsx)
- 核心 SQL 使用 PostgreSQL `WITH RECURSIVE bom_tree AS (...)` 按层级展开多级半成品/原料用量（自动乘以 `1 + scrap_rate` 损耗率），并利用路径数组 **`ARRAY[h.product_id, i.component_product_id] AS path`** + **`WHERE t.level_no < 10 AND NOT (sub_i.component_product_id = ANY(t.path))`** 实现数据库原生防死循环保护。
- 在展开树基础上，`mrp_analyze` 聚合所有底层叶子原料需求量，对比当前合格未过期库存精确算出缺料量，衔接生产制令 `SCZL` → 物料分解 `WLFJ` → 生产领料 `SCLL`（原子扣料+过期拦截）→ 验收完工入库 `SCRK`/`SCYS` 与外协 `GWCK`/`GWRK`/`GWTH`。

---

## 四、Redis 8 五大核心用法

封装于 [backend/src/redis_client.rs](file:///D:/file/hujiawei/huachang-erp/backend/src/redis_client.rs)：
- `session:{jti}`：在线会话强校验（支持服务端踢下线）；
- `blacklist:{jti}`：登出黑名单（旧 JWT 立即 `401`）；
- `perm:{account_set}:{user_id}`：RBAC 白名单权限缓存（变更秒级失效）；
- `seq:{account_set}:{prefix}:{YYYYMMDD}`：原子递增并发无重号单据流水号；
- `alerts:{account_set}`：60 秒预警快照缓存（降低工作台轮询 DB 压力）。

---

## 五、推荐学习路径与自动化验证

1. 运行 [scripts/verify_all.ps1](file:///D:/file/hujiawei/huachang-erp/scripts/verify_all.ps1) 体验 `cargo check` + **16 项集成测试**（`sprint1~5` + `phase7~11`）+ Vite 构建全绿验收。
2. 对照 `backend/tests/phase9_tests.rs`、`phase10_tests.rs`、`phase11_tests.rs` 精读真实端到端业务断言。
3. 使用 `demo` 账套按 [DEMO_GUIDE.md](file:///D:/file/hujiawei/huachang-erp/docs/DEMO_GUIDE.md) 走通全流程实机演示。
