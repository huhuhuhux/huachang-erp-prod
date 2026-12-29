import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import {
  Button,
  Card,
  Col,
  Divider,
  Form,
  Input,
  InputNumber,
  Modal,
  Row,
  Select,
  Space,
  Statistic,
  Table,
  Tabs,
  Tag,
} from 'antd';
import { MinusCircleOutlined, PlusOutlined, SwapOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

const DOC_LABELS: Record<string, { label: string; color: string }> = {
  STSH: { label: 'STSH 受托收货', color: 'cyan' },
  STTH: { label: 'STTH 受托退货', color: 'volcano' },
  STSB: { label: 'STSB 受托调价', color: 'geekblue' },
  STJS: { label: 'STJS 受托结算(应付)', color: 'green' },
  WTFH: { label: 'WTFH 委托发货', color: 'blue' },
  WTTH: { label: 'WTTH 委托退货(回仓)', color: 'orange' },
  WTSB: { label: 'WTSB 委托调价', color: 'purple' },
  WTJS: { label: 'WTJS 委托结算(应收)', color: 'gold' },
};

export function ConsignmentPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [docModal, setDocModal] = useState(false);
  const [docType, setDocType] = useState<string>('STSH');
  const [form] = Form.useForm();

  const { data: summary = [] } = useQuery({ queryKey: ['cg-sum', accountSet], queryFn: () => api.get<any[]>('/api/consignment/summary') });
  const { data: entrustedStocks = [] } = useQuery({
    queryKey: ['cg-st-stock', accountSet],
    queryFn: () => api.get<any[]>('/api/consignment/stocks?consign_type=ENTRUSTED_IN'),
  });
  const { data: consignedStocks = [] } = useQuery({
    queryKey: ['cg-wt-stock', accountSet],
    queryFn: () => api.get<any[]>('/api/consignment/stocks?consign_type=CONSIGNED_OUT'),
  });
  const { data: docs = [] } = useQuery({ queryKey: ['cg-docs', accountSet], queryFn: () => api.get<any[]>('/api/consignment/docs') });

  const { data: suppliers = [] } = useQuery({ queryKey: ['suppliers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/suppliers') });
  const { data: customers = [] } = useQuery({ queryKey: ['customers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/customers') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: batches = [] } = useQuery({ queryKey: ['batches', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batches') });

  const refresh = () => ['cg-sum', 'cg-st-stock', 'cg-wt-stock', 'cg-docs', 'batches', 'ledger'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));

  const openDoc = (dt: string) => {
    setDocType(dt);
    form.resetFields();
    form.setFieldsValue({ doc_type: dt, items: [{ qty: 1, unit_price: 25, tax_rate: 13 }] });
    setDocModal(true);
  };

  const stSum = summary.find((x: any) => x.consign_type === 'ENTRUSTED_IN') || { partner_count: 0, total_on_hand: 0, total_settled: 0, total_value: 0 };
  const wtSum = summary.find((x: any) => x.consign_type === 'CONSIGNED_OUT') || { partner_count: 0, total_on_hand: 0, total_settled: 0, total_value: 0 };
  const isEntrusted = ['STSH', 'STTH', 'STSB', 'STJS'].includes(docType);

  return (
    <Card
      title={<Space><SwapOutlined style={{ color: '#0f6e8c' }} /><span>委托 / 受托代销管理全栈（GOODSTKC / GOODWTKC + 8 类单据 STSH/STTH/STSB/STJS/WTFH/WTTH/WTSB/WTJS）</span></Space>}
      style={{ borderRadius: 12 }}
    >
      <Row gutter={12} style={{ marginBottom: 16 }}>
        <Col xs={12} md={6}><Card size="small"><Statistic title="受托在库数量 (GOODSTKC)" value={stSum.total_on_hand} /></Card></Col>
        <Col xs={12} md={6}><Card size="small"><Statistic title="受托库存货值" value={stSum.total_value} prefix="￥" /></Card></Col>
        <Col xs={12} md={6}><Card size="small"><Statistic title="委托在外数量 (GOODWTKC)" value={wtSum.total_on_hand} /></Card></Col>
        <Col xs={12} md={6}><Card size="small"><Statistic title="委托在外货值" value={wtSum.total_value} prefix="￥" /></Card></Col>
      </Row>

      <Tabs
        items={[
          {
            key: 'entrusted',
            label: `受托代销 (供应商放货我司代卖 ${entrustedStocks.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }} wrap>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => openDoc('STSH')}>STSH 受托收货</Button>
                  <Button onClick={() => openDoc('STTH')}>STTH 受托退货</Button>
                  <Button onClick={() => openDoc('STSB')}>STSB 受托调价</Button>
                  <Button type="dashed" onClick={() => openDoc('STJS')}>STJS 受托结算(生应付)</Button>
                </Space>
                <Table
                  rowKey="id" size="small" dataSource={entrustedStocks}
                  columns={[
                    { title: '供应商', dataIndex: 'partner_name' },
                    { title: '器械', render: (_: any, r: any) => `${r.product_code} ${r.product_name}` },
                    { title: '批号', dataIndex: 'batch_no' },
                    { title: '效期', dataIndex: 'expiry_date', render: (v) => v || '-' },
                    { title: '受托在库', dataIndex: 'qty_on_hand', render: (v) => <b>{v}</b> },
                    { title: '已结算', dataIndex: 'settled_qty' },
                    { title: '代销单价', dataIndex: 'unit_price', render: (v) => `￥${v}` },
                    { title: '税率', dataIndex: 'tax_rate', render: (v) => `${v}%` },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'consigned',
            label: `委托代销 (我司放货客户代卖 ${consignedStocks.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }} wrap>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => openDoc('WTFH')}>WTFH 委托发货(过期422拦截)</Button>
                  <Button onClick={() => openDoc('WTTH')}>WTTH 委托退货(回总部仓)</Button>
                  <Button onClick={() => openDoc('WTSB')}>WTSB 委托调价</Button>
                  <Button type="dashed" onClick={() => openDoc('WTJS')}>WTJS 委托结算(生应收)</Button>
                </Space>
                <Table
                  rowKey="id" size="small" dataSource={consignedStocks}
                  columns={[
                    { title: '客户/医院', dataIndex: 'partner_name' },
                    { title: '器械', render: (_: any, r: any) => `${r.product_code} ${r.product_name}` },
                    { title: '批号', dataIndex: 'batch_no' },
                    { title: '效期', dataIndex: 'expiry_date', render: (v) => v || '-' },
                    { title: '委托在外', dataIndex: 'qty_on_hand', render: (v) => <b>{v}</b> },
                    { title: '已结算', dataIndex: 'settled_qty' },
                    { title: '结算单价', dataIndex: 'unit_price', render: (v) => `￥${v}` },
                    { title: '税率', dataIndex: 'tax_rate', render: (v) => `${v}%` },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'docs',
            label: `全部代销单据流水 (${docs.length})`,
            children: (
              <Table
                rowKey="id" size="small" dataSource={docs}
                expandable={{
                  expandedRowRender: (r) => (
                    <Table rowKey="id" size="small" pagination={false} dataSource={r.items || []} columns={[
                      { title: '器械', render: (_: any, i: any) => `${i.product_code} ${i.product_name}` },
                      { title: '批号', dataIndex: 'batch_no' },
                      { title: '数量', dataIndex: 'qty' },
                      { title: '原价', dataIndex: 'old_price', render: (v: any) => v != null ? `￥${v}` : '-' },
                      { title: '单价', dataIndex: 'unit_price', render: (v: any) => `￥${v}` },
                      { title: '金额', dataIndex: 'line_amount', render: (v: any) => `￥${v}` },
                    ]} />
                  ),
                }}
                columns={[
                  { title: '单号', dataIndex: 'doc_no' },
                  { title: '单据类型', dataIndex: 'doc_type', render: (v) => <Tag color={DOC_LABELS[v]?.color || 'default'}>{DOC_LABELS[v]?.label || v}</Tag> },
                  { title: '往来单位', dataIndex: 'partner_name' },
                  { title: '日期', dataIndex: 'doc_date' },
                  { title: '数量/金额', render: (_: any, r: any) => `${r.total_qty} / ￥${r.total_amount}` },
                  { title: '往来单号', dataIndex: 'finance_ref', render: (v) => v ? <Tag color="green">{v}</Tag> : '-' },
                  { title: '经办人', dataIndex: 'operator_name' },
                  { title: '流程', width: 75, render: (_: any, r: any) => <DocFlowButton docType="CONSIGNMENT_DOC" docId={r.id} docNo={r.doc_no} title={`代销单 ${r.doc_type}`} /> },
                ]}
              />
            ),
          },
        ]}
      />

      <Modal
        title={`新建代销单据 — ${DOC_LABELS[docType]?.label || docType}`}
        width={860}
        open={docModal}
        onCancel={() => setDocModal(false)}
        destroyOnHidden
        onOk={async () => {
          const v = await form.validateFields();
          const res = await api.post<{ message: string }>('/api/consignment/docs', { ...v, doc_type: docType });
          message.success(res.message); setDocModal(false); refresh();
        }}
      >
        <Form form={form} layout="vertical">
          <Row gutter={12}>
            <Col span={12}>
              <Form.Item name="partner_id" label={isEntrusted ? '供应商 (受托方来源)' : '客户/医院 (委托代销方)'} rules={[{ required: true }]}>
                <Select
                  showSearch
                  optionFilterProp="label"
                  options={(isEntrusted ? suppliers : customers).map((x: any) => ({ value: x.id, label: x.name }))}
                />
              </Form.Item>
            </Col>
            <Col span={12}>
              <Form.Item name="remark" label="备注"><Input /></Form.Item>
            </Col>
          </Row>
          <Divider orientation="left">明细行</Divider>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" wrap style={{ display: 'flex', marginBottom: 8 }}>
                    {docType === 'WTFH' ? (
                      <Form.Item {...rest} name={[name, 'batch_id']} rules={[{ required: true }]}>
                        <Select
                          placeholder="选择总部批次(自动校验效期)"
                          style={{ width: 390 }}
                          options={batches.filter((b: any) => Number(b.qty_on_hand) > 0).map((b: any) => ({
                            value: b.id,
                            label: `${b.product_name} | ${b.batch_no} | 效期${b.expiry_date} | 余${b.qty_available}`,
                          }))}
                        />
                      </Form.Item>
                    ) : (
                      <>
                        <Form.Item {...rest} name={[name, 'product_id']} rules={[{ required: true }]}>
                          <Select placeholder="器械" style={{ width: 220 }} options={products.map((p: any) => ({ value: p.id, label: `${p.code} ${p.name}` }))} />
                        </Form.Item>
                        <Form.Item {...rest} name={[name, 'batch_no']} rules={[{ required: true }]}>
                          <Input placeholder="批号" style={{ width: 130 }} />
                        </Form.Item>
                        {docType === 'STSH' && (
                          <Form.Item {...rest} name={[name, 'expiry_date']}>
                            <Input placeholder="效期 YYYY-MM-DD" style={{ width: 130 }} />
                          </Form.Item>
                        )}
                      </>
                    )}
                    <Form.Item {...rest} name={[name, 'qty']} rules={[{ required: true }]}>
                      <InputNumber placeholder="数量" min={docType.endsWith('SB') ? 0 : 0.01} style={{ width: 90 }} />
                    </Form.Item>
                    <Form.Item {...rest} name={[name, 'unit_price']} rules={[{ required: true }]}>
                      <InputNumber placeholder={docType.endsWith('SB') ? '新单价' : '单价'} min={0} style={{ width: 100 }} />
                    </Form.Item>
                    <Form.Item {...rest} name={[name, 'tax_rate']}>
                      <InputNumber placeholder="税率%" min={0} max={20} style={{ width: 80 }} />
                    </Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ qty: 1, unit_price: 0, tax_rate: 13 })} icon={<PlusOutlined />}>添加明细</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>
    </Card>
  );
}
