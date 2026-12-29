# Sprint 4 开发任务书（销售出库全闭环 + 过期硬拦截弹窗 + FEFO + 出库复核 + 随货同行单 + 运输售后）

> 架构师验收结论：**Sprint 3 正式通过**（`cargo test` **9/9 全绿**、`npm.cmd run build` 零报错、`domain/expiry.rs` 与 `services/inventory.rs` 行锁/流水设计干净、`prod`/`demo` 双库隔离核验通过）。

---

## 零、Sprint 3 审查联动核对
- 请确认 `services/workflow.rs` 的 `on_workflow_approved_tx` / `on_workflow_status_sync_tx` 已完整覆盖并回写：`PURCHASE_ORDER`、`TRANSFER`（调拨审批通过自动过账）、以及本 Sprint 新增的 `SALES_ORDER`！

---

## 一、Sprint 4 业务范围（严禁偷工减料）

新建数据库迁移 `migrations/0004_sales_shipping_aftersales.sql`（自动在 `prod` / `demo` 双库执行）：

### 1. 销售订单 / 医用耗材订货单（`sales:*`，对齐 `QMJY-08` / `QR-015`）
- `sales_orders` + `sales_order_items`：
  - 单号 Redis `INCR`：`XS202612250001`
  - 提交前实时校验 **客户资质（`license::check_single_entity_license`）+ 产品注册证 + 生产厂家生产许可**；有 `BLOCKER` 过期证照直接 `HTTP 422` 阻断并返回结构化明细。
  - 若客户类型为 `RESEARCH`/`OTHER`，强制校验 `usage_requirement`（使用需求说明）非空。
  - 接入 `SALES_ORDER` 审批流（无节点自动免审直通）。
  - 实时展示各商品当前 **FEFO 可售库存汇总**（自动排除过期、锁定、不合格区库存）。

### 2. 销售出库单（`sales:*`，对齐 `QMJY-08` / `QR-009`）—— 核心演示亮点！
- `sales_outbounds` + `sales_outbound_items`：
  - 单号 Redis `INCR`：`CK202612250001`
  - 支持从已批准销售订单一键下推，或直接手工新建。
  - **支持 FEFO 一键自动选批**：调用 `domain/expiry::sort_batches_fefo` 自动分配最先到期的合格可售批号。
  - **过效期硬拦截（双重防线 — 核心需求 5！）**：
    - 前端选批时：已过期批次用醒目 **红底标签 +「已过期 X 天 · 禁止出库」** 标识；用户强行选中或提交时立即弹出红色阻断弹窗！
    - 后端保存/过账时（同一 DB 事务内）：`FOR UPDATE` 锁定 `inventory_batches` 行 → 强制调用 `validate_outbound_batch(...)`：
      - 若批次已过期且 `expiry_block_outbound=true`：**直接 `HTTP 422`**，`details.reason = "EXPIRED_BATCH_BLOCKED"`，附中文原因、批号、有效期、超期天数；
      - 若批次状态为 `LOCKED`/`UNQUALIFIED`/`EXPIRED`：**直接 `HTTP 422` 拒单**；
      - 若批次在 `expiry_near_days`（180 天）内：**返回 `warnings: [...]` 温和提醒数组**，前端弹窗显示「近效期提醒：请优先发运并告知客户」，允许确认继续出库！
  - **并发防超卖**：`stock_out_tx` 行锁 `FOR UPDATE` + `CHECK (qty_on_hand >= 0)` + 不可篡改 `inventory_ledger(OUT_SALES)`；必须编写 **真实 tokio 并发抢购测试**（如 10 个并发请求抢最后 5 件库存，严格只允许恰好 5 件成功、其余返回 422 库存不足、最终库存恰好为 `0`！）。
  - 支持 **销售出库记录 GSP 台账** 查询与 CSV 导出。
  - 过账后自动失效 Redis 预警缓存 `alerts:{account_set}`。

### 3. 出库复核（QR-012）与随货同行单（QR-006）
- `outbound_reviews` + `outbound_review_items`（`FH` 出库复核单）：
  - **GSP 双人复核原则**：复核员必须是 `is_reviewer = true` 的员工；可提示/校验复核员与制单人尽量分离（允许管理员/演示账号在提示下操作）。
  - 逐行核对：器械名称/规格型号/注册证号/生产厂家/批号/有效期/UDI/数量/包装完整性/标签清晰度/是否超期。
  - 复核通过（`PASS`）→ 自动生成 **随货同行单 `delivery_notes`（QR-006）**（`TX202612250001`）并关联 `outbound_id`；复核发现异常（`FAIL`）→ 可一键锁批并触发异常记录（供 Sprint 5 不合格品衔接）。
- **直调业务（可选轻量化）**：`sales_outbounds.is_direct_ship` 标记支持记录直调供应商与直调查询。

### 4. 运输承运单、冷链跟踪与客户签收（对齐 `QMJY-19`）
- `shipments`（关联 `delivery_note_id`、`carrier_id`、运单号、运输方式 `NORMAL`/`COLD_CHAIN`/`SF`、启运时间、启运温度、到达时间、到达温度、冷链超温标记、签收人、签收时间、状态 `IN_TRANSIT`/`SIGNED`/`ABNORMAL`）。
- 关联 Sprint 2 `carriers` 证照校验，冷链产品自动提示录入启运/到货温度。

### 5. 售后服务档案（QR-018）与客户投诉记录（QR-016）
- `after_sales_records`（`SHFW` 售后服务档案）：关联客户、器械/批号/原出库单、服务类型（安装/培训/维修/回访/咨询）、描述、处理措施、结果、回访日期、状态。
- `customer_complaints`（`TS` 客户投诉记录表）：关联客户、器械/批号、投诉内容、严重程度（`LOW`/`MEDIUM`/`HIGH`/`CRITICAL`）、调查结论、整改措施、闭环状态；高风险投诉可标记需质量部介入。

### 6. 动态打印模板初版（直接解决需求 3：零重启华畅标准单据！）
- **前端内置 HTML/CSS `@media print` 实时打印预览组件**（本 Sprint 先落地 3 张高频单据，Sprint 5 补齐全部 12+ 张）：
  - **随货同行单（QR-006）**
  - **出库复核单（QR-012）**
  - **销售出库记录（QR-009）**
  - 公司抬头、表格编号、版本全部从 `system_settings` 动态读取，零硬编码、零重启，支持浏览器一键打印/另存 PDF！

### 7. `demo` 演示账套种子数据（严禁污染 `prod`）
在 `src/seed_sprint4.rs`（仅 `huachang_erp_demo`）预置：
- 1 张已批准销售订单（关联 `测试医院`）
- 1 张已过账销售出库单（使用正常批 `DEMO-ZC-01` 的少量数量，或独立演示批保证仍有足够 `DEMO-ZC-01`/`DEMO-JXQ-*`/`DEMO-GQ-*` 供现场演示！）→ 配套 1 张已完成出库复核单（QR-012）+ 1 张随货同行单（QR-006）+ 1 条运输记录（可直接点打印预览看华畅标准表格效果！）
- 1 条售后回访记录（QR-018）+ 1 条客户投诉示例（QR-016）。

### 8. 前端页面（100% 真连后端、极佳交互体验）
- `销售管理`：销售订单（QR-015，一键下推出库）、销售出库（QR-009，**FEFO 自动选批 + 过期红底禁出弹窗 + 近效期黄底温和提醒**）、出库复核（QR-012，扫码/勾选双人复核一键生成随货同行单）、随货同行单（QR-006，一键打印预览）、销售 GSP 台账导出。
- `承运与售后`：运输承运与签收（冷链温度）、售后服务档案（QR-018）、客户投诉记录（QR-016）。
- **`PrintPreviewModal.tsx`**：通用 `@media print` A4/二分之一 A4 华畅标准打印预览弹窗（动态注入公司抬头与 QR 编号）。

---

## 二、自测与验收回报门槛
1. `cargo check --all-targets` 零错误零警告。
2. `cargo test` 全量通过（原 9 项 + Sprint 4 新增：**过期批次销售出库硬拦截 422 测试**、**近效期 180 天出库返回温和提醒并放行测试**、**锁定批次禁出库测试**、**tokio 10 并发抢购防超卖测试**、**销售订单→出库→复核→随货同行单→运输签收全闭环测试**、**客户资质过期禁提交销售订单测试**）。
3. `npm.cmd run build` 零报错。
4. 实启动后端跑真实 API 验证（重点演示 `DEMO-GQ-01` 被 422 硬拦截、`DEMO-JXQ-01` 近效期提醒放行、`DEMO-ZC-01` 正常出库并生成复核单+随货同行单）并回报完整输出。
