# Sprint 1 开发任务书（交接给开发 Agent `388ba54c-40dd-4cfb-af8e-e79fc7d8b7b6`）

## 目标
搭建 **华畅医疗器械经营 GSP/ERP 自研系统**（`D:\file\hujiawei\huachang-erp`）的完整工程骨架与 **Sprint 1：系统底座、双账套隔离、统一认证、白名单 RBAC、组织架构与审计日志**，并完成编译与自动化测试自检后回报架构师验收。

## 必读环境信息（本机已安装就绪）
- **Rust**：`C:\Users\Administrator\.cargo\bin`（`rustc 1.101.0`, `cargo 1.101.0`, `stable-x86_64-pc-windows-gnu`）
- **Node.js / npm / Vite**：`C:\Users\Administrator\AppData\Local\Programs\nodejs`（`v26.15.1` / `11.21.3` / `vite 8.4.6`；PowerShell 下用 `npm.cmd` / `npx.cmd`）
- **PostgreSQL 17.12**：`127.0.0.1:5432`，用户 `postgres` / 密码 `postgres`（`D:\tool\pgsql\bin\psql.exe`）
- **Redis 8.12.2**：`127.0.0.1:6379`（无密码，已启动监听 `PING -> PONG`）
- **完整设计蓝图**：`C:\Users\Administrator\.gemini\antigravity\brain\a622477a-2c0c-4084-8530-ce393e2148b3\huachang_gsp_erp_blueprint.md`（已同步到本仓库 `docs/ARCHITECTURE.md`）

## 工程目录结构
```
D:\file\hujiawei\huachang-erp\
├── backend/              # Rust (axum 0.8 + tokio + sqlx + redis + argon2 + jsonwebtoken + serde + uuid + chrono + tracing)
│   ├── Cargo.toml
│   ├── .env.example
│   ├── migrations/       # SQL 迁移（支持 prod 和 demo 两个独立 schema，或两个独立数据库 huachang_erp_prod / huachang_erp_demo）
│   └── src/
│       ├── main.rs
│       ├── config.rs
│       ├── db.rs         # PgPool 管理（prod/demo 双库切换，避免 search_path 泄漏）
│       ├── redis_client.rs
│       ├── error.rs      # 统一 ApiError -> { code, message, details }，中文友好错误提示
│       ├── middleware/   # JWT 鉴权、账套提取、权限点守卫、审计日志记录
│       ├── domain/       # 纯领域模型与校验
│       ├── routes/       # auth, users, departments, roles, permissions, settings, audit_logs, dashboard
│       └── seed.rs       # 幂等初始化种子数据（华畅 9 名员工 + admin + 6 部门 + 岗位 + RBAC 权限树）
├── frontend/             # React 19 + TypeScript + Vite + Ant Design 5 + TanStack Query + Zustand + React Router 7
│   ├── package.json
│   └── src/
│       ├── api/          # axios/fetch 封装（自动带 Authorization + X-Account-Set，统一中文错误弹窗）
│       ├── stores/       # authStore (user, token, permissions, accountSet)
│       ├── layouts/      # 现代企业级布局（侧栏导航 + 顶栏账套切换徽标 + 预警铃铛占位 + Ctrl+K 命令搜索）
│       ├── components/   # CommandPalette (Ctrl+K), PermissionGate
│       └── pages/        # Login, Dashboard(工作台骨架), System/{Users,Departments,Roles,Settings,AuditLogs}
├── docs/
│   ├── ARCHITECTURE.md
│   └── SPRINT1_SPEC.md
└── scripts/
    └── dev.ps1           # 一键启动提示/检查脚本
```

## Sprint 1 核心功能与硬性要求（严禁偷工减料）
1. **双账套彻底隔离**：
   - 使用两个独立 PostgreSQL 数据库：`huachang_erp_prod`（正式账套）与 `huachang_erp_demo`（非正式演示账套）。
   - 启动时自动建库（如不存在）、自动跑迁移、自动幂等 Seed。
   - 登录接口接受 `account_set: "prod" | "demo"`，JWT 中绑定 `account_set`，后端中间件根据 JWT 选择对应 `PgPool`（防止跨账套串库！），前端顶栏显著标识 **「正式账套」/「非正式演示账套」**（演示账套用醒目橙色标签）。
2. **统一人员 + 账号（彻底消灭旧系统 4 表分裂）**：
   - 数据表：`departments`（树形）、`positions`（岗位 + 管辖部门数组）、`users`（工号、登录名、姓名、密码 Argon2 哈希、部门、岗位、**所属公司名称、入职日期**、是否复核人、是否启用）、`roles`、`permissions`、`role_permissions`、`user_roles`、`system_settings`、`audit_logs`。
   - **种子数据必须严格按华畅《经营组织架构图》真实姓名（零错别字）**：
     - `admin` / 密码 `admin123`（超级管理员，全权限）
     - `0011` 李喆洋（企业负责人，企业负责人）
     - `0012` 黄铖荣（质量部，质量负责人）
     - `0013` 刘爽（质量部，质量管理员）
     - `0014` 李春玉（质量部，验收员）
     - `0015` 胡佳纬（质量部，计算机管理员）
     - `0016` 李欢欢（采购部，采购员）
     - `0017` 冯晓风（采购部，库房管理员）
     - `0018` 王泽滔（销售部，销售员/售后）
     - `0019` 陈淑娟（人事行政部，人事行政专员）
     - 统一默认密码：`123456`；统一所属公司：`深圳市华畅医疗创新有限公司`；统一入职日期可设 `2026-01-01`（支持页面随时修改）。
3. **白名单 RBAC（彻底取代金博 `XSET` 黑名单）**：
   - 定义完整模块权限点树（覆盖后续 Sprint 1~5 所有模块：`dashboard:*`, `system:*`, `mdm:*`, `workflow:*`, `first_营/first_business:*`, `purchase:*`, `warehouse:*`, `sales:*`, `quality:*`, `gsp_system:*`, `finance:*`, `report:*`, `print:*`），未授权 = 无权限。
   - **Redis 集成**：登录 Token / 会话状态与用户权限集合写入 Redis（`session:{jti}`, `perm:{account_set}:{user_id}`），角色/权限变更时立即失效 Redis 缓存；登出将 Token 加入黑名单。
   - **防自锁保护**：禁止管理员删除自己或移除最后一个具备 `system:role:manage` 权限的角色。
4. **不可篡改审计日志**：
   - 写操作（登录/登出/增改用户/改角色权限/改系统参数）自动记录 `audit_logs`（`user_id`, `username`, `action`, `resource`, `resource_id`, `before_json`, `after_json`, `ip`, `created_at`）。
   - 提供只读查询 API 与前端页面（支持按人、操作、时间筛选并展开 JSON diff 对比）。
5. **系统参数中心（为 Sprint 2~5 预埋清晰单一真相源）**：
   - `company_name` = `深圳市华畅医疗创新有限公司`
   - `expiry_near_days` = `180`（严格对齐 `QMJY-07-A` 6 个月近效期预警）
   - `expiry_block_outbound` = `true`（过期硬锁禁出库）
   - `outbound_fefo_enabled` = `true`（先到期先出）
   - `workflow_empty_auto_pass` = `true`（空审批流默认免审直通，解决旧系统卡死痛点）
   - `temp_min_c` = `10`, `temp_max_c` = `30`, `humidity_min_pct` = `20`, `humidity_max_pct` = `80`
6. **前端体验要求**：
   - 简洁大气的医疗器械企业级视觉（主色 `#0F6E8C` 医疗青蓝，搭配红/黄/绿状态色）。
   - 登录页支持**账套选择（正式/非正式演示）+ 下拉选员工或输入工号/用户名 + 快捷提示测试账号**。
   - 全局 **`Ctrl+K` 命令搜索面板**（搜索页面和快捷操作）。
   - 未开放的后续 Sprint 业务菜单可展示清晰中文分组并在路由内显示「规划所属 Sprint」说明，但 Sprint 1 所有菜单（工作台、组织部门、人员账号、角色权限、系统参数、审计日志）**必须 100% 完整可操作、真连后端、真落库**！

## 自测与回报要求
完成开发后请必须执行并附上真实输出：
1. `cargo check` 与 `cargo test`（至少包含：双账套隔离测试、Argon2 密码校验、白名单 RBAC 拦截测试、Redis 权限缓存与登出黑名单测试、审计日志写入测试、防自锁测试）。
2. `npm.cmd run build`（前端 TypeScript + Vite 生产构建零报错）。
3. 实际启动后端（如 `127.0.0.1:8080`），用 curl / PowerShell 验证登录 `admin` & `陈淑娟`（对比权限差异）、双账套数据隔离、修改员工信息写入审计日志。
4. 通过 `send_message` 回报完成摘要、启动方式、测试输出及遗留问题（如有）。不要自行宣布最终验收通过，等待架构师审查实测。
