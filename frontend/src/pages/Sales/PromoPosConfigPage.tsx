import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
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
import { CreditCardOutlined, DeleteOutlined, PlusOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

const PROMO_CATS = [
  { value: 'MZCX', label: 'MZCX AB买赠' },
  { value: 'PSCX', label: 'PSCX 门店促销' },
  { value: 'PSCJ', label: 'PSCJ 超额奖励' },
  { value: 'GMDZ', label: 'GMDZ 高买低赠' },
  { value: 'LDCY', label: 'LDCY 量大从优' },
  { value: 'ZHCX', label: 'ZHCX 组合促销' },
  { value: 'ZHCJ', label: 'ZHCJ 组合超量' },
  { value: 'PSZP', label: 'PSZP 经营类别赠品' },
];

export function PromoPosConfigPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [promoModal, setPromoModal] = useState(false); const [promoForm] = Form.useForm();
  const [ptModal, setPtModal] = useState(false); const [ptForm] = Form.useForm();
  const [batchModal, setBatchModal] = useState(false); const [batchForm] = Form.useForm();
  const [cardModal, setCardModal] = useState(false); const [cardForm] = Form.useForm();
  const [txnTarget, setTxnTarget] = useState<any | null>(null); const [txnForm] = Form.useForm();
  const [cfgModal, setCfgModal] = useState(false); const [cfgForm] = Form.useForm();
  const [cashModal, setCashModal] = useState(false); const [cashForm] = Form.useForm();

  const { data: promos = [] } = useQuery({ queryKey: ['p15-promos', accountSet], queryFn: () => api.get<any[]>('/api/sales/promo-rules') });
  const { data: ptConfigs = [] } = useQuery({ queryKey: ['p15-pts', accountSet], queryFn: () => api.get<any[]>('/api/pos/point-configs') });
  const { data: cards = [] } = useQuery({ queryKey: ['p15-cards', accountSet], queryFn: () => api.get<any[]>('/api/pos/stored-cards') });
  const { data: txns = [] } = useQuery({ queryKey: ['p15-txns', accountSet], queryFn: () => api.get<any[]>('/api/pos/card-txns') });
  const { data: posConfigs = [] } = useQuery({ queryKey: ['p15-cfg', accountSet], queryFn: () => api.get<any[]>('/api/pos/configs') });
  const { data: cashLogs = [] } = useQuery({ queryKey: ['p15-cash', accountSet], queryFn: () => api.get<any[]>('/api/pos/cash-in-out') });
  const { data: stores = [] } = useQuery({ queryKey: ['ch-stores', accountSet], queryFn: () => api.get<any[]>('/api/chain/stores') });

  const refresh = () => ['p15-promos', 'p15-pts', 'p15-cards', 'p15-txns', 'p15-cfg', 'p15-cash'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));

  return (
    <Card title={<Space><CreditCardOutlined style={{ color: '#0f6e8c' }} /><span>全套 8 类促销 / 积分配置与批量制卡 / 储值卡 / POS 终端与备用金</span></Space>} style={{ borderRadius: 12 }}>
      <Tabs
        items={[
          {
            key: 'promos',
            label: `8 类促销规则 (${promos.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => { promoForm.resetFields(); setPromoModal(true); }}>新增促销规则</Button>
                <Table rowKey="id" size="small" dataSource={promos} columns={[
                  { title: '编码', dataIndex: 'rule_code' },
                  { title: '类别', dataIndex: 'promo_category', render: (v) => <Tag color="blue">{v}</Tag> },
                  { title: '名称', dataIndex: 'rule_name' },
                  { title: '适用门店', dataIndex: 'store_name', render: (v) => v || '全门店' },
                  { title: '会员日/时段', render: (_: any, r: any) => `${r.member_day || '-'} / ${r.time_window || '-'}` },
                  { title: '起止日', render: (_: any, r: any) => `${r.start_date} ~ ${r.end_date}` },
                  { title: '状态', dataIndex: 'is_active', render: (v) => <Tag color={v ? 'green' : 'default'}>{v ? '启用' : '停用'}</Tag> },
                  {
                    title: '操作',
                    render: (_: any, r: any) => (
                      <Popconfirm title="删除?" onConfirm={async () => { await api.del(`/api/sales/promo-rules/${r.id}`); refresh(); }}>
                        <Button size="small" type="link" danger icon={<DeleteOutlined />} />
                      </Popconfirm>
                    ),
                  },
                ]} />
              </>
            ),
          },
          {
            key: 'points',
            label: `积分规则与批量制卡 (${ptConfigs.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { ptForm.resetFields(); setPtModal(true); }}>新增/编辑积分规则</Button>
                  <Button onClick={() => { batchForm.resetFields(); setBatchModal(true); }}>批量制卡 (BatchHYCard)</Button>
                </Space>
                <Table rowKey="id" size="small" dataSource={ptConfigs} columns={[
                  { title: '类型', dataIndex: 'config_type', render: (v) => <Tag color="cyan">{v}</Tag> },
                  { title: '编码', dataIndex: 'code' },
                  { title: '名称', dataIndex: 'name' },
                  { title: '倍率/折扣', dataIndex: 'ratio_value' },
                  { title: '兑换积分', dataIndex: 'points_cost' },
                  { title: '生效时段', dataIndex: 'time_range', render: (v) => v || '-' },
                ]} />
              </>
            ),
          },
          {
            key: 'cards',
            label: `储值卡与流水 (${cards.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => { cardForm.resetFields(); setCardModal(true); }}>储值卡开卡</Button>
                <Table rowKey="id" size="small" dataSource={cards} style={{ marginBottom: 16 }} columns={[
                  { title: '卡号', dataIndex: 'card_no' },
                  { title: '持卡人', dataIndex: 'holder_name' },
                  { title: '电话', dataIndex: 'phone' },
                  { title: '当前余额', dataIndex: 'balance', render: (v) => <b>￥{v}</b> },
                  { title: '累计充值/消费', render: (_: any, r: any) => `￥${r.total_loaded} / ￥${r.total_spent}` },
                  { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'ACTIVE' ? 'green' : 'default'}>{v}</Tag> },
                  {
                    title: '操作',
                    render: (_: any, r: any) => <Button size="small" type="primary" onClick={() => { setTxnTarget(r); txnForm.setFieldsValue({ txn_type: 'RECHARGE', amount: 100, pay_method: 'WECHAT' }); }}>充值/消费/退款</Button>,
                  },
                ]} />
                <Divider orientation="left">储值卡交易流水 (CARD_BALANCE_MX)</Divider>
                <Table rowKey="id" size="small" dataSource={txns} columns={[
                  { title: '流水号', dataIndex: 'txn_no' },
                  { title: '卡号', dataIndex: 'card_no' },
                  { title: '类型', dataIndex: 'txn_type', render: (v) => <Tag color={v === 'CONSUME' ? 'volcano' : 'green'}>{v}</Tag> },
                  { title: '金额', dataIndex: 'amount', render: (v) => `￥${v}` },
                  { title: '交易后余额', dataIndex: 'balance_after', render: (v) => <b>￥{v}</b> },
                  { title: '经办人', dataIndex: 'operator_name' },
                ]} />
              </>
            ),
          },
          {
            key: 'pos-cfg',
            label: `POS 终端配置与备用金 (${posConfigs.length}/${cashLogs.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { cfgForm.resetFields(); setCfgModal(true); }}>新增/修改 POS 配置</Button>
                  <Button icon={<PlusOutlined />} onClick={() => { cashForm.resetFields(); setCashModal(true); }}>登记备用金/中途缴款</Button>
                </Space>
                <Table rowKey="id" size="small" dataSource={posConfigs} style={{ marginBottom: 16 }} columns={[
                  { title: '分组', dataIndex: 'config_group', render: (v) => <Tag color="purple">{v}</Tag> },
                  { title: '配置键', dataIndex: 'config_key' },
                  { title: '名称', dataIndex: 'config_name' },
                  { title: '参数 JSON', dataIndex: 'config_value', render: (v) => <code>{JSON.stringify(v)}</code> },
                ]} />
                <Divider orientation="left">POS 备用金/收支流水 (POS_INOUTMONEY)</Divider>
                <Table rowKey="id" size="small" dataSource={cashLogs} columns={[
                  { title: '单号', dataIndex: 'doc_no' },
                  { title: '门店', dataIndex: 'store_name', render: (v) => v || '总部收银台' },
                  { title: '类型', dataIndex: 'entry_type' },
                  { title: '金额', dataIndex: 'amount', render: (v) => `￥${v}` },
                  { title: '收银员', dataIndex: 'cashier_name' },
                  { title: '日期', dataIndex: 'entry_date' },
                  { title: '原因', dataIndex: 'reason' },
                ]} />
              </>
            ),
          },
        ]}
      />

      <Modal title="新增 8 类促销规则" open={promoModal} onCancel={() => setPromoModal(false)} destroyOnHidden onOk={async () => { const v = await promoForm.validateFields(); await api.post('/api/sales/promo-rules', v); message.success('已保存'); setPromoModal(false); refresh(); }}>
        <Form form={promoForm} layout="vertical" initialValues={{ promo_category: 'MZCX', end_date: '2027-06-30' }}>
          <Form.Item name="promo_category" label="促销类型" rules={[{ required: true }]}><Select options={PROMO_CATS} /></Form.Item>
          <Form.Item name="rule_name" label="规则名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="store_id" label="适用门店(留空全门店)"><Select allowClear options={stores.map((s: any) => ({ value: s.id, label: s.store_name }))} /></Form.Item>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="member_day" label="会员日"><Input placeholder="每月18日" /></Form.Item></Col>
            <Col span={12}><Form.Item name="time_window" label="时段限制"><Input placeholder="09:00-21:00" /></Form.Item></Col>
          </Row>
          <Form.Item name="end_date" label="结束日期" rules={[{ required: true }]}><Input placeholder="YYYY-MM-DD" /></Form.Item>
        </Form>
      </Modal>
      <Modal title="会员积分规则配置" open={ptModal} onCancel={() => setPtModal(false)} destroyOnHidden onOk={async () => { const v = await ptForm.validateFields(); await api.post('/api/pos/point-configs', v); message.success('已保存'); setPtModal(false); refresh(); }}>
        <Form form={ptForm} layout="vertical" initialValues={{ config_type: 'POINT_RULE', ratio_value: 1, points_cost: 0 }}>
          <Form.Item name="config_type" label="配置类型"><Select options={[{ value: 'POINT_RULE', label: '积分规则' }, { value: 'LEVEL_DISCOUNT', label: '等级折扣' }, { value: 'REDEEM_ITEM', label: '积分兑换' }, { value: 'DOUBLE_PERIOD', label: '时段加倍' }]} /></Form.Item>
          <Form.Item name="code" label="规则编码" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="name" label="规则名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Row gutter={12}><Col span={12}><Form.Item name="ratio_value" label="倍率/折扣率"><InputNumber step={0.05} style={{ width: '100%' }} /></Form.Item></Col><Col span={12}><Form.Item name="points_cost" label="兑换积分数"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col></Row>
          <Form.Item name="time_range" label="生效时段"><Input placeholder="如 周六-周日" /></Form.Item>
        </Form>
      </Modal>
      <Modal title="会员卡批量制卡 (BatchHYCard)" open={batchModal} onCancel={() => setBatchModal(false)} destroyOnHidden onOk={async () => { const v = await batchForm.validateFields(); const r = await api.post<{ message: string }>('/api/pos/members/batch-cards', v); message.success(r.message); setBatchModal(false); }}>
        <Form form={batchForm} layout="vertical" initialValues={{ prefix: 'HY2026-', start_no: 1, count: 5, level_name: 'SILVER' }}>
          <Form.Item name="prefix" label="卡号前缀" rules={[{ required: true }]}><Input /></Form.Item>
          <Row gutter={12}><Col span={12}><Form.Item name="start_no" label="起始序号"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col><Col span={12}><Form.Item name="count" label="生成张数"><InputNumber min={1} max={200} style={{ width: '100%' }} /></Form.Item></Col></Row>
          <Form.Item name="level_name" label="默认等级"><Select options={[{ value: 'NORMAL', label: '普通' }, { value: 'SILVER', label: '银卡' }, { value: 'GOLD', label: '金卡' }, { value: 'VIP', label: 'VIP' }]} /></Form.Item>
        </Form>
      </Modal>
      <Modal title="储值卡开卡" open={cardModal} onCancel={() => setCardModal(false)} destroyOnHidden onOk={async () => { const v = await cardForm.validateFields(); await api.post('/api/pos/stored-cards', v); message.success('开卡成功'); setCardModal(false); refresh(); }}>
        <Form form={cardForm} layout="vertical" initialValues={{ initial_balance: 500 }}>
          <Form.Item name="holder_name" label="持卡人姓名" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="phone" label="手机号"><Input /></Form.Item>
          <Form.Item name="initial_balance" label="开卡首充金额"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="expiry_date" label="有效期"><Input placeholder="YYYY-MM-DD" /></Form.Item>
        </Form>
      </Modal>
      <Modal title={`储值卡交易 — ${txnTarget?.card_no || ''} (余额 ￥${txnTarget?.balance ?? 0})`} open={!!txnTarget} onCancel={() => setTxnTarget(null)} destroyOnHidden onOk={async () => { const v = await txnForm.validateFields(); const r = await api.post<{ message: string }>(`/api/pos/stored-cards/${txnTarget.id}/txn`, v); message.success(r.message); setTxnTarget(null); refresh(); }}>
        <Form form={txnForm} layout="vertical">
          <Form.Item name="txn_type" label="交易类型"><Select options={[{ value: 'RECHARGE', label: '充值' }, { value: 'CONSUME', label: '消费扣款(余额不足422拦截)' }, { value: 'REFUND', label: '退款入卡' }]} /></Form.Item>
          <Form.Item name="amount" label="金额" rules={[{ required: true }]}><InputNumber min={0.01} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="pay_method" label="支付方式"><Select options={[{ value: 'WECHAT', label: '微信' }, { value: 'ALIPAY', label: '支付宝' }, { value: 'CASH', label: '现金' }]} /></Form.Item>
          <Form.Item name="remark" label="备注"><Input /></Form.Item>
        </Form>
      </Modal>
      <Modal title="POS 终端配置" open={cfgModal} onCancel={() => setCfgModal(false)} destroyOnHidden onOk={async () => {
        const v = await cfgForm.validateFields();
        await api.post('/api/pos/configs', { ...v, config_value: JSON.parse(v.config_json || '{}') });
        message.success('已保存'); setCfgModal(false); refresh();
      }}>
        <Form form={cfgForm} layout="vertical" initialValues={{ config_group: 'POS_INFO', config_json: '{}' }}>
          <Form.Item name="config_group" label="分组"><Select options={[{ value: 'POS_INFO', label: '基础参数' }, { value: 'GRID_COLUMN', label: '网格列' }, { value: 'USER_GROUP', label: '权限组' }, { value: 'PRINT_TEMPLATE', label: '小票模板' }]} /></Form.Item>
          <Form.Item name="config_key" label="配置键" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="config_name" label="配置名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="config_json" label="JSON 内容"><Input.TextArea rows={3} /></Form.Item>
        </Form>
      </Modal>
      <Modal title="登记 POS 备用金 / 收支" open={cashModal} onCancel={() => setCashModal(false)} destroyOnHidden onOk={async () => { const v = await cashForm.validateFields(); await api.post('/api/pos/cash-in-out', v); message.success('已登记'); setCashModal(false); refresh(); }}>
        <Form form={cashForm} layout="vertical" initialValues={{ entry_type: 'PETTY_IN', amount: 1000 }}>
          <Form.Item name="store_id" label="门店(可选)"><Select allowClear options={stores.map((s: any) => ({ value: s.id, label: s.store_name }))} /></Form.Item>
          <Form.Item name="entry_type" label="类型"><Select options={[{ value: 'PETTY_IN', label: '备用金注入' }, { value: 'MID_REMIT', label: '中途缴款' }, { value: 'EXPENSE_OUT', label: '零星支出' }, { value: 'OTHER_IN', label: '其他收入' }]} /></Form.Item>
          <Form.Item name="amount" label="金额" rules={[{ required: true }]}><InputNumber min={0.01} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="reason" label="原因" rules={[{ required: true }]}><Input /></Form.Item>
        </Form>
      </Modal>
    </Card>
  );
}
