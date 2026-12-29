import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { Button, Card, Col, Form, Input, InputNumber, Modal, Row, Select, Space, Table, Tag } from 'antd';
import { PlusOutlined, PrinterOutlined, StarOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { PrintPreviewModal, fetchRealPrintDoc, type PrintDocData } from '../../components/PrintPreviewModal';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { useAuthStore } from '../../stores/authStore';

export function SupplierEvaluationsPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [open, setOpen] = useState(false);
  const [form] = Form.useForm();
  const [saving, setSaving] = useState(false);
  const [printDoc, setPrintDoc] = useState<PrintDocData | null>(null);
  const handlePrint = async (id?: string) => { const d = await fetchRealPrintDoc('QR-011', id); if (d) setPrintDoc(d); };

  const { data: rows = [], isLoading } = useQuery({
    queryKey: ['supplier-evals', accountSet],
    queryFn: () => api.get<any[]>('/api/first-business/evaluations'),
  });

  const { data: suppliers = [] } = useQuery({
    queryKey: ['suppliers', accountSet],
    queryFn: () => api.get<any[]>('/api/mdm/suppliers'),
  });

  const handleSave = async () => {
    const v = await form.validateFields();
    setSaving(true);
    try {
      const res = await api.post<{ message: string; total_score: number }>('/api/first-business/evaluations', v);
      message.success(`${res.message}（总分 ${res.total_score}）`);
      setOpen(false);
      form.resetFields();
      qc.invalidateQueries({ queryKey: ['supplier-evals'] });
      qc.invalidateQueries({ queryKey: ['suppliers'] });
    } finally {
      setSaving(false);
    }
  };

  const conclMap: Record<string, { label: string; color: string }> = {
    QUALIFIED: { label: '合格继续合作', color: 'green' },
    RECTIFY: { label: '限期整改', color: 'orange' },
    DISQUALIFIED: { label: '不合格淘汰', color: 'red' },
  };

  return (
    <Card
      title={<Space><StarOutlined style={{ color: '#0f6e8c' }} /><span>供方年度质量评价表（QR-011）</span></Space>}
      extra={<Space><Button icon={<PrinterOutlined />} onClick={() => handlePrint()}>打印汇总 (QR-011)</Button><Button type="primary" icon={<PlusOutlined />} onClick={() => { form.resetFields(); form.setFieldsValue({ eval_year: 2026, accept_rate_score: 20, delivery_score: 15, quality_score: 20, price_score: 15, service_score: 15, license_change_score: 10, adverse_event_score: 5 }); setOpen(true); }}>新增评价</Button></Space>}
      style={{ borderRadius: 12 }}
    >
      <Table
        rowKey="id"
        loading={isLoading}
        dataSource={rows}
        columns={[
          { title: '评价单号', dataIndex: 'eval_no', width: 170, render: (v) => <Tag>{v}</Tag> },
          { title: '供应商', dataIndex: 'supplier_name' },
          { title: '年度', dataIndex: 'eval_year', width: 80 },
          { title: '总分', dataIndex: 'total_score', width: 90, render: (v) => <strong>{v}</strong> },
          { title: '结论', dataIndex: 'conclusion', width: 130, render: (v) => <Tag color={conclMap[v]?.color}>{conclMap[v]?.label || v}</Tag> },
          { title: '评价人', dataIndex: 'evaluator_name', width: 100 },
          { title: '评价日期', dataIndex: 'eval_date', width: 120 },
          { title: '备注', dataIndex: 'comment', ellipsis: true },
          { title: '操作', width: 90, render: (_, r) => <DocFlowButton docType="SUPPLIER_EVALUATION" docId={r.id} docNo={r.eval_no} title="供方评价" /> },
        ]}
      />

      <Modal title="新建供方年度质量评价 (QR-011)" open={open} onCancel={() => setOpen(false)} onOk={handleSave} confirmLoading={saving} width={640} destroyOnHidden>
        <Form form={form} layout="vertical">
          <Row gutter={12}>
            <Col span={16}><Form.Item name="supplier_id" label="被评价供应商" rules={[{ required: true }]}><Select options={suppliers.map((s) => ({ value: s.id, label: `${s.name} (${s.code})` }))} /></Form.Item></Col>
            <Col span={8}><Form.Item name="eval_year" label="评价年度"><InputNumber style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="accept_rate_score" label="验收合格率 (0-20)"><InputNumber min={0} max={20} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="delivery_score" label="交付及时率 (0-15)"><InputNumber min={0} max={15} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="quality_score" label="产品质量 (0-20)"><InputNumber min={0} max={20} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="price_score" label="价格合理性 (0-15)"><InputNumber min={0} max={15} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="service_score" label="售后服务 (0-15)"><InputNumber min={0} max={15} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="license_change_score" label="资质合规 (0-10)"><InputNumber min={0} max={10} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="adverse_event_score" label="无不良事件 (0-5)"><InputNumber min={0} max={5} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Form.Item name="comment" label="综合评语"><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>
      <PrintPreviewModal open={!!printDoc} onClose={() => setPrintDoc(null)} doc={printDoc} />
    </Card>
  );
}
