# Sprint 6 开发任务书（最终收尾：工程精修 + 分包优化 + 一键启停 + 深度学习导读）

> 架构师验收结论：**Sprint 5 正式通过**（`cargo test` **11/11 全绿**、`npm.cmd run build` 零报错、`PrintPreviewModal.tsx` XSS 转义已核验、`prod`/`demo` 双库彻底隔离）。
> 本 Sprint 为**最终收官期**，重点是打磨工程体验、消除编译体积警告、补齐一键启动与验收脚本，并输出适合用户学习 **Rust + React + PostgreSQL + Redis + 产品/业务建模** 的高质量文档。

---

## 一、Sprint 6 精修任务

1. **前端代码分包与懒加载（消除 Vite >500kB chunk 警告）**
   - 在 `frontend/vite.config.ts` 中配置 `build.rollupOptions.output.manualChunks`（如拆出 `vendor-react`、`vendor-antd`、`vendor-query`）；
   - `App.tsx` 中对非首屏重页面（`QualityPage`、`GspSystemPage`、`FinancePage`、`TraceabilityPage`、`PrintTemplatesPage`、`InventoryExpiryPage` 等）使用 `React.lazy` + `<Suspense>` 懒加载。
   - 目标：`npm.cmd run build` 产物清爽、首屏体积大幅下降、无超限警告或明显改善。

2. **Sprint 5 审查小项加固（可选高价值）**
   - 在 `backend/src/routes/quality.rs` 中：对 `quality_holds` 解锁增加 `POST /api/quality/holds/{id}/release`（需 `quality:doubt:manage` 权限且留痕审计），让疑问器械锁定→调查→质量负责人批准解锁形成真正闭环。

3. **一键启动 & 停止 & 回归测试脚本（PowerShell 5.1 兼容）**
   - 更新 `D:\file\hujiawei\huachang-erp\scripts\dev.ps1`：
     - 自动检测 PostgreSQL (`5432`) 与 Redis (`6379`) 是否存活（未启动则提示或调用 `D:\tool\pgsql\start_pgsql.bat` / `D:\tool\redis\start.bat`）；
     - 分别在新窗口启动后端 (`cargo run`) 与前端 (`npm.cmd run dev`)，并打开/提示访问 `http://127.0.0.1:5173`。
   - 新增 `D:\file\hujiawei\huachang-erp\scripts\verify_all.ps1`：一键跑 `cargo check --all-targets` + `cargo test` + `npm.cmd run build` 并打印清晰汇总。

4. **高质量学习与交接文档（直接回应用户“学习新技术和产品/业务设计”目标！）**
   - **`docs/LEARNING_GUIDE.md`**：
     - Rust（Axum 路由/提取器/错误体/Argon2/SQLx 事务行锁 `FOR UPDATE`/纯领域函数单测）—— 配本仓库真实文件路径与代码导读！
     - React 19（Ant Design 5 / Zustand / TanStack Query / `Ctrl+K` 命令面板 / 懒加载分包 / HTML `@media print` 防 XSS 打印）
     - PostgreSQL 17（双库物理隔离、外键与 CHECK 约束、`NUMERIC(14,4)` 精确金额、不可篡改审计与流水表设计）
     - Redis 8（JWT 会话 + 登出黑名单、白名单权限缓存与实时失效、原子流水号 `INCR`、预警快照缓存）
     - 医疗器械 GSP 产品设计对照表（旧金博 10 大痛点 → 新系统具体如何重构，以及 `QMJY-01~23` / `QR-006~046` 映射表）
   - **`docs/DEMO_GUIDE.md`**：
     - 10 分钟给老师演示全流程脚本（含登录选账套 → 登录弹窗预警 → 9 人权限对比 → 首营多级审批自动入库 & 空流程免审直通 → **`DEMO-GQ-01` 过期硬拦截弹窗** → **`DEMO-JXQ-01` 近效期提醒** → **`DEMO-ZC-01` 正常出库复核 + `QR-006` 打印** → **`DEMO-ZC-01` UDI/批号全链路追溯 + 召回反查客户** → 应收应付账龄导出）。
   - **更新根 `README.md`**：环境要求、一键启动、默认账号表、测试命令、文档索引。

---

## 二、最终验收回报门槛
1. `scripts/verify_all.ps1` 实际执行并全绿（`cargo check` 0 错 0 警、`cargo test` 全部通过、`npm.cmd run build` 零报错）。
2. 附上前端分包后的真实 `dist/` chunk 大小清单。
3. 确认 `prod` 正式账套依然干净、`demo` 演示账套数据完整就绪，可随时启动给用户验收演示。
4. 通过 `send_message` 回报最终交付报告。
