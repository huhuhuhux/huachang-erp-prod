import { appMessage as message } from '../../utils/messageBridge';
import { useMemo, useState } from 'react';
import {
  Button,
  Card,
  Form,
  Input,
  InputNumber,
  Modal,
  Popconfirm,
  Select,
  Space,
  Switch,
  Table,
  Tabs,
  Tag,
  Typography,
} from 'antd';
import { ApartmentOutlined, DeleteOutlined, EditOutlined, PlusOutlined, ReloadOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { PermissionGate } from '../../components/PermissionGate';
import { useAuthStore } from '../../stores/authStore';
import type { DepartmentItem, PositionItem, UserRow } from '../../types';

type DeptTreeNode = DepartmentItem & { children?: DeptTreeNode[] };

function buildTree(list: DepartmentItem[]): DeptTreeNode[] {
  const map = new Map<string, DeptTreeNode>();
  list.forEach((d) => map.set(d.id, { ...d }));
  const roots: DeptTreeNode[] = [];
  list.forEach((d) => {
    const node = map.get(d.id)!;
    if (d.parent_id && map.has(d.parent_id)) {
      const parent = map.get(d.parent_id)!;
      parent.children = parent.children || [];
      parent.children.push(node);
    } else {
      roots.push(node);
    }
  });
  return roots;
}

export function DepartmentsPage() {
  const qc = useQueryClient();
  const { hasPermission, accountSet } = useAuthStore();
  const canManageDept = hasPermission('system:dept:manage');
  const canManagePos = hasPermission('system:position:manage');

  const [deptModalOpen, setDeptModalOpen] = useState(false);
  const [editingDept, setEditingDept] = useState<DepartmentItem | null>(null);
  const [deptForm] = Form.useForm();

  const [posModalOpen, setPosModalOpen] = useState(false);
  const [editingPos, setEditingPos] = useState<PositionItem | null>(null);
  const [posForm] = Form.useForm();

  const [saving, setSaving] = useState(false);

  const { data: depts = [], isLoading: loadingDepts } = useQuery({
    queryKey: ['departments', accountSet],
    queryFn: () => api.get<DepartmentItem[]>('/api/departments'),
  });

  const { data: positions = [], isLoading: loadingPos } = useQuery({
    queryKey: ['positions', accountSet],
    queryFn: () => api.get<PositionItem[]>('/api/positions'),
  });

  const { data: usersRes } = useQuery({
    queryKey: ['users-brief', accountSet],
    queryFn: () => api.get<{ items: UserRow[] }>('/api/users?page_size=200', { silentError: true }),
    enabled: hasPermission('system:user:view'),
  });
  const users = usersRes?.items || [];

  const deptTree = useMemo(() => buildTree(depts), [depts]);
  const deptNameMap = useMemo(() => new Map(depts.map((d) => [d.id, d.name])), [depts]);

  const openCreateDept = () => {
    setEditingDept(null);
    deptForm.resetFields();
    deptForm.setFieldsValue({ sort_order: 100, is_active: true });
    setDeptModalOpen(true);
  };

  const openEditDept = (record: DepartmentItem) => {
    setEditingDept(record);
    deptForm.setFieldsValue({
      code: record.code,
      name: record.name,
      parent_id: record.parent_id,
      sort_order: record.sort_order,
      manager_user_id: record.manager_user_id,
      description: record.description,
      is_active: record.is_active,
    });
    setDeptModalOpen(true);
  };

  const saveDept = async () => {
    const values = await deptForm.validateFields();
    setSaving(true);
    try {
      if (editingDept) {
        await api.put(`/api/departments/${editingDept.id}`, values);
        message.success('部门信息已更新');
      } else {
        await api.post('/api/departments', values);
        message.success('部门创建成功');
      }
      setDeptModalOpen(false);
      qc.invalidateQueries({ queryKey: ['departments'] });
    } finally {
      setSaving(false);
    }
  };

  const deleteDept = async (id: string) => {
    await api.del(`/api/departments/${id}`);
    message.success('部门已删除');
    qc.invalidateQueries({ queryKey: ['departments'] });
  };

  const openCreatePos = () => {
    setEditingPos(null);
    posForm.resetFields();
    posForm.setFieldsValue({ is_active: true, managed_department_ids: [] });
    setPosModalOpen(true);
  };

  const openEditPos = (record: PositionItem) => {
    setEditingPos(record);
    posForm.setFieldsValue({
      code: record.code,
      name: record.name,
      department_id: record.department_id,
      managed_department_ids: record.managed_department_ids,
      description: record.description,
      is_active: record.is_active,
    });
    setPosModalOpen(true);
  };

  const savePos = async () => {
    const values = await posForm.validateFields();
    setSaving(true);
    try {
      if (editingPos) {
        await api.put(`/api/positions/${editingPos.id}`, values);
        message.success('岗位信息已更新');
      } else {
        await api.post('/api/positions', values);
        message.success('岗位创建成功');
      }
      setPosModalOpen(false);
      qc.invalidateQueries({ queryKey: ['positions'] });
    } finally {
      setSaving(false);
    }
  };

  const deletePos = async (id: string) => {
    await api.del(`/api/positions/${id}`);
    message.success('岗位已删除');
    qc.invalidateQueries({ queryKey: ['positions'] });
  };

  return (
    <PermissionGate anyPermissions={['system:dept:view', 'system:position:view']} showDenied>
      <Card
        title={
          <Space>
            <ApartmentOutlined style={{ color: '#0f6e8c' }} />
            <span>组织架构与岗位管理</span>
          </Space>
        }
        extra={
          <Button
            icon={<ReloadOutlined />}
            onClick={() => {
              qc.invalidateQueries({ queryKey: ['departments'] });
              qc.invalidateQueries({ queryKey: ['positions'] });
            }}
          >
            刷新
          </Button>
        }
        style={{ borderRadius: 12 }}
      >
        <Tabs
          items={[
            {
              key: 'depts',
              label: `部门组织树（${depts.length}）`,
              children: (
                <>
                  <div style={{ marginBottom: 14, display: 'flex', justifyContent: 'space-between' }}>
                    <Typography.Text type="secondary">
                      管理华畅医疗器械经营组织部门层级与负责人（支持树形结构，删除前自动校验子部门与在册员工）。
                    </Typography.Text>
                    {canManageDept && (
                      <Button type="primary" icon={<PlusOutlined />} onClick={openCreateDept}>
                        新增部门
                      </Button>
                    )}
                  </div>
                  <Table<DeptTreeNode>
                    rowKey="id"
                    loading={loadingDepts}
                    dataSource={deptTree}
                    pagination={false}
                    expandable={{ defaultExpandAllRows: true }}
                    columns={[
                      { title: '部门名称', dataIndex: 'name', width: 220, render: (v) => <strong>{v}</strong> },
                      { title: '编码', dataIndex: 'code', width: 140, render: (v) => <Tag>{v}</Tag> },
                      {
                        title: '部门负责人',
                        dataIndex: 'manager_name',
                        width: 120,
                        render: (v) => v || <Typography.Text type="secondary">未指定</Typography.Text>,
                      },
                      { title: '在册人数', dataIndex: 'user_count', width: 100, render: (v) => `${v} 人` },
                      {
                        title: '状态',
                        dataIndex: 'is_active',
                        width: 90,
                        render: (v) => <Tag color={v ? 'green' : 'default'}>{v ? '启用' : '停用'}</Tag>,
                      },
                      { title: '职责说明', dataIndex: 'description', ellipsis: true },
                      {
                        title: '操作',
                        width: 150,
                        fixed: 'right',
                        render: (_, r) =>
                          canManageDept ? (
                            <Space size={4}>
                              <Button type="link" size="small" icon={<EditOutlined />} onClick={() => openEditDept(r)}>
                                编辑
                              </Button>
                              <Popconfirm
                                title="确定删除该部门吗？"
                                description="存在子部门或员工时后端将自动拦截"
                                onConfirm={() => deleteDept(r.id)}
                              >
                                <Button type="link" size="small" danger icon={<DeleteOutlined />}>
                                  删除
                                </Button>
                              </Popconfirm>
                            </Space>
                          ) : (
                            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                              只读
                            </Typography.Text>
                          ),
                      },
                    ]}
                  />
                </>
              ),
            },
            {
              key: 'positions',
              label: `岗位与管辖范围（${positions.length}）`,
              children: (
                <>
                  <div style={{ marginBottom: 14, display: 'flex', justifyContent: 'space-between' }}>
                    <Typography.Text type="secondary">
                      岗位支持配置「管辖部门数组」，供统一审批流自动按部门路由审批人。
                    </Typography.Text>
                    {canManagePos && (
                      <Button type="primary" icon={<PlusOutlined />} onClick={openCreatePos}>
                        新增岗位
                      </Button>
                    )}
                  </div>
                  <Table<PositionItem>
                    rowKey="id"
                    loading={loadingPos}
                    dataSource={positions}
                    pagination={{ pageSize: 20 }}
                    columns={[
                      { title: '岗位名称', dataIndex: 'name', width: 160, render: (v) => <strong>{v}</strong> },
                      { title: '编码', dataIndex: 'code', width: 130, render: (v) => <Tag>{v}</Tag> },
                      { title: '所属部门', dataIndex: 'department_name', width: 130 },
                      {
                        title: '管辖部门（审批路由用）',
                        dataIndex: 'managed_department_ids',
                        render: (ids: string[]) => (
                          <Space wrap size={[4, 4]}>
                            {(ids || []).length === 0 ? (
                              <Typography.Text type="secondary">-</Typography.Text>
                            ) : (
                              ids.map((id) => (
                                <Tag color="cyan" key={id} style={{ margin: 0 }}>
                                  {deptNameMap.get(id) || id.slice(0, 6)}
                                </Tag>
                              ))
                            )}
                          </Space>
                        ),
                      },
                      { title: '在岗人数', dataIndex: 'user_count', width: 90, render: (v) => `${v} 人` },
                      {
                        title: '状态',
                        dataIndex: 'is_active',
                        width: 80,
                        render: (v) => <Tag color={v ? 'green' : 'default'}>{v ? '启用' : '停用'}</Tag>,
                      },
                      {
                        title: '操作',
                        width: 150,
                        fixed: 'right',
                        render: (_, r) =>
                          canManagePos ? (
                            <Space size={4}>
                              <Button type="link" size="small" icon={<EditOutlined />} onClick={() => openEditPos(r)}>
                                编辑
                              </Button>
                              <Popconfirm title="确定删除该岗位吗？" onConfirm={() => deletePos(r.id)}>
                                <Button type="link" size="small" danger icon={<DeleteOutlined />}>
                                  删除
                                </Button>
                              </Popconfirm>
                            </Space>
                          ) : (
                            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                              只读
                            </Typography.Text>
                          ),
                      },
                    ]}
                  />
                </>
              ),
            },
          ]}
        />
      </Card>

      <Modal
        title={editingDept ? '编辑部门' : '新增部门'}
        open={deptModalOpen}
        onCancel={() => setDeptModalOpen(false)}
        onOk={saveDept}
        confirmLoading={saving}
        destroyOnHidden
      >
        <Form form={deptForm} layout="vertical">
          <Form.Item name="code" label="部门编码" rules={[{ required: true, message: '请输入部门编码' }]}>
            <Input disabled={!!editingDept} placeholder="例如 DEPT-QA" />
          </Form.Item>
          <Form.Item name="name" label="部门名称" rules={[{ required: true, message: '请输入部门名称' }]}>
            <Input placeholder="例如 质量部" />
          </Form.Item>
          <Form.Item name="parent_id" label="上级部门">
            <Select
              allowClear
              placeholder="无（顶级部门）"
              options={depts
                .filter((d) => d.id !== editingDept?.id)
                .map((d) => ({ value: d.id, label: `${d.name} (${d.code})` }))}
            />
          </Form.Item>
          <Form.Item name="manager_user_id" label="部门负责人">
            <Select
              allowClear
              showSearch
              optionFilterProp="label"
              placeholder="选择负责人"
              options={users.map((u) => ({ value: u.id, label: `${u.real_name} (${u.employee_no})` }))}
            />
          </Form.Item>
          <Form.Item name="sort_order" label="排序值">
            <InputNumber style={{ width: '100%' }} min={0} />
          </Form.Item>
          <Form.Item name="description" label="职责说明">
            <Input.TextArea rows={2} />
          </Form.Item>
          <Form.Item name="is_active" label="启用状态" valuePropName="checked">
            <Switch />
          </Form.Item>
        </Form>
      </Modal>

      <Modal
        title={editingPos ? '编辑岗位' : '新增岗位'}
        open={posModalOpen}
        onCancel={() => setPosModalOpen(false)}
        onOk={savePos}
        confirmLoading={saving}
        destroyOnHidden
      >
        <Form form={posForm} layout="vertical">
          <Form.Item name="code" label="岗位编码" rules={[{ required: true, message: '请输入岗位编码' }]}>
            <Input disabled={!!editingPos} placeholder="例如 POS-QA-SUB" />
          </Form.Item>
          <Form.Item name="name" label="岗位名称" rules={[{ required: true, message: '请输入岗位名称' }]}>
            <Input placeholder="例如 质量复核专员" />
          </Form.Item>
          <Form.Item name="department_id" label="所属部门">
            <Select
              allowClear
              options={depts.map((d) => ({ value: d.id, label: d.name }))}
            />
          </Form.Item>
          <Form.Item name="managed_department_ids" label="管辖部门（可多选）">
            <Select
              mode="multiple"
              options={depts.map((d) => ({ value: d.id, label: d.name }))}
            />
          </Form.Item>
          <Form.Item name="description" label="岗位说明">
            <Input.TextArea rows={2} />
          </Form.Item>
          <Form.Item name="is_active" label="启用状态" valuePropName="checked">
            <Switch />
          </Form.Item>
        </Form>
      </Modal>
    </PermissionGate>
  );
}
