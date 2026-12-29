import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { Button, Card, DatePicker, Form, Input, InputNumber, Modal, Popconfirm, Select, Space, Table, Tabs, Tag } from 'antd';
import { DeleteOutlined, PlusOutlined, TeamOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function SupplierExtPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [spOpen, setSpOpen] = useState(false);
  const [spForm] = Form.useForm();
  const [apOpen, setApOpen] = useState(false);
  const [apForm] = Form.useForm();
  const [pmOpen, setPmOpen] = useState(false);
  const [pmForm] = Form.useForm();

  const { data: salespersons = [] } = useQuery({ queryKey: ['sup-sp', accountSet], queryFn: () => api.get<any[]>('/api/purchase/salespersons') });
  const { data: authProds = [] } = useQuery({ queryKey: ['sup-ap', accountSet], queryFn: () => api.get<any[]>('/api/purchase/authorized-products') });
  const { data: prices = [] } = useQuery({ queryKey: ['price-mem', accountSet], queryFn: () => api.get<any[]>('/api/purchase/price-memory') });
  const { data: suppliers = [] } = useQuery({ queryKey: ['suppliers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/suppliers') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });

  const refresh = () => {
    ['sup-sp', 'sup-ap', 'price-mem'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));
  };

  return (
    <Card title={<Space><TeamOutlined style={{ color: '#0f6e8c' }} /><span>供商业务员授权 (GXRY)、委托品种 (SUWT) 与价格记忆 (iiukws)</span></Space>} style={{ borderRadius: 12 }}>
      <Tabs items={[
        {
          key: 'sp', label: `业务员授权 GXRY（${salespersons.length}）`,
          children: (
            <>
              <div style={{ marginBottom: 12, textAlign: 'right' }}><Button type="primary" icon={<PlusOutlined />} onClick={() => { spForm.resetFields(); setSpOpen(true); }}>登记供商业务员</Button></div>
              <Table rowKey="id" size="small" dataSource={salespersons} columns={[
                { title: '供应商', dataIndex: 'supplier_name' }, { title: '编码', dataIndex: 'code' }, { title: '姓名', dataIndex: 'name' },
                { title: '电话', dataIndex: 'phone' }, { title: '授权区域', dataIndex: 'auth_region' },
                { title: '授权效期', dataIndex: 'auth_expiry_date', render: (v, r) => v ? <Tag color={r.expiry_status === 'EXPIRED' ? 'red' : r.expiry_status === 'WARNING' ? 'orange' : 'green'}>{v} ({r.days_remaining}天)</Tag> : '-' },
                { title: '操作', render: (_, r) => <Popconfirm title="确认删除？" onConfirm={async () => { await api.del(`/api/purchase/salespersons/${r.id}`); refresh(); }}><Button size="small" type="link" danger icon={<DeleteOutlined />} /></Popconfirm> },
              ]} />
            </>
          ),
        },
        {
          key: 'ap', label: `委托品种 SUWT（${authProds.length}）`,
          children: (
            <>
              <div style={{ marginBottom: 12, textAlign: 'right' }}><Button type="primary" icon={<PlusOutlined />} onClick={() => { apForm.resetFields(); setApOpen(true); }}>绑定委托品种</Button></div>
              <Table rowKey="id" size="small" dataSource={authProds} columns={[
                { title: '供应商', dataIndex: 'supplier_name' }, { title: '委托业务员', dataIndex: 'salesperson_name' },
                { title: '器械品种', dataIndex: 'product_name' }, { title: '授权书号', dataIndex: 'auth_no' }, { title: '有效期至', dataIndex: 'valid_until' },
              ]} />
            </>
          ),
        },
        {
          key: 'pm', label: `供商价格记忆 iiukws（${prices.length}）`,
          children: (
            <>
              <div style={{ marginBottom: 12, textAlign: 'right' }}><Button type="primary" icon={<PlusOutlined />} onClick={() => { pmForm.resetFields(); setPmOpen(true); }}>设置协议参考价</Button></div>
              <Table rowKey="id" size="small" dataSource={prices} columns={[
                { title: '供应商', dataIndex: 'supplier_name' }, { title: '器械品种', dataIndex: 'product_name' },
                { title: '最近价', dataIndex: 'last_price', render: (v) => <Tag color="blue">¥{v}</Tag> },
                { title: '历史最低', dataIndex: 'lowest_price', render: (v) => `¥${v}` },
                { title: '历史最高', dataIndex: 'highest_price', render: (v) => `¥${v}` },
                { title: '平均价', dataIndex: 'avg_price', render: (v) => `¥${v}` },
                { title: '最近PO', dataIndex: 'last_po_no' }, { title: '更新日期', dataIndex: 'last_date' },
              ]} />
            </>
          ),
        },
      ]} />

      <Modal title="登记供商业务员授权 (GXRY)" open={spOpen} onCancel={() => setSpOpen(false)} destroyOnHidden onOk={async () => {
        const v = await spForm.validateFields();
        await api.post('/api/purchase/salespersons', { ...v, auth_expiry_date: v.auth_expiry_date ? v.auth_expiry_date.format('YYYY-MM-DD') : undefined });
        message.success('已登记'); setSpOpen(false); refresh();
      }}>
        <Form form={spForm} layout="vertical">
          <Form.Item name="supplier_id" label="供应商" rules={[{ required: true }]}><Select options={suppliers.map((s: any) => ({ value: s.id, label: s.name }))} /></Form.Item>
          <Space><Form.Item name="code" label="业务员编码" rules={[{ required: true }]}><Input /></Form.Item><Form.Item name="name" label="姓名" rules={[{ required: true }]}><Input /></Form.Item></Space>
          <Form.Item name="phone" label="联系电话"><Input /></Form.Item>
          <Form.Item name="auth_region" label="授权区域"><Input /></Form.Item>
          <Form.Item name="auth_expiry_date" label="授权有效期"><DatePicker style={{ width: '100%' }} /></Form.Item>
        </Form>
      </Modal>

      <Modal title="绑定供商委托品种 (SUWT)" open={apOpen} onCancel={() => setApOpen(false)} destroyOnHidden onOk={async () => {
        const v = await apForm.validateFields();
        await api.post('/api/purchase/authorized-products', { ...v, valid_until: v.valid_until ? v.valid_until.format('YYYY-MM-DD') : undefined });
        message.success('已绑定'); setApOpen(false); refresh();
      }}>
        <Form form={apForm} layout="vertical">
          <Form.Item name="supplier_id" label="供应商" rules={[{ required: true }]}><Select options={suppliers.map((s: any) => ({ value: s.id, label: s.name }))} /></Form.Item>
          <Form.Item name="salesperson_id" label="授权业务员"><Select allowClear options={salespersons.map((s: any) => ({ value: s.id, label: `${s.name} (${s.supplier_name})` }))} /></Form.Item>
          <Form.Item name="product_id" label="委托器械" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
          <Form.Item name="auth_no" label="委托书号"><Input /></Form.Item>
          <Form.Item name="valid_until" label="有效期至"><DatePicker style={{ width: '100%' }} /></Form.Item>
        </Form>
      </Modal>

      <Modal title="设置供商价格记忆 / 协议参考价" open={pmOpen} onCancel={() => setPmOpen(false)} destroyOnHidden onOk={async () => {
        const v = await pmForm.validateFields();
        await api.post('/api/purchase/price-memory', v); message.success('已保存'); setPmOpen(false); refresh();
      }}>
        <Form form={pmForm} layout="vertical">
          <Form.Item name="supplier_id" label="供应商" rules={[{ required: true }]}><Select options={suppliers.map((s: any) => ({ value: s.id, label: s.name }))} /></Form.Item>
          <Form.Item name="product_id" label="器械" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
          <Form.Item name="price" label="参考单价（元）" rules={[{ required: true }]}><InputNumber min={0.01} precision={4} style={{ width: '100%' }} /></Form.Item>
        </Form>
      </Modal>
    </Card>
  );
}
