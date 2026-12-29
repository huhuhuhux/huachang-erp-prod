import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import {
  Alert,
  Button,
  Card,
  Col,
  Modal,
  Row,
  Select,
  Space,
  Switch,
  Tag,
  Typography,
  Input,
} from 'antd';
import {
  ArrowRightOutlined,
  DeleteOutlined,
  PlusOutlined,
  SaveOutlined,
  SettingOutlined,
  WarningOutlined,
} from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { PermissionGate } from '../../components/PermissionGate';
import { useAuthStore } from '../../stores/authStore';
import type { PositionItem, RoleItem, UserRow } from '../../types';

interface WorkflowNodeView {
  id: string;
  step_order: number;
  node_name: string;
  approver_type: 'POSITION' | 'ROLE' | 'USER';
  approver_id: string;
  approver_label: string;
  active_user_count: number;
  missing_warning: boolean;
}

interface WorkflowDefView {
  id: string;
  doc_type: string;
  doc_name: string;
  qr_code: string | null;
  is_enabled: boolean;
  auto_pass_when_empty: boolean;
  description: string | null;
  nodes: WorkflowNodeView[];
  has_warning: boolean;
}

interface DraftNode {
  step_order: number;
  node_name: string;
  approver_type: 'POSITION' | 'ROLE' | 'USER';
  approver_id: string;
}

export function WorkflowConfigPage() {
  const qc = useQueryClient();
  const { accountSet, hasPermission } = useAuthStore();
  const canManage = hasPermission('workflow:config:manage');

  const [editingDef, setEditingDef] = useState<WorkflowDefView | null>(null);
  const [draftNodes, setDraftNodes] = useState<DraftNode[]>([]);
  const [saving, setSaving] = useState(false);

  const { data: defs = [], isLoading } = useQuery({
    queryKey: ['wf-defs', accountSet],
    queryFn: () => api.get<WorkflowDefView[]>('/api/workflow/definitions'),
  });

  const { data: positions = [] } = useQuery({
    queryKey: ['positions', accountSet],
    queryFn: () => api.get<PositionItem[]>('/api/positions', { silentError: true }),
    enabled: canManage,
  });

  const { data: roles = [] } = useQuery({
    queryKey: ['roles', accountSet],
    queryFn: () => api.get<RoleItem[]>('/api/roles', { silentError: true }),
    enabled: canManage,
  });

  const { data: usersRes } = useQuery({
    queryKey: ['users-brief', accountSet],
    queryFn: () => api.get<{ items: UserRow[] }>('/api/users?page_size=200', { silentError: true }),
    enabled: canManage,
  });
  const users = usersRes?.items || [];

  const toggleDef = async (def: WorkflowDefView, patch: Partial<Pick<WorkflowDefView, 'is_enabled' | 'auto_pass_when_empty'>>) => {
    await api.put(`/api/workflow/definitions/${def.id}`, {
      is_enabled: patch.is_enabled ?? def.is_enabled,
      auto_pass_when_empty: patch.auto_pass_when_empty ?? def.auto_pass_when_empty,
      description: def.description,
    });
    message.success('流程策略已更新');
    qc.invalidateQueries({ queryKey: ['wf-defs'] });
  };

  const openEditor = (def: WorkflowDefView) => {
    setEditingDef(def);
    setDraftNodes(
      def.nodes.map((n, idx) => ({
        step_order: idx + 1,
        node_name: n.node_name,
        approver_type: n.approver_type,
        approver_id: n.approver_id,
      })),
    );
  };

  const saveNodes = async () => {
    if (!editingDef) return;
    setSaving(true);
    try {
      const res = await api.put<{ message: string }>(`/api/workflow/definitions/${editingDef.id}/nodes`, {
        nodes: draftNodes.map((n, idx) => ({ ...n, step_order: idx + 1 })),
      });
      message.success(res.message);
      setEditingDef(null);
      qc.invalidateQueries({ queryKey: ['wf-defs'] });
    } finally {
      setSaving(false);
    }
  };

  return (
    <PermissionGate permission="workflow:config:view" showDenied>
      <Space direction="vertical" size={16} style={{ width: '100%' }}>
        <Alert
          type="success"
          showIcon
          style={{ borderRadius: 10 }}
          message="统一可视化审批引擎（彻底消灭旧系统“未进入审批流程不能审核”与隐藏草稿卡死）"
          description="无节点且开启「免审直通」时，单据提交即自动批准生效；若某节点缺少启用员工，此处将实时红字告警并在提交时返回清晰中文 HTTP 422 指引。"
        />

        <Row gutter={[16, 16]}>
          {defs.map((def) => (
            <Col xs={24} key={def.id}>
              <Card
                loading={isLoading}
                style={{
                  borderRadius: 12,
                  border: def.has_warning ? '1px solid #fca5a5' : '1px solid #e2e8f0',
                }}
                title={
                  <Space wrap>
                    <SettingOutlined style={{ color: '#0f6e8c' }} />
                    <strong>{def.doc_name}</strong>
                    <Tag>{def.doc_type}</Tag>
                    {def.qr_code && <Tag color="blue">{def.qr_code}</Tag>}
                    {def.has_warning && (
                      <Tag color="red" icon={<WarningOutlined />}>
                        存在无审批人节点
                      </Tag>
                    )}
                    {def.nodes.length === 0 && def.auto_pass_when_empty && (
                      <Tag color="cyan">空流程 · 免审直通</Tag>
                    )}
                  </Space>
                }
                extra={
                  canManage && (
                    <Space size={14}>
                      <Space size={4}>
                        <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                          启用
                        </Typography.Text>
                        <Switch
                          size="small"
                          checked={def.is_enabled}
                          onChange={(v) => toggleDef(def, { is_enabled: v })}
                        />
                      </Space>
                      <Space size={4}>
                        <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                          空流程直通
                        </Typography.Text>
                        <Switch
                          size="small"
                          checked={def.auto_pass_when_empty}
                          onChange={(v) => toggleDef(def, { auto_pass_when_empty: v })}
                        />
                      </Space>
                      <Button size="small" type="primary" ghost onClick={() => openEditor(def)}>
                        配置节点
                      </Button>
                    </Space>
                  )
                }
              >
                <div style={{ fontSize: 12.5, color: '#64748b', marginBottom: 12 }}>
                  {def.description || '无说明'}
                </div>

                {def.nodes.length === 0 ? (
                  <div
                    style={{
                      padding: '12px 16px',
                      borderRadius: 8,
                      background: '#f0f9ff',
                      border: '1px dashed #7dd3fc',
                      color: '#0369a1',
                      fontSize: 13,
                    }}
                  >
                    未配置审批节点 → {def.auto_pass_when_empty ? '提交即自动免审直通生效' : '提交将被拦截，请先添加节点'}
                  </div>
                ) : (
                  <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
                    <Tag color="default" style={{ padding: '6px 12px', fontSize: 13 }}>
                      发起提交
                    </Tag>
                    {def.nodes.map((n) => (
                      <div key={n.id} style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                        <ArrowRightOutlined style={{ color: '#94a3b8' }} />
                        <div
                          style={{
                            padding: '8px 14px',
                            borderRadius: 8,
                            background: n.missing_warning ? '#fef2f2' : '#f8fafc',
                            border: n.missing_warning ? '1px solid #f87171' : '1px solid #cbd5e1',
                          }}
                        >
                          <div style={{ fontWeight: 600, fontSize: 13 }}>
                            {n.step_order}. {n.node_name}
                          </div>
                          <div style={{ fontSize: 11.5, color: n.missing_warning ? '#dc2626' : '#64748b' }}>
                            {n.approver_label} · {n.active_user_count} 人启用
                            {n.missing_warning ? '（缺失审批人！）' : ''}
                          </div>
                        </div>
                      </div>
                    ))}
                    <ArrowRightOutlined style={{ color: '#94a3b8' }} />
                    <Tag color="green" style={{ padding: '6px 12px', fontSize: 13 }}>
                      批准生效
                    </Tag>
                  </div>
                )}
              </Card>
            </Col>
          ))}
        </Row>
      </Space>

      <Modal
        title={`配置审批节点：${editingDef?.doc_name || ''}`}
        open={!!editingDef}
        onCancel={() => setEditingDef(null)}
        onOk={saveNodes}
        okText="保存节点"
        okButtonProps={{ icon: <SaveOutlined /> }}
        confirmLoading={saving}
        width={760}
        destroyOnHidden
      >
        <Space direction="vertical" size={10} style={{ width: '100%' }}>
          {draftNodes.map((node, idx) => (
            <div
              key={idx}
              style={{
                display: 'grid',
                gridTemplateColumns: '48px 1.2fr 120px 1.5fr 40px',
                gap: 8,
                alignItems: 'center',
              }}
            >
              <Tag color="cyan" style={{ textAlign: 'center', margin: 0 }}>
                #{idx + 1}
              </Tag>
              <Input
                placeholder="节点名称（如 质量负责人审批）"
                value={node.node_name}
                onChange={(e) => {
                  const next = [...draftNodes];
                  next[idx] = { ...next[idx], node_name: e.target.value };
                  setDraftNodes(next);
                }}
              />
              <Select
                value={node.approver_type}
                onChange={(t) => {
                  const next = [...draftNodes];
                  next[idx] = { ...next[idx], approver_type: t, approver_id: '' };
                  setDraftNodes(next);
                }}
                options={[
                  { value: 'POSITION', label: '按岗位' },
                  { value: 'ROLE', label: '按角色' },
                  { value: 'USER', label: '指定员工' },
                ]}
              />
              <Select
                showSearch
                optionFilterProp="label"
                placeholder="选择审批对象"
                value={node.approver_id || undefined}
                onChange={(id) => {
                  const next = [...draftNodes];
                  next[idx] = { ...next[idx], approver_id: id };
                  setDraftNodes(next);
                }}
                options={
                  node.approver_type === 'POSITION'
                    ? positions.map((p) => ({ value: p.id, label: `${p.name} (${p.code})` }))
                    : node.approver_type === 'ROLE'
                      ? roles.map((r) => ({ value: r.id, label: `${r.name} (${r.code})` }))
                      : users.map((u) => ({ value: u.id, label: `${u.real_name} (${u.employee_no})` }))
                }
              />
              <Button
                danger
                type="text"
                icon={<DeleteOutlined />}
                onClick={() => setDraftNodes(draftNodes.filter((_, i) => i !== idx))}
              />
            </div>
          ))}

          <Button
            type="dashed"
            icon={<PlusOutlined />}
            block
            onClick={() =>
              setDraftNodes([
                ...draftNodes,
                {
                  step_order: draftNodes.length + 1,
                  node_name: `审批节点 ${draftNodes.length + 1}`,
                  approver_type: 'POSITION',
                  approver_id: positions[0]?.id || '',
                },
              ])
            }
          >
            添加审批节点
          </Button>
          {draftNodes.length === 0 && (
            <Alert
              type="info"
              message="节点为空：保存后如果开启了「空流程直通」，该单据提交即自动通过生效。"
            />
          )}
        </Space>
      </Modal>
    </PermissionGate>
  );
}
