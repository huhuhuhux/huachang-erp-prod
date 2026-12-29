import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { Button, Card, Col, Divider, Form, Input, InputNumber, Modal, Row, Select, Space, Switch, Table, Tabs, Tag } from 'antd';
import { DashboardOutlined, PlusOutlined, PrinterOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { PrintPreviewModal, fetchRealPrintDoc, type PrintDocData } from '../../components/PrintPreviewModal';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { useAuthStore } from '../../stores/authStore';

export function TempMaintainPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [tempOpen, setTempOpen] = useState(false);
  const [tempForm] = Form.useForm();
  const [inspOpen, setInspOpen] = useState(false);
  const [inspForm] = Form.useForm();
  const [printDoc, setPrintDoc] = useState<PrintDocData | null>(null);
  const handlePrint = async (code: string) => { const d = await fetchRealPrintDoc(code); if (d) setPrintDoc(d); };

  const { data: temps = [] } = useQuery({ queryKey: ['temp-logs', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/temp-logs') });
  const { data: maintains = [] } = useQuery({ queryKey: ['stock-maintains', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/inspections') });
  const { data: warehouses = [] } = useQuery({ queryKey: ['warehouses', accountSet], queryFn: () => api.get<any[]>('/api/mdm/warehouses') });
  const { data: batches = [] } = useQuery({ queryKey: ['batches', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batches') });

  const saveTemp = async () => {
    const v = await tempForm.validateFields();
    const res = await api.post<{ message: string; is_abnormal: boolean }>('/api/warehouse/temp-logs', v);
    if (res.is_abnormal) message.warning(res.message);
    else message.success(res.message);
    setTempOpen(false);
    qc.invalidateQueries({ queryKey: ['temp-logs'] });
    qc.invalidateQueries({ queryKey: ['alerts-summary'] });
  };

  const saveMaintain = async () => {
    const v = await inspForm.validateFields();
    const res = await api.post<{ message: string }>('/api/warehouse/inspections', v);
    message.success(res.message);
    setInspOpen(false);
    qc.invalidateQueries({ queryKey: ['stock-maintains'] });
    qc.invalidateQueries({ queryKey: ['batches'] });
  };

  return (
    <Card
      title={<Space><DashboardOutlined style={{ color: '#0f6e8c' }} /><span>库房温湿度记录 (QR-013 调控前后复测) & 在库检查养护 (QR-014 六项核对)</span></Space>}
      style={{ borderRadius: 12 }}
    >
      <Tabs
        items={[
          {
            key: 'temp',
            label: `温湿度记录 QR-013（${temps.length}）`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { tempForm.resetFields(); tempForm.setFieldsValue({ warehouse_id: warehouses[0]?.id, period: 'AM', temp_c: 22.0, humidity_pct: 50.0 }); setTempOpen(true); }}>
                    登记温湿度
                  </Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-013')}>打印温湿度记录表 (QR-013)</Button>
                </Space>
                <Table
                  rowKey="id"
                  dataSource={temps}
                  scroll={{ x: 1250 }}
                  columns={[
                    { title: '日期', dataIndex: 'log_date', width: 105 },
                    { title: '时段', dataIndex: 'period', width: 70 },
                    { title: '仓库', dataIndex: 'warehouse_name', width: 110 },
                    { title: '仪表编号', dataIndex: 'device_code', width: 100 },
                    { title: '室外(℃/%)', width: 105, render: (_, r) => r.outdoor_temp_c != null ? `${r.outdoor_temp_c} / ${r.outdoor_humidity_pct ?? '-'}` : '-' },
                    { title: '库内温度(℃)', dataIndex: 'temp_c', width: 100, render: (v, r) => <strong style={{ color: r.is_abnormal ? '#dc2626' : '#059669' }}>{v}</strong> },
                    { title: '库内湿度(%)', dataIndex: 'humidity_pct', width: 100 },
                    { title: '调控后复测', width: 145, render: (_, r) => r.after_temp_c != null ? `${r.after_temp_c}℃ / ${r.after_humidity_pct ?? '-'}% (${r.recheck_time || '-'})` : '-' },
                    { title: '状态', dataIndex: 'is_abnormal', width: 100, render: (v) => <Tag color={v ? 'red' : 'green'}>{v ? '越界报警' : '正常'}</Tag> },
                    { title: '异常说明 / 调控措施', render: (_, r) => r.abnormal_note || r.action_taken || '-' },
                    { title: '记录人', dataIndex: 'recorder_name', width: 85 },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'maintain',
            label: `在库检查养护 QR-014（${maintains.length}）`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => {
                    inspForm.resetFields();
                    inspForm.setFieldsValue({
                      maintain_type: 'GENERAL', check_qty: 0,
                      appearance_ok: true, packaging_ok: true, label_ok: true, expiry_ok: true, hygiene_ok: true, storage_cond_ok: true,
                      recheck_needed: false, conclusion: 'QUALIFIED', lock_batch: false,
                    });
                    setInspOpen(true);
                  }}>
                    登记在库养护
                  </Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-014')}>打印库房检查记录 (QR-014)</Button>
                </Space>
                <Table
                  rowKey="id"
                  dataSource={maintains}
                  scroll={{ x: 1180 }}
                  columns={[
                    { title: '养护单号', dataIndex: 'inspect_no', width: 155, render: (v) => <Tag>{v}</Tag> },
                    { title: '器械', dataIndex: 'product_name', width: 170 },
                    { title: '批号', dataIndex: 'batch_no', width: 125 },
                    { title: '类型', dataIndex: 'maintain_type', width: 90, render: (v) => <Tag color={v === 'KEY' ? 'gold' : 'default'}>{v === 'KEY' ? '重点养护' : '一般养护'}</Tag> },
                    { title: '检查数', dataIndex: 'check_qty', width: 80 },
                    {
                      title: '6项GSP核对', width: 220,
                      render: (_, r) => (
                        <Space size={2} wrap>
                          <Tag color={r.appearance_ok ? 'green' : 'red'}>外</Tag>
                          <Tag color={r.packaging_ok ? 'green' : 'red'}>包</Tag>
                          <Tag color={r.label_ok ? 'green' : 'red'}>标</Tag>
                          <Tag color={r.expiry_ok ? 'green' : 'red'}>效</Tag>
                          <Tag color={r.hygiene_ok ? 'green' : 'red'}>卫</Tag>
                          <Tag color={r.storage_cond_ok ? 'green' : 'red'}>储</Tag>
                        </Space>
                      ),
                    },
                    { title: '建议复检', dataIndex: 'recheck_needed', width: 85, render: (v) => (v ? <Tag color="orange">需复检</Tag> : '-') },
                    { title: '结论', dataIndex: 'conclusion', width: 85, render: (v) => <Tag color={v === 'QUALIFIED' ? 'green' : 'red'}>{v === 'QUALIFIED' ? '合格' : '异常'}</Tag> },
                    { title: '锁定批次', dataIndex: 'batch_locked', width: 85, render: (v) => (v ? <Tag color="red">已锁定</Tag> : '-') },
                    { title: '检查人', dataIndex: 'inspector_name', width: 85 },
                    { title: '操作', width: 80, fixed: 'right', render: (_, r) => <DocFlowButton docType="STOCK_MAINTAIN" docId={r.id} docNo={r.inspect_no} title="在库养护单" /> },
                  ]}
                />
              </>
            ),
          },
        ]}
      />

      <Modal title="登记库房温湿度与调控复测 (QR-013)" open={tempOpen} onCancel={() => setTempOpen(false)} onOk={saveTemp} width={680} destroyOnHidden>
        <Form form={tempForm} layout="vertical">
          <Row gutter={12}>
            <Col span={9}><Form.Item name="warehouse_id" label="仓库" rules={[{ required: true }]}><Select options={warehouses.map((w: any) => ({ value: w.id, label: w.name }))} /></Form.Item></Col>
            <Col span={7}><Form.Item name="period" label="时段"><Select options={[{ value: 'AM', label: '上午' }, { value: 'PM', label: '下午' }, { value: 'MANUAL', label: '手动复测' }]} /></Form.Item></Col>
            <Col span={8}><Form.Item name="device_code" label="温湿度计编号"><Input placeholder="如 TH-WH01-A" /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={6}><Form.Item name="outdoor_temp_c" label="室外温度(℃)"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="outdoor_humidity_pct" label="室外湿度(%)"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="temp_c" label="库内温度(℃)" rules={[{ required: true }]}><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="humidity_pct" label="库内湿度(%)" rules={[{ required: true }]}><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Form.Item name="action_taken" label="调控/纠偏措施"><Input.TextArea rows={2} placeholder="越界时填写开空调/除湿机等措施" /></Form.Item>
          <Divider orientation="left" style={{ margin: '6px 0 10px', fontSize: 13 }}>调控后复测记录（选填）</Divider>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="after_temp_c" label="调控后温度(℃)"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="after_humidity_pct" label="调控后湿度(%)"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="recheck_time" label="复测时间"><Input placeholder="如 14:30" /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>

      <Modal title="登记在库检查养护与 6 项核对 (QR-014)" open={inspOpen} onCancel={() => setInspOpen(false)} onOk={saveMaintain} width={680} destroyOnHidden>
        <Form form={inspForm} layout="vertical">
          <Form.Item name="batch_id" label="在库批次" rules={[{ required: true }]}><Select showSearch optionFilterProp="label" options={batches.map((b: any) => ({ value: b.id, label: `${b.product_name} | 批号 ${b.batch_no} | 在库 ${b.qty_on_hand}` }))} /></Form.Item>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="maintain_type" label="养护类型"><Select options={[{ value: 'GENERAL', label: '一般养护' }, { value: 'KEY', label: '重点养护' }]} /></Form.Item></Col>
            <Col span={8}><Form.Item name="check_qty" label="本次检查数量"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="conclusion" label="检查结论"><Select options={[{ value: 'QUALIFIED', label: '合格' }, { value: 'ABNORMAL', label: '异常' }]} /></Form.Item></Col>
          </Row>
          <Divider orientation="left" style={{ margin: '4px 0 10px', fontSize: 13 }}>6 项 GSP 在库检查核对开关</Divider>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="appearance_ok" label="① 外观完好" valuePropName="checked"><Switch /></Form.Item></Col>
            <Col span={8}><Form.Item name="packaging_ok" label="② 包装无破损受潮" valuePropName="checked"><Switch /></Form.Item></Col>
            <Col span={8}><Form.Item name="label_ok" label="③ 标签标识清晰" valuePropName="checked"><Switch /></Form.Item></Col>
            <Col span={8}><Form.Item name="expiry_ok" label="④ 效期正常无过期" valuePropName="checked"><Switch /></Form.Item></Col>
            <Col span={8}><Form.Item name="hygiene_ok" label="⑤ 库房卫生防虫鼠" valuePropName="checked"><Switch /></Form.Item></Col>
            <Col span={8}><Form.Item name="storage_cond_ok" label="⑥ 储运温湿条件合规" valuePropName="checked"><Switch /></Form.Item></Col>
          </Row>
          <Form.Item name="action_taken" label="处置措施"><Input.TextArea rows={2} /></Form.Item>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="recheck_needed" label="建议质量管理部门复检" valuePropName="checked"><Switch /></Form.Item></Col>
            <Col span={12}><Form.Item name="lock_batch" label="异常时一键锁定该批次（禁出）" valuePropName="checked"><Switch /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>
      <PrintPreviewModal open={!!printDoc} onClose={() => setPrintDoc(null)} doc={printDoc} />
    </Card>
  );
}
