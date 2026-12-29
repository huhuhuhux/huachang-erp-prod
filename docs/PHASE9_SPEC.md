# Phase 9 详细工程规格书 — 精细仓储物流（货位/拣货/复核异常/装箱送货结算）+ 调拨申请/调价/组装拆散 + 专业点仓漏盘 + 批号停用修改 + 借货管理全栈

> **对标金博 6.6 模块清单**：
> - 货位信息 (`YYYYY`)、仓库区域信息 (`HPQYXX`)、货位库存报表 (`RptBrowse:20`)
> - 拣货单 (`JHCK`)、拣货复核 (`JHFuHe`)、拣货完成 (`JHFinish`)、优先拣货 (`JHFirstBill`)、拣货参数设置 (`JHsysSet`)、禁止拣货时间设置 (`JHUnallowedTime`)、仓库员工与签到 (`JHWorkerSet`/`JHDayWorkSet`)、物流统计分析 (`RptBrowse:61`)
> - 复核异常单 (`FHYC`)、出货装箱 (`CHZX`)、出货送货 (`CHSH`)、出货结算 (`CHJS`)
> - 调拨申请 (`DBSQ`)、库存调价 (`KCTJ`)、库存组装 (`KCZZ`)、库存拆散 (`KCCS`)
> - 专业盘点全套：盘点准备 (`PDZZ`)、开始/结束盘点 (`BeginPd`/`EndPd`)、点仓单 (`TKPD`)、按商品点仓单 (`TSPD`)、按商品盘点 (`SPPD`)、漏盘统计 (`LpTj`)
> - 近效期批号停用单 (`PHTY`)、器械批号修改单 (`PHXG`)
> - **借货管理完整 4 单 + 4 报表**：客户借出 (`KHJC`)、借出归还 (`KHGH`)、公司借入 (`GSJR`)、借入归还 (`GSGH`) + 4 张实时未还/归还汇总报表

---

## 一、数据库迁移 (`backend/migrations/0008_phase9_warehouse_picking_borrowing.sql`)

### 1.1 货位与精细拣货/装箱/送货/结算
1. **`warehouse_bins`（货位信息 `YYYYY`）**：
   - `id UUID PK`, `warehouse_id UUID FK`, `zone_id UUID FK`, `bin_code VARCHAR(40) NOT NULL`, `bin_name VARCHAR(80) NOT NULL`, `aisle VARCHAR(20)`, `shelf VARCHAR(20)`, `level_no VARCHAR(20)`, `max_capacity NUMERIC(14,2) DEFAULT 9999`, `is_active BOOLEAN DEFAULT TRUE`, `remark TEXT`, `UNIQUE (warehouse_id, bin_code)`
   - 同步为 `inventory_batches` 扩展 `bin_id UUID NULL REFERENCES warehouse_bins(id) ON DELETE SET NULL` 与 `bin_code VARCHAR(40)`，提供货位库存报表 `GET /api/warehouse/bin-inventory`！
2. **`picking_config` & `picking_unallowed_times` & `warehouse_worker_checkins`**：
   - 拣货参数（是否按 FEFO 强制推货位、波次最大单数、是否允许超量复核）、禁止拣货时段（起止时间 + 生效星期 + 原因）、仓库员工与上下班签到记录。
3. **`picking_orders` & `picking_order_items`（拣货单 `JHCK`）**：
   - `id`, `pick_no UNIQUE`, `sales_order_id NULL`, `outbound_id NULL`, `customer_id NULL`, `priority INT DEFAULT 0`（优先拣货 `JHFirstBill` 可置顶！）, `picker_name`, `reviewer_name`, `status` (`PENDING` | `PICKING` | `PICKED` | `REVIEWED` | `EXCEPTION` | `PACKED`), `started_at`, `finished_at`, `reviewed_at`, `remark`
   - 明细：`id`, `pick_id`, `product_id`, `batch_id`, `batch_no`, `bin_code`, `plan_qty`, `picked_qty`, `reviewed_qty`, `diff_qty`, `remark`
   - 关联流转：从销售订单/出库单生成拣货单 → 支持优先置顶 → 拣货完成 (`JHFinish`) → 拣货复核 (`JHFuHe`) → 若有差异自动生成**复核异常单 (`FHYC`)** → 无异常可下推**出货装箱 (`CHZX`)**！
4. **`review_exceptions` & `review_exception_items`（复核异常单 `FHYC`）**：
   - 记录复核差异数量、异常类型（短少/多货/批号不符/包装破损）、处理措施（冲销/补拣/锁批）、状态（`OPEN`/`RESOLVED`）。
5. **`shipping_packings` & `shipping_packing_items`（出货装箱 `CHZX`）**：
   - `pack_no UNIQUE`, `pick_id NULL`, `outbound_id NULL`, `customer_id`, `box_count INT`, `loose_count INT`, `packer_name`, `pack_date`, `status` (`PACKED`/`DISPATCHED`), 明细记录每箱号 (`box_no`)、器械、批号、数量。
6. **`shipping_dispatches` & `shipping_dispatch_items`（出货送货 `CHSH`）**：
   - `dispatch_no UNIQUE`, `route_name`, `vehicle_no`, `driver_name`, `dispatch_date`, `total_boxes INT`, `status` (`DISPATCHED`/`DELIVERED`/`SETTLED`), 明细关联多个装箱单/出库单与客户应收金额。
7. **`shipping_settlements` & `shipping_settlement_items`（出货结算 `CHJS`）**：
   - `settle_no UNIQUE`, `dispatch_id NULL`, `settle_date`, `operator_name`, `total_amount`, `collected_amount`, `status`, 过账时自动生成应收核销收款记录 (`finance_payments`)！

### 1.2 调拨申请、库存调价、组装拆散、专业点仓与批号维护
1. **`transfer_applies` & `transfer_apply_items`（调拨申请 `DBSQ`）**：
   - 走 `TRANSFER_APPLY` 审批流，审批通过后可一键执行真实调拨（扣源仓/区/货位，入目标仓/区/货位）。
2. **`inventory_cost_adjustments` & `inventory_cost_adjustment_items`（库存调价 `KCTJ`）**：
   - 调整批次 `unit_cost`，留存调前单价、调后单价、调价差额与不可篡改审计日志。
3. **`inventory_assemblies` & `inventory_assembly_items`（库存组装 `KCZZ` & 库存拆散 `KCCS`）**：
   - `doc_type` (`ASSEMBLE` 组装 | `DISASSEMBLE` 拆散)：同一事务中原子扣减子件批次库存并入库成品批次（或拆散成品扣库存、入库子件），全部写入 `inventory_ledger`！
4. **`spot_check_sheets` & `spot_check_items`（点仓单 `TKPD` / 按商品点仓单 `TSPD`）**：
   - 支持按仓库全仓点仓或按指定商品点仓，支持漏盘统计 `GET /api/warehouse/stocktakes/{id}/missed`（对比在库有库存批次与已点仓批次，列出所有漏盘批号！）。
5. **`batch_disable_orders`（近效期批号停用单 `PHTY`）**：
   - 批量选取近效期或问题批号停用锁定（写 `inventory_batches.status = 'LOCKED'` + 原因留痕），支持一键恢复启用。
6. **`batch_modify_orders`（器械批号修改单 `PHXG`）**：
   - 仅限有权限质量/仓储负责人审批修正录错的批号、生产日期、有效期、灭菌批号或货位，同步留存修改前后对比快照到 `audit_logs`！

### 1.3 借货管理全栈（4 单 + 4 报表）
1. **`borrowing_orders` & `borrowing_order_items`**：
   - `direction` (`CUSTOMER_OUT` 客户借出 `KHJC` | `COMPANY_IN` 公司借入 `GSJR`)；
   - `borrow_no UNIQUE`, `partner_id`, `partner_name`, `borrow_date`, `due_return_date`, `status` (`OPEN` | `PARTIAL_RETURNED` | `CLOSED`), `operator_name`, `remark`；
   - 客户借出过账原子 `stock_out_tx`（严格执行过期硬拦截！）；公司借入过账原子 `stock_in_tx`（校验非过期并记录冷链信息）。
2. **`borrowing_returns` & `borrowing_return_items`**：
   - `direction` (`CUSTOMER_RETURN` 借出归还 `KHGH` | `COMPANY_RETURN` 借入归还 `GSGH`)；
   - 强制关联原借货单行防超还！客户归还过账原子入库，公司归还过账原子扣库，并自动更新原借货单 `returned_qty` 与状态（`PARTIAL_RETURNED` / `CLOSED`）；
   - 提供 4 张完整借货报表接口及 CSV 导出：客户借出报表、客户归还报表、公司借入报表、公司归还报表（含逾期未还高亮）。

---

## 二、前端页面规划
1. **新增 `WarehousePickingPage.tsx` (`/warehouse/picking`)**：货位管理 & 货位库存报表、拣货单（含优先拣货/拣货完成/拣货复核）、复核异常单 (`FHYC`)、出货装箱 (`CHZX`)、出货送货 (`CHSH`)、出货结算 (`CHJS`)、拣货参数与禁拣时段/员工签到/物流统计。
2. **新增 `WarehouseAdvancedPage.tsx` (`/warehouse/advanced`)**：调拨申请 (`DBSQ`)、库存调价 (`KCTJ`)、库存组装与拆散 (`KCZZ`/`KCCS`)、点仓单与漏盘统计 (`TKPD`/`SPPD`/`LpTj`)、近效期批号停用 (`PHTY`)、器械批号修改 (`PHXG`)。
3. **新增 `BorrowingPage.tsx` (`/warehouse/borrowing`)**：客户借出 (`KHJC`)、借出归还 (`KHGH`)、公司借入 (`GSJR`)、借入归还 (`GSGH`) + 4 张实时借还报表与逾期未还预警。

---

## 三、自动化测试要求 (`backend/tests/phase9_tests.rs`)
覆盖至少 6 项核心闭环：
1. 货位建档 + 货位库存报表 + 拣货单生成 → 优先置顶 → 拣货完成 → 复核异常自动生成 `FHYC` → 出货装箱 → 送货 → 结算自动生成收款单；
2. 调拨申请走审批流 → 批准后原子跨区调拨；
3. 库存组装 (`KCZZ`) & 库存拆散 (`KCCS`) 原子扣子件入成品/反向拆散；
4. 库存调价 (`KCTJ`) + 近效期批号停用 (`PHTY`) + 批号修改 (`PHXG`) 审计留痕；
5. 点仓单 (`TKPD`) 与漏盘统计 (`LpTj`) 准确检出未盘批次；
6. 借货全闭环：客户借出（过期硬拦截 + 正常扣库）→ 借出归还（防超还 + 恢复库存）& 公司借入 → 借入归还 + 4 张报表核算。
