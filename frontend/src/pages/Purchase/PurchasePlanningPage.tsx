import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import {
  Button,
  Card,
  Col,
  DatePicker,
  Divider,
  Form,
  Input,
  InputNumber,
  Modal,
  Row,
  Select,
  Space,
  Table,
  Tabs,
  Tag,
} from 'antd';
import {
  ArrowRightOutlined,
  MinusCircleOutlined,
  PlusOutlined,
  SendOutlined,
  ShoppingOutlined,
  ThunderboltOutlined,
} from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function PurchasePlanningPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [planOpen, setPlanOpen] = useState(false);
  const [planForm] = Form.useForm();
  const [inqPushTarget, setInqPushTarget] = useState<any | null>(null);
  const [inqPushSup, setInqPushSup] = useState<string>('');
  const [inqOpen, setInqOpen] = useState(false);
  const [inqForm] = Form.useForm();
  const [ctOpen, setCtOpen] = useState(false);
  const [ctForm] = Form.useForm();
  const [ctPushTarget, setCtPushTarget] = useState<any | null>(null);
  const [ctPushRows, setCtPushRows] = useState<any[]>([]);
  const [limOpen, setLimOpen] = useState(false);
  const [limForm] = Form.useForm();

  const { data: plans = [] } = useQuery({ queryKey: ['pur-plans', accountSet], queryFn: () => api.get<any[]>('/api/purchase/plans') });
  const { data: inquiries = [] } = useQuery({ queryKey: ['pur-inquiries', accountSet], queryFn: () => api.get<any[]>('/api/purchase/inquiries') });
  const { data: contracts = [] } = useQuery({ queryKey: ['pur-contracts', accountSet], queryFn: () => api.get<any[]>('/api/purchase/contracts') });
  const { data: limits = [] } = useQuery({ queryKey: ['stock-limits', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/stock-limits') });
  const { data: suppliers = [] } = useQuery({ queryKey: ['suppliers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/suppliers') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: warehouses = [] } = useQuery({ queryKey: ['warehouses', accountSet], queryFn: () => api.get<any[]>('/api/mdm/warehouses') });

  const refresh = () => {
    ['pur-plans', 'pur-inquiries', 'pur-contracts', 'stock-limits', 'po-list', 'price-mem'].forEach((k) =>
      qc.invalidateQueries({ queryKey: [k] }),
    );
  };

  return (
    <Card title={<Space><ShoppingOutlined style={{ color: '#0f6e8c' }} /><span>采购计划、询价、合同与库存上下限量补货中心</span></Space>} style={{ borderRadius: 12 }}>
      <Tabs
        items={[
          {
            key: 'plans',
            label: `采购计划 JHJH/PHJH（${plans.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { planForm.resetFields(); planForm.setFieldsValue({ plan_type: 'REGULAR', items: [{ product_id: products[0]?.id, plan_qty: 20, est_unit_price: 18 }] }); setPlanOpen(true); }}>新建采购计划</Button>
                </div>
                <Table
                  rowKey="id" size="small" dataSource={plans}
                  expandable={{
                    expandedRowRender: (r) => (
                      <Table size="small" pagination={false} rowKey="id" dataSource={r.items || []} columns={[
                        { title: '器械', dataIndex: 'product_name' }, { title: '建议供方', dataIndex: 'supplier_name' },
                        { title: '计划量/已转', render: (_: any, i: any) => `${i.plan_qty} / ${i.converted_qty}` },
                        { title: '参考销/安全/现存/短缺', render: (_: any, i: any) => `${i.ref_sales_qty ?? 0} / ${i.min_stock_qty ?? 0} / ${i.cur_stock_qty ?? 0} / ${i.shortage_qty ?? 0}` },
                        { title: '协议价/预估价', render: (_: any, i: any) => `¥${i.agreed_price ?? 0} / ¥${i.est_unit_price ?? 0}` },
                      ]} />
                    ),
                  }}
                  columns={[
                    { title: '计划单号', dataIndex: 'plan_no', render: (v) => <Tag color="cyan">{v}</Tag> },
                    { title: '类型', dataIndex: 'plan_type', render: (v) => <Tag>{v === 'TEMP' ? '临时计划' : '常规计划'}</Tag> },
                    { title: '部门', dataIndex: 'dept_name' }, { title: '日期', dataIndex: 'plan_date' },
                    { title: '计划员', dataIndex: 'planner_name' },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'APPROVED' ? 'green' : v === 'CONVERTED' ? 'blue' : 'default'}>{v}</Tag> },
                    {
                      title: '操作', width: 290,
                      render: (_, r) => (
                        <Space size={4}>
                          {['DRAFT', 'RETURNED'].includes(r.status) && (
                            <Button size="small" type="link" icon={<SendOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/purchase/plans/${r.id}/submit`); message.success(res.message); refresh(); }}>提交审批</Button>
                          )}
                          {r.status === 'APPROVED' && (
                            <>
                              <Button size="small" type="link" icon={<ArrowRightOutlined />} onClick={() => { setInqPushTarget(r); setInqPushSup(suppliers[0]?.id || ''); }}>转询价</Button>
                              <Button size="small" type="link" icon={<ArrowRightOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/purchase/plans/${r.id}/push-po`); message.success(res.message); refresh(); }}>拆单转PO</Button>
                            </>
                          )}
                          <DocFlowButton docType="PURCHASE_PLAN" docId={r.id} docNo={r.plan_no} title="采购计划单" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'inquiries',
            label: `采购询价 JHXJ（${inquiries.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { inqForm.resetFields(); inqForm.setFieldsValue({ supplier_id: suppliers[0]?.id, items: [{ product_id: products[0]?.id, qty: 10, quoted_price: 17.5 }] }); setInqOpen(true); }}>新建询价单</Button>
                </div>
                <Table
                  rowKey="id" size="small" dataSource={inquiries}
                  expandable={{
                    expandedRowRender: (r) => (
                      <Table size="small" pagination={false} rowKey="id" dataSource={r.items || []} columns={[
                        { title: '器械', dataIndex: 'product_name' }, { title: '数量', dataIndex: 'qty' },
                        { title: '报价', dataIndex: 'quoted_price', render: (v) => `¥${v}` }, { title: '税率%', dataIndex: 'tax_rate' }, { title: '交期(天)', dataIndex: 'delivery_days' },
                      ]} />
                    ),
                  }}
                  columns={[
                    { title: '询价单号', dataIndex: 'inquiry_no', render: (v) => <Tag color="blue">{v}</Tag> },
                    { title: '供应商', dataIndex: 'supplier_name' }, { title: '询价日', dataIndex: 'inquiry_date' },
                    { title: '有效期至', dataIndex: 'valid_until' },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'CONVERTED' ? 'green' : 'gold'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={2}>
                          {r.status !== 'CONVERTED' && (
                            <Button size="small" type="link" icon={<ArrowRightOutlined />} onClick={async () => {
                              const res = await api.post<{ message: string }>(`/api/purchase/inquiries/${r.id}/select-to-po`);
                              message.success(res.message); refresh();
                            }}>定标下推PO(刷新价格记忆)</Button>
                          )}
                          <DocFlowButton docType="PURCHASE_INQUIRY" docId={r.id} docNo={r.inquiry_no} title="采购询价单" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'contracts',
            label: `采购合同 JHHT（${contracts.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { ctForm.resetFields(); ctForm.setFieldsValue({ supplier_id: suppliers[0]?.id, items: [{ product_id: products[0]?.id, contract_qty: 100, unit_price: 18 }] }); setCtOpen(true); }}>新建框架合同</Button>
                </div>
                <Table
                  rowKey="id" size="small" dataSource={contracts}
                  expandable={{
                    expandedRowRender: (r) => (
                      <Table size="small" pagination={false} rowKey="id" dataSource={r.items || []} columns={[
                        { title: '器械', dataIndex: 'product_name' }, { title: '合同量', dataIndex: 'contract_qty' },
                        { title: '已下单', dataIndex: 'ordered_qty' }, { title: '剩余量', dataIndex: 'remaining_qty' },
                        { title: '合同价', dataIndex: 'unit_price', render: (v) => `¥${v}` },
                      ]} />
                    ),
                  }}
                  columns={[
                    { title: '合同编号', dataIndex: 'contract_no', render: (v) => <Tag color="purple">{v}</Tag> },
                    { title: '合同标题', dataIndex: 'title' }, { title: '供应商', dataIndex: 'supplier_name' },
                    { title: '有效期间', render: (_, r) => `${r.start_date} ~ ${r.end_date}` },
                    { title: '不含税/税额/总额', render: (_: any, r: any) => `¥${r.subtotal_excl_tax ?? 0} / ¥${r.total_tax ?? 0} / ¥${r.total_amount}` },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'ACTIVE' ? 'green' : 'default'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          {['DRAFT', 'RETURNED'].includes(r.status) && (
                            <Button size="small" type="link" icon={<SendOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/purchase/contracts/${r.id}/submit`); message.success(res.message); refresh(); }}>提交审批生效</Button>
                          )}
                          {r.status === 'ACTIVE' && (
                            <Button size="small" type="link" icon={<ArrowRightOutlined />} onClick={() => {
                              setCtPushTarget(r);
                              setCtPushRows((r.items || []).map((i: any) => ({ contract_item_id: i.id, product_name: i.product_name, remaining_qty: Number(i.remaining_qty), qty: Math.min(1, Number(i.remaining_qty)) })));
                            }}>按余量转PO</Button>
                          )}
                          <DocFlowButton docType="PURCHASE_CONTRACT" docId={r.id} docNo={r.contract_no} title="采购合同" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'limits',
            label: `库存上下限量与补货 ASDFASDF（${limits.length}）`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { limForm.resetFields(); limForm.setFieldsValue({ warehouse_id: warehouses[0]?.id, min_qty: 20, max_qty: 200, reorder_qty: 50 }); setLimOpen(true); }}>设置上下限</Button>
                  <Button danger icon={<ThunderboltOutlined />} onClick={async () => { const res = await api.post<{ message: string }>('/api/warehouse/stock-limits/generate-plan'); message.success(res.message); refresh(); }}>缺货一键生成补货计划</Button>
                </Space>
                <Table
                  rowKey="id" size="small" dataSource={limits}
                  columns={[
                    { title: '仓库', dataIndex: 'warehouse_name' }, { title: '器械', dataIndex: 'product_name' },
                    { title: '安全下限', dataIndex: 'min_qty' }, { title: '库存上限', dataIndex: 'max_qty' },
                    { title: '建议补货量', dataIndex: 'reorder_qty' }, { title: '当前正常库存', dataIndex: 'current_qty' },
                    { title: '预警状态', dataIndex: 'alert_status', render: (v) => v === 'LOW_STOCK' ? <Tag color="red">缺货预警</Tag> : v === 'OVER_STOCK' ? <Tag color="orange">超储</Tag> : <Tag color="green">正常</Tag> },
                  ]}
                />
              </>
            ),
          },
        ]}
      />

      <Modal title="新建采购计划 (JHJH)" open={planOpen} onCancel={() => setPlanOpen(false)} width={760} destroyOnHidden onOk={async () => {
        const v = await planForm.validateFields();
        await api.post('/api/purchase/plans', v); message.success('已创建'); setPlanOpen(false); refresh();
      }}>
        <Form form={planForm} layout="vertical">
          <Row gutter={12}>
            <Col span={8}><Form.Item name="plan_type" label="类型"><Select options={[{ value: 'REGULAR', label: '常规采购计划' }, { value: 'TEMP', label: '临时紧急计划' }]} /></Form.Item></Col>
            <Col span={8}><Form.Item name="dept_name" label="申请部门"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="remark" label="备注"><Input /></Form.Item></Col>
          </Row>
          <Divider style={{ margin: '6px 0 12px' }}>计划明细</Divider>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Row gutter={8} key={key} style={{ marginBottom: 8 }}>
                    <Col span={6}><Form.Item {...rest} name={[name, 'product_id']} noStyle rules={[{ required: true }]}><Select placeholder="器械" style={{ width: '100%' }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item></Col>
                    <Col span={5}><Form.Item {...rest} name={[name, 'suggested_supplier_id']} noStyle><Select allowClear placeholder="建议供方" style={{ width: '100%' }} options={suppliers.map((s: any) => ({ value: s.id, label: s.name }))} /></Form.Item></Col>
                    <Col span={3}><Form.Item {...rest} name={[name, 'plan_qty']} noStyle rules={[{ required: true }]}><InputNumber min={1} placeholder="计划量" style={{ width: '100%' }} /></Form.Item></Col>
                    <Col span={2}><Form.Item {...rest} name={[name, 'ref_sales_qty']} noStyle><InputNumber min={0} placeholder="参考销" style={{ width: '100%' }} /></Form.Item></Col>
                    <Col span={2}><Form.Item {...rest} name={[name, 'min_stock_qty']} noStyle><InputNumber min={0} placeholder="安全下" style={{ width: '100%' }} /></Form.Item></Col>
                    <Col span={2}><Form.Item {...rest} name={[name, 'cur_stock_qty']} noStyle><InputNumber min={0} placeholder="现存" style={{ width: '100%' }} /></Form.Item></Col>
                    <Col span={3}><Form.Item {...rest} name={[name, 'agreed_price']} noStyle><InputNumber min={0} placeholder="协议价" style={{ width: '100%' }} /></Form.Item></Col>
                    <Col span={1}>{fields.length > 1 && <Button type="text" danger icon={<MinusCircleOutlined />} onClick={() => remove(name)} />}</Col>
                  </Row>
                ))}
                <Button type="dashed" block icon={<PlusOutlined />} onClick={() => add({ plan_qty: 10, est_unit_price: 0 })}>添加行</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      <Modal title={`采购计划下推询价 — ${inqPushTarget?.plan_no || ''}`} open={!!inqPushTarget} onCancel={() => setInqPushTarget(null)} onOk={async () => {
        const res = await api.post<{ message: string }>(`/api/purchase/plans/${inqPushTarget.id}/push-inquiry`, { supplier_id: inqPushSup });
        message.success(res.message); setInqPushTarget(null); refresh();
      }}>
        <Select style={{ width: '100%' }} value={inqPushSup} onChange={setInqPushSup} options={suppliers.map((s: any) => ({ value: s.id, label: s.name }))} />
      </Modal>

      <Modal title="新建采购询价单 (JHXJ)" open={inqOpen} onCancel={() => setInqOpen(false)} width={700} destroyOnHidden onOk={async () => {
        const v = await inqForm.validateFields();
        await api.post('/api/purchase/inquiries', v); message.success('已保存'); setInqOpen(false); refresh();
      }}>
        <Form form={inqForm} layout="vertical">
          <Form.Item name="supplier_id" label="供应商" rules={[{ required: true }]}><Select options={suppliers.map((s: any) => ({ value: s.id, label: s.name }))} /></Form.Item>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Row gutter={8} key={key} style={{ marginBottom: 8 }}>
                    <Col span={11}><Form.Item {...rest} name={[name, 'product_id']} noStyle rules={[{ required: true }]}><Select placeholder="器械" style={{ width: '100%' }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item></Col>
                    <Col span={5}><Form.Item {...rest} name={[name, 'qty']} noStyle rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
                    <Col span={6}><Form.Item {...rest} name={[name, 'quoted_price']} noStyle rules={[{ required: true }]}><InputNumber min={0} placeholder="报价" style={{ width: '100%' }} /></Form.Item></Col>
                    <Col span={2}>{fields.length > 1 && <Button type="text" danger icon={<MinusCircleOutlined />} onClick={() => remove(name)} />}</Col>
                  </Row>
                ))}
                <Button type="dashed" block icon={<PlusOutlined />} onClick={() => add({ qty: 10, quoted_price: 0 })}>添加行</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      <Modal title="新建采购框架合同 (JHHT)" open={ctOpen} onCancel={() => setCtOpen(false)} width={740} destroyOnHidden onOk={async () => {
        const v = await ctForm.validateFields();
        await api.post('/api/purchase/contracts', { ...v, start_date: v.start_date.format('YYYY-MM-DD'), end_date: v.end_date.format('YYYY-MM-DD') });
        message.success('已创建'); setCtOpen(false); refresh();
      }}>
        <Form form={ctForm} layout="vertical">
          <Form.Item name="title" label="合同标题" rules={[{ required: true }]}><Input /></Form.Item>
          <Row gutter={12}>
            <Col span={6}><Form.Item name="supplier_id" label="供应商" rules={[{ required: true }]}><Select options={suppliers.map((s: any) => ({ value: s.id, label: s.name }))} /></Form.Item></Col>
            <Col span={4}><Form.Item name="pay_method" label="结算方式"><Select options={[{ value: 'BANK', label: '银行转账' }, { value: 'CREDIT', label: '月结' }, { value: 'ACCEPTANCE', label: '承兑' }]} /></Form.Item></Col>
            <Col span={4}><Form.Item name="currency" label="币种"><Select options={[{ value: 'CNY', label: 'CNY' }, { value: 'USD', label: 'USD' }]} /></Form.Item></Col>
            <Col span={5}><Form.Item name="start_date" label="开始日" rules={[{ required: true }]}><DatePicker style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={5}><Form.Item name="end_date" label="结束日" rules={[{ required: true }]}><DatePicker style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="delivery_address" label="交货地址"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="quality_clause" label="质量保证条款"><Input placeholder="符合国家医疗器械GSP及注册证技术要求" /></Form.Item></Col>
          </Row>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Row gutter={8} key={key} style={{ marginBottom: 8 }}>
                    <Col span={11}><Form.Item {...rest} name={[name, 'product_id']} noStyle rules={[{ required: true }]}><Select placeholder="器械" style={{ width: '100%' }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item></Col>
                    <Col span={5}><Form.Item {...rest} name={[name, 'contract_qty']} noStyle rules={[{ required: true }]}><InputNumber min={1} placeholder="合同量" style={{ width: '100%' }} /></Form.Item></Col>
                    <Col span={6}><Form.Item {...rest} name={[name, 'unit_price']} noStyle rules={[{ required: true }]}><InputNumber min={0} placeholder="单价" style={{ width: '100%' }} /></Form.Item></Col>
                    <Col span={2}>{fields.length > 1 && <Button type="text" danger icon={<MinusCircleOutlined />} onClick={() => remove(name)} />}</Col>
                  </Row>
                ))}
                <Button type="dashed" block icon={<PlusOutlined />} onClick={() => add({ contract_qty: 10, unit_price: 0 })}>添加行</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      <Modal title={`按合同余量下推采购订单 — ${ctPushTarget?.contract_no || ''}`} open={!!ctPushTarget} onCancel={() => setCtPushTarget(null)} onOk={async () => {
        const res = await api.post<{ message: string }>(`/api/purchase/contracts/${ctPushTarget.id}/push-po`, {
          items: ctPushRows.filter((r) => r.qty > 0).map((r) => ({ contract_item_id: r.contract_item_id, qty: r.qty })),
        });
        message.success(res.message); setCtPushTarget(null); refresh();
      }}>
        <Table rowKey="contract_item_id" size="small" pagination={false} dataSource={ctPushRows} columns={[
          { title: '器械', dataIndex: 'product_name' }, { title: '剩余可执行', dataIndex: 'remaining_qty' },
          { title: '本次下推量', render: (_, r, idx) => <InputNumber min={0} value={r.qty} onChange={(v) => { const n = [...ctPushRows]; n[idx].qty = v ?? 0; setCtPushRows(n); }} /> },
        ]} />
      </Modal>

      <Modal title="配置库存上下限量 (ASDFASDF)" open={limOpen} onCancel={() => setLimOpen(false)} destroyOnHidden onOk={async () => {
        const v = await limForm.validateFields();
        await api.post('/api/warehouse/stock-limits', v); message.success('已保存'); setLimOpen(false); refresh();
      }}>
        <Form form={limForm} layout="vertical">
          <Form.Item name="warehouse_id" label="仓库" rules={[{ required: true }]}><Select options={warehouses.map((w: any) => ({ value: w.id, label: w.name }))} /></Form.Item>
          <Form.Item name="product_id" label="器械" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="min_qty" label="安全下限" rules={[{ required: true }]}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="max_qty" label="上限" rules={[{ required: true }]}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="reorder_qty" label="建议补货" rules={[{ required: true }]}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>
    </Card>
  );
}
