import { useEffect, useMemo, useState } from 'react';
import { Input, Modal, Tag, Typography } from 'antd';
import {
  ClockCircleOutlined,
  EnterOutlined,
  LogoutOutlined,
  ReloadOutlined,
  SearchOutlined,
  ThunderboltOutlined,
} from '@ant-design/icons';
import { useNavigate } from 'react-router-dom';
import { NAV_DOMAINS } from '../config/navigation';
import { useAuthStore } from '../stores/authStore';
import { useUiStore } from '../stores/uiStore';
import { api } from '../api/client';

interface CommandEntry {
  key: string;
  label: string;
  subtitle?: string;
  section: string;
  keywords: string[];
  icon?: React.ReactNode;
  badge?: string;
  badgeColor?: string;
  action: () => void;
}

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
}

export function CommandPalette({ open, onClose }: CommandPaletteProps) {
  const navigate = useNavigate();
  const { hasPermission, hasAnyPermission, clearAuth } = useAuthStore();
  const recentPaths = useUiStore((s) => s.recentPaths);
  const [query, setQuery] = useState('');
  const [activeIndex, setActiveIndex] = useState(0);

  const commands = useMemo<CommandEntry[]>(() => {
    const canSee = (perm?: string, anyPerms?: string[]) => {
      if (perm) return hasPermission(perm);
      if (anyPerms) return hasAnyPermission(anyPerms);
      return true;
    };

    const allPages: CommandEntry[] = [];
    const pageByPath = new Map<string, CommandEntry>();

    for (const domain of NAV_DOMAINS) {
      for (const group of domain.groups) {
        for (const item of group.items) {
          if (!item.path || !canSee(item.permission, item.anyPermissions)) continue;
          const entry: CommandEntry = {
            key: item.key,
            label: item.label,
            subtitle: item.qrRefs
              ? `${domain.label} · ${group.label} · ${item.qrRefs}`
              : `${domain.label} · ${group.label}`,
            section: domain.shortLabel,
            keywords: [
              item.label,
              domain.label,
              group.label,
              item.path,
              item.qrRefs || '',
              ...(item.keywords || []),
            ],
            icon: item.icon,
            badge: domain.shortLabel,
            badgeColor: 'cyan',
            action: () => {
              navigate(item.path!);
              onClose();
            },
          };
          allPages.push(entry);
          pageByPath.set(item.path, entry);
        }
      }
    }

    const recents: CommandEntry[] = recentPaths
      .slice(0, 4)
      .map((p) => pageByPath.get(p))
      .filter((x): x is CommandEntry => !!x)
      .map((x) => ({
        ...x,
        key: `recent-${x.key}`,
        section: '最近访问',
        icon: <ClockCircleOutlined style={{ color: '#0d5c75' }} />,
        badge: '最近',
        badgeColor: 'blue',
      }));

    const quickDefs = [
      {
        key: 'quick-po',
        path: '/purchase/orders',
        label: '前往采购订单 / 收货 / 查验入库',
        subtitle: '快捷入口 · 采购到入库完整流程',
        keywords: ['新建采购', '采购订单', '收货登记', 'po'],
      },
      {
        key: 'quick-inv',
        path: '/warehouse/inventory',
        label: '前往批次库存与 180 天效期预警',
        subtitle: '快捷入口 · 查看红黄绿效期分区',
        keywords: ['效期预警', '过期批次', '库存查询', 'expiry'],
      },
      {
        key: 'quick-so',
        path: '/sales/outbounds',
        label: '前往销售订单与 FEFO 出库复核',
        subtitle: '快捷入口 · 自动推荐先到期先出批号',
        keywords: ['销售出库', 'FEFO', '随货同行', 'so'],
      },
      {
        key: 'quick-print',
        path: '/print/templates',
        label: '前往 46 份真实打印模板中心',
        subtitle: '快捷入口 · QR-001~046 动态套打',
        keywords: ['打印模板', 'QR-006', 'PDF', 'print'],
      },
    ];

    const quickActions: CommandEntry[] = quickDefs
      .filter((qd) => pageByPath.has(qd.path))
      .map((qd) => ({
        key: qd.key,
        label: qd.label,
        subtitle: qd.subtitle,
        section: '高频直达',
        keywords: qd.keywords,
        icon: <ThunderboltOutlined style={{ color: '#0d9488' }} />,
        badge: '直达',
        badgeColor: 'green',
        action: () => {
          navigate(qd.path);
          onClose();
        },
      }));

    const systemOps: CommandEntry[] = [
      {
        key: 'act-refresh',
        label: '刷新当前页面',
        subtitle: '重新拉取最新数据库状态',
        section: '系统操作',
        keywords: ['refresh', 'reload', '刷新'],
        icon: <ReloadOutlined />,
        badge: '操作',
        badgeColor: 'default',
        action: () => {
          onClose();
          window.location.reload();
        },
      },
      {
        key: 'act-logout',
        label: '安全退出登录',
        subtitle: '注销当前会话并将令牌加入 Redis 黑名单',
        section: '系统操作',
        keywords: ['logout', 'exit', '退出', '注销'],
        icon: <LogoutOutlined />,
        badge: '操作',
        badgeColor: 'volcano',
        action: async () => {
          onClose();
          try {
            await api.post('/api/auth/logout', undefined, { silentError: true });
          } catch {
            // ignore
          }
          clearAuth();
          navigate('/login');
        },
      },
    ];

    return [...recents, ...quickActions, ...allPages, ...systemOps];
  }, [hasPermission, hasAnyPermission, navigate, onClose, clearAuth, recentPaths]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) {
      // 默认展示：最近访问 + 高频直达 + 前若干业务页，避免列表重复杂乱
      const seen = new Set<string>();
      return commands.filter((c) => {
        if (c.section === '最近访问' || c.section === '高频直达' || c.section === '系统操作') {
          seen.add(c.label);
          return true;
        }
        return !seen.has(c.label);
      });
    }
    const base = commands.filter((c) => c.section !== '最近访问');
    return base.filter(
      (c) =>
        c.label.toLowerCase().includes(q) ||
        (c.subtitle || '').toLowerCase().includes(q) ||
        c.keywords.some((k) => k.toLowerCase().includes(q)),
    );
  }, [commands, query]);

  useEffect(() => {
    if (open) {
      setQuery('');
      setActiveIndex(0);
    }
  }, [open]);

  useEffect(() => {
    setActiveIndex(0);
  }, [query]);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      setActiveIndex((i) => (filtered.length ? (i + 1) % filtered.length : 0));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setActiveIndex((i) => (filtered.length ? (i - 1 + filtered.length) % filtered.length : 0));
    } else if (e.key === 'Enter' && filtered[activeIndex]) {
      e.preventDefault();
      filtered[activeIndex].action();
    }
  };

  return (
    <Modal
      open={open}
      onCancel={onClose}
      footer={null}
      closable={false}
      width={620}
      styles={{ body: { padding: 14 } }}
      destroyOnHidden
    >
      <div onKeyDown={handleKeyDown}>
        <Input
          autoFocus
          size="large"
          variant="borderless"
          prefix={<SearchOutlined style={{ color: '#0d5c75' }} />}
          suffix={<span className="hc-kbd">ESC</span>}
          placeholder="搜索页面、体系表号（如 QR-006 / FEFO / UDI）或高频动作..."
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          style={{ borderBottom: '1px solid #e5e9f0', borderRadius: 0, paddingBottom: 10 }}
        />

        <div style={{ maxHeight: 390, overflowY: 'auto', marginTop: 8 }}>
          {filtered.length === 0 ? (
            <div style={{ textAlign: 'center', padding: '36px 0', color: '#94a3b8' }}>
              未找到匹配页面或操作
            </div>
          ) : (
            filtered.map((cmd, idx) => (
              <div
                key={cmd.key}
                className={`hc-cmd-item ${idx === activeIndex ? 'active' : ''}`}
                onMouseEnter={() => setActiveIndex(idx)}
                onClick={cmd.action}
              >
                <div style={{ display: 'flex', alignItems: 'center', gap: 10, minWidth: 0 }}>
                  <span style={{ fontSize: 16, opacity: 0.9, flexShrink: 0 }}>{cmd.icon}</span>
                  <div style={{ minWidth: 0 }}>
                    <div
                      style={{
                        fontWeight: 500,
                        fontSize: 13.5,
                        overflow: 'hidden',
                        textOverflow: 'ellipsis',
                        whiteSpace: 'nowrap',
                      }}
                    >
                      {cmd.label}
                    </div>
                    {cmd.subtitle && (
                      <Typography.Text
                        type="secondary"
                        style={{ fontSize: 11.5 }}
                        ellipsis
                      >
                        {cmd.subtitle}
                      </Typography.Text>
                    )}
                  </div>
                </div>
                <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexShrink: 0 }}>
                  {cmd.badge && (
                    <Tag color={cmd.badgeColor} style={{ margin: 0, fontSize: 11 }}>
                      {cmd.badge}
                    </Tag>
                  )}
                  {idx === activeIndex && <EnterOutlined style={{ fontSize: 12, opacity: 0.6 }} />}
                </div>
              </div>
            ))
          )}
        </div>

        <div
          style={{
            marginTop: 8,
            paddingTop: 8,
            borderTop: '1px solid #f1f5f9',
            display: 'flex',
            justifyContent: 'space-between',
            fontSize: 12,
            color: '#64748b',
          }}
        >
          <span>仅展示当前账号白名单有权访问的 7 大业务域页面</span>
          <span style={{ display: 'flex', gap: 10 }}>
            <span>
              <span className="hc-kbd">↑↓</span> 选择
            </span>
            <span>
              <span className="hc-kbd">Enter</span> 打开
            </span>
          </span>
        </div>
      </div>
    </Modal>
  );
}
