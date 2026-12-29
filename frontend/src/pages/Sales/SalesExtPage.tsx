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
  Popconfirm,
  Row,
  Select,
  Space,
  Table,
  Tabs,
  Tag,
} from 'antd';
import { ArrowRightOutlined, DeleteOutlined, MinusCircleOutlined, PlusOutlined, SendOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function SalesExtPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [ctOpen, setCtOpen] = useState(false);
  const [ctForm] = Form.useForm();
  const [adjOpen, setAdjOpen] = useState(false);
  const [adjForm] = Form.useForm();
  const [authOpen, setAuthOpen] = useState(false);
  const [authForm] = Form.useForm();
  const [promoOpen, setPromoOpen] = useState(false);
  const [promoForm] = Form.useForm();
  const [rebOpen, setRebOpen] = useState(false);
  const [rebForm] = Form.useForm();
  const [useOpen, setUseOpen] = useState(false);
  const [useForm] = Form.useForm();
  const [stOpen, setStOpen] = useState(false);
  const [stForm] = Form.useForm();

  const { data: contracts = [] } = useQuery({ queryKey: ['sa-contracts', accountSet], queryFn: () => api.get<any[]>('/api/sales/contracts') });
  const { data: priceAdjs = [] } = useQuery({ queryKey: ['sa-price-adjs', accountSet], queryFn: () => api.get<any[]>('/api/sales/price-adjustments') });
  const { data: memories = [] } = useQuery({ queryKey: ['sa-price-mem', accountSet], queryFn: () => api.get<any[]>('/api/sales/price-memory') });
  const { data: authProds = [] } = useQuery({ queryKey: ['sa-auth-prods', accountSet], queryFn: () => api.get<any[]>('/api/sales/authorized-products') });
  const { data: promos = [] } = useQuery({ queryKey: ['sa-promos', accountSet], queryFn: () => api.get<any[]>('/api/sales/promotions') });
  const { data: rebates = [] } = useQuery({ queryKey: ['sa-rebates', accountSet], queryFn: () => api.get<any[]>('/api/sales/rebates') });
  const { data: usages = [] } = useQuery({ queryKey: ['sa-usages', accountSet], queryFn: () => api.get<any[]>('/api/sales/usage-outbounds') });
  const { data: statuses = [] } = useQuery({ queryKey: ['sa-statuses', accountSet], queryFn: () => api.get<any[]>('/api/sales/status-orders') });

  const { data: customers = [] } = useQuery({ queryKey: ['customers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/customers') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: batches = [] } = useQuery({ queryKey: ['batches', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batches') });

  const refresh = () => {
    ['sa-contracts', 'sa-price-adjs', 'sa-price-mem', 'sa-auth-prods', 'sa-promos', 'sa-rebates', 'sa-usages', 'sa-statuses', 'so-list', 'batches', 'fin-ledger'].forEach((k) =>
      qc.invalidateQueries({ queryKey: [k] }),
    );
  };

  return (
    <Card title="销售进阶：合同 / 调价与价格记忆 / 委托品种 / 促销赠品 / 退补 / 使用出库 / 销售状态">
      <Tabs
        items={[
          {
            key: 'contracts',
            label: `销售合同 XSHT (${contracts.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setCtOpen(true)}>新建销售合同</Button>
                <Table
                  rowKey="id" size="small" dataSource={contracts}
                  columns={[
                    { title: '合同号', dataIndex: 'contract_no' },
                    { title: '合同标题', dataIndex: 'title', render: (v) => v || '-' },
                    { title: '客户', dataIndex: 'customer_name' },
                    { title: '签订/起止', render: (_, r) => `${r.sign_date || '-'} / ${r.start_date} ~ ${r.end_date}` },
                    { title: '结算', dataIndex: 'pay_method', render: (v) => v || 'BANK' },
                    { title: '不含税/税额', render: (_, r) => `￥${r.subtotal_excl_tax ?? 0} / ￥${r.total_tax ?? 0}` },
                    { title: '总额', dataIndex: 'total_amount', render: (v) => `￥${v}` },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'ACTIVE' ? 'green' : v === 'CLOSED' ? 'blue' : 'default'}>{v}</Tag> },
                    { title: '明细(剩余)', render: (_, r) => (r.items || []).map((i: any) => `${i.product_name}: 余${i.remaining_qty}/${i.qty}`).join('；') },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space>
                          {['DRAFT', 'RETURNED'].includes(r.status) && (
                            <Button size="small" icon={<SendOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/sales/contracts/${r.id}/submit`); message.success(res.message); refresh(); }}>提交审批</Button>
                          )}
                          {r.status === 'ACTIVE' && (
                            <Button size="small" type="primary" icon={<ArrowRightOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/sales/contracts/${r.id}/push-so`); message.success(res.message); refresh(); }}>按余量下推订单</Button>
                          )}
                          <DocFlowButton docType="SALES_CONTRACT" docId={r.id} docNo={r.contract_no} title="销售合同" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'prices',
            label: `调价与客户价格记忆 (${memories.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setAdjOpen(true)}>新建销售调价单 (XSJT)</Button>
                <Divider orientation="left">客户价格记忆 (oewkxd)</Divider>
                <Table
                  rowKey="id" size="small" dataSource={memories} style={{ marginBottom: 16 }}
                  columns={[
                    { title: '客户', dataIndex: 'customer_name' },
                    { title: '器械', dataIndex: 'product_name' },
                    { title: '协议价', dataIndex: 'agreed_price', render: (v) => v ? `￥${v}` : '-' },
                    { title: '最近价', dataIndex: 'last_price', render: (v) => `￥${v}` },
                    { title: '最低/最高', render: (_, r) => `￥${r.lowest_price} / ￥${r.highest_price}` },
                    { title: '最近单号', dataIndex: 'last_so_no' },
                    { title: '日期', dataIndex: 'last_date' },
                  ]}
                />
                <Divider orientation="left">调价历史</Divider>
                <Table
                  rowKey="id" size="small" dataSource={priceAdjs}
                  columns={[
                    { title: '调价单号', dataIndex: 'adj_no' },
                    { title: '客户', dataIndex: 'customer_name', render: (v) => v || '通用基准价' },
                    { title: '器械', dataIndex: 'product_name' },
                    { title: '原价→新价', render: (_, r) => `￥${r.old_price} → ￥${r.new_price}` },
                    { title: '原因', dataIndex: 'reason' },
                    { title: '日期', dataIndex: 'effective_date' },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'auth',
            label: `客户委托品种 CLWT (${authProds.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setAuthOpen(true)}>新增委托授权</Button>
                <Table
                  rowKey="id" size="small" dataSource={authProds}
                  columns={[
                    { title: '客户', dataIndex: 'customer_name' },
                    { title: '授权器械', dataIndex: 'product_name' },
                    { title: '受托人', dataIndex: 'delegate_name' },
                    { title: '身份证号', dataIndex: 'delegate_id_no' },
                    { title: '有效期', render: (_, r) => `${r.auth_start} ~ ${r.auth_expiry}` },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'promos',
            label: `促销与赠品 (${promos.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setPromoOpen(true)}>新增促销活动</Button>
                <Table
                  rowKey="id" size="small" dataSource={promos}
                  columns={[
                    { title: '编码', dataIndex: 'promo_code' },
                    { title: '活动名称', dataIndex: 'promo_name' },
                    { title: '渠道', dataIndex: 'channel', render: (v) => <Tag color="blue">{v}</Tag> },
                    { title: '类型', dataIndex: 'promo_type' },
                    { title: '满/减/折', render: (_, r) => `满${r.threshold_amt}减${r.reduce_amt} | 折${r.discount_rate}` },
                    { title: '起止日', render: (_, r) => `${r.start_date} ~ ${r.end_date}` },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Popconfirm title="确认删除？" onConfirm={async () => { await api.del(`/api/sales/promotions/${r.id}`); refresh(); }}>
                          <Button type="link" danger size="small" icon={<DeleteOutlined />}>删除</Button>
                        </Popconfirm>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'rebates',
            label: `销售退补 XSBT (${rebates.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setRebOpen(true)}>新建销售退补单</Button>
                <Table
                  rowKey="id" size="small" dataSource={rebates}
                  columns={[
                    { title: '退补单号', dataIndex: 'rebate_no' },
                    { title: '客户', dataIndex: 'customer_name' },
                    { title: '类型', dataIndex: 'adj_type', render: (v) => <Tag color={v === 'SUPPLEMENT' ? 'orange' : 'green'}>{v === 'SUPPLEMENT' ? '补差(+应收)' : '退差(-应收)'}</Tag> },
                    { title: '差额', dataIndex: 'total_diff_amount', render: (v) => `￥${v}` },
                    { title: '原因', dataIndex: 'reason' },
                    { title: '日期', dataIndex: 'adj_date' },
                    { title: '流程', width: 75, render: (_: any, r: any) => <DocFlowButton docType="SALES_REBATE" docId={r.id} docNo={r.rebate_no} title="销售退补单" /> },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'usage',
            label: `使用出库 SYLX (${usages.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setUseOpen(true)}>新建使用出库</Button>
                <Table
                  rowKey="id" size="small" dataSource={usages}
                  columns={[
                    { title: '单号', dataIndex: 'usage_no' },
                    { title: '客户', dataIndex: 'customer_name', render: (v) => v || '内部领用' },
                    { title: '科室/部门', dataIndex: 'department_name' },
                    { title: '类型', dataIndex: 'usage_type' },
                    { title: '日期', dataIndex: 'usage_date' },
                    { title: '明细', render: (_, r) => (r.items || []).map((i: any) => `${i.product_name}(${i.batch_no}x${i.qty})`).join('；') },
                    { title: '流程', width: 75, render: (_: any, r: any) => <DocFlowButton docType="USAGE_OUTBOUND" docId={r.id} docNo={r.usage_no} title="使用出库单" /> },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'status',
            label: `销售状态单 XSZT (${statuses.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setStOpen(true)}>调整销售状态</Button>
                <Table
                  rowKey="id" size="small" dataSource={statuses}
                  columns={[
                    { title: '单号', dataIndex: 'order_no' },
                    { title: '客户', dataIndex: 'customer_name', render: (v) => v || '全部' },
                    { title: '器械', dataIndex: 'product_name', render: (v) => v || '全部' },
                    { title: '区域', dataIndex: 'region_name', render: (v) => v || '-' },
                    { title: '状态', dataIndex: 'sale_status', render: (v) => <Tag color={v === 'STOPPED' ? 'red' : v === 'LIMITED' ? 'orange' : 'green'}>{v}</Tag> },
                    { title: '原因', dataIndex: 'reason' },
                  ]}
                />
              </>
            ),
          },
        ]}
      />

      <Modal title="新建销售合同 (XSHT)" open={ctOpen} onCancel={() => setCtOpen(false)} onOk={async () => {
        const v = await ctForm.validateFields();
        const res = await api.post<{ message: string }>('/api/sales/contracts', v);
        message.success(res.message); setCtOpen(false); ctForm.resetFields(); refresh();
      }} width={780} destroyOnHidden>
        <Form form={ctForm} layout="vertical" initialValues={{ pay_method: 'BANK', items: [{ qty: 10, unit_price: 100 }] }}>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="title" label="合同标题"><Input placeholder="如 2026年度器械供货协议" /></Form.Item></Col>
            <Col span={12}><Form.Item name="customer_id" label="客户" rules={[{ required: true }]}><Select options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item></Col>
            <Col span={6}><Form.Item name="sign_date" label="签订日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={6}><Form.Item name="start_date" label="开始日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={6}><Form.Item name="end_date" label="结束日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={6}><Form.Item name="pay_method" label="结算方式"><Select options={[{ value: 'BANK', label: '对公转账' }, { value: 'MONTHLY', label: '月结' }, { value: 'CASH', label: '现金' }, { value: 'ACCEPTANCE', label: '承兑汇票' }]} /></Form.Item></Col>
            <Col span={12}><Form.Item name="delivery_address" label="交货地点"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="quality_clause" label="质量条款"><Input placeholder="符合国家医疗器械GSP质量验收标准" /></Form.Item></Col>
          </Row>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'product_id']} rules={[{ required: true }]}><Select placeholder="器械" style={{ width: 260 }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'qty']} rules={[{ required: true }]}><InputNumber placeholder="数量" min={1} style={{ width: 100 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'unit_price']} rules={[{ required: true }]}><InputNumber placeholder="单价" min={0} style={{ width: 120 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ qty: 1, unit_price: 0 })} icon={<PlusOutlined />}>添加合同明细</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      <Modal title="新建销售调价 (XSJT)" open={adjOpen} onCancel={() => setAdjOpen(false)} onOk={async () => {
        const v = await adjForm.validateFields();
        const res = await api.post<{ message: string }>('/api/sales/price-adjustments', v);
        message.success(res.message); setAdjOpen(false); adjForm.resetFields(); refresh();
      }} destroyOnHidden>
        <Form form={adjForm} layout="vertical">
          <Form.Item name="customer_id" label="指定客户（留空则更新商品基准售价）"><Select allowClear options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
          <Form.Item name="product_id" label="器械" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
          <Form.Item name="new_price" label="新单价" rules={[{ required: true }]}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="reason" label="调价原因" rules={[{ required: true }]}><Input /></Form.Item>
        </Form>
      </Modal>

      <Modal title="客户委托品种授权 (CLWT)" open={authOpen} onCancel={() => setAuthOpen(false)} onOk={async () => {
        const v = await authForm.validateFields();
        const res = await api.post<{ message: string }>('/api/sales/authorized-products', v);
        message.success(res.message); setAuthOpen(false); authForm.resetFields(); refresh();
      }} destroyOnHidden>
        <Form form={authForm} layout="vertical" initialValues={{ auth_expiry: '2027-12-31' }}>
          <Form.Item name="customer_id" label="客户" rules={[{ required: true }]}><Select options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
          <Form.Item name="product_id" label="授权器械" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
          <Form.Item name="delegate_name" label="受托人" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="delegate_id_no" label="身份证号"><Input /></Form.Item>
          <Form.Item name="auth_expiry" label="授权到期日" rules={[{ required: true }]}><Input placeholder="YYYY-MM-DD" /></Form.Item>
        </Form>
      </Modal>

      <Modal title="新增促销 / 赠品活动" open={promoOpen} onCancel={() => setPromoOpen(false)} onOk={async () => {
        const v = await promoForm.validateFields();
        const res = await api.post<{ message: string }>('/api/sales/promotions', v);
        message.success(res.message); setPromoOpen(false); promoForm.resetFields(); refresh();
      }} destroyOnHidden>
        <Form form={promoForm} layout="vertical" initialValues={{ channel: 'ALL', promo_type: 'FULL_REDUCE', end_date: '2027-03-31', threshold_amt: 500, reduce_amt: 50, discount_rate: 1 }}>
          <Form.Item name="promo_name" label="活动名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="channel" label="渠道"><Select options={[{ value: 'ALL', label: '全渠道' }, { value: 'WHOLESALE', label: '批发' }, { value: 'POS', label: 'POS零售' }]} /></Form.Item></Col>
            <Col span={12}><Form.Item name="promo_type" label="促销类型"><Select options={[{ value: 'BUY_GIFT', label: '买赠' }, { value: 'FULL_REDUCE', label: '满减' }, { value: 'DISCOUNT', label: '折扣' }, { value: 'BULK_TIER', label: '量大从优' }, { value: 'BUNDLE', label: '组合促销' }]} /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="threshold_amt" label="满额门槛"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="reduce_amt" label="减免额"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="discount_rate" label="折扣率"><InputNumber min={0.1} max={1} step={0.05} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Form.Item name="end_date" label="结束日期" rules={[{ required: true }]}><Input placeholder="YYYY-MM-DD" /></Form.Item>
        </Form>
      </Modal>

      <Modal title="新建销售退补单 (XSBT)" open={rebOpen} onCancel={() => setRebOpen(false)} onOk={async () => {
        const v = await rebForm.validateFields();
        const res = await api.post<{ message: string }>('/api/sales/rebates', v);
        message.success(res.message); setRebOpen(false); rebForm.resetFields(); refresh();
      }} destroyOnHidden>
        <Form form={rebForm} layout="vertical" initialValues={{ adj_type: 'REBATE' }}>
          <Form.Item name="customer_id" label="客户" rules={[{ required: true }]}><Select options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
          <Form.Item name="adj_type" label="类型"><Select options={[{ value: 'SUPPLEMENT', label: '补差（增加应收）' }, { value: 'REBATE', label: '退差（减少应收）' }]} /></Form.Item>
          <Form.Item name="total_diff_amount" label="金额" rules={[{ required: true }]}><InputNumber min={0.01} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="reason" label="原因" rules={[{ required: true }]}><Input /></Form.Item>
        </Form>
      </Modal>

      <Modal title="新建使用出库 (SYLX)" open={useOpen} onCancel={() => setUseOpen(false)} onOk={async () => {
        const v = await useForm.validateFields();
        const res = await api.post<{ message: string }>('/api/sales/usage-outbounds', v);
        message.success(res.message); setUseOpen(false); useForm.resetFields(); refresh();
      }} width={640} destroyOnHidden>
        <Form form={useForm} layout="vertical" initialValues={{ usage_type: 'HOSPITAL', items: [{ qty: 1 }] }}>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="customer_id" label="客户（可选）"><Select allowClear options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item></Col>
            <Col span={12}><Form.Item name="department_name" label="使用科室/部门" rules={[{ required: true }]}><Input /></Form.Item></Col>
          </Row>
          <Form.Item name="usage_type" label="领用类型"><Select options={[{ value: 'HOSPITAL', label: '院内使用' }, { value: 'SURGERY_SUPPORT', label: '跟台手术' }, { value: 'INTERNAL', label: '内部领用' }, { value: 'TRIAL', label: '临床试用' }]} /></Form.Item>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'batch_id']} rules={[{ required: true }]}><Select placeholder="库存批次" style={{ width: 360 }} options={batches.filter((b: any) => Number(b.qty_on_hand) > 0).map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | 余${b.qty_available}` }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'qty']} rules={[{ required: true }]}><InputNumber placeholder="数量" min={1} style={{ width: 100 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ qty: 1 })} icon={<PlusOutlined />}>添加明细</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      <Modal title="调整销售状态 (XSZT)" open={stOpen} onCancel={() => setStOpen(false)} onOk={async () => {
        const v = await stForm.validateFields();
        const res = await api.post<{ message: string }>('/api/sales/status-orders', v);
        message.success(res.message); setStOpen(false); stForm.resetFields(); refresh();
      }} destroyOnHidden>
        <Form form={stForm} layout="vertical" initialValues={{ sale_status: 'STOPPED' }}>
          <Form.Item name="customer_id" label="客户（可选）"><Select allowClear options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
          <Form.Item name="product_id" label="器械（可选）"><Select allowClear options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
          <Form.Item name="region_name" label="区域"><Input /></Form.Item>
          <Form.Item name="sale_status" label="状态"><Select options={[{ value: 'NORMAL', label: '正常可售' }, { value: 'LIMITED', label: '限售' }, { value: 'STOPPED', label: '停售' }]} /></Form.Item>
          <Form.Item name="reason" label="原因" rules={[{ required: true }]}><Input /></Form.Item>
        </Form>
      </Modal>
    </Card>
  );
}
