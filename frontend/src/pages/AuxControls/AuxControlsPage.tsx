import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import {
  Button,
  Card,
  Form,
  Input,
  Modal,
  Popconfirm,
  Select,
  Space,
  Table,
  Tabs,
  Tag,
} from 'antd';
import { CheckOutlined, ControlOutlined, PlusOutlined, SendOutlined, StopOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useNavigate } from 'react-router-dom';
import dayjs from 'dayjs';
import { api } from '../../api/client';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { useAuthStore } from '../../stores/authStore';

export function AuxControlsPage() {
  const qc = useQueryClient();
  const navigate = useNavigate();
  const { accountSet } = useAuthStore();

  const [xgOpen, setXgOpen] = useState(false);
  const [xgForm] = Form.useForm();
  const [permOpen, setPermOpen] = useState(false);
  const [permForm] = Form.useForm();

  const { data: unapproved = [] } = useQuery({ queryKey: ['aux-unapproved', accountSet], queryFn: () => api.get<any[]>('/api/aux/unapproved-bills') });
  const { data: cancellable = [] } = useQuery({ queryKey: ['aux-cancel', accountSet], queryFn: () => api.get<any[]>('/api/aux/cancellable-orders') });
  const { data: docChanges = [] } = useQuery({ queryKey: ['aux-xgqs', accountSet], queryFn: () => api.get<any[]>('/api/aux/doc-change-requests') });
  const { data: permChanges = [] } = useQuery({ queryKey: ['aux-perm', accountSet], queryFn: () => api.get<any[]>('/api/aux/perm-change-requests') });
  const { data: usersResp } = useQuery({ queryKey: ['users', accountSet], queryFn: () => api.get<any>('/api/users?page_size=100', { silentError: true }) });
  const users: any[] = Array.isArray(usersResp) ? usersResp : usersResp?.items || [];
  const { data: rolesResp } = useQuery({ queryKey: ['roles', accountSet], queryFn: () => api.get<any>('/api/roles', { silentError: true }) });
  const roles: any[] = Array.isArray(rolesResp) ? rolesResp : rolesResp?.items || [];

  const refresh = () => {
    ['aux-unapproved', 'aux-cancel', 'aux-xgqs', 'aux-perm', 'users'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));
  };

  return (
    <Card
      title={<Space><ControlOutlined style={{ color: '#0f6e8c' }} /><span>辅助管控中心（未审核单据 / 订单作废 / 单据修改申请 / 权限修改申请）</span></Space>}
      style={{ borderRadius: 12 }}
    >
      <Tabs
        items={[
          {
            key: 'unapproved',
            label: `未审核单据总览 NOHEBILLLIST（${unapproved.length}）`,
            children: (
              <Table
                rowKey={(r) => `${r.bill_type}-${r.id}`}
                size="small"
                dataSource={unapproved}
                columns={[
                  { title: '单据类型', dataIndex: 'bill_type', render: (v) => <Tag color="cyan">{v}</Tag> },
                  { title: '单据编号', dataIndex: 'doc_no' },
                  { title: '标题', dataIndex: 'title' },
                  { title: '制单人', dataIndex: 'applicant_name' },
                  { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'IN_APPROVAL' ? 'processing' : 'orange'}>{v}</Tag> },
                  { title: '创建时间', dataIndex: 'created_at', render: (v) => dayjs(v).format('YYYY-MM-DD HH:mm') },
                  { title: '跳转处理', render: (_, r) => <Button size="small" type="link" onClick={() => navigate(r.target_route)}>前往处理</Button> },
                ]}
              />
            ),
          },
          {
            key: 'cancel',
            label: `订单作废管理 CancelDD（${cancellable.length}）`,
            children: (
              <Table
                rowKey={(r) => `${r.order_type}-${r.id}`}
                size="small"
                dataSource={cancellable}
                columns={[
                  { title: '订单类型', dataIndex: 'order_type', render: (v) => <Tag color={v === 'PURCHASE_ORDER' ? 'blue' : 'green'}>{v === 'PURCHASE_ORDER' ? '采购订单' : '销售订单'}</Tag> },
                  { title: '订单编号', dataIndex: 'doc_no' },
                  { title: '往来单位', dataIndex: 'partner_name' },
                  { title: '日期', dataIndex: 'order_date' },
                  { title: '金额', dataIndex: 'total_amount', render: (v) => `¥${v}` },
                  { title: '状态', dataIndex: 'status', render: (v) => <Tag>{v}</Tag> },
                  { title: '经办人', dataIndex: 'owner_name' },
                  {
                    title: '操作',
                    render: (_, r) => (
                      <Space size={4}>
                        <Popconfirm
                          title={`确定作废订单 ${r.doc_no}？`}
                          onConfirm={async () => {
                            const res = await api.post<{ message: string }>('/api/aux/cancel-order', {
                              order_type: r.order_type, order_id: r.id, reason: '辅助管控中心人工取消作废',
                            });
                            message.success(res.message); refresh();
                          }}
                        >
                          <Button size="small" type="link" danger icon={<StopOutlined />}>作废订单</Button>
                        </Popconfirm>
                        <DocFlowButton docType={r.order_type} docId={r.id} docNo={r.doc_no} title={r.order_type === 'PURCHASE_ORDER' ? '采购订单' : '销售订单'} />
                      </Space>
                    ),
                  },
                ]}
              />
            ),
          },
          {
            key: 'xgqs',
            label: `单据修改申请单 XGQS（${docChanges.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { xgForm.resetFields(); setXgOpen(true); }}>新建单据修改申请</Button>
                </div>
                <Table
                  rowKey="id" size="small" dataSource={docChanges}
                  columns={[
                    { title: '申请单号', dataIndex: 'request_no' },
                    { title: '目标类型', dataIndex: 'target_doc_type' },
                    { title: '目标单号', dataIndex: 'target_doc_no', render: (v) => <Tag color="blue">{v}</Tag> },
                    { title: '修改原因', dataIndex: 'reason', ellipsis: true },
                    { title: '申请人', dataIndex: 'applicant_name' },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'EXECUTED' ? 'green' : v === 'APPROVED' ? 'cyan' : v === 'IN_APPROVAL' ? 'processing' : 'default'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          {['DRAFT', 'RETURNED'].includes(r.status) && (
                            <Button size="small" type="link" icon={<SendOutlined />} onClick={async () => {
                              const res = await api.post<{ message: string }>(`/api/aux/doc-change-requests/${r.id}/submit`);
                              message.success(res.message); refresh();
                            }}>提交审批</Button>
                          )}
                          {r.status === 'APPROVED' && (
                            <Button size="small" type="link" icon={<CheckOutlined />} onClick={async () => {
                              const res = await api.post<{ message: string }>(`/api/aux/doc-change-requests/${r.id}/execute`);
                              message.success(res.message); refresh();
                            }}>标记已执行</Button>
                          )}
                          <DocFlowButton docType="DOC_CHANGE_REQUEST" docId={r.id} docNo={r.request_no} title="单据修改申请" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'perm',
            label: `权限修改申请 PARAXGSQ（${permChanges.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { permForm.resetFields(); setPermOpen(true); }}>新建权限变更申请</Button>
                </div>
                <Table
                  rowKey="id" size="small" dataSource={permChanges}
                  columns={[
                    { title: '申请单号', dataIndex: 'request_no' },
                    { title: '目标员工', dataIndex: 'target_user_name' },
                    { title: '申请授予角色', dataIndex: 'requested_role_names' },
                    { title: '申请原因', dataIndex: 'reason', ellipsis: true },
                    { title: '申请人', dataIndex: 'applicant_name' },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'EXECUTED' ? 'green' : v === 'IN_APPROVAL' ? 'processing' : 'default'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          {['DRAFT', 'RETURNED'].includes(r.status) && (
                            <Button size="small" type="link" icon={<SendOutlined />} onClick={async () => {
                              const res = await api.post<{ message: string }>(`/api/aux/perm-change-requests/${r.id}/submit`);
                              message.success(res.message); refresh();
                            }}>提交审批并生效</Button>
                          )}
                          <DocFlowButton docType="PERM_CHANGE_REQUEST" docId={r.id} docNo={r.request_no} title="权限变更申请" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
        ]}
      />

      <Modal title="新建单据修改申请单 (XGQS)" open={xgOpen} onCancel={() => setXgOpen(false)} destroyOnHidden onOk={async () => {
        const v = await xgForm.validateFields();
        const res = await api.post<{ message: string }>('/api/aux/doc-change-requests', {
          target_doc_type: v.target_doc_type,
          target_doc_no: v.target_doc_no,
          field_changes_json: [{ field: v.field_name, before: v.before_val, after: v.after_val }],
          reason: v.reason,
        });
        message.success(res.message); setXgOpen(false); refresh();
      }}>
        <Form form={xgForm} layout="vertical" initialValues={{ target_doc_type: 'PURCHASE_ORDER' }}>
          <Form.Item name="target_doc_type" label="目标单据类型">
            <Select options={[{ value: 'PURCHASE_ORDER', label: '采购订单' }, { value: 'SALES_ORDER', label: '销售订单' }, { value: 'SALES_OUTBOUND', label: '销售出库' }]} />
          </Form.Item>
          <Form.Item name="target_doc_no" label="目标单据编号" rules={[{ required: true }]}><Input placeholder="例如 PO-DEMO-0001" /></Form.Item>
          <Form.Item name="field_name" label="申请修改字段" rules={[{ required: true }]}><Input placeholder="例如 expected_date / remark" /></Form.Item>
          <Space style={{ width: '100%' }}>
            <Form.Item name="before_val" label="修改前内容"><Input /></Form.Item>
            <Form.Item name="after_val" label="修改后内容" rules={[{ required: true }]}><Input /></Form.Item>
          </Space>
          <Form.Item name="reason" label="修改原因" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>

      <Modal title="新建权限修改申请 (PARAXGSQ — 审批通过自动生效并清缓存)" open={permOpen} onCancel={() => setPermOpen(false)} destroyOnHidden onOk={async () => {
        const v = await permForm.validateFields();
        const res = await api.post<{ message: string }>('/api/aux/perm-change-requests', v);
        message.success(res.message); setPermOpen(false); refresh();
      }}>
        <Form form={permForm} layout="vertical">
          <Form.Item name="target_user_id" label="目标员工" rules={[{ required: true }]}>
            <Select showSearch optionFilterProp="label" options={users.map((u: any) => ({ value: u.id, label: `${u.username} ${u.real_name}` }))} />
          </Form.Item>
          <Form.Item name="requested_role_ids" label="申请变更为以下角色" rules={[{ required: true }]}>
            <Select mode="multiple" options={roles.map((r: any) => ({ value: r.id, label: r.name }))} />
          </Form.Item>
          <Form.Item name="reason" label="变更原因" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>
    </Card>
  );
}
