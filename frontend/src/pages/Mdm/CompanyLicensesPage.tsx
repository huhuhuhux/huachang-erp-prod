import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { Button, Card, Drawer, Form, Input, InputNumber, Modal, Popconfirm, Space, Switch, Table, Tag } from 'antd';
import { DeleteOutlined, EditOutlined, PaperClipOutlined, PlusOutlined, SafetyCertificateOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { AttachmentPanel } from '../../components/AttachmentPanel';
import { LicenseBadge } from '../../components/LicenseBadge';
import { useAuthStore } from '../../stores/authStore';

export function CompanyLicensesPage() {
  const qc = useQueryClient();
  const { accountSet, hasPermission } = useAuthStore();
  const canManage = hasPermission('mdm:license:manage');
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<any | null>(null);
  const [attEntity, setAttEntity] = useState<any | null>(null);
  const [form] = Form.useForm();

  const { data: rows = [], isLoading } = useQuery({
    queryKey: ['company-licenses', accountSet],
    queryFn: () => api.get<any[]>('/api/mdm/company-licenses'),
  });

  const save = async () => {
    const v = await form.validateFields();
    if (editing) {
      await api.put(`/api/mdm/company-licenses/${editing.id}`, v);
      message.success('本企业证照已更新');
    } else {
      await api.post('/api/mdm/company-licenses', v);
      message.success('本企业证照已登记');
    }
    setOpen(false);
    qc.invalidateQueries({ queryKey: ['company-licenses'] });
    qc.invalidateQueries({ queryKey: ['alerts-summary'] });
  };

  return (
    <Card
      title={<Space><SafetyCertificateOutlined style={{ color: '#0f6e8c' }} /><span>本企业证照档案（深圳市华畅医疗创新有限公司）</span></Space>}
      extra={canManage && <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditing(null); form.resetFields(); form.setFieldsValue({ warn_days: 90, status: 'ACTIVE' }); setOpen(true); }}>登记证照</Button>}
      style={{ borderRadius: 12 }}
    >
      <Table
        rowKey="id"
        loading={isLoading}
        dataSource={rows}
        columns={[
          { title: '证照名称', dataIndex: 'license_name', render: (v) => <strong>{v}</strong> },
          { title: '证件编号', dataIndex: 'license_no', render: (v) => <Tag color="cyan">{v}</Tag> },
          { title: '发证机关', dataIndex: 'issuer' },
          { title: '有效期至', dataIndex: 'expiry_date', render: (v, r) => <LicenseBadge expiryDate={v} warnDays={r.warn_days} /> },
          { title: '经营范围', dataIndex: 'scope_text', ellipsis: true },
          {
            title: '操作', width: 170,
            render: (_, r) => (
              <Space size={2}>
                <Button type="link" size="small" icon={<PaperClipOutlined />} onClick={() => setAttEntity(r)}>扫描件</Button>
                {canManage && <Button type="link" size="small" icon={<EditOutlined />} onClick={() => { setEditing(r); form.setFieldsValue(r); setOpen(true); }}>编辑</Button>}
                {canManage && (
                  <Popconfirm title="确定删除？" onConfirm={async () => { await api.del(`/api/mdm/company-licenses/${r.id}`); qc.invalidateQueries({ queryKey: ['company-licenses'] }); }}>
                    <Button type="link" size="small" danger icon={<DeleteOutlined />} />
                  </Popconfirm>
                )}
              </Space>
            ),
          },
        ]}
      />

      <Modal title={editing ? '编辑本企业证照' : '登记本企业证照'} open={open} onCancel={() => setOpen(false)} onOk={save} destroyOnHidden>
        <Form form={form} layout="vertical">
          <Form.Item name="license_type" label="类型代码" rules={[{ required: true }]}><Input placeholder="BIZ_LICENSE / MED_OP_LICENSE / MED_FILING" /></Form.Item>
          <Form.Item name="license_name" label="证照名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="license_no" label="证号" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="issuer" label="发证机关"><Input /></Form.Item>
          <Form.Item name="expiry_date" label="有效期至 (YYYY-MM-DD，留空长期)"><Input placeholder="2029-12-31" /></Form.Item>
          <Form.Item name="warn_days" label="到期预警天数"><InputNumber style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="scope_text" label="核准范围"><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>

      <Drawer title={`证照扫描件：${attEntity?.license_name || ''}`} open={!!attEntity} onClose={() => setAttEntity(null)} width={520}>
        {attEntity && <AttachmentPanel entityType="company" entityId={attEntity.id} />}
      </Drawer>
    </Card>
  );
}

export function PartnerSimplePages() { return null; }
