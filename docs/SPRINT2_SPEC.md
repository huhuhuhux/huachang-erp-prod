# Sprint 2 开发任务书（主数据与证照引擎 + 可视化审批流引擎 + 首营全闭环）

> 架构师验收结论：**Sprint 1 有条件通过**（`cargo test` 4/4 通过、`npm.cmd run build` 零报错、双库与 9 名员工种子数据核验通过），请在本 Sprint **开头顺手修复 2 项审查意见**，然后完成 Sprint 2 全量交付。

---

## 零、Sprint 1 架构审查修复项（必做）
1. **Redis 会话严格校验（`backend/src/middleware/auth.rs`）**：将 `if let Some(session) = state.redis.get_session(&claims.jti).await?` 改为强制命中——若会话不存在直接返回 `401`（保证踢下线/Redis 清空后立即失效，不放行孤儿 JWT）。
2. **审计日志事务一致性**：新增 `record_audit_tx(&mut Transaction, ...)`；本 Sprint 所有新建/修改/审批/主数据写操作**必须与业务写入同事务提交**，禁止 `let _ = record_user_audit(...)` 静默吞错（Sprint 1 中 `users`/`roles`/`settings` 的核心写操作请一并改用事务内写审计）。
3. **可选增强**：`update_user` 支持前端显式清空 `phone`/`email`/`remark`/`hire_date`（用 `Option<Option<T>>` 或 serde double-option）。

---

## 一、Sprint 2 业务范围（严禁偷工减料）

### 1. 基础主数据与资质管理（`mdm:*`）
新建数据库迁移 `migrations/0002_mdm_workflow_first_business.sql`（自动在 `prod` 与 `demo` 双库执行）：
- **数据字典表 `dicts` + `dict_items`**：预置储运条件（常温/阴凉/冷藏/冷冻/特殊）、结算方式（现结/月结30天/月结60天/预付）、基本单位（个/支/盒/包/套/台/根/瓶）、经营范围（Ⅰ/Ⅱ/Ⅲ类常见医疗器械范围）、附件类型（12 类标准附件对齐华畅/GSP）。
- **本企业证照 `company_licenses`**：营业执照、医疗器械经营许可证/第二类备案凭证等（证号、发证机关、生效日、到期日、预警天数、状态）。
- **生产厂家 `manufacturers`**：编码、名称、简称、地址、联系人、电话、注册证/生产许可编号、许可证到期日、首营状态（`APPROVED`/`STOPPED`）、备注。
- **器械品种档案 `products`**（聚焦医疗器械 GSP，零药店/服装垃圾字段）：
  - `code`（唯一）、`name`、`generic_name`、`spec`（规格）、`model`（型号）、`unit`、`category_code`
  - `manufacturer_id`（FK）、`registrant_name`（注册人/备案人）、`reg_cert_no`（注册证/备案凭证号）、`reg_cert_expiry`（注册证有效期）、`reg_cert_warn_days`（默认 90）
  - `di_code`（医疗器械 DI/UDI 产品标识）、`storage_condition`（常温/阴凉/冷藏/冷冻/特殊）、`is_cold_chain`、`is_key_maintenance`、`is_implantable`
  - `shelf_life_months`、`expiry_near_days`（默认取系统参数 `180` 天）、`purchase_price`、`sale_price`
  - `first_business_status`（`APPROVED`/`PENDING`/`REJECTED`）、`is_active`
- **供应商档案 `suppliers`**：编码、名称、信用代码、地址、联系人、电话、开户行/账号、营业执照号及效期、经营/生产许可或备案号及效期、**随货同行单样式（bool）**、业务员姓名/身份证/授权期限、首营状态、质量评级、停用标志。
- **购货者/客户档案 `customers`**：编码、名称、客户类型（医院/经营企业/生产企业/科研机构）、信用代码、地址、收货地址、发票信息、联系人、电话、营业执照/医疗机构执业许可号及效期、经营许可/备案号及效期、**使用需求说明（科研/其他单位必填校验）**、信用额度、账期天数、首营状态、停用标志。
- **承运商档案 `carriers`**：编码、名称、联系人、电话、营业执照及效期、道路运输许可/委托协议及效期、运输方式（常温/冷链/顺丰等）、首营状态、停用标志。
- **仓库与质量分区 `warehouses` + `warehouse_zones`**：
  - 预置 2 仓：`001 合格仓`（含 **待验区-黄 / 合格品区-绿 / 发货区-绿 / 退货区-黄**）和 `002 不合格仓`（含 **不合格品区-红**），前端直观用红/黄/绿色标卡片展示！
- **电子附件库 `attachments`**：统一关联 `entity_type` (`company`/`product`/`manufacturer`/`supplier`/`customer`/`carrier`/`first_business`/`bill`) + `entity_id` + `attach_type_code` + 文件元信息，支持真实文件上传到 `D:\file\hujiawei\huachang-erp\data\uploads\{account_set}\`、下载与删除（防路径穿越校验！）。
- **证照效期实时校验服务（`domain/license.rs`）**：
  - 纯函数 + DB 校验：给定 `product`/`supplier`/`customer`/`manufacturer`/`carrier`/`company`，输出结构化报告 `LicenseCheckResult { passed: bool, blockers: Vec<LicenseIssue>, warnings: Vec<LicenseIssue> }`（每条含对象类型、名称、证照名、证号、到期日、剩余/超期天数、建议处理路由）。
  - 接入右上角 **预警铃铛真实接口 `GET /api/alerts/summary`**（先接入证照 90 天内到期/已过期预警 + 待我审批单据数！Sprint 3 再接入库存效期/温湿度）。

### 2. 统一可视化审批引擎（`workflow:*`）—— 彻底消灭金博卡死痛点！
- **数据表**：
  - `workflow_definitions`（`doc_type` 唯一、`doc_name`、`is_enabled`、`auto_pass_when_empty`、`description`）
  - `workflow_nodes`（`definition_id`、`step_order`、`node_name`、`approver_type`: `POSITION` | `ROLE` | `USER`、`approver_id`、`condition_json` 可选条件如金额阈值）
  - `workflow_instances`（`doc_type`、`doc_id`、`doc_no`、`title`、`applicant_id`、`applicant_name`、`applicant_dept_id`、`status`: `DRAFT`/`IN_APPROVAL`/`APPROVED`/`REJECTED`/`RETURNED`/`VOID`、`current_step`、`total_steps`、`auto_passed` bool、`submitted_at`、`finished_at`）
  - `workflow_tasks`（`instance_id`、`step_order`、`node_name`、`assignee_user_id`、`status`: `PENDING`/`APPROVED`/`REJECTED`/`RETURNED`/`SKIPPED`/`CANCELLED`、`comment`、`acted_at`）
- **核心规则（彻底解决旧系统“未进入审批流程不能审核”）**：
  1. 任意支持审批的单据在 **提交（`submit`）** 时统一进入引擎：
     - 若 `workflow_definitions` 未启用或无节点，且系统参数 `workflow_empty_auto_pass = true`：**自动免审直通** → `status = APPROVED`, `auto_passed = true`，立即触发回调（如首营自动入主数据正式库），并记录审计日志！
     - 若有节点：**严格按岗位/角色/指定人匹配当前启用员工生成 `workflow_tasks`**（不再因为漏配某个管辖部门就默默卡死！若某节点找不到任何启用审批人，立即返回清晰中文 422 提示具体缺少哪一岗位的人，并给出配置页面指引）。
  2. 支持操作：**提交（submit）、同意（approve）、驳回修改（return）、拒绝（reject）、撤回（withdraw）、作废（void）**，全部事务化写审计日志。
  3. 审批通过最后一步自动执行 **领域回调（`on_approved`）**；拒绝/驳回执行回调回写单据状态。
- **种子预置流程（严格对齐华畅 `QMJY` 与 `QR` 表格）**：
  - `FIRST_PRODUCT` 首营产品审批表（QR-034）：1. 质量管理员审核（刘爽）→ 2. 质量负责人审批（黄铖荣）→ 3. 企业负责人批准（李喆洋）
  - `FIRST_SUPPLIER` 首营企业审批表（QR-035）：1. 质量管理员审核 → 2. 质量负责人审批 → 3. 企业负责人批准
  - `FIRST_CUSTOMER` 客户资质审批表（QR-042）：1. 质量管理员审核 → 2. 质量负责人批准
  - `FIRST_CARRIER` 承运商资质审批表（QR-033）：1. 质量管理员审核 → 2. 质量负责人批准
  - 并预埋 `PURCHASE_ORDER`、`SALES_ORDER`、`SALES_RETURN_APPLY`、`QUALITY_HOLD`、`DISPOSAL`、`TRANSFER`（Sprint 3~5 直接复用！）
- **统一待办接口与页面**：
  - `GET /api/workflow/tasks/mine?tab=pending|done|initiated`
  - `GET /api/workflow/instances/{id}`（含完整时间轴步骤与审批意见）
  - `POST /api/workflow/instances/{id}/action`（`approve` / `return` / `reject` / `withdraw`）
  - 可视化流程配置页（卡片式横向流程图预览、增删调序节点、实时警告无审批人的节点、免审直通开关）。

### 3. 首营与资质准入全闭环（`first_business:*`，对应 `QMJY-06` / `QMJY-08`）
- **统一首营申请表 `first_business_applications`**（用 `app_type`: `SUPPLIER` | `PRODUCT` | `CUSTOMER` | `CARRIER`，`payload_json JSONB` 存各类型规范字段，`status` 与审批流同步，`linked_entity_id` 存审批通过后自动生成的正式档案 ID）。
  - 编号规则：用 **Redis 原子 `INCR`** 生成流水号（如 `SYQY202612250001` / `SYCP202612250001` / `KHZZ202612250001` / `CYZZ202612250001`）。
  - **提交前自动执行证照校验与资料完整性校验**（如首营产品必填注册证号/有效期/生产厂家/标签样稿提示；首营企业必填营业执照/许可/随货同行单样式勾选）。
  - **最后一级审批通过回调**：**同事务** 自动写入正式表（`suppliers` / `products` / `customers` / `carriers`），`first_business_status = 'APPROVED'`，回填 `linked_entity_id`，写审计日志！
  - **驳回/拒绝**：可修改后重新提交审批（保留历史审批记录）。
- **供方年度质量评价表 `supplier_evaluations`（QR-011）**：支持评分项（验收合格率、交付及时率、产品质量、价格、服务、资质变化、不良事件/召回）、总分自动计算、结论（合格继续合作/整改/淘汰停用），不合格可联动提示停用供方。
- **合格供方目录（QR-010） & 合格购方名录（QR-017）**：动态查询视图页，支持一键导出 CSV/Excel。

### 4. 双库种子数据要求
- 在 `prod` 和 `demo` 双库中均预置基础字典、华畅本企业证照、仓库分区（`001 合格仓` 4 区 + `002 不合格仓` 1 区）、10 类审批流定义。
- 在 **`demo` 非正式演示账套** 中额外预置**可立即演示证照预警与业务闭环**的数据：
  - 生产厂家 3 家（含 1 家正常、1 家证照即将到期 `<= 60天`、1 家证照已过期）
  - 器械品种 6 个（含常温/冷链/植介入、含正常注册证与 1 个注册证即将到期）
  - 供应商 3 家、客户 3 家（含测试医院、批发公司、科研机构）、承运商 2 家
  - 首营申请示例单 2 张（1 张待刘爽审批，1 张已审批通过生成正式档案）

### 5. 前端页面（100% 真连后端、现代体验）
- 顶栏 **预警铃铛抽屉** 真实接入 `GET /api/alerts/summary`（红点显示 **证照预警数 + 待我审批数**，点击直达对应页面）。
- 工作台 `DashboardPage` 实时展示真实统计（待审批、证照预警、合格供/购方数、器械档案数）。
- 新增菜单页面（全部真实 CRUD）：
  - `审批中心`：待办/已办/我发起（带步骤条详情抽屉与一键审批）、审批流程可视化配置页
  - `基础主数据`：本企业证照、器械档案（支持 CSV 导出 + 效期徽标）、生产厂家、供应商、客户、承运商、仓库与质量分区（红黄绿色标卡片）、数据字典
  - `首营管理`：首营申请单（4 类 Tab/统一新建表单 + 附件上传 + 提交审批 + 进度时间轴）、供方年度评价、合格供方/购方目录
- **统一附件组件**（上传/预览/下载/删除）复用在企业证照、主数据、首营申请上。

---

## 二、自测与验收回报门槛（完成后 `send_message` 回报架构师）
1. `cargo check --all-targets` 零错误零警告。
2. `cargo test` 全部通过（Sprint 1 原有 4 项 + Sprint 2 新增：Redis 孤儿 JWT 拒绝测试、事务审计一致性测试、首营产品多级审批→自动写入 `products` 闭环测试、**空审批流免审直通测试**、无审批人节点清晰 422 报错测试、证照过期结构化校验测试、附件防路径穿越测试）。
3. `npm.cmd run build` 零报错。
4. 实启动后端跑真实 API 验证：
   - 刘爽（0013）提交或审批首营单 → 黄铖荣（0012）→ 李喆洋（0011）批准 → 自动出现在正式 `products` 列表；
   - 停用某流程节点（置空）→ 提交单据验证自动 `APPROVED (auto_passed=true)`；
   - `GET /api/alerts/summary` 在 `demo` 账套返回真实证照到期预警；
   - 真实上传/下载一个测试附件并核对磁盘路径；
   - 验证 `prod` 账套未被 `demo` 演示数据污染。
