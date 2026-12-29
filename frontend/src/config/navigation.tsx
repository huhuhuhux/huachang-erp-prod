import type { ReactNode } from 'react';
import {
  ApartmentOutlined,
  AuditOutlined,
  BarChartOutlined,
  BookOutlined,
  CarOutlined,
  DashboardOutlined,
  DatabaseOutlined,
  DollarOutlined,
  FileProtectOutlined,
  HomeOutlined,
  InboxOutlined,
  MedicineBoxOutlined,
  PrinterOutlined,
  SafetyCertificateOutlined,
  SettingOutlined,
  ShopOutlined,
  ShoppingCartOutlined,
  SolutionOutlined,
  StarOutlined,
  TeamOutlined,
  TruckOutlined,
  UserSwitchOutlined,
  WarningOutlined,
} from '@ant-design/icons';

export interface NavItemConfig {
  key: string;
  label: string;
  path?: string;
  icon?: ReactNode;
  permission?: string;
  anyPermissions?: string[];
  qrRefs?: string;
  description?: string;
  keywords?: string[];
  children?: NavItemConfig[];
}

export interface NavDomainGroup {
  key: string;
  label: string;
  items: NavItemConfig[];
}

export interface NavDomainConfig {
  key: string;
  shortLabel: string;
  label: string;
  description: string;
  icon: ReactNode;
  defaultPath: string;
  groups: NavDomainGroup[];
}

export const NAV_DOMAINS: NavDomainConfig[] = [
  {
    key: 'workbench',
    shortLabel: '工作台',
    label: '工作台与审批中枢',
    description: '岗位待办、全景流程、合规预警与追溯',
    icon: <DashboardOutlined />,
    defaultPath: '/dashboard',
    groups: [
      {
        key: 'wb-daily',
        label: '日常处理',
        items: [
          {
            key: 'dashboard',
            label: '智能工作台总览',
            path: '/dashboard',
            icon: <DashboardOutlined />,
            permission: 'dashboard:view',
            keywords: ['首页', '看板', '预警', '总览', 'home'],
          },
          {
            key: 'wf-tasks',
            label: '我的审批与待办',
            path: '/workflow/tasks',
            icon: <AuditOutlined />,
            anyPermissions: ['workflow:task:view', 'dashboard:view'],
            qrRefs: 'QMJY-03',
            keywords: ['待办', '已办', '我发起', '审批', 'approve', 'task'],
          },
          {
            key: 'aux-controls',
            label: '辅助管控中心',
            path: '/aux/controls',
            icon: <SettingOutlined />,
            anyPermissions: ['aux:control:view', 'workflow:task:view', 'dashboard:view'],
            qrRefs: 'XGQS / PARAXGSQ / CancelDD',
            keywords: ['未审核', '作废', '单据修改申请', '权限修改申请', 'NOHEBILLLIST', 'CancelDD', 'XGQS', 'PARAXGSQ'],
          },
        ],
      },
      {
        key: 'wb-config',
        label: '追溯与配置',
        items: [
          {
            key: 'reports',
            label: 'UDI / 批号全链路追溯',
            path: '/reports/traceability',
            icon: <BarChartOutlined />,
            anyPermissions: ['report:trace:view', 'warehouse:inventory:view', 'dashboard:view'],
            qrRefs: '正反向追溯树',
            keywords: ['追溯', 'UDI', '批号', '正向', '反向'],
          },
          {
            key: 'wf-config',
            label: '审批流程可视化配置',
            path: '/workflow/config',
            icon: <SettingOutlined />,
            permission: 'workflow:config:view',
            qrRefs: 'QMJY-03',
            keywords: ['流程', '节点', '免审', 'workflow', 'config'],
          },
        ],
      },
    ],
  },
  {
    key: 'purchase',
    shortLabel: '采购',
    label: '采购与供应链',
    description: '首营准入、采购执行与供方评价',
    icon: <ShoppingCartOutlined />,
    defaultPath: '/purchase/orders',
    groups: [
      {
        key: 'pur-admission',
        label: '准入管理',
        items: [
          {
            key: 'fb-apps',
            label: '首营审批四表',
            path: '/first-business/applications',
            icon: <FileProtectOutlined />,
            anyPermissions: [
              'first_business:supplier:view',
              'first_business:product:view',
              'first_business:customer:view',
              'first_business:carrier:view',
            ],
            qrRefs: 'QR-033/034/035/042',
            keywords: ['首营', '首营产品', '首营企业', '客户资质', '承运商', '准入'],
          },
          {
            key: 'fb-qualified',
            label: '合格供/购方目录',
            path: '/first-business/qualified',
            icon: <SolutionOutlined />,
            anyPermissions: ['mdm:supplier:view', 'mdm:customer:view'],
            qrRefs: 'QR-010 / QR-017',
            keywords: ['合格供方', '合格购方', '目录', '名录', '导出'],
          },
          {
            key: 'fb-eval',
            label: '供方年度质量评价',
            path: '/first-business/evaluations',
            icon: <StarOutlined />,
            anyPermissions: ['first_business:supplier:view', 'mdm:supplier:view'],
            qrRefs: 'QR-011',
            keywords: ['供方评价', '评分', '年度评价', 'QR-011'],
          },
        ],
      },
      {
        key: 'pur-exec',
        label: '采供执行',
        items: [
          {
            key: 'purchase-planning',
            label: '采购计划 / 询价 / 合同 / 补货',
            path: '/purchase/planning',
            icon: <ShoppingCartOutlined />,
            anyPermissions: ['purchase:order:view', 'purchase:order:manage'],
            qrRefs: 'JHJH / JHXJ / JHHT / ASDFASDF',
            keywords: ['采购计划', '询价', '合同', '库存上下限', '安全库存', '补货'],
          },
          {
            key: 'purchase-flow',
            label: '采购订单 / 收货 / 查验 / 退货',
            path: '/purchase/orders',
            icon: <ShoppingCartOutlined />,
            anyPermissions: ['purchase:order:view', 'purchase:receive:manage', 'purchase:inspect:manage'],
            qrRefs: 'QR-007/036/046 · JSLJ/JTSQ/JHBT',
            keywords: ['采购', '收货', '验收', '入库', '退货', '拒收', '退补', '直调', 'GSP台账'],
          },
          {
            key: 'supplier-ext',
            label: '供商业务员 / 委托品种 / 价格记忆',
            path: '/purchase/supplier-ext',
            icon: <TeamOutlined />,
            anyPermissions: ['mdm:supplier:view', 'purchase:order:view'],
            qrRefs: 'GXRY / SUWT / iiukws',
            keywords: ['业务员授权', '委托品种', '价格记忆'],
          },
        ],
      },
    ],
  },
  {
    key: 'warehouse',
    shortLabel: '仓储',
    label: '仓储与冷链物流',
    description: '批号效期、温湿度养护、拣货与承运',
    icon: <InboxOutlined />,
    defaultPath: '/warehouse/inventory',
    groups: [
      {
        key: 'wh-stock',
        label: '库存与效期',
        items: [
          {
            key: 'warehouse-inv',
            label: '批次库存 / 盘点 / 效期',
            path: '/warehouse/inventory',
            icon: <InboxOutlined />,
            permission: 'warehouse:inventory:view',
            qrRefs: 'QMJY-07',
            keywords: ['库存', '批号', '效期', '180天', 'FEFO', '调拨', '盘点', '期初'],
          },
          {
            key: 'warehouse-temp',
            label: '温湿度与在库养护',
            path: '/warehouse/temp-maintain',
            icon: <WarningOutlined />,
            anyPermissions: ['warehouse:temp:manage', 'warehouse:maintain:manage', 'warehouse:inventory:view'],
            qrRefs: 'QR-013 / QR-014',
            keywords: ['温湿度', '超温', '养护', '检查', '锁批'],
          },
          {
            key: 'warehouse-udi',
            label: 'UDI 条码解析与核销',
            path: '/warehouse/udi',
            icon: <SafetyCertificateOutlined />,
            anyPermissions: ['warehouse:inventory:view', 'report:trace:view'],
            qrRefs: 'QXTM / UDICJB / UDIHX / XNOHX',
            keywords: ['UDI', '条码', 'GS1', 'MA', '核销', '序列号', '监管码'],
          },
        ],
      },
      {
        key: 'wh-ops',
        label: '作业与调度',
        items: [
          {
            key: 'warehouse-picking',
            label: '货位 / 拣货 / 装箱送货结算',
            path: '/warehouse/picking',
            icon: <TruckOutlined />,
            anyPermissions: ['warehouse:inventory:view', 'sales:outbound:manage', 'dashboard:view'],
            qrRefs: 'YYYYY / JHCK / FHYC / CHZX / CHSH / CHJS',
            keywords: ['货位', '拣货', '优先拣货', '复核异常', '装箱', '送货', '出货结算', '签到'],
          },
          {
            key: 'warehouse-advanced',
            label: '调拨申请 / 调价 / 组装 / 点仓 / 批号',
            path: '/warehouse/advanced',
            icon: <InboxOutlined />,
            anyPermissions: ['warehouse:inventory:view', 'warehouse:transfer:manage', 'dashboard:view'],
            qrRefs: 'DBSQ / KCTJ / KCZZ / KCCS / TKPD / PHTY / PHXG',
            keywords: ['调拨申请', '调价', '组装', '拆散', '点仓', '漏盘', '批号停用', '批号修改'],
          },
          {
            key: 'warehouse-borrowing',
            label: '借货管理（客户借出 / 公司借入）',
            path: '/warehouse/borrowing',
            icon: <UserSwitchOutlined />,
            anyPermissions: ['warehouse:inventory:view', 'sales:outbound:manage', 'dashboard:view'],
            qrRefs: 'KHJC / KHGH / GSJR / GSGH',
            keywords: ['借货', '客户借出', '借出归还', '公司借入', '借入归还', '逾期未还'],
          },
        ],
      },
      {
        key: 'wh-carrier',
        label: '承运物流',
        items: [
          {
            key: 'carrier-full',
            label: '承运管理全栈（评估/车辆/冷链/理赔）',
            path: '/carrier/full',
            icon: <CarOutlined />,
            anyPermissions: ['sales:transport:manage', 'mdm:carrier:view', 'dashboard:view'],
            qrRefs: 'QR-033 / CLGL / LCXH / BSLP / GSPJL213',
            keywords: ['承运评估', '车辆', '冷藏箱', '送货地点', '运输网络', '保险理赔', '在途温湿度'],
          },
        ],
      },
    ],
  },
  {
    key: 'sales',
    shortLabel: '销售',
    label: '销售、门店与 CRM',
    description: '批发 FEFO 出库、零售 POS、连锁与客户',
    icon: <TruckOutlined />,
    defaultPath: '/sales/outbounds',
    groups: [
      {
        key: 'sal-wholesale',
        label: '批发与交付',
        items: [
          {
            key: 'sales-flow',
            label: '销售出库(FEFO) / 复核打印',
            path: '/sales/outbounds',
            icon: <TruckOutlined />,
            anyPermissions: ['sales:order:view', 'sales:outbound:manage', 'sales:review:manage'],
            qrRefs: 'QR-006 / 009 / 012 / 015',
            keywords: ['销售', '出库', 'FEFO', '过期拦截', '复核', '随货同行', '打印'],
          },
          {
            key: 'sales-advanced',
            label: '销售合同 / 促销 / 退补 / 使用出库',
            path: '/sales/advanced',
            icon: <ShoppingCartOutlined />,
            anyPermissions: ['sales:order:view', 'dashboard:view'],
            qrRefs: 'XSHT / XSJT / oewkxd / CLWT / XSBT / SYLX / XSZT',
            keywords: ['销售合同', '销售调价', '客户价格记忆', '客户委托', '促销', '赠品', '退补', '使用出库', '销售状态'],
          },
          {
            key: 'shipping-aftersale',
            label: '运输签收与售后投诉',
            path: '/sales/shipping-aftersales',
            icon: <CarOutlined />,
            anyPermissions: ['sales:transport:manage', 'sales:aftersale:manage', 'sales:order:view'],
            qrRefs: 'QR-016 / QR-018',
            keywords: ['运输', '冷链', '签收', '售后', '投诉'],
          },
        ],
      },
      {
        key: 'sal-retail',
        label: '零售与渠道',
        items: [
          {
            key: 'sales-pos',
            label: 'POS 前台收银 / 日结 / 会员现金券',
            path: '/sales/pos',
            icon: <DollarOutlined />,
            anyPermissions: ['sales:order:view', 'sales:outbound:manage', 'dashboard:view'],
            qrRefs: 'XSPS / XSRJ / HYJF / HYHK / XJJB',
            keywords: ['POS', '收银', '日结', '会员', '积分', '换卡', '现金券'],
          },
          {
            key: 'sales-promo-pos-config',
            label: '8类促销 / 储值卡 / POS全套配置',
            path: '/sales/promo-pos-config',
            icon: <DollarOutlined />,
            anyPermissions: ['sales:order:view', 'system:setting:view', 'dashboard:view'],
            qrRefs: 'MZCX~PSZP / HYJFGZSZ / BatchHYCard / CARD_BALANCE / SetPosInfo',
            keywords: ['促销', '买赠', '组合', '积分规则', '批量制卡', '储值卡', 'POS配置', '备用金'],
          },
          {
            key: 'chain-stores',
            label: '多门店连锁配送',
            path: '/chain/stores',
            icon: <ShopOutlined />,
            anyPermissions: ['sales:order:view', 'warehouse:inventory:view', 'dashboard:view'],
            qrRefs: 'INFO_TPOS / LSQH~LSTH / MDPH~JKHD',
            keywords: ['门店', '连锁', '请货', '配货', '发货', '收货', '门店退货', '铺货', '门店调价', '缴款'],
          },
          {
            key: 'consignment',
            label: '委托/受托代销（8类单据）',
            path: '/chain/consignment',
            icon: <UserSwitchOutlined />,
            anyPermissions: ['warehouse:inventory:view', 'sales:order:view', 'purchase:order:view', 'dashboard:view'],
            qrRefs: 'GOODSTKC / GOODWTKC / STSH~WTJS',
            keywords: ['代销', '受托', '委托', 'STSH', 'STJS', 'WTFH', 'WTJS', '结算'],
          },
        ],
      },
      {
        key: 'sal-crm',
        label: '客户与市场',
        items: [
          {
            key: 'sales-crm',
            label: '客户关系 CRM（商机/跟进）',
            path: '/sales/crm',
            icon: <UserSwitchOutlined />,
            anyPermissions: ['sales:order:view', 'mdm:customer:view', 'dashboard:view'],
            qrRefs: 'XCEXE_CRM',
            keywords: ['CRM', '商机', '漏斗', '联系人', '拜访', '跟进', '客户分级'],
          },
          {
            key: 'extra-biz',
            label: '营业外收支 / 排行 / 标签 / 公告',
            path: '/sales/extra-biz',
            icon: <BarChartOutlined />,
            anyPermissions: ['dashboard:view', 'sales:order:view'],
            qrRefs: 'YYSR / YYZC / ZJ_HZ / SCDC / XSPH / BQDY / MSGBUFF',
            keywords: ['营业外', '资金总账', '市场调查', '销售排行', '标签打印', '晶体条码', '站内公告'],
          },
        ],
      },
    ],
  },
  {
    key: 'quality',
    shortLabel: '质量',
    label: '质量合规 (GSP)',
    description: '质量事件闭环、GSP 体系与打印中心',
    icon: <SafetyCertificateOutlined />,
    defaultPath: '/quality/events',
    groups: [
      {
        key: 'qa-ctrl',
        label: '质量控制',
        items: [
          {
            key: 'quality-events',
            label: '退换货 / 不合格 / 销毁 / 召回',
            path: '/quality/events',
            icon: <WarningOutlined />,
            anyPermissions: ['quality:return:manage', 'quality:nonconforming:manage', 'quality:adverse:manage', 'dashboard:view'],
            qrRefs: 'QR-008/019/020/037~045',
            keywords: ['退货', '消毒', '不合格', '销毁', '不良事件', '召回', '风险会商'],
          },
          {
            key: 'quality-advanced',
            label: '质量进阶（停售/复检/追回/评审）',
            path: '/quality/advanced',
            icon: <SafetyCertificateOutlined />,
            anyPermissions: ['quality:doubt:manage', 'gsp_system:doc:manage', 'dashboard:view'],
            qrRefs: 'ZLCX / ZLXX / ZLFJ / TSTZ / QXZHGL222',
            keywords: ['质量查询', '信息台账', '复检通知', '停售通知', '抽样', '重点养护', '器械追回', '年度管理评审'],
          },
        ],
      },
      {
        key: 'qa-archive',
        label: '体系与档案',
        items: [
          {
            key: 'gsp-system',
            label: 'GSP 体系保障',
            path: '/gsp/system',
            icon: <BookOutlined />,
            anyPermissions: ['gsp_system:doc:manage', 'gsp_system:health:manage', 'dashboard:view'],
            qrRefs: 'QR-001~032',
            keywords: ['体系文件', '健康档案', '培训', '设备校准', '内审自查'],
          },
          {
            key: 'gsp-full-archives',
            label: 'GSP 76表归档 / 文档柜 / 检验报告',
            path: '/gsp/full-archives',
            icon: <FileProtectOutlined />,
            anyPermissions: ['gsp_system:doc:manage', 'gsp_system:equipment:manage', 'dashboard:view'],
            qrRefs: 'GSP_* / DOCFOLDER / DOCFILE / GOODJYBG',
            keywords: ['GSP归档', '计量器具', '文件借阅', '企业文档柜', '出厂检验报告', 'CAPA', '满意度'],
          },
          {
            key: 'print-center',
            label: '46 份真实打印模板中心',
            path: '/print/templates',
            icon: <PrinterOutlined />,
            anyPermissions: ['print:template:view', 'print:execute', 'dashboard:view'],
            qrRefs: 'QR-001~046',
            keywords: ['打印', '模板', 'PDF', 'BatchPrint', '批量打印', 'QR-006', 'QR-034'],
          },
        ],
      },
    ],
  },
  {
    key: 'finance',
    shortLabel: '财务',
    label: '财务总账与生产',
    description: '往来账款、复式总账、经营报表与 BOM',
    icon: <DollarOutlined />,
    defaultPath: '/finance/accounting',
    groups: [
      {
        key: 'fin-gl',
        label: '核算与总账',
        items: [
          {
            key: 'finance',
            label: '往来账款与开票',
            path: '/finance/ledger',
            icon: <DollarOutlined />,
            anyPermissions: ['finance:payable:view', 'finance:receivable:view', 'dashboard:view'],
            qrRefs: 'QMJY-05 / 08',
            keywords: ['应收', '应付', '账龄', '收付款', '发票'],
          },
          {
            key: 'finance-accounting',
            label: '财务总账（科目/凭证/三大报表）',
            path: '/finance/accounting',
            icon: <DollarOutlined />,
            anyPermissions: ['finance:payable:view', 'finance:receivable:view', 'dashboard:view'],
            qrRefs: 'CWPZ / 试算平衡 / 三大报表',
            keywords: ['会计科目', '财务凭证', '过账', '结转损益', '资产负债表', '利润表', '现金流量表', '总账', '明细账'],
          },
          {
            key: 'finance-cashier-assets',
            label: '出纳日记账 / 固定资产 / 工资',
            path: '/finance/cashier-assets',
            icon: <DollarOutlined />,
            anyPermissions: ['finance:payable:view', 'finance:receivable:view', 'dashboard:view'],
            qrRefs: 'CWCN / GDZC / GZ',
            keywords: ['出纳', '日记账', '固定资产', '折旧', '工资', '计件工资'],
          },
        ],
      },
      {
        key: 'fin-ops',
        label: '经营与制造',
        items: [
          {
            key: 'reports-center',
            label: '综合报表与期末结转中心',
            path: '/reports/center',
            icon: <BarChartOutlined />,
            anyPermissions: ['report:gsp:view', 'dashboard:view'],
            qrRefs: 'MANARep / LookBill / JieTerm2',
            keywords: ['经理查询', '单据跟踪', '流向表', '滞销表', '期末结转', '反结转', '核算', '快照备份'],
          },
          {
            key: 'production-bom-mrp',
            label: '生产 BOM 递归 / 缺料 / 外协',
            path: '/production/bom-mrp',
            icon: <ApartmentOutlined />,
            anyPermissions: ['warehouse:inventory:view', 'dashboard:view'],
            qrRefs: 'DATA_BOM / SCZL / SCLL / SCRK / GWCK',
            keywords: ['BOM', '递归展开', '缺料分析', 'MRP', '生产制令', '领料', '完工入库', '外协'],
          },
        ],
      },
    ],
  },
  {
    key: 'system',
    shortLabel: '基础',
    label: '基础资料与系统治理',
    description: '主数据档案、组织权限、人力与审计',
    icon: <DatabaseOutlined />,
    defaultPath: '/mdm/products',
    groups: [
      {
        key: 'sys-mdm',
        label: '基础主数据',
        items: [
          {
            key: 'mdm-company',
            label: '本企业证照档案',
            path: '/mdm/company-licenses',
            icon: <SafetyCertificateOutlined />,
            anyPermissions: ['mdm:license:view', 'dashboard:view'],
            keywords: ['本企业', '营业执照', '经营许可证', '备案'],
          },
          {
            key: 'mdm-products',
            label: '器械品种档案',
            path: '/mdm/products',
            icon: <MedicineBoxOutlined />,
            permission: 'mdm:product:view',
            keywords: ['器械', '产品', '注册证', 'UDI', 'DI', '冷链'],
          },
          {
            key: 'mdm-manufacturers',
            label: '生产厂家档案',
            path: '/mdm/manufacturers',
            icon: <HomeOutlined />,
            anyPermissions: ['mdm:manufacturer:view', 'mdm:product:view'],
            keywords: ['厂家', '生产企业', '许可证'],
          },
          {
            key: 'mdm-suppliers',
            label: '供应商档案',
            path: '/mdm/suppliers',
            icon: <ShopOutlined />,
            permission: 'mdm:supplier:view',
            keywords: ['供应商', '供方', '随货同行', '授权'],
          },
          {
            key: 'mdm-customers',
            label: '购货者/客户档案',
            path: '/mdm/customers',
            icon: <UserSwitchOutlined />,
            permission: 'mdm:customer:view',
            keywords: ['客户', '医院', '科研', '账期'],
          },
          {
            key: 'mdm-carriers',
            label: '承运商档案',
            path: '/mdm/carriers',
            icon: <CarOutlined />,
            permission: 'mdm:carrier:view',
            keywords: ['承运商', '物流', '冷链运输'],
          },
          {
            key: 'mdm-warehouses',
            label: '仓库与红黄绿分区',
            path: '/mdm/warehouses',
            icon: <InboxOutlined />,
            anyPermissions: ['mdm:warehouse:view', 'warehouse:inventory:view'],
            keywords: ['仓库', '分区', '待验区', '合格品区', '不合格品区'],
          },
          {
            key: 'mdm-dicts',
            label: '数据字典',
            path: '/mdm/dicts',
            icon: <BookOutlined />,
            anyPermissions: ['system:setting:view', 'mdm:product:view'],
            keywords: ['字典', '储运条件', '单位', '附件类型', '经营范围'],
          },
          {
            key: 'mdm-compliance',
            label: '证照对照与税收编码',
            path: '/mdm/compliance-matrix',
            icon: <SafetyCertificateOutlined />,
            anyPermissions: ['mdm:license:view', 'mdm:product:view'],
            qrRefs: 'ZzDzb / Ssbh',
            keywords: ['证照对照', '税收编码', 'TreeZzDzb', 'SuppZzDzb', 'ClntZzDzb', 'Ssbh'],
          },
        ],
      },
      {
        key: 'sys-org',
        label: '组织与人力',
        items: [
          {
            key: 'departments',
            label: '组织架构与岗位',
            path: '/system/departments',
            icon: <ApartmentOutlined />,
            anyPermissions: ['system:dept:view', 'system:position:view'],
            keywords: ['部门', '岗位', '组织', '架构'],
          },
          {
            key: 'users',
            label: '人员与账号管理',
            path: '/system/users',
            icon: <TeamOutlined />,
            permission: 'system:user:view',
            keywords: ['员工', '账号', '密码', '复核人'],
          },
          {
            key: 'roles',
            label: '角色与白名单权限',
            path: '/system/roles',
            icon: <SafetyCertificateOutlined />,
            permission: 'system:role:view',
            keywords: ['RBAC', '授权', '权限矩阵', '角色'],
          },
          {
            key: 'hr-management',
            label: '人力资源档案与考勤',
            path: '/hr/management',
            icon: <TeamOutlined />,
            anyPermissions: ['gsp_system:health:manage', 'system:user:view', 'dashboard:view'],
            qrRefs: 'WORK_BASE~TimeCard',
            keywords: ['人事', '员工档案', '考勤', '打卡', '请假', '加班', '绩效考核', '奖惩'],
          },
        ],
      },
      {
        key: 'sys-gov',
        label: '系统治理',
        items: [
          {
            key: 'settings',
            label: '系统参数中心',
            path: '/system/settings',
            icon: <SettingOutlined />,
            permission: 'system:setting:view',
            keywords: ['效期', '180', 'FEFO', '温湿度', '免审', '参数'],
          },
          {
            key: 'ops-fda',
            label: '系统治理 / 向导 / 省药监上报',
            path: '/system/ops-fda',
            icon: <SettingOutlined />,
            anyPermissions: ['system:setting:view', 'report:gsp:view', 'dashboard:view'],
            qrRefs: 'SetBillType / StartWizard / BILL_JXFDA',
            keywords: ['初始化向导', '单据规则', '订单重算', '归档快照', '省药监', 'FDA', 'XML'],
          },
          {
            key: 'jinbo-mapping',
            label: '金博 692 表 100% 映射中心',
            path: '/system/jinbo-mapping',
            icon: <DatabaseOutlined />,
            anyPermissions: ['dashboard:view', 'system:setting:view'],
            qrRefs: 'KingboxQXW66 (692/692)',
            keywords: ['金博', '692', '映射', '对照', 'KingboxQXW66'],
          },
          {
            key: 'audit-logs',
            label: '不可篡改审计日志',
            path: '/system/audit-logs',
            icon: <AuditOutlined />,
            permission: 'system:audit:view',
            keywords: ['操作日志', '登录记录', 'diff', '审计'],
          },
        ],
      },
    ],
  },
];

// 向后兼容导出扁平分组形态
export const NAV_CONFIG: NavItemConfig[] = NAV_DOMAINS.map((domain) => ({
  key: `${domain.key}-domain`,
  label: domain.label,
  icon: domain.icon,
  children: domain.groups.flatMap((g) => g.items),
}));

export function flattenNavItems(items: NavItemConfig[] = NAV_CONFIG): NavItemConfig[] {
  const result: NavItemConfig[] = [];
  for (const item of items) {
    if (item.path) result.push(item);
    if (item.children) result.push(...flattenNavItems(item.children));
  }
  return result;
}

export interface NavLookupResult {
  domain: NavDomainConfig;
  group: NavDomainGroup;
  item: NavItemConfig;
}

export function findNavByPath(pathname: string): NavLookupResult | null {
  for (const domain of NAV_DOMAINS) {
    for (const group of domain.groups) {
      for (const item of group.items) {
        if (item.path === pathname) {
          return { domain, group, item };
        }
      }
    }
  }
  // 容错前缀匹配（如未来出现子详情路由）
  for (const domain of NAV_DOMAINS) {
    for (const group of domain.groups) {
      for (const item of group.items) {
        if (item.path && item.path !== '/' && pathname.startsWith(`${item.path}/`)) {
          return { domain, group, item };
        }
      }
    }
  }
  return null;
}

export function findDomainByPath(pathname: string): NavDomainConfig {
  return findNavByPath(pathname)?.domain || NAV_DOMAINS[0];
}
