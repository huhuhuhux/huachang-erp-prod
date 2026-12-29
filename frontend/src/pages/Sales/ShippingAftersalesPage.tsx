import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { Button, Card, Col, Form, Input, InputNumber, Modal, Row, Select, Space, Table, Tabs, Tag } from 'antd';
import { CarOutlined, EditOutlined, PlusOutlined, PrinterOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { PrintPreviewModal, fetchRealPrintDoc, type PrintDocData } from '../../components/PrintPreviewModal';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { useAuthStore } from '../../stores/authStore';

export function ShippingAftersalesPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [shipOpen, setShipOpen] = useState(false);
  const [shipForm] = Form.useForm();
  const [signTarget, setSignTarget] = useState<any | null>(null);
  const [signForm] = Form.useForm();
  const [asOpen, setAsOpen] = useState(false);
  const [editingAs, setEditingAs] = useState<any | null>(null);
  const [asForm] = Form.useForm();
  const [cpOpen, setCpOpen] = useState(false);
  const [editingCp, setEditingCp] = useState<any | null>(null);
  const [cpForm] = Form.useForm();
  const [printDoc, setPrintDoc] = useState<PrintDocData | null>(null);

  const { data: shipments = [] } = useQuery({ queryKey: ['shipments', accountSet], queryFn: () => api.get<any[]>('/api/sales/shipments') });
  const { data: afterSales = [] } = useQuery({ queryKey: ['after-sales', accountSet], queryFn: () => api.get<any[]>('/api/sales/after-sales') });
  const { data: complaints = [] } = useQuery({ queryKey: ['complaints', accountSet], queryFn: () => api.get<any[]>('/api/sales/complaints') });
  const { data: deliveryNotes = [] } = useQuery({ queryKey: ['delivery-notes', accountSet], queryFn: () => api.get<any[]>('/api/sales/delivery-notes') });
  const { data: carriers = [] } = useQuery({ queryKey: ['carriers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/carriers') });
  const { data: customers = [] } = useQuery({ queryKey: ['customers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/customers') });

  const refresh = () => {
    ['shipments', 'after-sales', 'complaints'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));
  };

  const handlePrint = async (code: string, docId?: string) => {
    const data = await fetchRealPrintDoc(code, docId);
    if (data) setPrintDoc(data);
  };

  return (
    <Card title={<Space><CarOutlined style={{ color: '#0f6e8c' }} /><span>运输冷链签收、售后服务 (QR-018) 与客户投诉 (QR-016)</span></Space>} style={{ borderRadius: 12 }}>
      <Tabs
        items={[
          {
            key: 'ship',
            label: `运输与签收（${shipments.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}><Button type="primary" icon={<PlusOutlined />} onClick={() => { shipForm.resetFields(); setShipOpen(true); }}>登记承运单</Button></div>
                <Table
                  rowKey="id" dataSource={shipments} scroll={{ x: 1150 }}
                  columns={[
                    { title: '运输单号', dataIndex: 'shipment_no' }, { title: '随货同行单', dataIndex: 'delivery_note_no' },
                    { title: '承运商', dataIndex: 'carrier_name' }, { title: '运单/委托号', render: (_: any, r: any) => [r.tracking_no, r.entrust_no].filter(Boolean).join('/') || '-' },
                    { title: '车牌/冷藏箱', render: (_: any, r: any) => [r.vehicle_plate, r.cold_box_code].filter(Boolean).join('/') || '-' },
                    { title: '方式', dataIndex: 'transport_mode', render: (v) => <Tag color={v === 'COLD' ? 'blue' : 'default'}>{v}</Tag> },
                    { title: '温度(高/低/均/环)', render: (_: any, r: any) => `${r.max_temp_c ?? '-'}/${r.min_temp_c ?? '-'}/${r.avg_temp_c ?? '-'}/${r.ambient_temp_c ?? '-'}℃` },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'SIGNED' ? 'green' : v === 'ABNORMAL' ? 'red' : 'processing'}>{v}</Tag> },
                    { title: '签收人', dataIndex: 'signer_name' },
                    { title: '操作', render: (_, r) => (
                      <Space size={4}>
                        {r.status === 'IN_TRANSIT' && <Button type="link" size="small" onClick={() => { setSignTarget(r); signForm.resetFields(); }}>客户签收</Button>}
                        <DocFlowButton docType="SHIPMENT" docId={r.id} docNo={r.shipment_no} title="运输单" />
                      </Space>
                    ) },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'as',
            label: `售后服务 QR-018（${afterSales.length}）`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditingAs(null); asForm.resetFields(); setAsOpen(true); }}>登记售后</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-018')}>打印汇总 (QR-018)</Button>
                </Space>
                <Table rowKey="id" dataSource={afterSales} columns={[
                  { title: '单号', dataIndex: 'service_no' }, { title: '客户', dataIndex: 'customer_name' },
                  { title: '类型', dataIndex: 'service_type' }, { title: '描述', dataIndex: 'description', ellipsis: true },
                  { title: '结果', dataIndex: 'result' }, { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'CLOSED' ? 'green' : 'orange'}>{v}</Tag> },
                  { title: '操作', render: (_, r) => (
                    <Space size={4}>
                      <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditingAs(r); asForm.setFieldsValue(r); setAsOpen(true); }}>编辑/结案</Button>
                      <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-018', r.id)}>打印</Button>
                      <DocFlowButton docType="AFTER_SALE" docId={r.id} docNo={r.service_no} title="售后单" />
                    </Space>
                  ) },
                ]} />
              </>
            ),
          },
          {
            key: 'cp',
            label: `客户投诉 QR-016（${complaints.length}）`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button danger type="primary" icon={<PlusOutlined />} onClick={() => { setEditingCp(null); cpForm.resetFields(); setCpOpen(true); }}>登记投诉</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-016')}>打印汇总 (QR-016)</Button>
                </Space>
                <Table rowKey="id" dataSource={complaints} columns={[
                  { title: '投诉单号', dataIndex: 'complaint_no' }, { title: '客户', dataIndex: 'customer_name' },
                  { title: '严重度', dataIndex: 'severity', render: (v) => <Tag color={v === 'CRITICAL' || v === 'HIGH' ? 'red' : 'orange'}>{v}</Tag> },
                  { title: '内容', dataIndex: 'content', ellipsis: true },
                  { title: '质量部介入', dataIndex: 'need_qa', render: (v) => (v ? <Tag color="red">需要</Tag> : '-') },
                  { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'CLOSED' ? 'green' : 'orange'}>{v}</Tag> },
                  { title: '操作', render: (_, r) => (
                    <Space size={4}>
                      <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditingCp(r); cpForm.setFieldsValue(r); setCpOpen(true); }}>处理/结案</Button>
                      <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-016', r.id)}>打印</Button>
                      <DocFlowButton docType="COMPLAINT" docId={r.id} docNo={r.complaint_no} title="投诉单" />
                    </Space>
                  ) },
                ]} />
              </>
            ),
          },
        ]}
      />

      <Modal title="登记运输承运单 (YSJL/CYDD 全字段)" open={shipOpen} onCancel={() => setShipOpen(false)} width={760} onOk={async () => { const v = await shipForm.validateFields(); await api.post('/api/sales/shipments', v); message.success('已登记'); setShipOpen(false); refresh(); }} destroyOnHidden>
        <Form form={shipForm} layout="vertical" initialValues={{ transport_mode: 'NORMAL' }}>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="delivery_note_id" label="随货同行单" rules={[{ required: true }]}><Select options={deliveryNotes.map((d: any) => ({ value: d.id, label: `${d.note_no} (${d.customer_name})` }))} /></Form.Item></Col>
            <Col span={12}><Form.Item name="carrier_id" label="承运商" rules={[{ required: true }]}><Select options={carriers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={6}><Form.Item name="tracking_no" label="物流单号"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="entrust_no" label="委托运输单号"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="vehicle_plate" label="车牌号"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="cold_box_code" label="冷藏箱编号"><Input /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="ship_address" label="启运地址"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="receive_address" label="送达地址"><Input /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={6}><Form.Item name="receiver_contact" label="收货联系人"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="receiver_phone" label="收货电话"><Input /></Form.Item></Col>
            <Col span={4}><Form.Item name="transport_mode" label="方式"><Select options={[{ value: 'NORMAL', label: '常温' }, { value: 'COLD', label: '冷链' }]} /></Form.Item></Col>
            <Col span={4}><Form.Item name="transit_hours" label="时长(h)"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={4}><Form.Item name="distance_km" label="距离(km)"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={5}><Form.Item name="depart_temp_c" label="启运℃"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={5}><Form.Item name="max_temp_c" label="最高℃"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={5}><Form.Item name="min_temp_c" label="最低℃"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={5}><Form.Item name="avg_temp_c" label="平均℃"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={4}><Form.Item name="ambient_temp_c" label="环境℃"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>

      <Modal title="客户签收确认" open={!!signTarget} onCancel={() => setSignTarget(null)} onOk={async () => { const v = await signForm.validateFields(); const res = await api.post<{ message: string }>(`/api/sales/shipments/${signTarget.id}/sign`, v); message.success(res.message); setSignTarget(null); refresh(); }} destroyOnHidden>
        <Form form={signForm} layout="vertical">
          <Form.Item name="signer_name" label="签收人" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="arrival_temp_c" label="到货温度 (℃, 冷链必填)"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item>
        </Form>
      </Modal>

      <Modal title={editingAs ? `编辑/结案售后服务 (${editingAs.service_no})` : '登记售后服务 (QR-018)'} open={asOpen} onCancel={() => setAsOpen(false)} onOk={async () => {
        const v = await asForm.validateFields();
        if (editingAs) await api.put(`/api/sales/after-sales/${editingAs.id}`, v);
        else await api.post('/api/sales/after-sales', v);
        message.success('已保存'); setAsOpen(false); refresh();
      }} destroyOnHidden>
        <Form form={asForm} layout="vertical" initialValues={{ service_type: 'FOLLOW_UP', status: 'OPEN' }}>
          {!editingAs && <Form.Item name="customer_id" label="客户" rules={[{ required: true }]}><Select options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>}
          {!editingAs && <Form.Item name="service_type" label="服务类型"><Select options={[{ value: 'INSTALL', label: '装机' }, { value: 'TRAINING', label: '培训' }, { value: 'REPAIR', label: '维修' }, { value: 'FOLLOW_UP', label: '回访' }]} /></Form.Item>}
          <Form.Item name="description" label="服务内容" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
          <Form.Item name="action_taken" label="采取措施"><Input /></Form.Item>
          <Form.Item name="result" label="处理结果"><Input /></Form.Item>
          {editingAs && <Form.Item name="status" label="状态"><Select options={[{ value: 'OPEN', label: '处理中' }, { value: 'CLOSED', label: '已结案' }]} /></Form.Item>}
        </Form>
      </Modal>

      <Modal title={editingCp ? `处理/结案客户投诉 (${editingCp.complaint_no})` : '登记客户投诉 (QR-016)'} open={cpOpen} onCancel={() => setCpOpen(false)} onOk={async () => {
        const v = await cpForm.validateFields();
        if (editingCp) await api.put(`/api/sales/complaints/${editingCp.id}`, v);
        else await api.post('/api/sales/complaints', v);
        message.success('已保存'); setCpOpen(false); refresh();
      }} destroyOnHidden>
        <Form form={cpForm} layout="vertical" initialValues={{ severity: 'MEDIUM', status: 'OPEN' }}>
          {!editingCp && <Form.Item name="customer_id" label="客户" rules={[{ required: true }]}><Select options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>}
          {!editingCp && <Form.Item name="severity" label="严重度"><Select options={[{ value: 'LOW', label: '低' }, { value: 'MEDIUM', label: '中' }, { value: 'HIGH', label: '高(需质量部介入)' }, { value: 'CRITICAL', label: '严重(需质量部介入)' }]} /></Form.Item>}
          {!editingCp && <Form.Item name="content" label="投诉内容" rules={[{ required: true }]}><Input.TextArea rows={3} /></Form.Item>}
          <Form.Item name="investigation" label="调查情况"><Input.TextArea rows={2} /></Form.Item>
          <Form.Item name="corrective_plan" label="整改措施"><Input.TextArea rows={2} /></Form.Item>
          {editingCp && (
            <>
              <Form.Item name="qa_conclusion" label="质量部结案意见"><Input /></Form.Item>
              <Form.Item name="status" label="状态"><Select options={[{ value: 'OPEN', label: '待处理' }, { value: 'INVESTIGATING', label: '调查中' }, { value: 'CLOSED', label: '已结案' }]} /></Form.Item>
            </>
          )}
        </Form>
      </Modal>

      <PrintPreviewModal open={!!printDoc} onClose={() => setPrintDoc(null)} doc={printDoc} />
    </Card>
  );
}
