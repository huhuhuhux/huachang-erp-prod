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
  Switch,
  Table,
  Tabs,
  Tag,
} from 'antd';
import {
  ArrowRightOutlined,
  CheckCircleOutlined,
  EditOutlined,
  MinusCircleOutlined,
  PlusOutlined,
  ShopOutlined,
} from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function ChainStorePage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [storeFilter, setStoreFilter] = useState<string>('');
  const [storeModal, setStoreModal] = useState(false);
  const [editingStore, setEditingStore] = useState<any | null>(null);
  const [storeForm] = Form.useForm();

  const [reqModal, setReqModal] = useState(false);
  const [reqForm] = Form.useForm();
  const [dispModal, setDispModal] = useState(false);
  const [dispForm] = Form.useForm();
  const [recTarget, setRecTarget] = useState<any | null>(null);
  const [recForm] = Form.useForm();
  const [retModal, setRetModal] = useState(false);
  const [retForm] = Form.useForm();
  const [distModal, setDistModal] = useState(false);
  const [distForm] = Form.useForm();
  const [adjModal, setAdjModal] = useState(false);
  const [adjForm] = Form.useForm();
  const [remitModal, setRemitModal] = useState(false);
  const [remitForm] = Form.useForm();
  const [remitAdjTarget, setRemitAdjTarget] = useState<any | null>(null);
  const [remitAdjForm] = Form.useForm();

  const { data: stores = [] } = useQuery({ queryKey: ['ch-stores', accountSet], queryFn: () => api.get<any[]>('/api/chain/stores') });
  const { data: inv = [] } = useQuery({
    queryKey: ['ch-inv', accountSet, storeFilter],
    queryFn: () => api.get<any[]>(`/api/chain/inventory${storeFilter ? `?store_id=${storeFilter}` : ''}`),
  });
  const { data: reqs = [] } = useQuery({ queryKey: ['ch-reqs', accountSet], queryFn: () => api.get<any[]>('/api/chain/requisitions') });
  const { data: allocs = [] } = useQuery({ queryKey: ['ch-allocs', accountSet], queryFn: () => api.get<any[]>('/api/chain/allocations') });
  const { data: disps = [] } = useQuery({ queryKey: ['ch-disps', accountSet], queryFn: () => api.get<any[]>('/api/chain/dispatches') });
  const { data: receipts = [] } = useQuery({ queryKey: ['ch-recs', accountSet], queryFn: () => api.get<any[]>('/api/chain/receipts') });
  const { data: returns = [] } = useQuery({ queryKey: ['ch-rets', accountSet], queryFn: () => api.get<any[]>('/api/chain/returns') });
  const { data: dists = [] } = useQuery({ queryKey: ['ch-dists', accountSet], queryFn: () => api.get<any[]>('/api/chain/distributions') });
  const { data: prices = [] } = useQuery({
    queryKey: ['ch-prices', accountSet, storeFilter],
    queryFn: () => api.get<any[]>(`/api/chain/prices${storeFilter ? `?store_id=${storeFilter}` : ''}`),
  });
  const { data: priceAdjs = [] } = useQuery({ queryKey: ['ch-padjs', accountSet], queryFn: () => api.get<any[]>('/api/chain/price-adjustments') });
  const { data: remittances = [] } = useQuery({ queryKey: ['ch-remits', accountSet], queryFn: () => api.get<any[]>('/api/chain/remittances') });

  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: batches = [] } = useQuery({ queryKey: ['batches', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batches') });
  const { data: warehouses = [] } = useQuery({ queryKey: ['warehouses', accountSet], queryFn: () => api.get<any[]>('/api/mdm/warehouses') });

  const refresh = () => {
    ['ch-stores', 'ch-inv', 'ch-reqs', 'ch-allocs', 'ch-disps', 'ch-recs', 'ch-rets', 'ch-dists', 'ch-prices', 'ch-padjs', 'ch-remits', 'batches', 'ledger'].forEach((k) =>
      qc.invalidateQueries({ queryKey: [k] }),
    );
  };

  return (
    <Card
      title={<Space><ShopOutlined style={{ color: '#0f6e8c' }} /><span>多门店连锁配送全栈（INFO_TPOS / LSQH / LSPH / LSFH / LSSH / LSTH / MDPH / MDJG / MDTJ / MDJK / JKHD）</span></Space>}
      style={{ borderRadius: 12 }}
    >
      <Tabs
        items={[
          {
            key: 'stores',
            label: `门店档案与库存 (${stores.length}/${inv.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }} wrap>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditingStore(null); storeForm.resetFields(); setStoreModal(true); }}>
                    新增门店
                  </Button>
                  <Select
                    allowClear
                    placeholder="按门店筛选库存/价格"
                    style={{ width: 220 }}
                    value={storeFilter || undefined}
                    onChange={(v) => setStoreFilter(v || '')}
                    options={stores.map((s: any) => ({ value: s.id, label: `${s.store_code} ${s.store_name}` }))}
                  />
                </Space>
                <Table
                  rowKey="id" size="small" dataSource={stores} style={{ marginBottom: 16 }}
                  columns={[
                    { title: '编码', dataIndex: 'store_code', render: (v) => <Tag color="blue">{v}</Tag> },
                    { title: '门店名称', dataIndex: 'store_name' },
                    { title: '类型', dataIndex: 'store_type', render: (v) => <Tag>{v}</Tag> },
                    { title: '区域', dataIndex: 'region_name' },
                    { title: '店长/电话', render: (_: any, r: any) => `${r.manager_name || '-'} / ${r.phone || '-'}` },
                    { title: '价格档位', dataIndex: 'price_tier' },
                    { title: '信用额度', dataIndex: 'credit_limit', render: (v) => `￥${v}` },
                    { title: '状态', dataIndex: 'is_active', render: (v) => <Tag color={v ? 'green' : 'default'}>{v ? '营业中' : '停用'}</Tag> },
                    {
                      title: '操作',
                      render: (_: any, r: any) => (
                        <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditingStore(r); storeForm.setFieldsValue(r); setStoreModal(true); }}>编辑</Button>
                      ),
                    },
                  ]}
                />
                <Divider orientation="left">门店实时库存台账</Divider>
                <Table
                  rowKey="id" size="small" dataSource={inv}
                  columns={[
                    { title: '门店', render: (_: any, r: any) => `${r.store_code} ${r.store_name}` },
                    { title: '器械', render: (_: any, r: any) => `${r.product_code} ${r.product_name}` },
                    { title: '批号', dataIndex: 'batch_no' },
                    { title: '效期', dataIndex: 'expiry_date', render: (v) => v || '-' },
                    { title: '在库数量', dataIndex: 'qty_on_hand', render: (v) => <b>{v}</b> },
                    { title: '单位成本', dataIndex: 'unit_cost', render: (v) => `￥${v}` },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'req-alloc',
            label: `请货与配货 LSQH/LSPH (${reqs.length}/${allocs.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => { reqForm.resetFields(); setReqModal(true); }}>
                  新建门店请货单 (LSQH)
                </Button>
                <Table
                  rowKey="id" size="small" dataSource={reqs} style={{ marginBottom: 16 }}
                  expandable={{
                    expandedRowRender: (r) => (
                      <Table rowKey="id" size="small" pagination={false} dataSource={r.items || []} columns={[
                        { title: '器械', render: (_: any, i: any) => `${i.product_code} ${i.product_name}` },
                        { title: '请货数', dataIndex: 'req_qty' },
                        { title: '核准数', dataIndex: 'approved_qty' },
                        { title: '参考单价', dataIndex: 'unit_price', render: (v: any) => `￥${v}` },
                        { title: '金额', dataIndex: 'line_amount', render: (v: any) => `￥${v}` },
                      ]} />
                    ),
                  }}
                  columns={[
                    { title: '请货单号', dataIndex: 'req_no' },
                    { title: '门店', dataIndex: 'store_name' },
                    { title: '请货日/期望日', render: (_: any, r: any) => `${r.req_date} / ${r.expected_date || '-'}` },
                    { title: '总数量/金额', render: (_: any, r: any) => `${r.total_qty} / ￥${r.total_amount}` },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'ALLOCATED' ? 'green' : 'blue'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_: any, r: any) => (
                        <Space size={2}>
                          {r.status === 'DRAFT' && (
                            <Button size="small" type="primary" icon={<ArrowRightOutlined />} onClick={async () => {
                              const res = await api.post<{ message: string }>(`/api/chain/requisitions/${r.id}/push-allocation`);
                              message.success(res.message); refresh();
                            }}>下推配货单</Button>
                          )}
                          <DocFlowButton docType="STORE_REQUISITION" docId={r.id} docNo={r.req_no} title="门店请货单" />
                        </Space>
                      ),
                    },
                  ]}
                />
                <Divider orientation="left">总部配货单 (LSPH)</Divider>
                <Table
                  rowKey="id" size="small" dataSource={allocs}
                  columns={[
                    { title: '配货单号', dataIndex: 'alloc_no' },
                    { title: '门店', dataIndex: 'store_name' },
                    { title: '日期', dataIndex: 'alloc_date' },
                    { title: '数量/金额', render: (_: any, r: any) => `${r.total_qty} / ￥${r.total_amount}` },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'DISPATCHED' ? 'green' : 'orange'}>{v}</Tag> },
                    { title: '经办人', dataIndex: 'operator_name' },
                    { title: '流程', width: 75, render: (_: any, r: any) => <DocFlowButton docType="STORE_ALLOCATION" docId={r.id} docNo={r.alloc_no} title="总部配货单" /> },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'disp-rec',
            label: `发货与收货 LSFH/LSSH (${disps.length}/${receipts.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => { dispForm.resetFields(); setDispModal(true); }}>
                  新建门店发货单 (LSFH 含过期硬拦截)
                </Button>
                <Table
                  rowKey="id" size="small" dataSource={disps} style={{ marginBottom: 16 }}
                  expandable={{
                    expandedRowRender: (r) => (
                      <Table rowKey="id" size="small" pagination={false} dataSource={r.items || []} columns={[
                        { title: '器械', dataIndex: 'product_name' },
                        { title: '批号', dataIndex: 'batch_no' },
                        { title: '效期', dataIndex: 'expiry_date' },
                        { title: '发货数', dataIndex: 'qty' },
                        { title: '成本/配送价', render: (_: any, i: any) => `￥${i.unit_cost} / ￥${i.unit_price}` },
                      ]} />
                    ),
                  }}
                  columns={[
                    { title: '发货单号', dataIndex: 'dispatch_no' },
                    { title: '门店', dataIndex: 'store_name' },
                    { title: '发货日', dataIndex: 'dispatch_date' },
                    { title: '承运/运单', render: (_: any, r: any) => `${r.carrier_name || '-'} / ${r.waybill_no || '-'}` },
                    { title: '发车温度', dataIndex: 'depart_temp_c', render: (v) => v != null ? `${v}℃` : '-' },
                    { title: '数量/金额', render: (_: any, r: any) => `${r.total_qty} / ￥${r.total_amount}` },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'RECEIVED' ? 'green' : 'blue'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_: any, r: any) => (
                        <Space size={2}>
                          {r.status === 'IN_TRANSIT' && (
                            <Button size="small" type="primary" icon={<CheckCircleOutlined />} onClick={() => { setRecTarget(r); recForm.setFieldsValue({ temp_ok: true, package_ok: true }); }}>
                              门店签收 (LSSH)
                            </Button>
                          )}
                          <DocFlowButton docType="STORE_DISPATCH" docId={r.id} docNo={r.dispatch_no} title="门店发货单" />
                        </Space>
                      ),
                    },
                  ]}
                />
                <Divider orientation="left">门店收货单 (LSSH)</Divider>
                <Table
                  rowKey="id" size="small" dataSource={receipts}
                  columns={[
                    { title: '收货单号', dataIndex: 'receipt_no' },
                    { title: '关联发货单', dataIndex: 'dispatch_no' },
                    { title: '门店', dataIndex: 'store_name' },
                    { title: '到货温度', dataIndex: 'arrival_temp_c', render: (v) => v != null ? `${v}℃` : '-' },
                    { title: '实收/差异', render: (_: any, r: any) => `${r.total_received} / ${r.total_diff}` },
                    { title: '签收人', dataIndex: 'receiver_name' },
                    { title: '流程', width: 75, render: (_: any, r: any) => <DocFlowButton docType="STORE_RECEIPT" docId={r.id} docNo={r.receipt_no} title="门店收货单" /> },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'ret-dist',
            label: `退货与铺货 LSTH/MDPH (${returns.length}/${dists.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { retForm.resetFields(); setRetModal(true); }}>新建门店退货申请 (LSTH)</Button>
                  <Button icon={<PlusOutlined />} onClick={() => { distForm.resetFields(); setDistModal(true); }}>新建多门店铺货单 (MDPH)</Button>
                </Space>
                <Table
                  rowKey="id" size="small" dataSource={returns} style={{ marginBottom: 16 }}
                  columns={[
                    { title: '退货单号', dataIndex: 'return_no' },
                    { title: '门店', dataIndex: 'store_name' },
                    { title: '退货日期', dataIndex: 'return_date' },
                    { title: '数量/金额', render: (_: any, r: any) => `${r.total_qty} / ￥${r.total_amount}` },
                    { title: '原因', dataIndex: 'reason' },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'POSTED' ? 'green' : 'orange'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_: any, r: any) => (
                        <Space size={2}>
                          {r.status === 'PENDING' && (
                            <Button size="small" type="primary" onClick={async () => {
                              const res = await api.post<{ message: string }>(`/api/chain/returns/${r.id}/confirm`);
                              message.success(res.message); refresh();
                            }}>确认入总部仓</Button>
                          )}
                          <DocFlowButton docType="STORE_RETURN" docId={r.id} docNo={r.return_no} title="门店退货单" />
                        </Space>
                      ),
                    },
                  ]}
                />
                <Divider orientation="left">门店铺货单 (MDPH)</Divider>
                <Table
                  rowKey="id" size="small" dataSource={dists}
                  columns={[
                    { title: '铺货单号', dataIndex: 'dist_no' },
                    { title: '主题', dataIndex: 'title' },
                    { title: '门店数', dataIndex: 'store_count' },
                    { title: '总数量', dataIndex: 'total_qty' },
                    { title: '经办人', dataIndex: 'operator_name' },
                    { title: '日期', dataIndex: 'dist_date' },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'prices',
            label: `门店价格与调价 MDJG/MDTJ (${prices.length}/${priceAdjs.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => { adjForm.resetFields(); setAdjModal(true); }}>
                  新建门店调价单 (MDTJ 自动刷新执行价)
                </Button>
                <Table
                  rowKey="id" size="small" dataSource={prices} style={{ marginBottom: 16 }}
                  columns={[
                    { title: '门店', dataIndex: 'store_name' },
                    { title: '器械', render: (_: any, r: any) => `${r.product_code} ${r.product_name}` },
                    { title: '零售价', dataIndex: 'retail_price', render: (v) => <b>￥{v}</b> },
                    { title: '会员价', dataIndex: 'member_price', render: (v) => `￥${v}` },
                    { title: '最低限价', dataIndex: 'min_price', render: (v) => `￥${v}` },
                  ]}
                />
                <Divider orientation="left">门店调价历史 (MDTJ)</Divider>
                <Table
                  rowKey="id" size="small" dataSource={priceAdjs}
                  columns={[
                    { title: '调价单号', dataIndex: 'adj_no' },
                    { title: '门店', dataIndex: 'store_name' },
                    { title: '器械', dataIndex: 'product_name' },
                    { title: '零售价变动', render: (_: any, r: any) => `￥${r.old_retail_price} → ￥${r.new_retail_price}` },
                    { title: '原因', dataIndex: 'reason' },
                    { title: '生效日期', dataIndex: 'effective_date' },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'remits',
            label: `门店缴款与调整 MDJK/JKHD (${remittances.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => { remitForm.resetFields(); setRemitModal(true); }}>
                  登记门店缴款 (MDJK)
                </Button>
                <Table
                  rowKey="id" size="small" dataSource={remittances}
                  columns={[
                    { title: '缴款单号', dataIndex: 'remit_no' },
                    { title: '门店', dataIndex: 'store_name' },
                    { title: '方式', dataIndex: 'pay_method', render: (v) => <Tag color="blue">{v}</Tag> },
                    { title: '缴款额/手续费', render: (_: any, r: any) => `￥${r.amount} / -￥${r.fee_amount}` },
                    { title: '调整差额', dataIndex: 'adjusted_amount', render: (v) => `￥${v}` },
                    { title: '实到账', dataIndex: 'final_amount', render: (v) => <b>￥{v}</b> },
                    { title: '对账状态', dataIndex: 'reconcile_status', render: (v) => <Tag color={v === 'MATCHED' ? 'green' : v === 'ADJUSTED' ? 'orange' : 'blue'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_: any, r: any) => (
                        <Button size="small" onClick={() => { setRemitAdjTarget(r); remitAdjForm.resetFields(); }}>缴款调整 (JKHD)</Button>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
        ]}
      />

      {/* 门店弹窗 */}
      <Modal title={editingStore ? '编辑门店档案' : '新增门店档案 (INFO_TPOS)'} width={700} open={storeModal} onCancel={() => setStoreModal(false)} destroyOnHidden onOk={async () => {
        const v = await storeForm.validateFields();
        if (editingStore) await api.put(`/api/chain/stores/${editingStore.id}`, v);
        else await api.post('/api/chain/stores', v);
        message.success('门店档案已保存'); setStoreModal(false); refresh();
      }}>
        <Form form={storeForm} layout="vertical" initialValues={{ store_type: 'DIRECT', price_tier: 'RETAIL', credit_limit: 50000, is_active: true }}>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="store_code" label="门店编码" rules={[{ required: true }]}><Input disabled={!!editingStore} /></Form.Item></Col>
            <Col span={10}><Form.Item name="store_name" label="门店名称" rules={[{ required: true }]}><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="store_type" label="类型"><Select options={[{ value: 'DIRECT', label: '直营店' }, { value: 'FRANCHISE', label: '加盟店' }, { value: 'CLINIC', label: '院内店' }, { value: 'KIOSK', label: '专柜' }]} /></Form.Item></Col>
            <Col span={8}><Form.Item name="region_name" label="区域"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="manager_name" label="店长"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="phone" label="联系电话"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="warehouse_id" label="对应配送仓"><Select allowClear options={warehouses.map((w: any) => ({ value: w.id, label: w.name }))} /></Form.Item></Col>
            <Col span={8}><Form.Item name="price_tier" label="价格档位"><Select options={[{ value: 'RETAIL', label: '零售价' }, { value: 'MEMBER', label: '会员价' }, { value: 'WHOLESALE', label: '内部调拨价' }]} /></Form.Item></Col>
            <Col span={8}><Form.Item name="credit_limit" label="信用额度"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={18}><Form.Item name="address" label="门店地址"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="is_active" label="营业中" valuePropName="checked"><Switch /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>

      {/* 请货单弹窗 */}
      <Modal title="新建门店请货单 (LSQH)" width={760} open={reqModal} onCancel={() => setReqModal(false)} destroyOnHidden onOk={async () => {
        const v = await reqForm.validateFields();
        const res = await api.post<{ message: string }>('/api/chain/requisitions', v);
        message.success(res.message); setReqModal(false); refresh();
      }}>
        <Form form={reqForm} layout="vertical" initialValues={{ items: [{ req_qty: 5, unit_price: 40 }] }}>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="store_id" label="请货门店" rules={[{ required: true }]}><Select options={stores.map((s: any) => ({ value: s.id, label: `${s.store_code} ${s.store_name}` }))} /></Form.Item></Col>
            <Col span={12}><Form.Item name="expected_date" label="期望到货日"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
          </Row>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'product_id']} rules={[{ required: true }]}><Select placeholder="器械品种" style={{ width: 320 }} options={products.map((p: any) => ({ value: p.id, label: `${p.code} ${p.name}` }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'req_qty']} rules={[{ required: true }]}><InputNumber placeholder="数量" min={1} style={{ width: 110 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'unit_price']}><InputNumber placeholder="参考价" min={0} style={{ width: 120 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ req_qty: 1, unit_price: 0 })} icon={<PlusOutlined />}>添加明细</Button>
              </>
            )}
          </Form.List>
          <Form.Item name="remark" label="备注" style={{ marginTop: 8 }}><Input /></Form.Item>
        </Form>
      </Modal>

      {/* 发货单弹窗 */}
      <Modal title="新建门店发货单 (LSFH 扣减总部批次库存)" width={780} open={dispModal} onCancel={() => setDispModal(false)} destroyOnHidden onOk={async () => {
        const v = await dispForm.validateFields();
        const res = await api.post<{ message: string }>('/api/chain/dispatches', v);
        message.success(res.message); setDispModal(false); refresh();
      }}>
        <Form form={dispForm} layout="vertical" initialValues={{ items: [{ qty: 2 }] }}>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="store_id" label="目标门店" rules={[{ required: true }]}><Select options={stores.map((s: any) => ({ value: s.id, label: s.store_name }))} /></Form.Item></Col>
            <Col span={8}><Form.Item name="alloc_id" label="关联配货单(可选)"><Select allowClear options={allocs.filter((a: any) => a.status === 'PENDING').map((a: any) => ({ value: a.id, label: a.alloc_no }))} /></Form.Item></Col>
            <Col span={8}><Form.Item name="depart_temp_c" label="发车温度(℃)"><InputNumber style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={12}><Form.Item name="carrier_name" label="承运商"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="waybill_no" label="运单号"><Input /></Form.Item></Col>
          </Row>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'batch_id']} rules={[{ required: true }]}><Select placeholder="选择总部库存批次" style={{ width: 420 }} options={batches.filter((b: any) => Number(b.qty_on_hand) > 0).map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | 效期${b.expiry_date} | 余${b.qty_available}` }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'qty']} rules={[{ required: true }]}><InputNumber placeholder="数量" min={1} style={{ width: 100 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'unit_price']}><InputNumber placeholder="配送价" min={0} style={{ width: 110 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ qty: 1 })} icon={<PlusOutlined />}>添加发货批号</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      {/* 门店收货签收弹窗 */}
      <Modal title={`门店收货签收 (LSSH) — ${recTarget?.dispatch_no || ''}`} open={!!recTarget} onCancel={() => setRecTarget(null)} destroyOnHidden onOk={async () => {
        const v = await recForm.validateFields();
        const res = await api.post<{ message: string }>('/api/chain/receipts', { dispatch_id: recTarget.id, ...v });
        message.success(res.message); setRecTarget(null); refresh();
      }}>
        <Form form={recForm} layout="vertical">
          <Form.Item name="arrival_temp_c" label="到货温度(℃)"><InputNumber style={{ width: '100%' }} /></Form.Item>
          <Space><Form.Item name="temp_ok" label="温度合格" valuePropName="checked"><Switch /></Form.Item><Form.Item name="package_ok" label="包装完好" valuePropName="checked"><Switch /></Form.Item></Space>
          <Form.Item name="remark" label="签收备注（默认按发货数量全额签收并累加门店库存）"><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>

      {/* 门店退货弹窗 */}
      <Modal title="新建门店退货申请 (LSTH)" width={760} open={retModal} onCancel={() => setRetModal(false)} destroyOnHidden onOk={async () => {
        const v = await retForm.validateFields();
        const res = await api.post<{ message: string }>('/api/chain/returns', v);
        message.success(res.message); setRetModal(false); refresh();
      }}>
        <Form form={retForm} layout="vertical" initialValues={{ items: [{ qty: 1, expiry_date: '2027-12-31' }] }}>
          <Row gutter={12}>
            <Col span={10}><Form.Item name="store_id" label="退货门店" rules={[{ required: true }]}><Select options={stores.map((s: any) => ({ value: s.id, label: s.store_name }))} /></Form.Item></Col>
            <Col span={14}><Form.Item name="reason" label="退货原因" rules={[{ required: true }]}><Input /></Form.Item></Col>
          </Row>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'product_id']} rules={[{ required: true }]}><Select placeholder="器械" style={{ width: 220 }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'batch_no']} rules={[{ required: true }]}><Input placeholder="批号" style={{ width: 130 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'expiry_date']} rules={[{ required: true }]}><Input placeholder="YYYY-MM-DD" style={{ width: 120 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'qty']} rules={[{ required: true }]}><InputNumber placeholder="数量" min={1} style={{ width: 90 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ qty: 1, expiry_date: '2027-12-31' })} icon={<PlusOutlined />}>添加退货明细</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      {/* 多门店铺货弹窗 */}
      <Modal title="新建多门店铺货单 (MDPH)" width={780} open={distModal} onCancel={() => setDistModal(false)} destroyOnHidden onOk={async () => {
        const v = await distForm.validateFields();
        const res = await api.post<{ message: string }>('/api/chain/distributions', v);
        message.success(res.message); setDistModal(false); refresh();
      }}>
        <Form form={distForm} layout="vertical" initialValues={{ items: [{ qty: 5, unit_price: 40 }] }}>
          <Form.Item name="title" label="铺货主题" rules={[{ required: true }]}><Input placeholder="如 新品上市首期铺货" /></Form.Item>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'store_id']} rules={[{ required: true }]}><Select placeholder="门店" style={{ width: 180 }} options={stores.map((s: any) => ({ value: s.id, label: s.store_name }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'product_id']} rules={[{ required: true }]}><Select placeholder="器械" style={{ width: 220 }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'qty']} rules={[{ required: true }]}><InputNumber placeholder="数量" min={1} style={{ width: 90 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'unit_price']}><InputNumber placeholder="单价" min={0} style={{ width: 100 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ qty: 5, unit_price: 0 })} icon={<PlusOutlined />}>添加铺货行</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      {/* 门店调价弹窗 */}
      <Modal title="新建门店调价单 (MDTJ)" open={adjModal} onCancel={() => setAdjModal(false)} destroyOnHidden onOk={async () => {
        const v = await adjForm.validateFields();
        const res = await api.post<{ message: string }>('/api/chain/price-adjustments', v);
        message.success(res.message); setAdjModal(false); refresh();
      }}>
        <Form form={adjForm} layout="vertical">
          <Form.Item name="store_id" label="门店" rules={[{ required: true }]}><Select options={stores.map((s: any) => ({ value: s.id, label: s.store_name }))} /></Form.Item>
          <Form.Item name="product_id" label="器械" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="new_retail_price" label="新零售价" rules={[{ required: true }]}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="new_member_price" label="新会员价"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="new_min_price" label="最低限价"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Form.Item name="reason" label="调价原因" rules={[{ required: true }]}><Input /></Form.Item>
        </Form>
      </Modal>

      {/* 缴款单弹窗 */}
      <Modal title="登记门店缴款 (MDJK)" open={remitModal} onCancel={() => setRemitModal(false)} destroyOnHidden onOk={async () => {
        const v = await remitForm.validateFields();
        const res = await api.post<{ message: string }>('/api/chain/remittances', v);
        message.success(res.message); setRemitModal(false); refresh();
      }}>
        <Form form={remitForm} layout="vertical" initialValues={{ pay_method: 'BANK', fee_amount: 0 }}>
          <Form.Item name="store_id" label="门店" rules={[{ required: true }]}><Select options={stores.map((s: any) => ({ value: s.id, label: s.store_name }))} /></Form.Item>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="pay_method" label="方式"><Select options={[{ value: 'BANK', label: '银行转账' }, { value: 'CASH', label: '现金' }, { value: 'WECHAT', label: '微信' }, { value: 'ALIPAY', label: '支付宝' }, { value: 'POS_CARD', label: '刷卡' }]} /></Form.Item></Col>
            <Col span={8}><Form.Item name="amount" label="缴款金额" rules={[{ required: true }]}><InputNumber min={0.01} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="fee_amount" label="手续费"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Form.Item name="bank_ref_no" label="银行回单号"><Input /></Form.Item>
          <Form.Item name="remark" label="备注"><Input /></Form.Item>
        </Form>
      </Modal>

      {/* 缴款调整弹窗 */}
      <Modal title={`门店缴款调整 (JKHD) — ${remitAdjTarget?.remit_no || ''}`} open={!!remitAdjTarget} onCancel={() => setRemitAdjTarget(null)} destroyOnHidden onOk={async () => {
        const v = await remitAdjForm.validateFields();
        const res = await api.post<{ message: string }>('/api/chain/remittance-adjustments', { remit_id: remitAdjTarget.id, ...v });
        message.success(res.message); setRemitAdjTarget(null); refresh();
      }}>
        <Form form={remitAdjForm} layout="vertical">
          <Form.Item name="diff_amount" label="差额调整（正数增加实到账，负数扣减）" rules={[{ required: true }]}><InputNumber style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="reason" label="调整原因" rules={[{ required: true }]}><Input /></Form.Item>
        </Form>
      </Modal>
    </Card>
  );
}
