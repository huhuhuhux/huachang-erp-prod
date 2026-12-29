import { useEffect, useMemo, useState } from 'react';
import {
  Alert,
  App as AntApp,
  Avatar,
  Badge,
  Breadcrumb,
  Button,
  Card,
  Col,
  Divider,
  Drawer,
  Dropdown,
  Empty,
  List,
  Modal,
  Row,
  Space,
  Statistic,
  Tag,
  Tooltip,
  Typography,
} from 'antd';
import type { MenuProps } from 'antd';
import {
  AuditOutlined,
  BellOutlined,
  CloseOutlined,
  ColumnHeightOutlined,
  ExperimentOutlined,
  LogoutOutlined,
  MenuFoldOutlined,
  MenuUnfoldOutlined,
  RightOutlined,
  SafetyOutlined,
  SearchOutlined,
  StarFilled,
  StarOutlined,
  UserOutlined,
  WarningOutlined,
} from '@ant-design/icons';
import { Outlet, useLocation, useNavigate } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import dayjs from 'dayjs';
import {
  NAV_DOMAINS,
  findNavByPath,
  type NavDomainConfig,
  type NavItemConfig,
} from '../config/navigation';
import { useAuthStore } from '../stores/authStore';
import { useUiStore } from '../stores/uiStore';
import { CommandPalette } from '../components/CommandPalette';
import { api } from '../api/client';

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

export function AppLayout() {
  const navigate = useNavigate();
  const location = useLocation();
  const { message } = AntApp.useApp();
  const {
    user,
    accountSet,
    accountSetName,
    permissions,
    hasPermission,
    hasAnyPermission,
    clearAuth,
  } = useAuthStore();
  const {
    density,
    toggleDensity,
    subSiderCollapsed,
    toggleSubSiderCollapsed,
    setSubSiderCollapsed,
    openTabs,
    pinnedPaths,
    visitTab,
    closeTab,
    closeOtherTabs,
    togglePin,
  } = useUiStore();

  const [cmdOpen, setCmdOpen] = useState(false);
  const [alertOpen, setAlertOpen] = useState(false);
  const [loginAlertOpen, setLoginAlertOpen] = useState(false);

  const isDemo = accountSet === 'demo';

  const { data: alerts } = useQuery({
    queryKey: ['alerts-summary', accountSet],
    queryFn: () => api.get<AlertsSummary>('/api/alerts/summary', { silentError: true }),
    refetchInterval: 30_000,
  });

  // 过滤当前账号有权访问的 7 大业务域与域内页面
  const visibleDomains = useMemo<NavDomainConfig[]>(() => {
    const canSee = (item: NavItemConfig) => {
      if (item.permission) return hasPermission(item.permission);
      if (item.anyPermissions) return hasAnyPermission(item.anyPermissions);
      return true;
    };

    return NAV_DOMAINS.map((domain) => {
      const groups = domain.groups
        .map((g) => ({ ...g, items: g.items.filter(canSee) }))
        .filter((g) => g.items.length > 0);
      const firstPath = groups[0]?.items[0]?.path || domain.defaultPath;
      return { ...domain, defaultPath: firstPath, groups };
    }).filter((d) => d.groups.length > 0);
  }, [hasPermission, hasAnyPermission]);

  const currentMatch = useMemo(() => findNavByPath(location.pathname), [location.pathname]);
  const activeDomain = useMemo(() => {
    if (currentMatch) {
      return visibleDomains.find((d) => d.key === currentMatch.domain.key) || visibleDomains[0];
    }
    return visibleDomains[0];
  }, [currentMatch, visibleDomains]);

  // 自动记录当前路由到工作区多标签栏与最近访问
  useEffect(() => {
    if (currentMatch?.item.path) {
      visitTab(currentMatch.item.path, currentMatch.item.label);
    }
  }, [currentMatch?.item.path, currentMatch?.item.label, visitTab]);

  // 收藏的常用页面（仅保留当前角色有权访问的）
  const pinnedItems = useMemo(() => {
    const lookup = new Map<string, NavItemConfig>();
    for (const d of visibleDomains) {
      for (const g of d.groups) {
        for (const item of g.items) {
          if (item.path) lookup.set(item.path, item);
        }
      }
    }
    return pinnedPaths.map((p) => lookup.get(p)).filter((x): x is NavItemConfig => !!x);
  }, [visibleDomains, pinnedPaths]);

  // 登录后自动弹出预警提醒卡片（当日已点“今日不再弹出”则跳过）
  useEffect(() => {
    if (!alerts || alerts.total_badge <= 0) return;
    const dismissKey = `hc-alert-dismiss-${accountSet}-${user?.id}-${dayjs().format('YYYY-MM-DD')}`;
    const shownSessionKey = `hc-alert-shown-${accountSet}-${user?.id}`;
    if (localStorage.getItem(dismissKey) === '1' || sessionStorage.getItem(shownSessionKey) === '1') {
      return;
    }
    sessionStorage.setItem(shownSessionKey, '1');
    setLoginAlertOpen(true);
  }, [alerts, accountSet, user?.id]);

  // Ctrl+K / Cmd+K 全局命令面板
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setCmdOpen((prev) => !prev);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const handleLogout = async () => {
    try {
      await api.post('/api/auth/logout', undefined, { silentError: true });
    } catch {
      // ignore
    }
    sessionStorage.removeItem(`hc-alert-shown-${accountSet}-${user?.id}`);
    clearAuth();
    message.success('已安全退出登录');
    navigate('/login');
  };

  const dismissToday = () => {
    const dismissKey = `hc-alert-dismiss-${accountSet}-${user?.id}-${dayjs().format('YYYY-MM-DD')}`;
    localStorage.setItem(dismissKey, '1');
    setLoginAlertOpen(false);
  };

  const handleDomainClick = (domain: NavDomainConfig) => {
    if (subSiderCollapsed) setSubSiderCollapsed(false);
    if (activeDomain?.key !== domain.key) {
      navigate(domain.defaultPath);
    }
  };

  const handleCloseTab = (path: string, e: React.MouseEvent) => {
    e.stopPropagation();
    const fallback = closeTab(path);
    if (path === location.pathname && fallback) {
      navigate(fallback);
    }
  };

  const userMenu: MenuProps['items'] = [
    {
      key: 'info',
      disabled: true,
      label: (
        <div style={{ padding: '4px 0' }}>
          <div style={{ fontWeight: 600, color: '#0f172a' }}>
            {user?.real_name}（{user?.employee_no}）
          </div>
          <div style={{ fontSize: 12, color: '#64748b' }}>
            {user?.department_name || '未分配部门'} · {user?.position_name || '未分配岗位'}
          </div>
          <div style={{ fontSize: 12, color: '#0d5c75', marginTop: 2 }}>
            白名单权限点：{permissions.length} 项
          </div>
        </div>
      ),
    },
    { type: 'divider' },
    {
      key: 'toggle-density',
      icon: <ColumnHeightOutlined />,
      label: `切换表格密度（当前：${density === 'small' ? '紧凑' : '舒适'}）`,
      onClick: toggleDensity,
    },
    {
      key: 'switch-account-set',
      icon: <ExperimentOutlined />,
      label: '返回登录页切换账套',
      onClick: handleLogout,
    },
    { key: 'logout', icon: <LogoutOutlined />, danger: true, label: '退出登录', onClick: handleLogout },
  ];

  const totalBadge = alerts?.total_badge ?? 0;
  const blockerCount = (alerts?.expired_batch_count ?? 0) + (alerts?.license_blocker_count ?? 0);
  const currentIsPinned = currentMatch?.item.path ? pinnedPaths.includes(currentMatch.item.path) : false;

  return (
    <div style={{ display: 'flex', minHeight: '100vh', background: 'var(--hc-bg)' }}>
      {/* 1. 最左侧 72px 深色主域图标轨 */}
      <aside className={`hc-rail ${isDemo ? 'hc-rail-demo' : 'hc-rail-prod'}`}>
        <div
          onClick={() => navigate('/dashboard')}
          title="华畅医疗 GSP/ERP — 返回工作台"
          style={{
            width: 40,
            height: 40,
            borderRadius: 11,
            background: isDemo
              ? 'linear-gradient(135deg, #f59e0b 0%, #d97706 100%)'
              : 'linear-gradient(135deg, #0d9488 0%, #0d5c75 100%)',
            color: '#fff',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            fontWeight: 700,
            fontSize: 17,
            marginBottom: 16,
            cursor: 'pointer',
            boxShadow: '0 4px 12px rgba(0,0,0,0.22)',
          }}
        >
          华
        </div>

        <div style={{ flex: 1, width: '100%', display: 'flex', flexDirection: 'column', alignItems: 'center', overflowY: 'auto' }}>
          {visibleDomains.map((domain) => {
            const isActive = activeDomain?.key === domain.key;
            return (
              <Tooltip key={domain.key} title={domain.label} placement="right">
                <div
                  className={`hc-rail-item ${isActive ? 'active' : ''}`}
                  onClick={() => handleDomainClick(domain)}
                >
                  {domain.icon}
                  <span>{domain.shortLabel}</span>
                </div>
              </Tooltip>
            );
          })}
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 6, paddingTop: 8 }}>
          <Tooltip title="全局搜索命令 (Ctrl+K)" placement="right">
            <div className="hc-rail-item" onClick={() => setCmdOpen(true)} style={{ marginBottom: 0 }}>
              <SearchOutlined style={{ fontSize: 16 }} />
              <span>搜索</span>
            </div>
          </Tooltip>
        </div>
      </aside>

      {/* 2. 域内分组次级侧栏（224px，可收起） */}
      <aside className={`hc-subsider ${subSiderCollapsed ? 'collapsed' : ''}`}>
        <div
          style={{
            height: 56,
            padding: '0 14px',
            borderBottom: '1px solid #f1f5f9',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            flexShrink: 0,
          }}
        >
          <div style={{ minWidth: 0 }}>
            <div style={{ fontWeight: 700, fontSize: 14, color: '#0f172a', lineHeight: 1.25 }}>
              {activeDomain?.label || '华畅医疗 GSP/ERP'}
            </div>
            <div style={{ fontSize: 11, color: '#64748b', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
              {activeDomain?.description || '合规经营管理系统'}
            </div>
          </div>
          <Tooltip title="收起菜单">
            <Button
              type="text"
              size="small"
              icon={<MenuFoldOutlined />}
              onClick={toggleSubSiderCollapsed}
            />
          </Tooltip>
        </div>

        <div className="hc-subsider-scroll">
          {/* 收藏常用页快速入口 */}
          {pinnedItems.length > 0 && (
            <div style={{ marginBottom: 6 }}>
              <div className="hc-sub-group-title" style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
                <StarFilled style={{ color: '#f59e0b', fontSize: 11 }} />
                <span>常用收藏</span>
              </div>
              {pinnedItems.map((item) => {
                const isActive = location.pathname === item.path;
                return (
                  <div
                    key={`pin-${item.key}`}
                    className={`hc-sub-item ${isActive ? 'active' : ''}`}
                    onClick={() => item.path && navigate(item.path)}
                    style={{ fontSize: 12.5, padding: '5px 10px' }}
                  >
                    <span style={{ display: 'flex', alignItems: 'center', gap: 7, minWidth: 0 }}>
                      <span style={{ opacity: 0.78, fontSize: 13 }}>{item.icon}</span>
                      <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                        {item.label}
                      </span>
                    </span>
                    <StarFilled
                      className="hc-sub-pin pinned"
                      onClick={(e) => {
                        e.stopPropagation();
                        if (item.path) togglePin(item.path);
                      }}
                    />
                  </div>
                );
              })}
              <Divider style={{ margin: '8px 0 4px' }} />
            </div>
          )}

          {/* 当前业务域内的分组导航 */}
          {activeDomain?.groups.map((group) => (
            <div key={group.key}>
              <div className="hc-sub-group-title">{group.label}</div>
              {group.items.map((item) => {
                const isActive = location.pathname === item.path;
                const isPinned = item.path ? pinnedPaths.includes(item.path) : false;
                return (
                  <div
                    key={item.key}
                    className={`hc-sub-item ${isActive ? 'active' : ''}`}
                    onClick={() => item.path && navigate(item.path)}
                    title={item.qrRefs ? `${item.label}（${item.qrRefs}）` : item.label}
                  >
                    <span style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
                      <span style={{ opacity: 0.85, fontSize: 14, flexShrink: 0 }}>{item.icon}</span>
                      <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                        {item.label}
                      </span>
                    </span>
                    {item.path && (
                      <span
                        className={`hc-sub-pin ${isPinned ? 'pinned' : ''}`}
                        onClick={(e) => {
                          e.stopPropagation();
                          togglePin(item.path!);
                        }}
                        title={isPinned ? '取消收藏' : '收藏到常用'}
                      >
                        {isPinned ? <StarFilled /> : <StarOutlined />}
                      </span>
                    )}
                  </div>
                );
              })}
            </div>
          ))}
        </div>
      </aside>

      {/* 3. 右侧主内容区域 */}
      <div style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column' }}>
        {isDemo && (
          <div className="hc-demo-banner">
            <ExperimentOutlined />
            <span>
              当前处于 <strong>非正式演示账套 (huachang_erp_demo)</strong>，所有操作与正式账套物理隔离，不会污染真实业务！
            </span>
          </div>
        )}

        {/* 紧凑顶部工具栏 */}
        <header
          style={{
            height: 56,
            padding: '0 18px',
            background: '#ffffff',
            borderBottom: '1px solid var(--hc-border)',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            position: 'sticky',
            top: 0,
            zIndex: 15,
            gap: 12,
          }}
        >
          <div style={{ flex: 1, minWidth: 0, display: 'flex', alignItems: 'center', gap: 6, overflow: 'hidden' }}>
            {subSiderCollapsed && (
              <Tooltip title="展开子菜单">
                <Button
                  type="text"
                  icon={<MenuUnfoldOutlined />}
                  onClick={toggleSubSiderCollapsed}
                  style={{ flexShrink: 0 }}
                />
              </Tooltip>
            )}
            <Breadcrumb
              items={[
                { title: activeDomain?.shortLabel || '工作台' },
                ...(currentMatch
                  ? [
                      { title: currentMatch.group.label },
                      {
                        title: (
                          <span style={{ color: '#0f172a', fontWeight: 600 }}>
                            {currentMatch.item.label}
                          </span>
                        ),
                      },
                    ]
                  : []),
              ]}
              style={{
                fontSize: 13,
                whiteSpace: 'nowrap',
                overflow: 'hidden',
                textOverflow: 'ellipsis',
                minWidth: 0,
              }}
            />
            {currentMatch?.item.path && (
              <Tooltip title={currentIsPinned ? '取消收藏' : '收藏到常用'}>
                <Button
                  type="text"
                  size="small"
                  style={{ flexShrink: 0 }}
                  icon={
                    currentIsPinned ? (
                      <StarFilled style={{ color: '#f59e0b' }} />
                    ) : (
                      <StarOutlined style={{ color: '#94a3b8' }} />
                    )
                  }
                  onClick={() => togglePin(currentMatch.item.path!)}
                />
              </Tooltip>
            )}
          </div>

          <Space size={8} style={{ flexShrink: 0 }}>
            <Tag
              color={isDemo ? 'orange' : 'cyan'}
              icon={isDemo ? <ExperimentOutlined /> : <SafetyOutlined />}
              style={{ margin: 0, padding: '2px 8px', fontSize: 12, fontWeight: 600, borderRadius: 6, whiteSpace: 'nowrap' }}
            >
              {accountSetName}
            </Tag>

            <Button
              onClick={() => setCmdOpen(true)}
              icon={<SearchOutlined />}
              style={{
                color: '#64748b',
                borderRadius: 8,
                background: '#f8fafc',
                borderColor: '#e5e9f0',
                width: 176,
                display: 'flex',
                justifyContent: 'space-between',
                alignItems: 'center',
              }}
            >
              <span style={{ flex: 1, textAlign: 'left', fontSize: 12.5 }}>搜索页面...</span>
              <span className="hc-kbd">Ctrl+K</span>
            </Button>

            <Tooltip title={`界面密度切换（当前：${density === 'small' ? '紧凑 · 一屏多看' : '舒适'}）`}>
              <Button
                type={density === 'small' ? 'primary' : 'default'}
                ghost={density === 'small'}
                icon={<ColumnHeightOutlined />}
                onClick={toggleDensity}
                style={{ fontSize: 12, whiteSpace: 'nowrap' }}
              >
                {density === 'small' ? '紧凑' : '舒适'}
              </Button>
            </Tooltip>

            <Tooltip title="查看 5 类实时合规预警（过期/近效期/证照/温湿度/待审批）">
              <div
                onClick={() => setAlertOpen(true)}
                className="hc-num"
                style={{
                  display: 'inline-flex',
                  alignItems: 'center',
                  gap: 6,
                  padding: '4px 10px',
                  borderRadius: 999,
                  cursor: 'pointer',
                  fontSize: 12,
                  fontWeight: 600,
                  whiteSpace: 'nowrap',
                  border: `1px solid ${blockerCount > 0 ? '#fecaca' : totalBadge > 0 ? '#fde68a' : '#a7f3d0'}`,
                  background: blockerCount > 0 ? '#fef2f2' : totalBadge > 0 ? '#fffbeb' : '#ecfdf5',
                  color: blockerCount > 0 ? '#b91c1c' : totalBadge > 0 ? '#b45309' : '#047857',
                }}
              >
                <span
                  style={{
                    width: 7,
                    height: 7,
                    borderRadius: '50%',
                    background: blockerCount > 0 ? '#dc2626' : totalBadge > 0 ? '#d97706' : '#059669',
                    flexShrink: 0,
                  }}
                />
                <BellOutlined style={{ fontSize: 13 }} />
                <span>{totalBadge > 0 ? `预警 ${totalBadge}` : '合规正常'}</span>
              </div>
            </Tooltip>

            <Dropdown menu={{ items: userMenu }} placement="bottomRight">
              <Space style={{ cursor: 'pointer', padding: '3px 6px', borderRadius: 8, whiteSpace: 'nowrap' }}>
                <Avatar
                  size={30}
                  style={{ backgroundColor: isDemo ? '#d97706' : '#0d5c75', flexShrink: 0 }}
                  icon={<UserOutlined />}
                >
                  {user?.real_name?.slice(-1)}
                </Avatar>
                <div style={{ lineHeight: 1.2, whiteSpace: 'nowrap' }}>
                  <div style={{ fontSize: 12.5, fontWeight: 600, color: '#0f172a' }}>
                    {user?.real_name}
                  </div>
                  <div style={{ fontSize: 11, color: '#64748b' }}>
                    {user?.position_name || user?.username}
                  </div>
                </div>
              </Space>
            </Dropdown>
          </Space>
        </header>

        {/* 36px 工作区多标签栏 */}
        <div className="hc-tabbar">
          <div className="hc-tabbar-scroll">
            {openTabs.map((tab) => {
              const isActive = location.pathname === tab.path;
              return (
                <div
                  key={tab.path}
                  className={`hc-wstab ${isActive ? 'active' : ''}`}
                  onClick={() => navigate(tab.path)}
                  title={tab.label}
                >
                  <span className="hc-wstab-label">{tab.label}</span>
                  {tab.closable !== false && (
                    <CloseOutlined
                      className="hc-wstab-close"
                      onClick={(e) => handleCloseTab(tab.path, e)}
                    />
                  )}
                </div>
              );
            })}
          </div>
          {openTabs.length > 2 && (
            <div style={{ flexShrink: 0, display: 'flex', alignItems: 'center', height: '100%', paddingLeft: 4 }}>
              <Button
                type="link"
                size="small"
                style={{ fontSize: 11.5, color: '#64748b', padding: '0 6px', whiteSpace: 'nowrap' }}
                onClick={() => closeOtherTabs(location.pathname)}
              >
                关闭其他
              </Button>
            </div>
          )}
        </div>

        {/* 主内容画布 */}
        <main style={{ flex: 1, padding: 16, maxWidth: 1680, width: '100%', margin: '0 auto' }}>
          <Outlet />
        </main>
      </div>

      <CommandPalette open={cmdOpen} onClose={() => setCmdOpen(false)} />

      {/* 登录自动预警弹窗 */}
      <Modal
        open={loginAlertOpen}
        onCancel={() => setLoginAlertOpen(false)}
        width={620}
        destroyOnHidden
        title={
          <Space>
            <WarningOutlined style={{ color: '#dc2626', fontSize: 18 }} />
            <span>GSP 实时合规预警提醒（{accountSetName}）</span>
          </Space>
        }
        footer={[
          <Button key="dismiss" onClick={dismissToday}>今日不再弹出</Button>,
          <Button key="close" onClick={() => setLoginAlertOpen(false)}>稍后查看</Button>,
          <Button
            key="go"
            type="primary"
            onClick={() => {
              setLoginAlertOpen(false);
              navigate('/warehouse/inventory');
            }}
          >
            立即前往处理
          </Button>,
        ]}
      >
        <Alert
          type={blockerCount > 0 ? 'error' : 'warning'}
          showIcon
          style={{ marginBottom: 16 }}
          message={`检测到 ${totalBadge} 项待关注的效期 / 证照 / 温湿度 / 审批提醒`}
          description={`当前系统近效期预警标准为 ${alerts?.expiry_near_days ?? 180} 天（对齐 QMJY-07-A）。`}
        />
        <Row gutter={[12, 12]}>
          <Col span={8}><Card size="small" style={{ background: '#fef2f2', borderColor: '#fecaca' }}><Statistic title="已过期批次" value={alerts?.expired_batch_count ?? 0} suffix="批" valueStyle={{ color: '#dc2626' }} /></Card></Col>
          <Col span={8}><Card size="small" style={{ background: '#fffbeb', borderColor: '#fde68a' }}><Statistic title="近效期批次" value={alerts?.near_expiry_batch_count ?? 0} suffix="批" valueStyle={{ color: '#d97706' }} /></Card></Col>
          <Col span={8}><Card size="small" style={{ background: '#fef2f2', borderColor: '#fecaca' }}><Statistic title="温湿度异常" value={alerts?.abnormal_temp_count ?? 0} suffix="条" valueStyle={{ color: '#dc2626' }} /></Card></Col>
          <Col span={8}><Card size="small" style={{ background: '#fef2f2', borderColor: '#fecaca' }}><Statistic title="证照已过期" value={alerts?.license_blocker_count ?? 0} suffix="项" valueStyle={{ color: '#dc2626' }} /></Card></Col>
          <Col span={8}><Card size="small" style={{ background: '#fffbeb', borderColor: '#fde68a' }}><Statistic title="证照临期预警" value={alerts?.license_warning_count ?? 0} suffix="项" valueStyle={{ color: '#d97706' }} /></Card></Col>
          <Col span={8}><Card size="small" style={{ background: '#f0f9ff', borderColor: '#bae6fd' }}><Statistic title="待我审批单据" value={alerts?.pending_approvals ?? 0} suffix="张" valueStyle={{ color: '#0284c7' }} /></Card></Col>
        </Row>
      </Modal>

      {/* 右上角 5 类预警抽屉 */}
      <Drawer
        title={
          <Space>
            <WarningOutlined style={{ color: totalBadge > 0 ? '#dc2626' : '#0d5c75' }} />
            <span>实时预警与待办中心（5 类）</span>
            {totalBadge > 0 && <Tag color="red">{totalBadge} 项</Tag>}
          </Space>
        }
        open={alertOpen}
        onClose={() => setAlertOpen(false)}
        width={460}
        destroyOnHidden
      >
        {totalBadge === 0 ? (
          <Empty description="当前无过期/近效期、证照、温湿度或待审批预警" />
        ) : (
          <Space direction="vertical" size={12} style={{ width: '100%' }}>
            {(alerts?.pending_approvals ?? 0) > 0 && (
              <Alert
                type="info"
                showIcon
                icon={<AuditOutlined />}
                message={`待我审批单据 ${alerts?.pending_approvals} 张`}
                action={
                  <Button
                    type="link"
                    size="small"
                    onClick={() => {
                      setAlertOpen(false);
                      navigate('/workflow/tasks');
                    }}
                  >
                    处理 <RightOutlined />
                  </Button>
                }
              />
            )}

            {(alerts?.expired_batches?.length ?? 0) > 0 && (
              <>
                <Divider orientation="left" style={{ margin: '4px 0' }}>
                  <Tag color="red">已过期在库批次（{alerts?.expired_batches.length}）</Tag>
                </Divider>
                <List
                  size="small"
                  dataSource={alerts?.expired_batches || []}
                  renderItem={(b) => (
                    <List.Item
                      style={{ background: '#fef2f2', borderRadius: 8, padding: '8px 12px', marginBottom: 6, border: '1px solid #fecaca' }}
                      actions={[
                        <Button
                          key="go"
                          type="link"
                          size="small"
                          danger
                          onClick={() => {
                            setAlertOpen(false);
                            navigate('/warehouse/inventory');
                          }}
                        >
                          处置
                        </Button>,
                      ]}
                    >
                      <List.Item.Meta
                        title={<Typography.Text type="danger" strong style={{ fontSize: 13 }}>{b.product_name} · {b.batch_no}</Typography.Text>}
                        description={<span style={{ fontSize: 12 }}>效期 {b.expiry_date}（{b.label}）· 数量 {b.qty_on_hand}</span>}
                      />
                    </List.Item>
                  )}
                />
              </>
            )}

            {(alerts?.near_expiry_batches?.length ?? 0) > 0 && (
              <>
                <Divider orientation="left" style={{ margin: '4px 0' }}>
                  <Tag color="orange">近效期批次 &le;{alerts?.expiry_near_days ?? 180}天（{alerts?.near_expiry_batches.length}）</Tag>
                </Divider>
                <List
                  size="small"
                  dataSource={alerts?.near_expiry_batches || []}
                  renderItem={(b) => (
                    <List.Item
                      style={{ background: '#fffbeb', borderRadius: 8, padding: '8px 12px', marginBottom: 6, border: '1px solid #fde68a' }}
                      actions={[
                        <Button
                          key="go"
                          type="link"
                          size="small"
                          onClick={() => {
                            setAlertOpen(false);
                            navigate('/warehouse/inventory');
                          }}
                        >
                          查看
                        </Button>,
                      ]}
                    >
                      <List.Item.Meta
                        title={<Typography.Text strong style={{ fontSize: 13, color: '#92400e' }}>{b.product_name} · {b.batch_no}</Typography.Text>}
                        description={<span style={{ fontSize: 12 }}>效期 {b.expiry_date}（{b.label}）· 数量 {b.qty_on_hand}</span>}
                      />
                    </List.Item>
                  )}
                />
              </>
            )}

            {(alerts?.abnormal_temp_logs?.length ?? 0) > 0 && (
              <>
                <Divider orientation="left" style={{ margin: '4px 0' }}>
                  <Tag color="red">近 7 天温湿度越界（{alerts?.abnormal_temp_logs.length}）</Tag>
                </Divider>
                <List
                  size="small"
                  dataSource={alerts?.abnormal_temp_logs || []}
                  renderItem={(t) => (
                    <List.Item
                      style={{ background: '#fef2f2', borderRadius: 8, padding: '8px 12px', marginBottom: 6, border: '1px solid #fecaca' }}
                      actions={[
                        <Button
                          key="go"
                          type="link"
                          size="small"
                          danger
                          onClick={() => {
                            setAlertOpen(false);
                            navigate('/warehouse/temp-maintain');
                          }}
                        >
                          核查
                        </Button>,
                      ]}
                    >
                      <List.Item.Meta
                        title={<Typography.Text type="danger" strong style={{ fontSize: 13 }}>{t.warehouse_name} · {t.temp_c}℃ / {t.humidity_pct}%</Typography.Text>}
                        description={<span style={{ fontSize: 12 }}>{t.log_date} {t.period} · {t.abnormal_note}</span>}
                      />
                    </List.Item>
                  )}
                />
              </>
            )}

            {(alerts?.license_blockers?.length ?? 0) > 0 && (
              <>
                <Divider orientation="left" style={{ margin: '4px 0' }}>
                  <Tag color="red">证照已过期阻断（{alerts?.license_blockers.length}）</Tag>
                </Divider>
                <List
                  size="small"
                  dataSource={alerts?.license_blockers || []}
                  renderItem={(i) => (
                    <List.Item
                      style={{ background: '#fef2f2', borderRadius: 8, padding: '8px 12px', marginBottom: 6, border: '1px solid #fecaca' }}
                      actions={[
                        <Button
                          key="go"
                          type="link"
                          size="small"
                          danger
                          onClick={() => {
                            setAlertOpen(false);
                            navigate(i.action_route);
                          }}
                        >
                          更新
                        </Button>,
                      ]}
                    >
                      <List.Item.Meta
                        title={<Typography.Text type="danger" strong style={{ fontSize: 13 }}>{i.entity_name}</Typography.Text>}
                        description={<span style={{ fontSize: 12 }}>{i.message}</span>}
                      />
                    </List.Item>
                  )}
                />
              </>
            )}

            {(alerts?.license_warnings?.length ?? 0) > 0 && (
              <>
                <Divider orientation="left" style={{ margin: '4px 0' }}>
                  <Tag color="orange">证照临期预警（{alerts?.license_warnings.length}）</Tag>
                </Divider>
                <List
                  size="small"
                  dataSource={alerts?.license_warnings || []}
                  renderItem={(i) => (
                    <List.Item
                      style={{ background: '#fffbeb', borderRadius: 8, padding: '8px 12px', marginBottom: 6, border: '1px solid #fde68a' }}
                      actions={[
                        <Button
                          key="go"
                          type="link"
                          size="small"
                          onClick={() => {
                            setAlertOpen(false);
                            navigate(i.action_route);
                          }}
                        >
                          查看
                        </Button>,
                      ]}
                    >
                      <List.Item.Meta
                        title={<Typography.Text strong style={{ fontSize: 13, color: '#92400e' }}>{i.entity_name}</Typography.Text>}
                        description={<span style={{ fontSize: 12 }}>{i.message}</span>}
                      />
                    </List.Item>
                  )}
                />
              </>
            )}
          </Space>
        )}
      </Drawer>
    </div>
  );
}
