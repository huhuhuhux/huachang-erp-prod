# 华畅医疗器械经营 GSP/ERP 自研系统

基于对旧金博 `KingboxQXW66` 与华畅 `QMJY-01~23` / `QR-001~046` 体系文件的**全量净室分析（Clean-Room Analysis）**，面向医疗器械经营 GSP 合规与现代企业级全栈工程打造的完整系统（**248 张真实 PostgreSQL 数据表、3,196 列、50+ 懒加载业务页面、46 份真实动态 `QR-*` 打印模板、金博 6.6 全部 692 张表 100% 映射对照中心**）。

- **后端**：Rust（Axum 0.8 + Tokio + SQLx 0.8 + Argon2 + jsonwebtoken 10 + rust_decimal）
- **前端**：React 19 + TypeScript + Vite 6 + Ant Design 5 + TanStack Query 5 + Zustand 5（全量路由懒加载与 3-chunk vendor 分包，零循环依赖）
- **数据库与缓存**：PostgreSQL 17.12（`huachang_erp_prod` / `huachang_erp_demo` 物理双库隔离，迁移 `0001~0018` 共 248 表 / 3,196 列）+ Redis 8.12.2

---

## 一、核心业务域全景（100% 对标金博 6.6）

| 业务域 | 核心能力与单据 | 典型页面路由 |
|---|---|---|
| 组织权限与系统 | 统一员工/部门/岗位、白名单 RBAC + 防自锁、系统参数、不可篡改审计日志 | `/system/*` |
| 统一审批与辅助管控 | 可视化审批流配置（18 类单据、空流程免审直通）、未审单据、作废、单据/权限变更申请 | `/workflow/*`, `/aux/controls` |
| 首营与主数据合规 | 首营四表自动入库、年度供方评价、合格供购方目录、证照对照矩阵、22 项医疗器械税收编码、CSV 导入 | `/first-business/*`, `/mdm/*` |
| 采购全闭环与 UDI | 采购计划/询价/合同/安全库存补货、多行订单/收货/冷链验收/入库、拒收/退补/直调、业务员授权/价格记忆、GS1 UDI 解析与核销 | `/purchase/*`, `/warehouse/udi` |
| 仓储物流与借货全栈 | 批次库存/效期 180 天预警/盘点/温湿度养护、货位与货位库存、优先拣货/复核异常 `FHYC`/装箱/送货/结算自动生收款、调拨申请/调价/组装拆散/点仓漏盘/批号停用修改、借货 4 单（`KHJC`/`KHGH`/`GSJR`/`GSGH`）+ 4 报表 | `/warehouse/*` |
| 销售进阶、POS 与承运 | 多行销售订单（自动带出客户价格记忆）、一键 FEFO 出库 + 过期 422 硬拦截、销售合同/调价/促销赠品/退补/使用出库/销售状态、POS 前台收银/日结/会员积分换卡/现金券、承运商评估 `QR-033`/车辆冷藏箱/运输网络/签收投诉/保险理赔/冷链在途超温告警 | `/sales/*`, `/carrier/full` |
| 质量进阶与体系保障 | 退换货消毒、疑问锁批解锁、双人监销销毁、不良事件/召回反查/风险会商、查询便函/信息台账/复检与停售通知（一键锁批）/抽样/重点养护目录/器械追回/年度管理评审、GSP 体系保障 | `/quality/*`, `/gsp/system` |
| 往来账、总账会计与报表 | 应收应付账龄与收付款发票、52 标准会计科目、凭证 `CWPZ`（借贷不平 422 拦截）/审过账/结转损益、试算平衡/总账/明细账/资产负债表/利润表/现金流量表、出纳日记账/固定资产折旧/工资表、经理查询/单据跟踪/流向滞销/期末结转反结转/库存流水一致性核算/快照备份 | `/finance/*`, `/reports/*` |
| 生产 BOM 与外协 | 多级 BOM 递归展开树（`WITH RECURSIVE` 防环）、齐套缺料分析、生产制令/物料分解/领料扣库/验收完工入库、外协出库/入库/退货 | `/production/bom-mrp` |
| 多门店连锁与代销 | 门店档案与库存、请货→配货→发货（过期 422 拦截）→收货→退货回仓→铺货→调价→缴款调整、受托/委托代销 8 类单据与双库存台账（结算自动生应付/应收） | `/chain/stores`, `/chain/consignment` |
| 人力考勤、CRM 与促销 | 员工完整档案/7 类履历/月度考勤统计、CRM 多联系人/商机漏斗/跟进分级、8 类促销规则/批量制卡/储值卡（余额不足 422 拦截）/POS 终端配置与备用金 | `/hr/management`, `/sales/crm`, `/sales/promo-pos-config` |
| GSP 76 表归档与文档柜 | 人员档案/培训签到/设备验收/强检计量器具/仓库设施/文件借阅归还/树形文档柜/批号出厂检验报告（含扫描件附件）/CAPA/满意度调查/专项记录 | `/gsp/full-archives` |
| 营业外、药监上报与 692 表映射 | 营业外收支一键转凭证与资金总账、市场调查/销售排行/标签打印/晶体条码/站内公告、初始化向导/36 单据规则/订单重算/归档快照/省药监 XML 上报、**金博 692 表 100% 映射中心** | `/sales/extra-biz`, `/system/ops-fda`, `/system/jinbo-mapping` |
| 46 份真实动态打印 | 全部 `QR-001~046` 绑定真实 DB 单据动态渲染 + 批量连续打印 + `escapeHtml` XSS 防护 | `/print/templates` |

---

## 二、环境要求

| 组件 | 版本 / 路径 | 端口 |
|---|---|---|
| Rust | `1.101.0` (`stable-x86_64-pc-windows-gnu`, `C:\Users\Administrator\.cargo\bin`) | - |
| MinGW-w64 | 便携版 `w64devkit`（`D:\tool\w64devkit\bin`，不改全局 PATH） | - |
| Node.js | `v26.15.1`（`C:\Users\Administrator\AppData\Local\Programs\nodejs`） | - |
| PostgreSQL | `17.12`（`D:\tool\pgsql\start_pgsql.bat`） | `127.0.0.1:5432` |
| Redis | `8.12.2`（`D:\tool\redis\start.bat`） | `127.0.0.1:6379` |

---

## 三、一键启动

```powershell
# 一键检查 PG/Redis（未启动会自动尝试调用 start_pgsql.bat / start.bat）
# 并在独立窗口启动后端 (:8080) 与前端 (:5173)，自动打开浏览器
powershell -ExecutionPolicy Bypass -File D:\file\hujiawei\huachang-erp\scripts\dev.ps1

# 仅做环境检查不启动前后端
powershell -ExecutionPolicy Bypass -File D:\file\hujiawei\huachang-erp\scripts\dev.ps1 -CheckOnly
```

启动后访问：
- **前端界面**：`http://127.0.0.1:5173`
- **后端健康检查**：`http://127.0.0.1:8080/api/health`

---

## 四、默认账号表

登录页支持选择 **正式账套 (`prod`)** 或 **非正式演示账套 (`demo`)**，两套数据物理隔离。

| 工号 / 账号 | 姓名 | 默认密码 | 说明 |
|---|---|---|---|
| `admin` | 超级管理员 | `admin123` | 拥有全部白名单权限与防自锁保护 |
| `0011` | 李喆洋 | `123456` | 企业负责人 |
| `0012` | 黄铖荣 | `123456` | 质量负责人 |
| `0013` | 刘爽 | `123456` | 质量管理员 |
| `0014` | 李春玉 | `123456` | 验收员 |
| `0015` | 胡佳纬 | `123456` | 计算机管理员 |
| `0016` | 李欢欢 | `123456` | 采购员 |
| `0017` | 冯晓风 | `123456` | 库房管理员 |
| `0018` | 王泽滔 | `123456` | 销售员/售后 |
| `0019` | 陈淑娟 | `123456` | 人事行政专员 |

> **安全提示**：演示时请务必选择 **`demo`（非正式演示账套）**，保持 **`prod`（正式账套）** 业务表始终 0 行干净。

---

## 五、一键回归测试与构建

```powershell
# 依次执行：cargo check --all-targets + cargo test (16 项全绿) + npm.cmd run build
powershell -ExecutionPolicy Bypass -File D:\file\hujiawei\huachang-erp\scripts\verify_all.ps1
```

单独跳过集成测试做快速构建检查：

```powershell
powershell -ExecutionPolicy Bypass -File D:\file\hujiawei\huachang-erp\scripts\verify_all.ps1 -SkipTests
```

---

## 六、文档索引

- 架构与产品总蓝图：[docs/ARCHITECTURE.md](file:///D:/file/hujiawei/huachang-erp/docs/ARCHITECTURE.md)
- **深度学习与业务设计导读（含 Phase 7–11 核心技术详解）**：[docs/LEARNING_GUIDE.md](file:///D:/file/hujiawei/huachang-erp/docs/LEARNING_GUIDE.md)
- **全流程答辩演示脚本**：[docs/DEMO_GUIDE.md](file:///D:/file/hujiawei/huachang-erp/docs/DEMO_GUIDE.md)
- 阶段规格书：`docs/SPRINT1_SPEC.md` ~ `docs/SPRINT6_SPEC.md`、`docs/PHASE7_SPEC.md` ~ `docs/PHASE11_SPEC.md`

---

## 七、目录结构

```text
huachang-erp/
├── backend/         # Rust Axum API、迁移 0001~0010 (183 表)、种子数据、16 项集成测试
├── frontend/        # React 19 + AntD 5 + Vite 6 前端（40+ 懒加载页面与 3-chunk 分包）
├── scripts/         # PowerShell 5.1 一键启动 (dev.ps1) 与全量回归验收 (verify_all.ps1)
├── docs/            # 架构蓝图、各期 Spec、深度学习导读、全流程演示脚本
└── data/uploads/    # 证照/附件隔离存储目录（按 prod/demo 区分）
```
