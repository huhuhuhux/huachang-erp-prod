import { appMessage as message } from '../../utils/messageBridge';
import { useEffect, useState } from 'react';
import {
  Alert,
  Button,
  Card,
  Checkbox,
  Col,
  Divider,
  Form,
  Input,
  List,
  Modal,
  Popconfirm,
  Row,
  Select,
  Space,
  Tag,
  Typography,
} from 'antd';
import { DeleteOutlined, PlusOutlined, SafetyCertificateOutlined, SaveOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { PermissionGate } from '../../components/PermissionGate';
import { useAuthStore } from '../../stores/authStore';
import type { PermissionModuleGroup, RoleItem } from '../../types';

const SCOPE_LABELS: Record<string, { label: string; color: string }> = {
  ALL: { label: '全部数据', color: 'volcano' },
  DEPT: { label: '本部门数据', color: 'blue' },
  SELF: { label: '仅本人数据', color: 'green' },
};

const TYPE_BADGES: Record<string, { label: string; color: string }> = {
  menu: { label: '菜单', color: 'cyan' },
  action: { label: '操作', color: 'blue' },
  field: { label: '字段', color: 'purple' },
};

export function RolesPage() {
  const qc = useQueryClient();
  const { hasPermission, accountSet } = useAuthStore();
  const canManage = hasPermission('system:role:manage');

  const [selectedRoleId, setSelectedRoleId] = useState<string | null>(null);
  const [checkedPerms, setCheckedPerms] = useState<string[]>([]);
  const [savingPerms, setSavingPerms] = useState(false);

  const [createOpen, setCreateOpen] = useState(false);
  const [createForm] = Form.useForm();
  const [creating, setCreating] = useState(false);

  const { data: roles = [], isLoading: loadingRoles } = useQuery({
    queryKey: ['roles', accountSet],
    queryFn: () => api.get<RoleItem[]>('/api/roles'),
  });

  const { data: permGroups = [] } = useQuery({
    queryKey: ['permissions', accountSet],
    queryFn: () => api.get<PermissionModuleGroup[]>('/api/permissions'),
  });

  const selectedRole = roles.find((r) => r.id === selectedRoleId) || roles[0] || null;

  useEffect(() => {
    if (!selectedRoleId && roles.length > 0) {
      setSelectedRoleId(roles[0].id);
    }
  }, [roles, selectedRoleId]);

  useEffect(() => {
    if (selectedRole) {
      setCheckedPerms(selectedRole.permission_codes || []);
    }
  }, [selectedRole?.id, selectedRole?.permission_codes]);

  const togglePerm = (code: string, checked: boolean) => {
    setCheckedPerms((prev) =>
      checked ? Array.from(new Set([...prev, code])) : prev.filter((c) => c !== code),
    );
  };

  const toggleModuleAll = (group: PermissionModuleGroup, checked: boolean) => {
    const codes = group.permissions.map((p) => p.code);
    setCheckedPerms((prev) =>
      checked ? Array.from(new Set([...prev, ...codes])) : prev.filter((c) => !codes.includes(c)),
    );
  };

  const handleSavePermissions = async () => {
    if (!selectedRole) return;
    setSavingPerms(true);
    try {
      const res = await api.put<{ message: string }>(`/api/roles/${selectedRole.id}/permissions`, {
        permission_codes: checkedPerms,
      });
      message.success(res.message);
      qc.invalidateQueries({ queryKey: ['roles'] });
    } finally {
      setSavingPerms(false);
    }
  };

  const handleCreateRole = async () => {
    const values = await createForm.validateFields();
    setCreating(true);
    try {
      const res = await api.post<{ id: string }>('/api/roles', {
        ...values,
        permission_codes: ['dashboard:view'],
      });
      message.success('角色创建成功');
      setCreateOpen(false);
      createForm.resetFields();
      await qc.invalidateQueries({ queryKey: ['roles'] });
      setSelectedRoleId(res.id);
    } finally {
      setCreating(false);
    }
  };

  const handleDeleteRole = async (id: string) => {
    await api.del(`/api/roles/${id}`);
    message.success('角色已删除');
    setSelectedRoleId(null);
    qc.invalidateQueries({ queryKey: ['roles'] });
  };

  const totalPerms = permGroups.reduce((acc, g) => acc + g.permissions.length, 0);

  return (
    <PermissionGate permission="system:role:view" showDenied>
      <Alert
        type="info"
        showIcon
        style={{ marginBottom: 14, borderRadius: 10 }}
        message="白名单 RBAC（彻底取代金博 S_S_OPER.XSET 3600 字黑名单反写）"
        description="未勾选 = 无权限；修改权限并保存后，后端会实时失效受影响用户的 Redis 权限缓存，并触发管理员防自锁保护（阻止移除最后一个拥有 system:role:manage 的管理员）。"
      />

      <Row gutter={[16, 16]}>
        <Col xs={24} lg={8}>
          <Card
            title={
              <Space>
                <SafetyCertificateOutlined style={{ color: '#0f6e8c' }} />
                <span>角色列表（{roles.length}）</span>
              </Space>
            }
            extra={
              canManage && (
                <Button size="small" type="primary" icon={<PlusOutlined />} onClick={() => setCreateOpen(true)}>
                  新增角色
                </Button>
              )
            }
            loading={loadingRoles}
            style={{ borderRadius: 12 }}
          >
            <List
              dataSource={roles}
              renderItem={(role) => {
                const active = selectedRole?.id === role.id;
                const scope = SCOPE_LABELS[role.data_scope] || SCOPE_LABELS.DEPT;
                return (
                  <List.Item
                    onClick={() => setSelectedRoleId(role.id)}
                    style={{
                      cursor: 'pointer',
                      padding: '12px 14px',
                      borderRadius: 8,
                      marginBottom: 6,
                      background: active ? '#e6f4f8' : '#f8fafc',
                      border: active ? '1px solid #0f6e8c' : '1px solid #e2e8f0',
                    }}
                  >
                    <div style={{ width: '100%' }}>
                      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                        <Space size={6}>
                          <strong>{role.name}</strong>
                          {role.is_system && <Tag color="gold" style={{ margin: 0 }}>内置</Tag>}
                        </Space>
                        <Tag color={scope.color} style={{ margin: 0 }}>
                          {scope.label}
                        </Tag>
                      </div>
                      <div style={{ fontSize: 12, color: '#64748b', marginTop: 4 }}>
                        {role.code} · {role.user_count} 人 · {role.permission_codes.length} 项权限
                      </div>
                    </div>
                  </List.Item>
                );
              }}
            />
          </Card>
        </Col>

        <Col xs={24} lg={16}>
          <Card
            title={
              selectedRole ? (
                <Space>
                  <span>权限矩阵：{selectedRole.name}</span>
                  <Tag color="cyan">
                    已选 {checkedPerms.length} / {totalPerms}
                  </Tag>
                </Space>
              ) : (
                '请选择左侧角色'
              )
            }
            extra={
              selectedRole && canManage ? (
                <Space>
                  {!selectedRole.is_system && (
                    <Popconfirm title="确定删除该自定义角色？" onConfirm={() => handleDeleteRole(selectedRole.id)}>
                      <Button danger icon={<DeleteOutlined />}>
                        删除角色
                      </Button>
                    </Popconfirm>
                  )}
                  <Button
                    type="primary"
                    icon={<SaveOutlined />}
                    loading={savingPerms}
                    onClick={handleSavePermissions}
                  >
                    保存授权并刷新缓存
                  </Button>
                </Space>
              ) : null
            }
            style={{ borderRadius: 12 }}
          >
            {selectedRole && (
              <>
                <Typography.Paragraph type="secondary" style={{ marginBottom: 14 }}>
                  {selectedRole.description || '无描述'}
                </Typography.Paragraph>

                <Space direction="vertical" size={14} style={{ width: '100%' }}>
                  {permGroups.map((group) => {
                    const groupCodes = group.permissions.map((p) => p.code);
                    const checkedCount = groupCodes.filter((c) => checkedPerms.includes(c)).length;
                    const allChecked = checkedCount === groupCodes.length && groupCodes.length > 0;
                    const indeterminate = checkedCount > 0 && checkedCount < groupCodes.length;

                    return (
                      <div
                        key={group.module}
                        style={{
                          border: '1px solid #e2e8f0',
                          borderRadius: 10,
                          padding: '12px 14px',
                          background: '#fcfdfe',
                        }}
                      >
                        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                          <Checkbox
                            disabled={!canManage}
                            indeterminate={indeterminate}
                            checked={allChecked}
                            onChange={(e) => toggleModuleAll(group, e.target.checked)}
                          >
                            <strong>{group.module_name}</strong>
                            <Typography.Text type="secondary" style={{ marginLeft: 8, fontSize: 12 }}>
                              ({group.module})
                            </Typography.Text>
                          </Checkbox>
                          <Tag color={checkedCount > 0 ? 'cyan' : 'default'}>
                            {checkedCount} / {groupCodes.length}
                          </Tag>
                        </div>

                        <Divider style={{ margin: '10px 0' }} />

                        <Row gutter={[10, 8]}>
                          {group.permissions.map((p) => {
                            const tb = TYPE_BADGES[p.perm_type] || TYPE_BADGES.action;
                            return (
                              <Col xs={24} sm={12} xl={8} key={p.code}>
                                <Checkbox
                                  disabled={!canManage}
                                  checked={checkedPerms.includes(p.code)}
                                  onChange={(e) => togglePerm(p.code, e.target.checked)}
                                >
                                  <Space size={4}>
                                    <span>{p.name}</span>
                                    <Tag color={tb.color} style={{ margin: 0, fontSize: 10, lineHeight: '16px' }}>
                                      {tb.label}
                                    </Tag>
                                  </Space>
                                </Checkbox>
                                <div style={{ fontSize: 11, color: '#94a3b8', marginLeft: 24 }}>{p.code}</div>
                              </Col>
                            );
                          })}
                        </Row>
                      </div>
                    );
                  })}
                </Space>
              </>
            )}
          </Card>
        </Col>
      </Row>

      <Modal
        title="新增自定义角色"
        open={createOpen}
        onCancel={() => setCreateOpen(false)}
        onOk={handleCreateRole}
        confirmLoading={creating}
        destroyOnHidden
      >
        <Form form={createForm} layout="vertical" initialValues={{ data_scope: 'DEPT' }}>
          <Form.Item name="code" label="角色编码" rules={[{ required: true, message: '请输入角色编码' }]}>
            <Input placeholder="例如 qa_assistant" />
          </Form.Item>
          <Form.Item name="name" label="角色名称" rules={[{ required: true, message: '请输入角色名称' }]}>
            <Input placeholder="例如 质量助理" />
          </Form.Item>
          <Form.Item name="data_scope" label="数据范围" rules={[{ required: true }]}>
            <Select
              options={[
                { value: 'ALL', label: 'ALL - 全部数据' },
                { value: 'DEPT', label: 'DEPT - 本部门数据' },
                { value: 'SELF', label: 'SELF - 仅本人数据' },
              ]}
            />
          </Form.Item>
          <Form.Item name="description" label="职责描述">
            <Input.TextArea rows={2} />
          </Form.Item>
        </Form>
      </Modal>
    </PermissionGate>
  );
}
