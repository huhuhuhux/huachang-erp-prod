import { useMemo } from 'react';
import { Button, Card, Col, Empty, List, Row, Skeleton, Space, Tag, Typography } from 'antd';
import {
  AuditOutlined,
  BarChartOutlined,
  CarOutlined,
  CheckCircleOutlined,
  DollarOutlined,
  FileProtectOutlined,
  InboxOutlined,
  MedicineBoxOutlined,
  PrinterOutlined,
  RightOutlined,
  SafetyCertificateOutlined,
  SettingOutlined,
  ShoppingCartOutlined,
  TruckOutlined,
  WarningOutlined,
} from '@ant-design/icons';
import { useQuery } from '@tanstack/react-query';
import { useNavigate } from 'react-router-dom';
import dayjs from 'dayjs';
import { api } from '../api/client';
import { useAuthStore } from '../stores/authStore';
import { FlowStepper, KpiStrip, type FlowStepItem, type KpiItem } from '../components/ui';
import type { DashboardSummary } from '../types';

interface AlertsSummary {
  total_badge: number;
  expiry_near_days: number;
  pending_approvals: number;
  license_blocker_count: number;
  license_warning_count: number;
  expired_batch_count: number;
  near_expiry_batch_count: number;
  abnormal_temp_count: number;
  license_blockers: any[];
  license_warnings: any[];
  expired_batches: any[];
  near_expiry_batches: any[];
  abnormal_temp_logs: any[];
}

interface ManagerOverview {
  purchase_total: string | number;
  sales_total: string | number;
  pos_total: string | number;
  estimated_cogs: string | number;
  estimated_gross_profit: string | number;
  inventory_qty: string | number;
  inventory_value: string | number;
  expired_batches: number;
  near_expiry_batches: number;
  pending_approvals: number;
  ap_balance: string | number;
  ar_balance: string | number;
}

function fmtMoney(v: string | number | undefined): string {
  const n = Number(v || 0);
  if (!Number.isFinite(n)) return '0.00';
  return n.toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
}

export function DashboardPage() {
  const navigate = useNavigate();
  const { user, accountSet, accountSetName, permissions, hasPermission, hasAnyPermission } =
    useAuthStore();

  const { data, isLoading } = useQuery({
    queryKey: ['dashboard-summary', accountSet],
    queryFn: () => api.get<DashboardSummary>('/api/dashboard/summary'),
  });

  const { data: alerts } = useQuery({
    queryKey: ['alerts-summary', accountSet],
    queryFn: () => api.get<AlertsSummary>('/api/alerts/summary', { silentError: true }),
    refetchInterval: 30_000,
  });

  const { data: overview } = useQuery({
    queryKey: ['manager-overview', accountSet],
    queryFn: () => api.get<ManagerOverview>('/api/reports/manager-overview', { silentError: true }),
    refetchInterval: 60_000,
  });

  const isDemo = accountSet === 'demo';

  // 按岗位与权限动态推荐 4 个最高频快捷动作
  const quickActions = useMemo(() => {
    const pos = user?.position_name || '';
    const candidates = [
      {
        label: '待我审批',
        path: '/workflow/tasks',
        icon: <AuditOutlined />,
        show: hasAnyPermission(['workflow:task:view', 'dashboard:view']),
        priority: pos.includes('负责') || pos.includes('质量') ? 10 : 8,
      },
      {
        label: '首营审批四表',
        path: '/first-business/applications',
        icon: <FileProtectOutlined />,
        show: hasAnyPermission(['first_business:product:view', 'first_business:supplier:view']),
        priority: pos.includes('质量') ? 9 : 4,
      },
      {
        label: '采购订单与收验',
        path: '/purchase/orders',
        icon: <ShoppingCartOutlined />,
        show: hasAnyPermission(['purchase:order:view', 'purchase:receive:manage', 'purchase:inspect:manage']),
        priority: pos.includes('采购') || pos.includes('验收') ? 10 : 6,
      },
      {
        label: '批次效期库存',
        path: '/warehouse/inventory',
        icon: <InboxOutlined />,
        show: hasPermission('warehouse:inventory:view'),
        priority: pos.includes('库房') || pos.includes('质量') ? 10 : 7,
      },
      {
        label: '销售 FEFO 出库',
        path: '/sales/outbounds',
        icon: <TruckOutlined />,
        show: hasAnyPermission(['sales:order:view', 'sales:outbound:manage']),
        priority: pos.includes('销售') ? 10 : 5,
      },
      {
        label: '打印模板中心',
        path: '/print/templates',
        icon: <PrinterOutlined />,
        show: hasAnyPermission(['print:template:view', 'dashboard:view']),
        priority: 3,
      },
      {
        label: '系统参数中心',
        path: '/system/settings',
        icon: <SettingOutlined />,
        show: hasPermission('system:setting:view'),
        priority: pos.includes('计算机') || pos.includes('行政') ? 9 : 2,
      },
    ];
    return candidates
      .filter((c) => c.show)
      .sort((a, b) => b.priority - a.priority)
      .slice(0, 4);
  }, [user?.position_name, hasPermission, hasAnyPermission]);

  // 8 步医疗器械 GSP 端到端全景业务流程
  const gspProcessSteps: Array<FlowStepItem & { path: string }> = [
    {
      key: 'step1',
      stepNo: '01',
      label: '首营准入',
      subtitle: 'QR-033~035/042',
      icon: <FileProtectOutlined />,
      path: '/first-business/applications',
    },
    {
      key: 'step2',
      stepNo: '02',
      label: '采购计划/订单',
      subtitle: 'QR-036 / 审批流',
      icon: <ShoppingCartOutlined />,
      path: '/purchase/orders',
    },
    {
      key: 'step3',
      stepNo: '03',
      label: '收货查验入库',
      subtitle: 'QR-007 合格分区',
      icon: <SafetyCertificateOutlined />,
      path: '/purchase/orders',
    },
    {
      key: 'step4',
      stepNo: '04',
      label: '在库养护/效期',
      subtitle: 'QR-013/014 180天',
      icon: <InboxOutlined />,
      count: (alerts?.expired_batch_count ?? 0) + (alerts?.near_expiry_batch_count ?? 0),
      countTone: (alerts?.expired_batch_count ?? 0) > 0 ? 'danger' : 'warning',
      path: '/warehouse/inventory',
    },
    {
      key: 'step5',
      stepNo: '05',
      label: '销售 FEFO/复核',
      subtitle: 'QR-006/012/015',
      icon: <TruckOutlined />,
      path: '/sales/outbounds',
    },
    {
      key: 'step6',
      stepNo: '06',
      label: '运输签收/售后',
      subtitle: 'QR-016 / QR-018',
      icon: <CarOutlined />,
      path: '/sales/shipping-aftersales',
    },
    {
      key: 'step7',
      stepNo: '07',
      label: '质量退换/召回',
      subtitle: 'QR-008/019/037~045',
      icon: <WarningOutlined />,
      path: '/quality/events',
    },
    {
      key: 'step8',
      stepNo: '08',
      label: '财务总账/报表',
      subtitle: '凭证 / 三大报表',
      icon: <DollarOutlined />,
      path: '/finance/accounting',
    },
  ];

  // 合并实时风险行动清单
  const actionItems = useMemo(() => {
    const list: Array<{
      key: string;
      severity: 'error' | 'warning' | 'info';
      title: string;
      desc: string;
      actionLabel: string;
      path: string;
    }> = [];

    if ((alerts?.pending_approvals ?? 0) > 0) {
      list.push({
        key: 'pending-wf',
        severity: 'info',
        title: `有 ${alerts?.pending_approvals} 张单据等待您审批`,
        desc: '前往统一审批与待办中心处理，支持查看上下游流程',
        actionLabel: '立即审批',
        path: '/workflow/tasks',
      });
    }
    for (const b of (alerts?.expired_batches || []).slice(0, 3)) {
      list.push({
        key: `exp-${b.batch_no}-${b.product_name}`,
        severity: 'error',
        title: `[已过期] ${b.product_name} · 批号 ${b.batch_no}`,
        desc: `效期 ${b.expiry_date}（${b.label}）· 在库 ${b.qty_on_hand}（已触发出库硬拦截）`,
        actionLabel: '处置批次',
        path: '/warehouse/inventory',
      });
    }
    for (const t of (alerts?.abnormal_temp_logs || []).slice(0, 2)) {
      list.push({
        key: `tmp-${t.log_date}-${t.warehouse_name}`,
        severity: 'error',
        title: `[温湿度越界] ${t.warehouse_name} · ${t.temp_c}℃ / ${t.humidity_pct}%`,
        desc: `${t.log_date} ${t.period} · ${t.abnormal_note || '请及时核查调控措施'}`,
        actionLabel: '核查记录',
        path: '/warehouse/temp-maintain',
      });
    }
    for (const l of (alerts?.license_blockers || []).slice(0, 2)) {
      list.push({
        key: `lic-b-${l.entity_name}-${l.message}`,
        severity: 'error',
        title: `[证照过期] ${l.entity_name}`,
        desc: l.message,
        actionLabel: '更新证照',
        path: l.action_route || '/mdm/company-licenses',
      });
    }
    for (const b of (alerts?.near_expiry_batches || []).slice(0, 3)) {
      list.push({
        key: `near-${b.batch_no}-${b.product_name}`,
        severity: 'warning',
        title: `[近效期] ${b.product_name} · 批号 ${b.batch_no}`,
        desc: `效期 ${b.expiry_date}（${b.label}）· 在库 ${b.qty_on_hand}`,
        actionLabel: '查看预警',
        path: '/warehouse/inventory',
      });
    }
    for (const l of (alerts?.license_warnings || []).slice(0, 2)) {
      list.push({
        key: `lic-w-${l.entity_name}-${l.message}`,
        severity: 'warning',
        title: `[证照临期] ${l.entity_name}`,
        desc: l.message,
        actionLabel: '查看证照',
        path: l.action_route || '/mdm/company-licenses',
      });
    }
    return list;
  }, [alerts]);

  if (isLoading || !data) {
    return (
      <Card>
        <Skeleton active paragraph={{ rows: 9 }} />
      </Card>
    );
  }

  const pendingApprovals = alerts?.pending_approvals ?? data.stats.pending_approvals ?? 0;
  const expiredCount = alerts?.expired_batch_count ?? overview?.expired_batches ?? 0;
  const nearExpiryCount = alerts?.near_expiry_batch_count ?? overview?.near_expiry_batches ?? 0;
  const licBlocker = alerts?.license_blocker_count ?? data.stats.license_blockers ?? 0;
  const licWarning = alerts?.license_warning_count ?? data.stats.license_warnings ?? 0;

  const kpiItems: KpiItem[] = [
    {
      key: 'pending',
      label: '待我审批单据',
      value: pendingApprovals,
      suffix: '张',
      tone: pendingApprovals > 0 ? 'info' : 'neutral',
      icon: <AuditOutlined />,
      hint: '点击进入统一审批与待办中心',
      onClick: () => navigate('/workflow/tasks'),
    },
    {
      key: 'expired',
      label: '已过期批次（红警）',
      value: expiredCount,
      suffix: '批',
      tone: expiredCount > 0 ? 'danger' : 'success',
      icon: <WarningOutlined />,
      hint: expiredCount > 0 ? '出库已自动触发 422 硬拦截' : '当前无过期在库批次',
      onClick: () => navigate('/warehouse/inventory'),
    },
    {
      key: 'near',
      label: `近效期 ≤${alerts?.expiry_near_days ?? 180} 天（黄警）`,
      value: nearExpiryCount,
      suffix: '批',
      tone: nearExpiryCount > 0 ? 'warning' : 'success',
      icon: <InboxOutlined />,
      hint: '对齐 QMJY-07-A 6 个月预警标准',
      onClick: () => navigate('/warehouse/inventory'),
    },
    {
      key: 'license',
      label: '证照到期 / 过期预警',
      value: licBlocker + licWarning,
      suffix: '项',
      tone: licBlocker > 0 ? 'danger' : licWarning > 0 ? 'warning' : 'success',
      icon: <SafetyCertificateOutlined />,
      hint: `过期阻断 ${licBlocker} 项 · 临期提醒 ${licWarning} 项`,
      onClick: () => navigate('/mdm/company-licenses'),
    },
    {
      key: 'inventory',
      label: '当前在库货值',
      value: `¥${fmtMoney(overview?.inventory_value)}`,
      tone: 'primary',
      icon: <MedicineBoxOutlined />,
      hint: `合计 ${Number(overview?.inventory_qty ?? 0).toLocaleString('zh-CN')} 件 · 品种 ${data.stats.product_count ?? 0} 个`,
      onClick: () => navigate('/warehouse/inventory'),
    },
    {
      key: 'sales',
      label: '累计销售与预估毛利',
      value: `¥${fmtMoney(Number(overview?.sales_total ?? 0) + Number(overview?.pos_total ?? 0))}`,
      tone: 'teal',
      icon: <BarChartOutlined />,
      hint: `预估毛利 ¥${fmtMoney(overview?.estimated_gross_profit)} · 采购 ¥${fmtMoney(overview?.purchase_total)}`,
      onClick: () => navigate('/reports/center'),
    },
  ];

  return (
    <Space direction="vertical" size={14} style={{ width: '100%' }}>
      {/* 1. 岗位定制欢迎栏 */}
      <div
        style={{
          borderRadius: 12,
          padding: '20px 24px',
          background: isDemo
            ? 'linear-gradient(135deg, #9a3412 0%, #c2410c 52%, #d97706 100%)'
            : 'linear-gradient(135deg, #082f40 0%, #0d5c75 58%, #0d9488 100%)',
          color: '#ffffff',
          boxShadow: '0 4px 16px rgba(13, 92, 117, 0.14)',
        }}
      >
        <Row justify="space-between" align="middle" gutter={[16, 14]}>
          <Col>
            <Space size={8} style={{ marginBottom: 6 }} wrap>
              <Tag
                color={isDemo ? 'gold' : 'rgba(255,255,255,0.2)'}
                style={{
                  color: isDemo ? '#78350f' : '#ffffff',
                  border: 'none',
                  margin: 0,
                  fontWeight: 600,
                }}
              >
                {accountSetName}
              </Tag>
              <Tag
                style={{
                  background: 'rgba(255,255,255,0.16)',
                  color: '#ffffff',
                  border: '1px solid rgba(255,255,255,0.25)',
                  margin: 0,
                }}
              >
                已授权 {permissions.length} 项白名单权限
              </Tag>
              <span style={{ fontSize: 12, color: 'rgba(255,255,255,0.78)' }}>
                {dayjs().format('YYYY年MM月DD日 dddd')}
              </span>
            </Space>
            <Typography.Title level={3} style={{ color: '#fff', margin: 0, fontSize: 21 }}>
              你好，{user?.real_name}（{user?.position_name || user?.username}）
            </Typography.Title>
            <Typography.Text style={{ color: 'rgba(255,255,255,0.85)', fontSize: 13 }}>
              {String(data.policy.company_name || '深圳市华畅医疗创新有限公司')} · 合格供方 {data.stats.supplier_count ?? 0} 家 · 合格购方 {data.stats.customer_count ?? 0} 家
            </Typography.Text>
          </Col>
          <Col>
            <Space wrap size={8}>
              {quickActions.map((act) => (
                <Button
                  key={act.path}
                  icon={act.icon}
                  onClick={() => navigate(act.path)}
                  style={{
                    background: 'rgba(255,255,255,0.95)',
                    borderColor: 'transparent',
                    color: isDemo ? '#9a3412' : '#083a4a',
                    fontWeight: 600,
                  }}
                >
                  {act.label}
                </Button>
              ))}
            </Space>
          </Col>
        </Row>
      </div>

      {/* 2. 6 张真实数据驱动 KPI 卡片 */}
      <KpiStrip items={kpiItems} colSpan={{ xs: 12, sm: 12, md: 8, lg: 8, xl: 4 }} />

      {/* 3. 可点击的医疗器械 GSP 端到端 8 步全景业务流程图 */}
      <Card
        size="small"
        style={{ borderRadius: 12, borderColor: '#e5e9f0' }}
        title={
          <Space size={8}>
            <SafetyCertificateOutlined style={{ color: '#0d5c75' }} />
            <span style={{ fontWeight: 700, fontSize: 14 }}>
              医疗器械 GSP 端到端全景业务流程
            </span>
            <Tag color="cyan" style={{ margin: 0, fontWeight: 400, fontSize: 11 }}>
              点击任意环节直达对应业务模块
            </Tag>
          </Space>
        }
        extra={
          <Button
            type="link"
            size="small"
            onClick={() => navigate('/reports/traceability')}
          >
            UDI / 批号全链路追溯 <RightOutlined />
          </Button>
        }
      >
        <FlowStepper
          steps={gspProcessSteps}
          onSelect={(key) => {
            const target = gspProcessSteps.find((s) => s.key === key);
            if (target) navigate(target.path);
          }}
        />
      </Card>

      {/* 4. 实时风险行动清单 + 合规策略条与最近审计动态 */}
      <Row gutter={[14, 14]}>
        <Col xs={24} lg={13}>
          <Card
            style={{ borderRadius: 12, borderColor: '#e5e9f0', height: '100%' }}
            title={
              <Space size={8}>
                <WarningOutlined style={{ color: actionItems.length > 0 ? '#dc2626' : '#059669' }} />
                <span style={{ fontWeight: 700 }}>实时风险与待办行动清单</span>
                {actionItems.length > 0 ? (
                  <Tag color="red" style={{ margin: 0 }}>{alerts?.total_badge ?? actionItems.length} 项待处置</Tag>
                ) : (
                  <Tag color="green" style={{ margin: 0 }}>全部合规正常</Tag>
                )}
              </Space>
            }
            extra={
              <Button type="link" size="small" onClick={() => navigate('/warehouse/inventory')}>
                前往库存效期中心 <RightOutlined />
              </Button>
            }
          >
            {actionItems.length === 0 ? (
              <Empty
                image={Empty.PRESENTED_IMAGE_SIMPLE}
                description={
                  <Space direction="vertical" size={4}>
                    <span style={{ color: '#059669', fontWeight: 600 }}>
                      <CheckCircleOutlined style={{ marginRight: 6 }} />
                      当前账套无过期批次、临期预警、证照阻断、温湿度异常或待审批单据
                    </span>
                    <span style={{ fontSize: 12, color: '#64748b' }}>
                      系统每 30 秒自动巡检 5 类 GSP 合规状态
                    </span>
                  </Space>
                }
              />
            ) : (
              <List
                size="small"
                dataSource={actionItems}
                renderItem={(item) => {
                  const palette =
                    item.severity === 'error'
                      ? { bg: '#fef2f2', border: '#fecaca', tagColor: 'red', tagText: '紧急' }
                      : item.severity === 'warning'
                        ? { bg: '#fffbeb', border: '#fde68a', tagColor: 'orange', tagText: '预警' }
                        : { bg: '#f0f9ff', border: '#bae6fd', tagColor: 'blue', tagText: '待办' };
                  return (
                    <List.Item
                      style={{
                        background: palette.bg,
                        border: `1px solid ${palette.border}`,
                        borderRadius: 8,
                        padding: '9px 12px',
                        marginBottom: 8,
                      }}
                      actions={[
                        <Button
                          key="act"
                          type="link"
                          size="small"
                          danger={item.severity === 'error'}
                          onClick={() => navigate(item.path)}
                          style={{ fontWeight: 600 }}
                        >
                          {item.actionLabel} <RightOutlined />
                        </Button>,
                      ]}
                    >
                      <List.Item.Meta
                        title={
                          <Space size={6}>
                            <Tag color={palette.tagColor} style={{ margin: 0, fontSize: 11 }}>
                              {palette.tagText}
                            </Tag>
                            <Typography.Text strong style={{ fontSize: 13 }}>
                              {item.title}
                            </Typography.Text>
                          </Space>
                        }
                        description={
                          <span style={{ fontSize: 12, color: '#475569' }}>{item.desc}</span>
                        }
                      />
                    </List.Item>
                  );
                }}
              />
            )}
          </Card>
        </Col>

        <Col xs={24} lg={11}>
          <Space direction="vertical" size={14} style={{ width: '100%' }}>
            <Card
              size="small"
              style={{ borderRadius: 12, borderColor: '#e5e9f0' }}
              title={<span style={{ fontWeight: 700 }}>核心 GSP 合规策略（单一真相源）</span>}
              extra={
                hasPermission('system:setting:view') && (
                  <Button type="link" size="small" onClick={() => navigate('/system/settings')}>
                    配置 <RightOutlined />
                  </Button>
                )
              }
            >
              <Row gutter={[8, 8]}>
                {[
                  { label: '近效期预警', value: `${String(data.policy.expiry_near_days ?? 180)} 天`, color: 'gold' },
                  { label: '过期出库拦截', value: data.policy.expiry_block_outbound ? '硬拦截' : '关闭', color: data.policy.expiry_block_outbound ? 'green' : 'red' },
                  { label: 'FEFO 先到期先出', value: data.policy.outbound_fefo_enabled ? '已开启' : '关闭', color: data.policy.outbound_fefo_enabled ? 'cyan' : 'default' },
                  { label: '空审批流免审', value: data.policy.workflow_empty_auto_pass ? '直通' : '阻断', color: data.policy.workflow_empty_auto_pass ? 'green' : 'orange' },
                  { label: '常温温度范围', value: `${String(data.policy.temp_min_c ?? 10)}~${String(data.policy.temp_max_c ?? 30)}℃`, color: 'blue' },
                  { label: '常温湿度范围', value: `${String(data.policy.humidity_min_pct ?? 20)}~${String(data.policy.humidity_max_pct ?? 80)}%`, color: 'blue' },
                ].map((p) => (
                  <Col xs={12} key={p.label}>
                    <div
                      style={{
                        padding: '8px 10px',
                        borderRadius: 7,
                        background: '#f8fafc',
                        border: '1px solid #e5e9f0',
                        display: 'flex',
                        justifyContent: 'space-between',
                        alignItems: 'center',
                        fontSize: 12,
                      }}
                    >
                      <span style={{ color: '#475569' }}>{p.label}</span>
                      <Tag color={p.color} style={{ margin: 0, fontWeight: 600, fontSize: 11 }} className="hc-num">
                        {p.value}
                      </Tag>
                    </div>
                  </Col>
                ))}
              </Row>
            </Card>

            <Card
              size="small"
              style={{ borderRadius: 12, borderColor: '#e5e9f0' }}
              title={<span style={{ fontWeight: 700 }}>最近安全与操作审计动态</span>}
              extra={
                hasPermission('system:audit:view') && (
                  <Button type="link" size="small" onClick={() => navigate('/system/audit-logs')}>
                    全部 <RightOutlined />
                  </Button>
                )
              }
            >
              {!hasPermission('system:audit:view') ? (
                <div style={{ padding: '20px 10px', textAlign: 'center', color: '#64748b', fontSize: 12.5 }}>
                  <SafetyCertificateOutlined style={{ fontSize: 22, color: '#94a3b8', marginBottom: 6, display: 'block' }} />
                  当前角色无审计日志查看权限（白名单 RBAC 生效中）
                </div>
              ) : (
                <List
                  size="small"
                  dataSource={(data.recent_audits || []).slice(0, 5)}
                  locale={{ emptyText: '暂无审计记录' }}
                  renderItem={(log) => (
                    <List.Item style={{ padding: '7px 0' }}>
                      <List.Item.Meta
                        title={
                          <Space size={6}>
                            <Typography.Text strong style={{ fontSize: 12.5 }}>
                              {log.real_name || log.username}
                            </Typography.Text>
                            <Tag
                              color={log.action.includes('FAIL') || log.action === 'DELETE' ? 'red' : 'blue'}
                              style={{ margin: 0, fontSize: 11 }}
                            >
                              {log.action}
                            </Tag>
                            <Tag style={{ margin: 0, fontSize: 11 }}>{log.resource}</Tag>
                          </Space>
                        }
                        description={
                          <span className="hc-num" style={{ fontSize: 11.5, color: '#64748b' }}>
                            {dayjs(log.created_at).format('YYYY-MM-DD HH:mm:ss')}
                          </span>
                        }
                      />
                    </List.Item>
                  )}
                />
              )}
            </Card>
          </Space>
        </Col>
      </Row>
    </Space>
  );
}
