import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { Button, Card, Form, Input, InputNumber, Modal, Popconfirm, Select, Space, Switch, Table, Tabs, Tag } from 'antd';
import { DeleteOutlined, EditOutlined, PlusOutlined, SafetyCertificateOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function MdmCompliancePage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [lmOpen, setLmOpen] = useState(false);
  const [editLm, setEditLm] = useState<any | null>(null);
  const [lmForm] = Form.useForm();
  const [tcOpen, setTcOpen] = useState(false);
  const [editTc, setEditTc] = useState<any | null>(null);
  const [tcForm] = Form.useForm();

  const { data: matrix = [] } = useQuery({ queryKey: ['lic-matrix', accountSet], queryFn: () => api.get<any[]>('/api/mdm/license-matrix') });
  const { data: taxCodes = [] } = useQuery({ queryKey: ['tax-codes', accountSet], queryFn: () => api.get<any[]>('/api/mdm/tax-codes') });

  return (
    <Card title={<Space><SafetyCertificateOutlined style={{ color: '#0f6e8c' }} /><span>证照对照表 (TreeZzDzb/SuppZzDzb/ClntZzDzb) 与税收编码分类 (Ssbh)</span></Space>} style={{ borderRadius: 12 }}>
      <Tabs items={[
        {
          key: 'matrix', label: `证照对照规则矩阵（${matrix.length}）`,
          children: (
            <>
              <div style={{ marginBottom: 12, textAlign: 'right' }}>
                <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditLm(null); lmForm.resetFields(); lmForm.setFieldsValue({ subject_type: 'SUPPLIER_DIST', device_class: 'II', is_required: true, block_on_exp: true, warn_days: 90 }); setLmOpen(true); }}>新增规则</Button>
              </div>
              <Table rowKey="id" size="small" dataSource={matrix} columns={[
                { title: '主体类型', dataIndex: 'subject_type', render: (v) => <Tag color="blue">{v}</Tag> },
                { title: '器械类别', dataIndex: 'device_class', render: (v) => <Tag>{v}</Tag> },
                { title: '必查证照名称', dataIndex: 'license_name' },
                { title: '必填', dataIndex: 'is_required', render: (v) => (v ? <Tag color="green">必查</Tag> : '选填') },
                { title: '过期硬阻断', dataIndex: 'block_on_exp', render: (v) => (v ? <Tag color="red">阻断</Tag> : <Tag color="orange">提醒</Tag>) },
                { title: '预警天数', dataIndex: 'warn_days', render: (v) => `${v}天` },
                { title: '操作', render: (_, r) => (
                  <Space size={4}>
                    <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditLm(r); lmForm.setFieldsValue(r); setLmOpen(true); }}>编辑</Button>
                    <Popconfirm title="确认删除？" onConfirm={async () => { await api.del(`/api/mdm/license-matrix/${r.id}`); qc.invalidateQueries({ queryKey: ['lic-matrix'] }); }}>
                      <Button size="small" type="link" danger icon={<DeleteOutlined />} />
                    </Popconfirm>
                  </Space>
                ) },
              ]} />
            </>
          ),
        },
        {
          key: 'tax', label: `医疗器械税收分类编码 Ssbh（${taxCodes.length}）`,
          children: (
            <>
              <div style={{ marginBottom: 12, textAlign: 'right' }}>
                <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditTc(null); tcForm.resetFields(); tcForm.setFieldsValue({ default_tax_rate: 13 }); setTcOpen(true); }}>新增税收编码</Button>
              </div>
              <Table rowKey="id" size="small" dataSource={taxCodes} columns={[
                { title: '税收分类编码', dataIndex: 'code', render: (v) => <Tag color="cyan">{v}</Tag> },
                { title: '分类名称', dataIndex: 'name' }, { title: '简称', dataIndex: 'short_name' },
                { title: '默认税率%', dataIndex: 'default_tax_rate' }, { title: '说明', dataIndex: 'description', ellipsis: true },
                { title: '操作', render: (_, r) => (
                  <Space size={4}>
                    <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditTc(r); tcForm.setFieldsValue(r); setTcOpen(true); }}>编辑</Button>
                    <Popconfirm title="确认删除？" onConfirm={async () => { await api.del(`/api/mdm/tax-codes/${r.id}`); qc.invalidateQueries({ queryKey: ['tax-codes'] }); }}>
                      <Button size="small" type="link" danger icon={<DeleteOutlined />} />
                    </Popconfirm>
                  </Space>
                ) },
              ]} />
            </>
          ),
        },
      ]} />

      <Modal title={editLm ? '编辑证照对照规则' : '新增证照对照规则'} open={lmOpen} onCancel={() => setLmOpen(false)} destroyOnHidden onOk={async () => {
        const v = await lmForm.validateFields();
        if (editLm) await api.put(`/api/mdm/license-matrix/${editLm.id}`, v);
        else await api.post('/api/mdm/license-matrix', v);
        message.success('已保存'); setLmOpen(false); qc.invalidateQueries({ queryKey: ['lic-matrix'] });
      }}>
        <Form form={lmForm} layout="vertical">
          <Form.Item name="subject_type" label="主体类型"><Select options={[
            { value: 'COMPANY', label: '本企业' }, { value: 'SUPPLIER_MFG', label: '生产型供商' },
            { value: 'SUPPLIER_DIST', label: '经销型供商' }, { value: 'CUSTOMER_HOSP', label: '医疗机构客户' },
            { value: 'CUSTOMER_DIST', label: '经营企业客户' }, { value: 'CARRIER', label: '承运商' },
          ]} /></Form.Item>
          <Form.Item name="device_class" label="器械类别"><Select options={[{ value: 'ALL', label: '全部' }, { value: 'I', label: 'I类' }, { value: 'II', label: 'II类' }, { value: 'III', label: 'III类' }]} /></Form.Item>
          <Form.Item name="license_name" label="证照名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Space><Form.Item name="is_required" label="必查" valuePropName="checked"><Switch /></Form.Item><Form.Item name="block_on_exp" label="过期硬阻断" valuePropName="checked"><Switch /></Form.Item></Space>
          <Form.Item name="warn_days" label="提前预警天数"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item>
        </Form>
      </Modal>

      <Modal title={editTc ? '编辑税收编码' : '新增税收编码'} open={tcOpen} onCancel={() => setTcOpen(false)} destroyOnHidden onOk={async () => {
        const v = await tcForm.validateFields();
        if (editTc) await api.put(`/api/mdm/tax-codes/${editTc.id}`, v);
        else await api.post('/api/mdm/tax-codes', v);
        message.success('已保存'); setTcOpen(false); qc.invalidateQueries({ queryKey: ['tax-codes'] });
      }}>
        <Form form={tcForm} layout="vertical">
          <Form.Item name="code" label="税收编码" rules={[{ required: true }]}><Input disabled={!!editTc} /></Form.Item>
          <Form.Item name="name" label="分类名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="short_name" label="简称"><Input /></Form.Item>
          <Form.Item name="default_tax_rate" label="默认税率(%)"><InputNumber min={0} max={20} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="description" label="说明"><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>
    </Card>
  );
}
