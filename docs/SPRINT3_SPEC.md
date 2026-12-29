# Sprint 3 开发任务书（采购入库全闭环 + 批次/UDI 库存账本 + 温湿度养护 + 180 天效期预警中心）

> 架构师验收结论：**Sprint 2 正式通过**（`cargo test` 7/7 绿、`npm.cmd run build` 零报错、Redis 严格会话校验与事务审计已落实、双库隔离核验通过）。
> 顺手修复 2 个审查发现的小问题：
> 1. `backend/src/routes/attachments.rs`：`delete_attachment` 权限补齐 `first_business:customer:manage`、`first_business:carrier:manage`；`download_attachment` 的 `Content-Disposition` 兼容中文文件名（`filename*=UTF-8''...` 编码，并过滤 `\r`/`\n`）。

---

## 一、Sprint 3 业务范围（严禁偷工减料）

新建数据库迁移 `migrations/0003_purchase_inventory_expiry.sql`（自动在 `prod` / `demo` 双库执行）：

### 1. 采购与进货验收全闭环（`purchase:*`，对齐 `QMJY-05` / `QR-007/036/046`）
- **核心表**：
  - `purchase_orders` + `purchase_order_items`（`PO` 采购订单，QR-036，接入 Sprint 2 `PURCHASE_ORDER` 审批流，空流程自动免审直通！）
    - 提交前实时调用 **证照校验引擎**（校验供方 + 各明细商品注册证 + 对应厂家生产许可）：**有 `BLOCKER`（过期证照）禁止提交并返回结构化明细 422**；有 `WARNING`（临期）返回警告列表但允许放行。
  - `purchase_receipts` + `purchase_receipt_items`（`SH` 采购收货单，支持从已批准 PO 一键下推！记录随货同行单号、运输方式、冷链启运/到货温度、拒收数量与拒收原因）。
  - `incoming_inspections` + `incoming_inspection_items`（`YS` 进货查验/验收单，QR-007，支持从收货单一键下推！每行录入：**批号/序列号、生产日期、有效期至、灭菌批号/效期、UDI 码、到货数量、合格数量、不合格数量、外观/标签/说明书/合格证检查结果、验收结论 `QUALIFIED`/`PARTIAL`/`REJECTED`**）。
    - **效期检查规则**：距离有效期 `<= expiry_near_days`（180 天）标记 `is_near_expiry=true` 弹窗提醒；已过期严禁合格入库，强制提示转拒收/不合格品！
    - **确认验收过账（事务级原子操作）**：
      - 合格数量 → 写入 `001 合格仓`（`QUALIFIED` 合格品区）`inventory_batches` 并记 `inventory_ledger`（`IN_PURCHASE`）；
      - 不合格数量（若有）→ 写入 `002 不合格仓`（`UNQUALIFIED` 不合格品区）`inventory_batches`（`is_locked = true`）并自动记 `inventory_ledger`（`IN_UNQUALIFIED`）；
      - 同步生成 **GSP 采购记录、进货查验记录、入库记录** 视图/查询接口（满足飞检追溯）。
  - `purchase_returns` + `purchase_return_items`（`CT` 采购退货单，关联原采购入库/批次，打印 `QR-046` 退货返回厂家签收单，严格校验 **退货数量 <= 当前该批次可用库存 & <= 原入库剩余可退数量**，事务级扣减库存并记 `OUT_PURCHASE_RETURN`）。

### 2. 批次 / 序列号 / UDI 实时库存账本（`warehouse:*`，对齐 `QMJY-07`）
- **核心表**：
  - `inventory_batches`（唯一键：`warehouse_id + zone_id + product_id + batch_no + serial_no`）：
    - `qty_on_hand`（在库数量）、`qty_reserved`（未过账预占数量）、`qty_available`（计算字段/视图 = `qty_on_hand - qty_reserved`，CHECK `qty_on_hand >= 0`）
    - `unit_cost`（`NUMERIC(14,4)`）、`production_date`、`expiry_date`、`sterilization_batch`、`udi_code`、`supplier_id`
    - `status`（`NORMAL` / `LOCKED` / `EXPIRED` / `UNQUALIFIED`）
    - `lock_reason`、`locked_by`、`locked_at`
  - `inventory_ledger`（不可篡改库存流水账本：每一笔入/出/调/盘都写入 `change_qty`、`after_qty`、`biz_type`、`biz_doc_no`、`batch_id`、`operator_id`、`created_at`）。
- **期初库存 `opening_stock`**：支持单条录入或 CSV 批量导入期初批次库存（过账后写 `inventory_batches` + `inventory_ledger(IN_OPENING)`，支持 `prod` / `demo` 独立操作）。
- **库存调拨 `stock_transfers` + items**：支持合格仓 ↔ 不合格仓 / 库区间调拨（接入 `TRANSFER` 审批流；调入不合格区自动 `UNQUALIFIED` + `is_locked`）。
- **其他出入库 `misc_stock_docs` + items**：支持报溢/赠品入库（`OTHER_IN`）与领用/损耗出库（`OTHER_OUT`）。
- **库存盘点 `stocktakes` + items**：一键创建盘点任务并冻结快照账面数量 → 录入实盘数量 → 自动计算盘盈/盘亏/漏盘 → 审批确认后自动生成盘盈/盘亏流水调整库存。
- **批次停用/锁定与解锁**：支持对近效期或质量疑问批次手动锁定（禁止出库），解锁留痕审计。

### 3. 库房温湿度记录 & 在库检查养护（`warehouse:*`，对齐 `QMJY-07` / `QR-013/014`）
- **温湿度记录 `temp_humidity_logs`**（QR-013）：记录仓库/区域、记录日期、时段（上午/下午/手动/自动）、温度℃、湿度%；保存时自动比对 `system_settings`（`temp_min_c=10`, `temp_max_c=30`, `humidity_min_pct=20`, `humidity_max_pct=80`），越界自动标红 `is_abnormal = true` 并要求填纠偏措施（`action_taken`），且计入预警中心！
- **在库检查/养护记录 `stock_inspections`**（QR-014）：支持一键拉取当前在库批次（区分一般养护与重点养护），记录外观/包装/标签/效期/卫生结论；发现异常可一键标记锁定该批次。

### 4. 统一 180 天效期策略引擎 + FEFO 排序 + Redis 实时预警（核心亮点！）
- **纯领域模块 `backend/src/domain/expiry.rs`**：
  - `classify_batch_expiry(today, expiry_date, near_days)` → `EXPIRED`（已过期，红灯阻断）/ `NEAR_EXPIRY`（`<= near_days` 默认 180 天，黄灯催销）/ `NORMAL`（绿灯）
  - `sort_batches_fefo(...)`：**先到期先出（FEFO）** 自动排序，自动过滤已过期/锁定/零库存批次，为 Sprint 4 销售出库直接供数！
  - `validate_outbound_batch(...)`：给定批次与单据日期，若过期且 `expiry_block_outbound=true`，返回明确中文阻断错误。
- **升级 `GET /api/alerts/summary`（接入 Redis 缓存 `alerts:{account_set}` + 变更即失效）**：
  - 统一返回 5 类实时预警：`license_blockers`、`license_warnings`、`expired_batches`（已过期在库批次）、`near_expiry_batches`（180 天内近效期在库批次）、`abnormal_temp_logs`（近 7 天未闭环温湿度异常）、`pending_approvals`（待我审批单据数）。
  - 提供 **近效期/超效期专项查询接口**（`GET /api/warehouse/expiry-report`）与 **自动扫描锁定过期批次接口**（`POST /api/warehouse/expiry/lock-expired`）。
- **前端登录即弹窗预警（核心演示体验！）**：
  - 在 **`非正式演示账套 (demo)`**（以及有预警时的任意账套）登录后，自动弹窗展示 **预警汇总卡片**（过期批次数红灯、近效期 180 天批次数黄灯、证照到期数、温湿度异常数、待我审批数），点“立即处理”直达对应页面，点“今日不再弹出”可暂存。
- **Redis 原子单据流水号 helper**：抽取公共 `next_doc_no(redis, account_set, prefix)`，用于 `PO`/`SH`/`YS`/`CT`/`DB`/`PD`/`QT` 全部单据号，并发绝不撞号。

### 5. `demo` 演示账套预置库存与数据（专供老师演示，严禁污染 `prod`！）
在 `src/seed_sprint3.rs` 中，**仅向 `huachang_erp_demo`** 幂等预置：
- **8 批清晰演示库存**（全部关联真实 `demo` 器械与 `001 合格仓` 合格品区，完整批次成本/生产日期/有效期/UDI）：
  - **已过期 3 批**（红灯）：`DEMO-GQ-01`（过期 71 天）、`DEMO-GQ-02`（过期 25 天）、`DEMO-GQ-03`（过期 10 天）
  - **近效期 3 批**（黄灯，180 天预警期内）：`DEMO-JXQ-01`（剩 21 天）、`DEMO-JXQ-02`（剩 65 天）、`DEMO-JXQ-03`（剩 141 天）
  - **正常效期 2 批**（绿灯）：`DEMO-ZC-01`（2028-12-31）、`DEMO-ZC-02`（2029-06-30）
- 温湿度记录 4 条（3 条正常 + **1 条超温异常 33.5℃** 演示红灯报警！）
- 示例采购订单 1 张（待审批或已批准可一键下推收货演示）。

### 6. 前端页面（全部真实 CRUD 与联动）
- `采购管理`：采购订单（含一键下推收货 + 证照校验阻断弹窗）、采购收货（含一键下推验收）、进货查验验收（QR-007）、采购退货（QR-046）、GSP 采验入台账查询（可导出 CSV）
- `仓储与效期`：实时批次库存账本（红黄绿效期灯 + FEFO 排序预览 + 手动锁定/解锁）、期初库存（含 CSV 导入）、库存调拨、其他出入库、盘点管理、近效期/超效期专项工作台（一键锁定过期批）、温湿度记录（QR-013，越界红灯）、在库检查养护（QR-014）
- 登录后自动弹出 **预警提醒弹窗**，右上角铃铛抽屉展示全部 5 类实时预警。

---

## 二、自测与验收回报门槛
1. `cargo check --all-targets` 零错误零警告。
2. `cargo test` 全量通过（原 7 项 + Sprint 3 新增：180 天效期分类与 FEFO 排序纯函数测试、过期证照禁提交采购订单 422 测试、**采购订单→收货→查验验收（含合格/不合格分仓）→入库→库存流水全链路测试**、采购退货防超退测试、温湿度越界自动报警测试、盘点快照→差异调整测试、**`demo` 账套预警汇总含过期/近效期/温湿度异常而 `prod` 干净测试**）。
3. `npm.cmd run build` 零报错。
4. 实启动后端跑真实 API 验证并回报完整输出，等待架构师审查验收。
