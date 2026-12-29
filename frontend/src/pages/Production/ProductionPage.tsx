import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import {
  Alert,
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
  Table,
  Tabs,
  Tag,
} from 'antd';
import { ApartmentOutlined, MinusCircleOutlined, PlusOutlined, ThunderboltOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function ProductionPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [bomOpen, setBomOpen] = useState(false); const [bomForm] = Form.useForm();
  const [explodeData, setExplodeData] = useState<any | null>(null);
  const [mrpData, setMrpData] = useState<any | null>(null);
  const [ordOpen, setOrdOpen] = useState(false); const [ordForm] = Form.useForm();
  const [issTarget, setIssTarget] = useState<any | null>(null); const [issForm] = Form.useForm();
  const [recTarget, setRecTarget] = useState<any | null>(null); const [recForm] = Form.useForm();
  const [osOpen, setOsOpen] = useState(false); const [osForm] = Form.useForm();
  const osType = Form.useWatch('doc_type', osForm) || 'ISSUE';

  const { data: boms = [] } = useQuery({ queryKey: ['prod-boms', accountSet], queryFn: () => api.get<any[]>('/api/production/boms') });
  const { data: orders = [] } = useQuery({ queryKey: ['prod-orders', accountSet], queryFn: () => api.get<any[]>('/api/production/orders') });
  const { data: outsources = [] } = useQuery({ queryKey: ['prod-os', accountSet], queryFn: () => api.get<any[]>('/api/production/outsource') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: suppliers = [] } = useQuery({ queryKey: ['suppliers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/suppliers') });
  const { data: batches = [] } = useQuery({ queryKey: ['batches', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batches') });

  const refresh = () => ['prod-boms', 'prod-orders', 'prod-os', 'batches', 'ledger'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));

  return (
    <Card title="生产 BOM 递归树 / 缺料分析 / 制令领料完工 / 外协加工全栈">
      <Tabs
        items={[
          {
            key: 'bom',
            label: `BOM 与递归展开 (${boms.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setBomOpen(true)}>新建 BOM</Button>
                <Table rowKey="id" size="small" dataSource={boms} columns={[
                  { title: 'BOM编码', dataIndex: 'bom_code' }, { title: '成品', dataIndex: 'product_name' },
                  { title: '版本', dataIndex: 'version' }, { title: '基准量', dataIndex: 'base_qty' },
                  { title: '子件数', render: (_, r) => (r.items || []).length },
                  {
                    title: '操作',
                    render: (_, r) => (
                      <Space>
                        <Button size="small" icon={<ApartmentOutlined />} onClick={async () => { const res = await api.get<any>(`/api/production/boms/${r.id}/explode?qty=1`); setExplodeData(res); }}>多级递归展开</Button>
                        <Button size="small" type="primary" icon={<ThunderboltOutlined />} onClick={async () => { const res = await api.post<any>('/api/production/mrp-analyze', { bom_id: r.id, plan_qty: 5 }); setMrpData(res); }}>齐套缺料分析(5套)</Button>
                      </Space>
                    ),
                  },
                ]} />
                {explodeData && (
                  <Card size="small" style={{ marginTop: 12 }} title={`BOM 多级递归展开树（目标量 ${explodeData.target_qty}）`}>
                    <Table rowKey={(_, i) => String(i)} size="small" pagination={false} dataSource={explodeData.nodes || []} columns={[
                      { title: '层级', dataIndex: 'level_no', render: (v) => <Tag color="blue">L{v}</Tag> },
                      { title: '子件编码', dataIndex: 'component_code' }, { title: '子件名称', dataIndex: 'component_name' },
                      { title: '需求量', dataIndex: 'required_qty' },
                      { title: '有下级BOM', dataIndex: 'has_sub_bom', render: (v) => v ? <Tag color="purple">半成品</Tag> : '底层原料' },
                    ]} />
                  </Card>
                )}
                {mrpData && (
                  <Card size="small" style={{ marginTop: 12 }} title={`齐套缺料分析（计划量 ${mrpData.plan_qty}）`}>
                    <Alert type={mrpData.all_ready ? 'success' : 'warning'} showIcon style={{ marginBottom: 8 }} message={mrpData.all_ready ? '全部原料齐套可立即排产！' : `有 ${mrpData.shortage_count} 种原料存在缺口，请及时采购`} />
                    <Table rowKey="product_id" size="small" pagination={false} dataSource={mrpData.items || []} columns={[
                      { title: '原料', dataIndex: 'product_name' }, { title: '需求量', dataIndex: 'required_qty' },
                      { title: '合格可用量', dataIndex: 'available_qty' }, { title: '缺料量', dataIndex: 'shortage_qty', render: (v) => Number(v) > 0 ? <Tag color="red">缺 {v}</Tag> : <Tag color="green">齐套</Tag> },
                    ]} />
                  </Card>
                )}
              </>
            ),
          },
          {
            key: 'orders',
            label: `生产制令与领料完工 (${orders.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setOrdOpen(true)}>下达生产制令 (SCZL)</Button>
                <Table rowKey="id" size="small" dataSource={orders} columns={[
                  { title: '制令号', dataIndex: 'order_no' }, { title: '成品', dataIndex: 'product_name' },
                  { title: 'BOM', dataIndex: 'bom_code' }, { title: '计划/完工', render: (_, r) => `${r.plan_qty} / ${r.completed_qty}` },
                  { title: '关联销售单/批号', render: (_, r) => `${r.linked_so_no || '-'} / ${r.planned_batch_no || '-'}` },
                  { title: '车间/主管', render: (_, r) => `${r.workshop || '-'} / ${r.supervisor_name || '-'}` },
                  { title: '状态', dataIndex: 'status', render: (v) => <Tag color="blue">{v}</Tag> },
                  {
                    title: '操作', width: 320,
                    render: (_, r) => (
                      <Space wrap>
                        {r.bom_id && <Button size="small" onClick={async () => { const res = await api.post<{ message: string }>(`/api/production/orders/${r.id}/decompose`); message.success(res.message); }}>物料分解</Button>}
                        <Button size="small" onClick={() => { setIssTarget(r); issForm.setFieldsValue({ items: [{ qty: 1 }] }); }}>生产领料</Button>
                        <Button size="small" type="primary" onClick={() => { setRecTarget(r); recForm.setFieldsValue({ qty: 1, expiry_date: '2028-12-31', inspect_result: 'QUALIFIED' }); }}>验收完工入库</Button>
                        <DocFlowButton docType="PRODUCTION_ORDER" docId={r.id} docNo={r.order_no} title="生产制令" />
                      </Space>
                    ),
                  },
                ]} />
              </>
            ),
          },
          {
            key: 'outsource',
            label: `外协加工 GWCK/GWRK/GWTH (${outsources.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setOsOpen(true)}>新建外协单据</Button>
                <Table rowKey="id" size="small" dataSource={outsources} columns={[
                  { title: '单号', dataIndex: 'doc_no' },
                  { title: '类型', dataIndex: 'doc_type', render: (v) => <Tag color={v === 'ISSUE' ? 'blue' : v === 'RECEIPT' ? 'green' : 'red'}>{v}</Tag> },
                  { title: '外协厂', dataIndex: 'supplier_name' },
                  { title: '合同/结算', render: (_, r) => `${r.contract_no || '-'} / ${r.pay_method || 'BANK'}` },
                  { title: '预计归还/加工费', render: (_, r) => `${r.expected_return_date || '-'} / ￥${r.processing_fee}` },
                  { title: '日期', dataIndex: 'doc_date' },
                  { title: '明细', render: (_, r) => (r.items || []).map((i: any) => `${i.product_name}(${i.batch_no}x${i.qty})`).join('；') },
                  { title: '流程', width: 75, render: (_: any, r: any) => <DocFlowButton docType="OUTSOURCE_ORDER" docId={r.id} docNo={r.doc_no} title="外协加工单" /> },
                ]} />
              </>
            ),
          },
        ]}
      />

      <Modal title="新建 BOM" open={bomOpen} onCancel={() => setBomOpen(false)} onOk={async () => { const v = await bomForm.validateFields(); await api.post('/api/production/boms', v); message.success('已创建'); setBomOpen(false); refresh(); }} width={640} destroyOnHidden>
        <Form form={bomForm} layout="vertical" initialValues={{ base_qty: 1, version: 'V1.0', items: [{ qty_per_base: 1, scrap_rate: 0 }] }}>
          <Form.Item name="product_id" label="成品器械" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
          <Row gutter={12}><Col span={12}><Form.Item name="version" label="版本"><Input /></Form.Item></Col><Col span={12}><Form.Item name="base_qty" label="基准量"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col></Row>
          <Divider orientation="left">子件</Divider>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'component_product_id']} rules={[{ required: true }]}><Select placeholder="子件" style={{ width: 260 }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'qty_per_base']} rules={[{ required: true }]}><InputNumber placeholder="用量" min={0.01} style={{ width: 100 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'scrap_rate']}><InputNumber placeholder="损耗率" min={0} max={0.5} step={0.01} style={{ width: 100 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ qty_per_base: 1, scrap_rate: 0 })} icon={<PlusOutlined />}>添加子件</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>
      <Modal title="下达生产制令" width={600} open={ordOpen} onCancel={() => setOrdOpen(false)} onOk={async () => { const v = await ordForm.validateFields(); await api.post('/api/production/orders', v); message.success('已下达'); setOrdOpen(false); refresh(); }} destroyOnHidden>
        <Form form={ordForm} layout="vertical" initialValues={{ plan_qty: 5, workshop: '装配一车间' }}>
          <Form.Item name="product_id" label="成品器械" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
          <Form.Item name="bom_id" label="绑定 BOM"><Select allowClear options={boms.map((b: any) => ({ value: b.id, label: `${b.bom_code} - ${b.product_name}` }))} /></Form.Item>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="plan_qty" label="计划数量" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={12}><Form.Item name="workshop" label="车间"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="linked_so_no" label="关联销售订单"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="planned_batch_no" label="计划生产批号"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="supervisor_name" label="车间主管"><Input /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>
      <Modal title={`生产领料 (SCLL) — ${issTarget?.order_no || ''}`} open={!!issTarget} onCancel={() => setIssTarget(null)} onOk={async () => { const v = await issForm.validateFields(); const res = await api.post<{ message: string }>('/api/production/issues', { order_id: issTarget.id, ...v }); message.success(res.message); setIssTarget(null); refresh(); }} width={620} destroyOnHidden>
        <Form form={issForm} layout="vertical">
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'batch_id']} rules={[{ required: true }]}><Select placeholder="原料批次" style={{ width: 360 }} options={batches.filter((b: any) => Number(b.qty_on_hand) > 0).map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | 余${b.qty_available}` }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'qty']} rules={[{ required: true }]}><InputNumber placeholder="领料数" min={1} style={{ width: 100 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ qty: 1 })} icon={<PlusOutlined />}>添加批次</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>
      <Modal title={`生产验收完工入库 (SCRK) — ${recTarget?.order_no || ''}`} width={600} open={!!recTarget} onCancel={() => setRecTarget(null)} onOk={async () => { const v = await recForm.validateFields(); const res = await api.post<{ message: string }>('/api/production/receipts', { order_id: recTarget.id, ...v }); message.success(res.message); setRecTarget(null); refresh(); }} destroyOnHidden>
        <Form form={recForm} layout="vertical">
          <Row gutter={12}>
            <Col span={12}><Form.Item name="batch_no" label="成品批号" rules={[{ required: true }]}><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="sterilization_batch" label="灭菌批号"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="expiry_date" label="有效期" rules={[{ required: true }]}><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={12}><Form.Item name="inspect_result" label="验收结果"><Select options={[{ value: 'QUALIFIED', label: '合格' }, { value: 'UNQUALIFIED', label: '不合格' }]} /></Form.Item></Col>
            <Col span={6}><Form.Item name="qty" label="完工数" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="qualified_qty" label="合格数"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="scrap_qty" label="报废数"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="unit_cost" label="单位成本"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Form.Item name="remark" label="备注"><Input /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新建外协加工单" open={osOpen} onCancel={() => setOsOpen(false)} onOk={async () => { const v = await osForm.validateFields(); const res = await api.post<{ message: string }>('/api/production/outsource', v); message.success(res.message); setOsOpen(false); refresh(); }} width={760} destroyOnHidden>
        <Form form={osForm} layout="vertical" initialValues={{ doc_type: 'ISSUE', processing_fee: 0, pay_method: 'BANK', items: [{ qty: 1, expiry_date: '2028-12-31' }] }}>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="doc_type" label="类型"><Select options={[{ value: 'ISSUE', label: '外协出库 GWCK' }, { value: 'RECEIPT', label: '外协入库 GWRK' }, { value: 'RETURN', label: '外协退货 GWTH' }]} /></Form.Item></Col>
            <Col span={10}><Form.Item name="supplier_id" label="外协厂" rules={[{ required: true }]}><Select options={suppliers.map((s: any) => ({ value: s.id, label: s.name }))} /></Form.Item></Col>
            <Col span={6}><Form.Item name="processing_fee" label="加工费"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="contract_no" label="外协合同号"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="pay_method" label="结算方式"><Select options={[{ value: 'BANK', label: '对公转账' }, { value: 'MONTHLY', label: '月结' }, { value: 'CASH', label: '现金' }]} /></Form.Item></Col>
            <Col span={6}><Form.Item name="expected_return_date" label="预计回货日"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={6}><Form.Item name="quality_standard" label="质量标准"><Input placeholder="按图纸及YY标准" /></Form.Item></Col>
          </Row>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    {osType === 'RECEIPT' ? (
                      <>
                        <Form.Item {...rest} name={[name, 'product_id']} rules={[{ required: true }]}><Select placeholder="成品" style={{ width: 170 }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
                        <Form.Item {...rest} name={[name, 'batch_no']} rules={[{ required: true }]}><Input placeholder="批号" style={{ width: 120 }} /></Form.Item>
                        <Form.Item {...rest} name={[name, 'expiry_date']} rules={[{ required: true }]}><Input placeholder="YYYY-MM-DD" style={{ width: 120 }} /></Form.Item>
                      </>
                    ) : (
                      <Form.Item {...rest} name={[name, 'batch_id']} rules={[{ required: true }]}><Select placeholder="库存批次" style={{ width: 340 }} options={batches.filter((b: any) => Number(b.qty_on_hand) > 0).map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | 余${b.qty_available}` }))} /></Form.Item>
                    )}
                    <Form.Item {...rest} name={[name, 'qty']} rules={[{ required: true }]}><InputNumber placeholder="数量" min={1} style={{ width: 90 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ qty: 1, expiry_date: '2028-12-31' })} icon={<PlusOutlined />}>添加明细</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>
    </Card>
  );
}
