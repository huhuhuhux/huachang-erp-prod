import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { Button, Card, Descriptions, Form, Input, InputNumber, Modal, Popconfirm, Select, Space, Table, Tabs, Tag } from 'antd';
import { BarcodeOutlined, DeleteOutlined, DownloadOutlined, EditOutlined, PlusOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function UdiBarcodePage() {
  const qc = useQueryClient();
  const { accountSet, token } = useAuthStore();
  const [scanInput, setScanInput] = useState(
    accountSet === 'demo' ? '(01)06901234567890(11)250101(17)281231(10)DEMO-ZC-01(21)SN0099' : '',
  );
  const [parsed, setParsed] = useState<any | null>(null);
  const [verOpen, setVerOpen] = useState(false);
  const [verForm] = Form.useForm();
  const [editVer, setEditVer] = useState<any | null>(null);
  const [editVerForm] = Form.useForm();
  const [hierOpen, setHierOpen] = useState(false);
  const [hierForm] = Form.useForm();
  const [ruleOpen, setRuleOpen] = useState(false);
  const [ruleForm] = Form.useForm();

  const { data: rules = [] } = useQuery({ queryKey: ['udi-rules', accountSet], queryFn: () => api.get<any[]>('/api/udi/rules') });
  const { data: hierarchies = [] } = useQuery({ queryKey: ['udi-hier', accountSet], queryFn: () => api.get<any[]>('/api/udi/hierarchies') });
  const { data: vers = [] } = useQuery({ queryKey: ['udi-ver', accountSet], queryFn: () => api.get<any[]>('/api/udi/verifications') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });

  const refresh = () => ['udi-rules', 'udi-hier', 'udi-ver'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));

  const doParse = async () => {
    const res = await api.post<any>('/api/udi/parse', { code: scanInput });
    setParsed(res);
  };

  const exportCsv = async () => {
    const res = await fetch('/api/udi/verifications?format=csv', {
      headers: { Authorization: `Bearer ${token}`, 'X-Account-Set': accountSet },
    });
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a'); a.href = url; a.download = 'udi_verifications.csv'; a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <Card title={<Space><BarcodeOutlined style={{ color: '#0f6e8c' }} /><span>UDI / 器械条码解析、包装层级与核销中心 (QXTM / UDIHX / XNOHX)</span></Space>} style={{ borderRadius: 12 }}>
      <Tabs items={[
        {
          key: 'scanner', label: 'UDI 实时扫码解析器',
          children: (
            <Space direction="vertical" size={16} style={{ width: '100%' }}>
              <Input.Search size="large" enterButton="解析 GS1 / MA 条码" value={scanInput} onChange={(e) => setScanInput(e.target.value)} onSearch={doParse} placeholder="扫码枪输入或粘贴 (01)DI(11)生产(17)效期(10)批号(21)序列号" />
              {parsed && (
                <Descriptions bordered size="small" column={2} title="解析结果">
                  <Descriptions.Item label="编码标准"><Tag color="cyan">{parsed.standard_type}</Tag></Descriptions.Item>
                  <Descriptions.Item label="解析状态">{parsed.parsed_ok ? <Tag color="green">成功</Tag> : <Tag color="red">未识别 DI</Tag>}</Descriptions.Item>
                  <Descriptions.Item label="DI 产品标识 (01)">{parsed.di_code || '-'}</Descriptions.Item>
                  <Descriptions.Item label="生产日期 (11)">{parsed.production_date || '-'}</Descriptions.Item>
                  <Descriptions.Item label="失效日期 (17)">{parsed.expiry_date || '-'}</Descriptions.Item>
                  <Descriptions.Item label="生产批号 (10)">{parsed.batch_no || '-'}</Descriptions.Item>
                  <Descriptions.Item label="序列号 (21)">{parsed.serial_no || '-'}</Descriptions.Item>
                  <Descriptions.Item label="自动匹配器械">{parsed.matched_product ? `${parsed.matched_product.code} ${parsed.matched_product.name}` : '未匹配到'}</Descriptions.Item>
                </Descriptions>
              )}
              {parsed?.parsed_ok && (
                <Button type="primary" onClick={async () => {
                  await api.post('/api/udi/verifications', { verify_type: 'UDI', code_value: scanInput, product_id: parsed.matched_product?.id, direction: 'IN' });
                  message.success('已写入 UDI 核销台账'); refresh();
                }}>一键登记为入库核销记录</Button>
              )}
            </Space>
          ),
        },
        {
          key: 'vers', label: `UDI / 序列号 / 监管码核销（${vers.length}）`,
          children: (
            <>
              <Space style={{ marginBottom: 12 }}>
                <Button type="primary" icon={<PlusOutlined />} onClick={() => { verForm.resetFields(); verForm.setFieldsValue({ verify_type: 'UDI', direction: 'IN' }); setVerOpen(true); }}>新增核销</Button>
                <Button icon={<DownloadOutlined />} onClick={exportCsv}>导出监管码 CSV</Button>
              </Space>
              <Table rowKey="id" size="small" dataSource={vers} columns={[
                { title: '类型', dataIndex: 'verify_type', render: (v) => <Tag color="blue">{v}</Tag> },
                { title: '标识码', dataIndex: 'code_value', ellipsis: true },
                { title: '批号', dataIndex: 'batch_no' }, { title: '序列号', dataIndex: 'serial_no' },
                { title: '方向', dataIndex: 'direction' }, { title: '关联单号', dataIndex: 'ref_doc_no' },
                { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'VERIFIED' ? 'green' : 'default'}>{v}</Tag> },
                { title: '操作', render: (_, r) => <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditVer(r); editVerForm.setFieldsValue(r); }}>更正</Button> },
              ]} />
            </>
          ),
        },
        {
          key: 'hier', label: `UDI 包装层级表 UDICJB（${hierarchies.length}）`,
          children: (
            <>
              <div style={{ marginBottom: 12, textAlign: 'right' }}><Button type="primary" icon={<PlusOutlined />} onClick={() => { hierForm.resetFields(); hierForm.setFieldsValue({ pack_level: 'BOX', contains_qty: 10 }); setHierOpen(true); }}>新增层级</Button></div>
              <Table rowKey="id" size="small" dataSource={hierarchies} columns={[
                { title: '器械', dataIndex: 'product_name' }, { title: '本级 DI', dataIndex: 'di_code' },
                { title: '包装层级', dataIndex: 'pack_level', render: (v) => <Tag color="purple">{v}</Tag> },
                { title: '下级 DI', dataIndex: 'next_level_di' }, { title: '内装数量', dataIndex: 'contains_qty' },
                { title: '操作', render: (_, r) => <Popconfirm title="删除？" onConfirm={async () => { await api.del(`/api/udi/hierarchies/${r.id}`); refresh(); }}><Button size="small" type="link" danger icon={<DeleteOutlined />} /></Popconfirm> },
              ]} />
            </>
          ),
        },
        {
          key: 'rules', label: `条码/UDI 规则 QXTM（${rules.length}）`,
          children: (
            <>
              <div style={{ marginBottom: 12, textAlign: 'right' }}><Button type="primary" icon={<PlusOutlined />} onClick={() => { ruleForm.resetFields(); ruleForm.setFieldsValue({ standard_type: 'GS1', batch_ai: '10', prod_date_ai: '11', expiry_ai: '17', serial_ai: '21' }); setRuleOpen(true); }}>新增规则</Button></div>
              <Table rowKey="id" size="small" dataSource={rules} columns={[
                { title: '规则编码', dataIndex: 'rule_code' }, { title: '名称', dataIndex: 'rule_name' },
                { title: '标准', dataIndex: 'standard_type', render: (v) => <Tag>{v}</Tag> },
                { title: '批号AI', dataIndex: 'batch_ai' }, { title: '生产AI', dataIndex: 'prod_date_ai' },
                { title: '效期AI', dataIndex: 'expiry_ai' }, { title: '序列AI', dataIndex: 'serial_ai' },
              ]} />
            </>
          ),
        },
      ]} />

      <Modal title="新增核销记录" open={verOpen} onCancel={() => setVerOpen(false)} destroyOnHidden onOk={async () => {
        const v = await verForm.validateFields();
        await api.post('/api/udi/verifications', v); message.success('已登记'); setVerOpen(false); refresh();
      }}>
        <Form form={verForm} layout="vertical">
          <Form.Item name="verify_type" label="类型"><Select options={[{ value: 'UDI', label: 'UDI 码' }, { value: 'SERIAL', label: '序列号' }, { value: 'SUPERVISION_CODE', label: '监管码' }]} /></Form.Item>
          <Form.Item name="code_value" label="标识码（支持扫码自动解析）" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="product_id" label="关联器械"><Select allowClear options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
          <Form.Item name="direction" label="方向"><Select options={[{ value: 'IN', label: '入库' }, { value: 'OUT', label: '出库' }, { value: 'RETURN', label: '退货' }]} /></Form.Item>
          <Form.Item name="ref_doc_no" label="关联单号"><Input /></Form.Item>
        </Form>
      </Modal>

      <Modal title="更正核销记录" open={!!editVer} onCancel={() => setEditVer(null)} destroyOnHidden onOk={async () => {
        const v = await editVerForm.validateFields();
        await api.put(`/api/udi/verifications/${editVer.id}`, v); message.success('已更正'); setEditVer(null); refresh();
      }}>
        <Form form={editVerForm} layout="vertical">
          <Form.Item name="batch_no" label="批号"><Input /></Form.Item>
          <Form.Item name="serial_no" label="序列号"><Input /></Form.Item>
          <Form.Item name="status" label="状态"><Select options={[{ value: 'VERIFIED', label: 'VERIFIED' }, { value: 'ACTIVE', label: 'ACTIVE' }, { value: 'VOID', label: 'VOID' }]} /></Form.Item>
          <Form.Item name="remark" label="更正说明"><Input /></Form.Item>
        </Form>
      </Modal>

      <Modal title="新增 UDI 包装层级" open={hierOpen} onCancel={() => setHierOpen(false)} destroyOnHidden onOk={async () => {
        const v = await hierForm.validateFields();
        await api.post('/api/udi/hierarchies', v); message.success('已保存'); setHierOpen(false); refresh();
      }}>
        <Form form={hierForm} layout="vertical">
          <Form.Item name="product_id" label="器械" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
          <Form.Item name="di_code" label="本级 DI" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="pack_level" label="层级"><Select options={[{ value: 'BASE', label: '最小销售单元' }, { value: 'BOX', label: '中包装' }, { value: 'CASE', label: '大箱' }]} /></Form.Item>
          <Form.Item name="next_level_di" label="下级 DI"><Input /></Form.Item>
          <Form.Item name="contains_qty" label="内装数量" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item>
        </Form>
      </Modal>

      <Modal title="新增条码解析规则" open={ruleOpen} onCancel={() => setRuleOpen(false)} destroyOnHidden onOk={async () => {
        const v = await ruleForm.validateFields();
        await api.post('/api/udi/rules', v); message.success('已保存'); setRuleOpen(false); refresh();
      }}>
        <Form form={ruleForm} layout="vertical">
          <Form.Item name="rule_code" label="规则编码" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="rule_name" label="规则名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="standard_type" label="标准"><Select options={[{ value: 'GS1', label: 'GS1' }, { value: 'MA', label: 'MA' }, { value: 'HIBC', label: 'HIBC' }]} /></Form.Item>
          <Space>
            <Form.Item name="batch_ai" label="批号AI"><Input style={{ width: 65 }} /></Form.Item>
            <Form.Item name="prod_date_ai" label="生产AI"><Input style={{ width: 65 }} /></Form.Item>
            <Form.Item name="expiry_ai" label="效期AI"><Input style={{ width: 65 }} /></Form.Item>
            <Form.Item name="serial_ai" label="序列AI"><Input style={{ width: 65 }} /></Form.Item>
          </Space>
        </Form>
      </Modal>
    </Card>
  );
}
