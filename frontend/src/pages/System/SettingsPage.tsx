import { appMessage as message } from '../../utils/messageBridge';
import { useEffect, useState } from 'react';
import {
  Alert,
  Button,
  Card,
  Col,
  Input,
  InputNumber,
  Row,
  Space,
  Switch,
  Tag,
  Typography,
} from 'antd';
import { ReloadOutlined, SaveOutlined, SettingOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { PermissionGate } from '../../components/PermissionGate';
import { useAuthStore } from '../../stores/authStore';
import type { SystemSettingItem } from '../../types';

const CATEGORY_META: Record<string, { title: string; desc: string; color: string }> = {
  company: { title: '企业与抬头信息', desc: '全系统及动态 HTML 打印单据抬头唯一来源', color: 'cyan' },
  expiry: { title: '统一效期与证照策略中心', desc: '彻底解决旧系统 7 个分散效期开关互殴问题（默认 180 天）', color: 'gold' },
  workflow: { title: '审批引擎策略', desc: '解决旧系统无流程单据隐藏草稿卡死问题', color: 'blue' },
  warehouse: { title: '库房温湿度阈值（QR-013）', desc: '用于温湿度记录越界自动报警', color: 'green' },
  numbering: { title: '单据自动编号前缀', desc: '搭配 Redis INCR 原子流水号生成规则', color: 'purple' },
};

export function SettingsPage() {
  const qc = useQueryClient();
  const { hasPermission, accountSet } = useAuthStore();
  const canManage = hasPermission('system:setting:manage');

  const [draft, setDraft] = useState<Record<string, unknown>>({});
  const [saving, setSaving] = useState(false);

  const { data: settings = [], isLoading } = useQuery({
    queryKey: ['settings', accountSet],
    queryFn: () => api.get<SystemSettingItem[]>('/api/settings'),
  });

  useEffect(() => {
    const next: Record<string, unknown> = {};
    settings.forEach((s) => {
      next[s.key] = s.value;
    });
    setDraft(next);
  }, [settings]);

  const grouped = settings.reduce<Record<string, SystemSettingItem[]>>((acc, s) => {
    acc[s.category] = acc[s.category] || [];
    acc[s.category].push(s);
    return acc;
  }, {});

  const dirtyCount = settings.filter((s) => JSON.stringify(draft[s.key]) !== JSON.stringify(s.value)).length;

  const handleSave = async () => {
    const items = settings
      .filter((s) => JSON.stringify(draft[s.key]) !== JSON.stringify(s.value))
      .map((s) => ({ key: s.key, value: draft[s.key] }));

    if (items.length === 0) {
      message.info('当前没有未保存的参数修改');
      return;
    }

    setSaving(true);
    try {
      const res = await api.put<{ message: string }>('/api/settings', { items });
      message.success(`${res.message}（已记录审计日志）`);
      qc.invalidateQueries({ queryKey: ['settings'] });
      qc.invalidateQueries({ queryKey: ['dashboard-summary'] });
    } finally {
      setSaving(false);
    }
  };

  return (
    <PermissionGate permission="system:setting:view" showDenied>
      <Space direction="vertical" size={16} style={{ width: '100%' }}>
        <Card
          title={
            <Space>
              <SettingOutlined style={{ color: '#0f6e8c' }} />
              <span>系统参数中心（单一真相源）</span>
              {dirtyCount > 0 && <Tag color="orange">{dirtyCount} 项未保存</Tag>}
            </Space>
          }
          extra={
            <Space>
              <Button icon={<ReloadOutlined />} onClick={() => qc.invalidateQueries({ queryKey: ['settings'] })}>
                重新加载
              </Button>
              {canManage && (
                <Button
                  type="primary"
                  icon={<SaveOutlined />}
                  loading={saving}
                  disabled={dirtyCount === 0}
                  onClick={handleSave}
                >
                  保存全部变更
                </Button>
              )}
            </Space>
          }
          loading={isLoading}
          style={{ borderRadius: 12 }}
        >
          <Alert
            type="success"
            showIcon
            style={{ marginBottom: 16, borderRadius: 8 }}
            message="全系统合规策略单一真相源"
            description="所有参数变更均写入不可篡改审计日志，并精确记录变更前后的值（before_json / after_json）。"
          />

          <Space direction="vertical" size={16} style={{ width: '100%' }}>
            {Object.entries(grouped).map(([category, items]) => {
              const meta = CATEGORY_META[category] || { title: category, desc: '', color: 'default' };
              return (
                <Card
                  key={category}
                  size="small"
                  title={
                    <Space>
                      <Tag color={meta.color} style={{ margin: 0 }}>{meta.title}</Tag>
                      <Typography.Text type="secondary" style={{ fontSize: 12, fontWeight: 400 }}>
                        {meta.desc}
                      </Typography.Text>
                    </Space>
                  }
                  style={{ borderRadius: 10, background: '#fcfdfe' }}
                >
                  <Row gutter={[20, 14]}>
                    {items.map((item) => {
                      const val = draft[item.key];
                      const changed = JSON.stringify(val) !== JSON.stringify(item.value);
                      return (
                        <Col xs={24} md={12} key={item.key}>
                          <div
                            style={{
                              padding: '12px 14px',
                              borderRadius: 8,
                              background: changed ? '#fffbeb' : '#ffffff',
                              border: changed ? '1px solid #fbbf24' : '1px solid #e2e8f0',
                            }}
                          >
                            <div style={{ display: 'flex', justifyContent: 'space-between', marginBottom: 6 }}>
                              <div>
                                <strong>{item.label}</strong>
                                <Typography.Text type="secondary" style={{ fontSize: 11, marginLeft: 8 }}>
                                  {item.key}
                                </Typography.Text>
                              </div>
                              {item.value_type === 'boolean' && (
                                <Switch
                                  disabled={!canManage}
                                  checked={Boolean(val)}
                                  onChange={(checked) => setDraft((d) => ({ ...d, [item.key]: checked }))}
                                />
                              )}
                            </div>

                            {item.value_type === 'string' && (
                              <Input
                                disabled={!canManage}
                                value={String(val ?? '')}
                                onChange={(e) => setDraft((d) => ({ ...d, [item.key]: e.target.value }))}
                              />
                            )}
                            {item.value_type === 'number' && (
                              <InputNumber
                                disabled={!canManage}
                                style={{ width: '100%' }}
                                value={typeof val === 'number' ? val : Number(val ?? 0)}
                                onChange={(v) => setDraft((d) => ({ ...d, [item.key]: v ?? 0 }))}
                              />
                            )}

                            {item.description && (
                              <div style={{ fontSize: 12, color: '#64748b', marginTop: 6 }}>{item.description}</div>
                            )}
                          </div>
                        </Col>
                      );
                    })}
                  </Row>
                </Card>
              );
            })}
          </Space>
        </Card>
      </Space>
    </PermissionGate>
  );
}
