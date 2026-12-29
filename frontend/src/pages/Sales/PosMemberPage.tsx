import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import {
  Button,
  Card,
  Col,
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
import { LockOutlined, MinusCircleOutlined, PlusOutlined, ShoppingCartOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function PosMemberPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [saleOpen, setSaleOpen] = useState(false);
  const [saleForm] = Form.useForm();
  const [memOpen, setMemOpen] = useState(false);
  const [memForm] = Form.useForm();
  const [ptsTarget, setPtsTarget] = useState<any | null>(null);
  const [ptsForm] = Form.useForm();
  const [cardTarget, setCardTarget] = useState<any | null>(null);
  const [cardForm] = Form.useForm();
  const [vchOpen, setVchOpen] = useState(false);
  const [vchForm] = Form.useForm();

  const { data: sales = [] } = useQuery({ queryKey: ['pos-sales', accountSet], queryFn: () => api.get<any[]>('/api/pos/sales') });
  const { data: closings = [] } = useQuery({ queryKey: ['pos-closings', accountSet], queryFn: () => api.get<any[]>('/api/pos/daily-closings') });
  const { data: members = [] } = useQuery({ queryKey: ['pos-members', accountSet], queryFn: () => api.get<any[]>('/api/pos/members') });
  const { data: vouchers = [] } = useQuery({ queryKey: ['pos-vouchers', accountSet], queryFn: () => api.get<any[]>('/api/pos/vouchers') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: batches = [] } = useQuery({ queryKey: ['batches', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batches') });

  const refresh = () => {
    ['pos-sales', 'pos-closings', 'pos-members', 'pos-vouchers', 'batches', 'ledger'].forEach((k) =>
      qc.invalidateQueries({ queryKey: [k] }),
    );
  };

  return (
    <Card title="POS 前台收银 (XSPS) / 日结 (XSRJ) / 会员积分现金券">
      <Tabs
        items={[
          {
            key: 'pos',
            label: `POS 收银 (${sales.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<ShoppingCartOutlined />} onClick={() => setSaleOpen(true)}>前台收银开单 (FEFO+过期拦截)</Button>
                  <Button icon={<LockOutlined />} onClick={async () => { const res = await api.post<{ message: string }>('/api/pos/daily-closings', {}); message.success(res.message); refresh(); }}>一键 POS 日结锁账</Button>
                </Space>
                <Table
                  rowKey="id" size="small" dataSource={sales}
                  columns={[
                    { title: '收银单号', dataIndex: 'sale_no' },
                    { title: '会员', dataIndex: 'member_name', render: (v) => v || '散客' },
                    { title: '原价', dataIndex: 'gross_amount', render: (v) => `￥${v}` },
                    { title: '折扣/券抵', render: (_, r) => `-￥${r.discount_amount} / -￥${r.voucher_deduct}` },
                    { title: '实收', dataIndex: 'payable_amount', render: (v) => <b>￥{v}</b> },
                    { title: '支付方式', dataIndex: 'pay_method', render: (v) => <Tag color="blue">{v}</Tag> },
                    { title: '得积分', dataIndex: 'points_earned' },
                    { title: '状态', dataIndex: 'is_closed', render: (v) => <Tag color={v ? 'green' : 'gold'}>{v ? '已日结' : '待日结'}</Tag> },
                    { title: '流程', width: 75, render: (_: any, r: any) => <DocFlowButton docType="POS_SALE" docId={r.id} docNo={r.sale_no} title="POS收银单" /> },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'closing',
            label: `POS 日结记录 XSRJ (${closings.length})`,
            children: (
              <Table
                rowKey="id" size="small" dataSource={closings}
                columns={[
                  { title: '日结单号', dataIndex: 'close_no' },
                  { title: '日期', dataIndex: 'close_date' },
                  { title: '笔数', dataIndex: 'order_count' },
                  { title: '现金', dataIndex: 'cash_amount' },
                  { title: '微信', dataIndex: 'wechat_amount' },
                  { title: '支付宝', dataIndex: 'alipay_amount' },
                  { title: '刷卡', dataIndex: 'card_amount' },
                  { title: '医保', dataIndex: 'med_ins_amount' },
                  { title: '券核销', dataIndex: 'voucher_total' },
                  { title: '总实收', dataIndex: 'total_amount', render: (v) => <b>￥{v}</b> },
                ]}
              />
            ),
          },
          {
            key: 'members',
            label: `会员档案 / 积分 / 换卡 (${members.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setMemOpen(true)}>新增会员</Button>
                <Table
                  rowKey="id" size="small" dataSource={members}
                  columns={[
                    { title: '卡号', dataIndex: 'card_no' },
                    { title: '姓名', dataIndex: 'member_name' },
                    { title: '性别', dataIndex: 'gender', render: (v) => v || '-' },
                    { title: '手机号', dataIndex: 'phone' },
                    { title: '医保卡号', dataIndex: 'med_insurance_no', render: (v) => v || '-' },
                    { title: '等级', dataIndex: 'level_name', render: (v) => <Tag color="gold">{v}</Tag> },
                    { title: '折扣率', dataIndex: 'discount_rate' },
                    { title: '当前积分', dataIndex: 'points' },
                    { title: '有效期', dataIndex: 'valid_until', render: (v) => v || '-' },
                    { title: '累计消费', dataIndex: 'total_spent', render: (v) => `￥${v}` },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space>
                          <Button size="small" onClick={() => { setPtsTarget(r); ptsForm.resetFields(); }}>积分调整</Button>
                          <Button size="small" onClick={() => { setCardTarget(r); cardForm.resetFields(); }}>换卡</Button>
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'vouchers',
            label: `现金券 XJJB (${vouchers.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setVchOpen(true)}>发放现金券</Button>
                <Table
                  rowKey="id" size="small" dataSource={vouchers}
                  columns={[
                    { title: '券码', dataIndex: 'voucher_code' },
                    { title: '归属会员', dataIndex: 'member_name', render: (v) => v || '通用券' },
                    { title: '面额', dataIndex: 'face_value', render: (v) => `￥${v}` },
                    { title: '满减门槛', dataIndex: 'min_spend', render: (v) => `满￥${v}` },
                    { title: '有效期', dataIndex: 'expiry_date' },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'UNUSED' ? 'green' : 'default'}>{v}</Tag> },
                    { title: '核销单号', dataIndex: 'used_sale_no', render: (v) => v || '-' },
                  ]}
                />
              </>
            ),
          },
        ]}
      />

      <Modal title="POS 前台收银开单 (XSPS)" open={saleOpen} onCancel={() => setSaleOpen(false)} onOk={async () => {
        const v = await saleForm.validateFields();
        const res = await api.post<{ message: string }>('/api/pos/sales', v);
        message.success(res.message); setSaleOpen(false); saleForm.resetFields(); refresh();
      }} width={720} destroyOnHidden>
        <Form form={saleForm} layout="vertical" initialValues={{ pay_method: 'WECHAT', items: [{ qty: 1, unit_price: 120 }] }}>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="member_id" label="会员（可选，自动享折扣+积分）"><Select allowClear options={members.map((m: any) => ({ value: m.id, label: `${m.member_name} (${m.card_no})` }))} /></Form.Item></Col>
            <Col span={8}><Form.Item name="voucher_code" label="现金券码（可选）"><Select allowClear options={vouchers.filter((v: any) => v.status === 'UNUSED').map((v: any) => ({ value: v.voucher_code, label: `${v.voucher_code} (-￥${v.face_value})` }))} /></Form.Item></Col>
            <Col span={8}><Form.Item name="pay_method" label="支付方式"><Select options={[{ value: 'WECHAT', label: '微信' }, { value: 'ALIPAY', label: '支付宝' }, { value: 'CASH', label: '现金' }, { value: 'CARD', label: '刷卡' }, { value: 'MEDICAL_INS', label: '医保' }]} /></Form.Item></Col>
          </Row>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'product_id']}><Select allowClear placeholder="按器械FEFO" style={{ width: 190 }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'batch_id']}><Select allowClear placeholder="或指定批号" style={{ width: 200 }} options={batches.filter((b: any) => Number(b.qty_on_hand) > 0).map((b: any) => ({ value: b.id, label: `${b.batch_no} (余${b.qty_available})` }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'qty']} rules={[{ required: true }]}><InputNumber placeholder="数量" min={1} style={{ width: 80 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'unit_price']} rules={[{ required: true }]}><InputNumber placeholder="单价" min={0} style={{ width: 95 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ qty: 1, unit_price: 0 })} icon={<PlusOutlined />}>添加商品</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      <Modal title="新增 POS 会员" width={680} open={memOpen} onCancel={() => setMemOpen(false)} onOk={async () => {
        const v = await memForm.validateFields();
        const res = await api.post<{ message: string }>('/api/pos/members', v);
        message.success(res.message); setMemOpen(false); memForm.resetFields(); refresh();
      }} destroyOnHidden>
        <Form form={memForm} layout="vertical" initialValues={{ level_name: 'SILVER' }}>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="member_name" label="会员姓名" rules={[{ required: true }]}><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="gender" label="性别"><Select allowClear options={[{ value: '男', label: '男' }, { value: '女', label: '女' }]} /></Form.Item></Col>
            <Col span={8}><Form.Item name="birthday" label="生日"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={8}><Form.Item name="phone" label="手机号"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="level_name" label="会员等级"><Select options={[{ value: 'NORMAL', label: '普通(1.0)' }, { value: 'SILVER', label: '银卡(0.95)' }, { value: 'GOLD', label: '金卡(0.90)' }, { value: 'VIP', label: 'VIP(0.85)' }]} /></Form.Item></Col>
            <Col span={8}><Form.Item name="valid_until" label="会员有效期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={12}><Form.Item name="id_card_no" label="身份证号"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="med_insurance_no" label="医保卡号"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="address" label="联系地址"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="referrer_name" label="推荐人"><Input /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>

      <Modal title={`积分调整 — ${ptsTarget?.member_name || ''}`} open={!!ptsTarget} onCancel={() => setPtsTarget(null)} onOk={async () => {
        const v = await ptsForm.validateFields();
        const res = await api.post<{ message: string }>(`/api/pos/members/${ptsTarget.id}/points`, v);
        message.success(res.message); setPtsTarget(null); refresh();
      }} destroyOnHidden>
        <Form form={ptsForm} layout="vertical">
          <Form.Item name="delta_points" label="增减积分（负数扣减）" rules={[{ required: true }]}><InputNumber style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="reason" label="原因" rules={[{ required: true }]}><Input /></Form.Item>
        </Form>
      </Modal>

      <Modal title={`会员换卡 — ${cardTarget?.member_name || ''}`} open={!!cardTarget} onCancel={() => setCardTarget(null)} onOk={async () => {
        const v = await cardForm.validateFields();
        const res = await api.post<{ message: string }>(`/api/pos/members/${cardTarget.id}/replace-card`, v);
        message.success(res.message); setCardTarget(null); refresh();
      }} destroyOnHidden>
        <Form form={cardForm} layout="vertical">
          <Form.Item name="new_card_no" label="新卡号" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="reason" label="原因"><Input /></Form.Item>
        </Form>
      </Modal>

      <Modal title="发放现金券 (XJJB)" open={vchOpen} onCancel={() => setVchOpen(false)} onOk={async () => {
        const v = await vchForm.validateFields();
        const res = await api.post<{ message: string }>('/api/pos/vouchers', v);
        message.success(res.message); setVchOpen(false); vchForm.resetFields(); refresh();
      }} destroyOnHidden>
        <Form form={vchForm} layout="vertical" initialValues={{ face_value: 20, min_spend: 100, expiry_date: '2027-06-30' }}>
          <Form.Item name="member_id" label="归属会员（留空为通用券）"><Select allowClear options={members.map((m: any) => ({ value: m.id, label: m.member_name }))} /></Form.Item>
          <Form.Item name="face_value" label="券面额" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="min_spend" label="满减门槛"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="expiry_date" label="有效期" rules={[{ required: true }]}><Input placeholder="YYYY-MM-DD" /></Form.Item>
        </Form>
      </Modal>
    </Card>
  );
}
