import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import {
  Button,
  Card,
  Col,
  DatePicker,
  Form,
  Input,
  Modal,
  Popconfirm,
  Row,
  Select,
  Space,
  Switch,
  Table,
  Tag,
  Typography,
} from 'antd';
import {
  DeleteOutlined,
  EditOutlined,
  KeyOutlined,
  PlusOutlined,
  ReloadOutlined,
  SafetyOutlined,
  TeamOutlined,
} from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import dayjs from 'dayjs';
import { api } from '../../api/client';
import { PermissionGate } from '../../components/PermissionGate';
import { useAuthStore } from '../../stores/authStore';
import type { DepartmentItem, PositionItem, RoleItem, UserRow } from '../../types';

export function UsersPage() {
  const qc = useQueryClient();
  const { hasPermission, accountSet, user: currentUser } = useAuthStore();
  const canManage = hasPermission('system:user:manage');
  const canResetPwd = hasPermission('system:user:reset_password');
  const canAssignRoles = hasPermission('system:role:manage');

  const [keyword, setKeyword] = useState('');
  const [deptFilter, setDeptFilter] = useState<string | undefined>();
  const [activeFilter, setActiveFilter] = useState<boolean | undefined>();

  const [modalOpen, setModalOpen] = useState(false);
  const [editing, setEditing] = useState<UserRow | null>(null);
  const [form] = Form.useForm();

  const [pwdModalUser, setPwdModalUser] = useState<UserRow | null>(null);
  const [pwdForm] = Form.useForm();

  const [roleModalUser, setRoleModalUser] = useState<UserRow | null>(null);
  const [selectedRoleIds, setSelectedRoleIds] = useState<string[]>([]);

  const [saving, setSaving] = useState(false);

  const queryParams = new URLSearchParams();
  if (keyword.trim()) queryParams.set('keyword', keyword.trim());
  if (deptFilter) queryParams.set('department_id', deptFilter);
  if (activeFilter !== undefined) queryParams.set('is_active', String(activeFilter));
  queryParams.set('page_size', '100');

  const { data: usersData, isLoading } = useQuery({
    queryKey: ['users', accountSet, keyword, deptFilter, activeFilter],
    queryFn: () => api.get<{ items: UserRow[]; total: number }>(`/api/users?${queryParams.toString()}`),
  });

  const { data: depts = [] } = useQuery({
    queryKey: ['departments', accountSet],
    queryFn: () => api.get<DepartmentItem[]>('/api/departments', { silentError: true }),
    enabled: hasPermission('system:dept:view') || hasPermission('system:user:view'),
  });

  const { data: positions = [] } = useQuery({
    queryKey: ['positions', accountSet],
    queryFn: () => api.get<PositionItem[]>('/api/positions', { silentError: true }),
    enabled: hasPermission('system:position:view') || hasPermission('system:user:view'),
  });

  const { data: roles = [] } = useQuery({
    queryKey: ['roles', accountSet],
    queryFn: () => api.get<RoleItem[]>('/api/roles', { silentError: true }),
    enabled: hasPermission('system:role:view') || hasPermission('system:user:view'),
  });

  const openCreate = () => {
    setEditing(null);
    form.resetFields();
    form.setFieldsValue({
      company_name: '深圳市华畅医疗创新有限公司',
      hire_date: dayjs('2026-01-01'),
      is_reviewer: false,
      is_active: true,
      password: '',
    });
    setModalOpen(true);
  };

  const openEdit = (record: UserRow) => {
    setEditing(record);
    form.setFieldsValue({
      employee_no: record.employee_no,
      username: record.username,
      real_name: record.real_name,
      company_name: record.company_name,
      department_id: record.department_id,
      position_id: record.position_id,
      hire_date: record.hire_date ? dayjs(record.hire_date) : null,
      phone: record.phone,
      email: record.email,
      is_reviewer: record.is_reviewer,
      is_active: record.is_active,
      remark: record.remark,
    });
    setModalOpen(true);
  };

  const handleSave = async () => {
    const values = await form.validateFields();
    const payload = {
      ...values,
      hire_date: values.hire_date ? values.hire_date.format('YYYY-MM-DD') : null,
    };
    if (editing) {
      delete payload.username;
      delete payload.password;
      delete payload.role_ids;
    } else if (!payload.password) {
      payload.password = '123456';
    }
    setSaving(true);
    try {
      if (editing) {
        await api.put(`/api/users/${editing.id}`, payload);
        message.success('员工信息已更新（已写入审计日志）');
      } else {
        await api.post('/api/users', payload);
        message.success('员工账号创建成功（已写入审计日志）');
      }
      setModalOpen(false);
      qc.invalidateQueries({ queryKey: ['users'] });
    } finally {
      setSaving(false);
    }
  };

  const handleResetPwd = async () => {
    if (!pwdModalUser) return;
    const values = await pwdForm.validateFields();
    setSaving(true);
    try {
      await api.post(`/api/users/${pwdModalUser.id}/reset-password`, values);
      message.success(`已重置 ${pwdModalUser.real_name} 的登录密码`);
      setPwdModalUser(null);
      pwdForm.resetFields();
    } finally {
      setSaving(false);
    }
  };

  const handleAssignRoles = async () => {
    if (!roleModalUser) return;
    setSaving(true);
    try {
      await api.put(`/api/users/${roleModalUser.id}/roles`, { role_ids: selectedRoleIds });
      message.success('角色已更新，Redis 权限缓存已实时失效刷新');
      setRoleModalUser(null);
      qc.invalidateQueries({ queryKey: ['users'] });
      qc.invalidateQueries({ queryKey: ['roles'] });
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (id: string) => {
    await api.del(`/api/users/${id}`);
    message.success('员工账号已删除');
    qc.invalidateQueries({ queryKey: ['users'] });
  };

  return (
    <PermissionGate permission="system:user:view" showDenied>
      <Card
        title={
          <Space>
            <TeamOutlined style={{ color: '#0f6e8c' }} />
            <span>统一人员与账号管理（{usersData?.total ?? 0} 人）</span>
          </Space>
        }
        extra={
          <Space>
            <Button icon={<ReloadOutlined />} onClick={() => qc.invalidateQueries({ queryKey: ['users'] })}>
              刷新
            </Button>
            {canManage && (
              <Button type="primary" icon={<PlusOutlined />} onClick={openCreate}>
                新增员工
              </Button>
            )}
          </Space>
        }
        style={{ borderRadius: 12 }}
      >
        <div style={{ marginBottom: 14, display: 'flex', gap: 10, flexWrap: 'wrap' }}>
          <Input.Search
            allowClear
            style={{ width: 260 }}
            placeholder="搜索工号 / 姓名 / 登录名 / 手机号"
            onSearch={setKeyword}
            onChange={(e) => {
              if (!e.target.value) setKeyword('');
            }}
          />
          <Select
            allowClear
            style={{ width: 170 }}
            placeholder="按部门筛选"
            value={deptFilter}
            onChange={setDeptFilter}
            options={depts.map((d) => ({ value: d.id, label: d.name }))}
          />
          <Select
            allowClear
            style={{ width: 130 }}
            placeholder="账号状态"
            value={activeFilter}
            onChange={setActiveFilter}
            options={[
              { value: true, label: '启用' },
              { value: false, label: '已停用' },
            ]}
          />
          <Typography.Text type="secondary" style={{ lineHeight: '32px', fontSize: 12 }}>
            彻底合并旧系统 4 张分裂人员表：员工档案、登录账号、复核资格与 RBAC 角色一站式维护。
          </Typography.Text>
        </div>

        <Table<UserRow>
          rowKey="id"
          loading={isLoading}
          dataSource={usersData?.items || []}
          scroll={{ x: 1280 }}
          pagination={{ pageSize: 20, showTotal: (t) => `共 ${t} 人` }}
          columns={[
            {
              title: '工号 / 登录名',
              width: 140,
              fixed: 'left',
              render: (_, r) => (
                <div>
                  <div style={{ fontWeight: 600 }}>{r.employee_no}</div>
                  <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                    {r.username}
                  </Typography.Text>
                </div>
              ),
            },
            {
              title: '姓名',
              dataIndex: 'real_name',
              width: 110,
              fixed: 'left',
              render: (v, r) => (
                <Space size={4}>
                  <strong>{v}</strong>
                  {r.id === currentUser?.id && <Tag color="cyan">我</Tag>}
                </Space>
              ),
            },
            {
              title: '部门 / 岗位',
              width: 170,
              render: (_, r) => (
                <div>
                  <div>{r.department_name || '-'}</div>
                  <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                    {r.position_name || '-'}
                  </Typography.Text>
                </div>
              ),
            },
            { title: '所属公司', dataIndex: 'company_name', width: 220, ellipsis: true },
            {
              title: '入职日期',
              dataIndex: 'hire_date',
              width: 115,
              render: (v) => v || '-',
            },
            {
              title: 'RBAC 角色',
              width: 180,
              render: (_, r) => (
                <Space wrap size={[4, 4]}>
                  {(r.roles || []).length === 0 ? (
                    <Tag>未分配</Tag>
                  ) : (
                    r.roles.map((role) => (
                      <Tag key={role.id} color={role.code === 'super_admin' ? 'volcano' : 'blue'} style={{ margin: 0 }}>
                        {role.name}
                      </Tag>
                    ))
                  )}
                </Space>
              ),
            },
            {
              title: '复核资格',
              dataIndex: 'is_reviewer',
              width: 90,
              render: (v) => (v ? <Tag color="green">可复核</Tag> : <Tag>-</Tag>),
            },
            {
              title: '状态',
              dataIndex: 'is_active',
              width: 80,
              render: (v) => <Tag color={v ? 'green' : 'red'}>{v ? '启用' : '停用'}</Tag>,
            },
            {
              title: '操作',
              width: 240,
              fixed: 'right',
              render: (_, r) => (
                <Space size={2} wrap>
                  {canManage && (
                    <Button type="link" size="small" icon={<EditOutlined />} onClick={() => openEdit(r)}>
                      编辑
                    </Button>
                  )}
                  {canAssignRoles && (
                    <Button
                      type="link"
                      size="small"
                      icon={<SafetyOutlined />}
                      onClick={() => {
                        setRoleModalUser(r);
                        setSelectedRoleIds((r.roles || []).map((x) => x.id));
                      }}
                    >
                      角色
                    </Button>
                  )}
                  {canResetPwd && (
                    <Button
                      type="link"
                      size="small"
                      icon={<KeyOutlined />}
                      onClick={() => {
                        setPwdModalUser(r);
                        pwdForm.resetFields();
                      }}
                    >
                      密码
                    </Button>
                  )}
                  {canManage && (
                    <Popconfirm
                      title={`确定删除员工「${r.real_name}」吗？`}
                      description="管理员防自锁保护会拦截删除自己或最后一个管理员"
                      onConfirm={() => handleDelete(r.id)}
                    >
                      <Button type="link" size="small" danger icon={<DeleteOutlined />}>
                        删除
                      </Button>
                    </Popconfirm>
                  )}
                </Space>
              ),
            },
          ]}
        />
      </Card>

      <Modal
        title={editing ? `编辑员工：${editing.real_name}` : '新增员工账号'}
        open={modalOpen}
        onCancel={() => setModalOpen(false)}
        onOk={handleSave}
        confirmLoading={saving}
        width={680}
        destroyOnHidden
      >
        <Form form={form} layout="vertical">
          <Row gutter={14}>
            <Col span={8}>
              <Form.Item name="employee_no" label="工号" rules={[{ required: true, message: '请输入工号' }]}>
                <Input placeholder="例如 0020" />
              </Form.Item>
            </Col>
            <Col span={8}>
              <Form.Item name="username" label="登录名" rules={[{ required: true, message: '请输入登录名' }]}>
                <Input disabled={!!editing} placeholder="通常同工号" />
              </Form.Item>
            </Col>
            <Col span={8}>
              <Form.Item name="real_name" label="真实姓名" rules={[{ required: true, message: '请输入姓名' }]}>
                <Input placeholder="输入员工姓名" />
              </Form.Item>
            </Col>
          </Row>

          {!editing && (
            <Row gutter={14}>
              <Col span={12}>
                <Form.Item name="password" label="初始密码（留空默认 123456）">
                  <Input.Password placeholder="默认 123456，至少 6 位" />
                </Form.Item>
              </Col>
              {canAssignRoles && (
                <Col span={12}>
                  <Form.Item name="role_ids" label="初始 RBAC 角色">
                    <Select
                      mode="multiple"
                      placeholder="选择角色"
                      options={roles.map((r) => ({ value: r.id, label: r.name }))}
                    />
                  </Form.Item>
                </Col>
              )}
            </Row>
          )}

          <Row gutter={14}>
            <Col span={12}>
              <Form.Item name="department_id" label="所属部门">
                <Select allowClear options={depts.map((d) => ({ value: d.id, label: d.name }))} />
              </Form.Item>
            </Col>
            <Col span={12}>
              <Form.Item name="position_id" label="岗位">
                <Select allowClear options={positions.map((p) => ({ value: p.id, label: p.name }))} />
              </Form.Item>
            </Col>
          </Row>

          <Row gutter={14}>
            <Col span={14}>
              <Form.Item name="company_name" label="所属公司" rules={[{ required: true }]}>
                <Input />
              </Form.Item>
            </Col>
            <Col span={10}>
              <Form.Item name="hire_date" label="入职日期">
                <DatePicker style={{ width: '100%' }} />
              </Form.Item>
            </Col>
          </Row>

          <Row gutter={14}>
            <Col span={12}>
              <Form.Item name="phone" label="联系电话">
                <Input />
              </Form.Item>
            </Col>
            <Col span={12}>
              <Form.Item name="email" label="电子邮箱">
                <Input />
              </Form.Item>
            </Col>
          </Row>

          <Form.Item name="remark" label="备注">
            <Input.TextArea rows={2} />
          </Form.Item>

          <Space size={28}>
            <Form.Item name="is_reviewer" label="具备出库/验收复核资格" valuePropName="checked">
              <Switch />
            </Form.Item>
            <Form.Item name="is_active" label="账号启用状态" valuePropName="checked">
              <Switch />
            </Form.Item>
          </Space>
        </Form>
      </Modal>

      <Modal
        title={`重置密码：${pwdModalUser?.real_name || ''}`}
        open={!!pwdModalUser}
        onCancel={() => setPwdModalUser(null)}
        onOk={handleResetPwd}
        confirmLoading={saving}
        destroyOnHidden
      >
        <Form form={pwdForm} layout="vertical">
          <Form.Item
            name="new_password"
            label="新密码"
            rules={[
              { required: true, message: '请输入新密码' },
              { min: 6, message: '密码长度至少为 6 位' },
            ]}
          >
            <Input.Password placeholder="输入至少 6 位新密码" />
          </Form.Item>
        </Form>
      </Modal>

      <Modal
        title={`分配 RBAC 角色：${roleModalUser?.real_name || ''}`}
        open={!!roleModalUser}
        onCancel={() => setRoleModalUser(null)}
        onOk={handleAssignRoles}
        confirmLoading={saving}
        destroyOnHidden
      >
        <Typography.Paragraph type="secondary" style={{ fontSize: 13 }}>
          白名单模式：员工最终权限为所选角色权限点的并集。保存后后端会立即清除该员工的 Redis 权限缓存。
        </Typography.Paragraph>
        <Select
          mode="multiple"
          style={{ width: '100%' }}
          placeholder="选择一个或多个角色"
          value={selectedRoleIds}
          onChange={setSelectedRoleIds}
          options={roles.map((r) => ({
            value: r.id,
            label: `${r.name}（${r.code} · ${r.permission_codes.length} 项权限）`,
          }))}
        />
      </Modal>
    </PermissionGate>
  );
}
