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
  Switch,
  Table,
  Tabs,
  Tag,
} from 'antd';
import { BellOutlined, CheckOutlined, PlusOutlined, PrinterOutlined, ThunderboltOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function ExtraBizPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [sortBy, setSortBy] = useState<'amount' | 'qty' | 'profit'>('amount');

  const [noModal, setNoModal] = useState(false); const [noForm] = Form.useForm();
  const [svModal, setSvModal] = useState(false); const [svForm] = Form.useForm();
  const [lbModal, setLbModal] = useState(false); const [lbForm] = Form.useForm();
  const [lbPreview, setLbPreview] = useState<any | null>(null);
  const [lrModal, setLrModal] = useState(false); const [lrForm] = Form.useForm();
  const [msgModal, setMsgModal] = useState(false); const [msgForm] = Form.useForm();

  const { data: nonOps = [] } = useQuery({ queryKey: ['ex-nonop', accountSet], queryFn: () => api.get<any[]>('/api/extra/non-operating') });
  const { data: funds } = useQuery({ queryKey: ['ex-funds', accountSet], queryFn: () => api.get<any>('/api/extra/fund-ledger') });
  const { data: surveys = [] } = useQuery({ queryKey: ['ex-sv', accountSet], queryFn: () => api.get<any[]>('/api/extra/market-surveys') });
  const { data: ranking } = useQuery({ queryKey: ['ex-rk', accountSet, sortBy], queryFn: () => api.get<any>(`/api/extra/sales-ranking?sort_by=${sortBy}`) });
  const { data: labels = [] } = useQuery({ queryKey: ['ex-lb', accountSet], queryFn: () => api.get<any[]>('/api/extra/labels') });
  const { data: lensRules = [] } = useQuery({ queryKey: ['ex-lr', accountSet], queryFn: () => api.get<any[]>('/api/extra/lens-rules') });
  const { data: msgs = [] } = useQuery({ queryKey: ['ex-msg', accountSet], queryFn: () => api.get<any[]>('/api/extra/messages') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });

  const refresh = () => ['ex-nonop', 'ex-funds', 'ex-sv', 'ex-rk', 'ex-lb', 'ex-lr', 'ex-msg', 'acc-vouchers'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));

  return (
    <Card title={<Space><BellOutlined style={{ color: '#0f6e8c' }} /><span>营业外收支与资金总账 / 市场调查 / 销售排行 / 标签打印 / 晶体条码 / 站内公告</span></Space>} style={{ borderRadius: 12 }}>
      <Tabs
        items={[
          {
            key: 'nonop',
            label: `营业外收支与资金总账 (${nonOps.length})`,
            children: (
              <>
                <Row gutter={12} style={{ marginBottom: 16 }}>
                  <Col span={8}><Card size="small"><Statistic title="总流入 (ZJ_HZ)" value={funds?.total_inflow ?? 0} prefix="￥" /></Card></Col>
                  <Col span={8}><Card size="small"><Statistic title="总流出" value={funds?.total_outflow ?? 0} prefix="￥" /></Card></Col>
                  <Col span={8}><Card size="small"><Statistic title="净资金结余" value={funds?.net_balance ?? 0} prefix="￥" /></Card></Col>
                </Row>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => { noForm.resetFields(); setNoModal(true); }}>登记营业外收支/调拨</Button>
                <Table rowKey="id" size="small" dataSource={nonOps} style={{ marginBottom: 16 }} columns={[
                  { title: '单号', dataIndex: 'entry_no' },
                  { title: '类型', dataIndex: 'entry_type', render: (v) => <Tag color={v === 'YYSR' || v === 'SRDB' ? 'green' : 'volcano'}>{v}</Tag> },
                  { title: '日期', dataIndex: 'entry_date' }, { title: '摘要类别', dataIndex: 'category_name' },
                  { title: '金额', dataIndex: 'amount', render: (v) => <b>￥{v}</b> },
                  { title: '往来方', dataIndex: 'partner_name' },
                  {
                    title: '凭证',
                    render: (_: any, r: any) => (
                      <Space size={2}>
                        {r.linked_voucher_id ? <Tag color="green">已转凭证</Tag> : (
                          <Button size="small" icon={<ThunderboltOutlined />} onClick={async () => {
                            const res = await api.post<{ message: string }>(`/api/extra/non-operating/${r.id}/to-voucher`);
                            message.success(res.message); refresh();
                          }}>一键转凭证</Button>
                        )}
                        <DocFlowButton docType="NON_OPERATING" docId={r.id} docNo={r.entry_no} title="营业外收支单" />
                      </Space>
                    ),
                  },
                ]} />
                <Divider orientation="left">企业资金总账聚合流水 (往来收付 + 出纳 + 门店缴款 + 营业外)</Divider>
                <Table rowKey={(_, i) => String(i)} size="small" dataSource={funds?.items || []} columns={[
                  { title: '来源', dataIndex: 'source_type', render: (v) => <Tag color="blue">{v}</Tag> },
                  { title: '单号', dataIndex: 'doc_no' }, { title: '日期', dataIndex: 'biz_date' },
                  { title: '摘要', dataIndex: 'summary' },
                  { title: '流入', dataIndex: 'inflow', render: (v) => Number(v) > 0 ? <span style={{ color: '#3f8600' }}>+￥{v}</span> : '-' },
                  { title: '流出', dataIndex: 'outflow', render: (v) => Number(v) > 0 ? <span style={{ color: '#cf1322' }}>-￥{v}</span> : '-' },
                ]} />
              </>
            ),
          },
          {
            key: 'rank',
            label: `销售排行与市场调查 (${surveys.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <span>排序维度：</span>
                  <Select value={sortBy} onChange={setSortBy} style={{ width: 140 }} options={[
                    { value: 'amount', label: '按销售额排行' }, { value: 'qty', label: '按销量排行' }, { value: 'profit', label: '按毛利额排行' },
                  ]} />
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { svForm.resetFields(); setSvModal(true); }}>登记市场调查 (SCDC)</Button>
                </Space>
                <Table rowKey="product_id" size="small" dataSource={ranking?.rows || []} style={{ marginBottom: 16 }} columns={[
                  { title: '排名', render: (_: any, __: any, i: number) => <Tag color={i < 3 ? 'gold' : 'default'}>#{i + 1}</Tag> },
                  { title: '编码', dataIndex: 'product_code' }, { title: '器械', dataIndex: 'product_name' },
                  { title: '销量', dataIndex: 'total_qty' }, { title: '销售额', dataIndex: 'total_amount', render: (v) => `￥${v}` },
                  { title: '毛利额', dataIndex: 'total_profit', render: (v) => <b>￥{v}</b> },
                ]} />
                <Divider orientation="left">市场调查单 (SCDC)</Divider>
                <Table rowKey="id" size="small" dataSource={surveys} columns={[
                  { title: '单号', dataIndex: 'survey_no' }, { title: '日期', dataIndex: 'survey_date' },
                  { title: '竞品企业', dataIndex: 'competitor_name' }, { title: '器械', dataIndex: 'product_name' },
                  { title: '竞品价/我司价', render: (_: any, r: any) => `￥${r.comp_price} / ￥${r.our_price}` },
                  { title: '市场反馈', dataIndex: 'market_feedback' }, { title: '调研人', dataIndex: 'surveyor_name' },
                ]} />
              </>
            ),
          },
          {
            key: 'labels',
            label: `标签打印 BQDY 与晶体条码 (${labels.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { lbForm.resetFields(); setLbModal(true); }}>新建标签打印作业</Button>
                  <Button icon={<PlusOutlined />} onClick={() => { lrForm.resetFields(); setLrModal(true); }}>新增晶体条码规则</Button>
                </Space>
                <Table rowKey="id" size="small" dataSource={labels} style={{ marginBottom: 16 }} columns={[
                  { title: '作业号', dataIndex: 'job_no' }, { title: '类型', dataIndex: 'label_type', render: (v) => <Tag color="cyan">{v}</Tag> },
                  { title: '品名', dataIndex: 'product_name' }, { title: '规格', dataIndex: 'spec_model' },
                  { title: '批号/效期', render: (_: any, r: any) => `${r.batch_no || '-'} / ${r.expiry_date || '-'}` },
                  { title: '货位', dataIndex: 'bin_code' }, { title: '份数', dataIndex: 'copies' },
                  { title: '操作', render: (_: any, r: any) => <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => setLbPreview(r)}>预览标签</Button> },
                ]} />
                <Divider orientation="left">人工晶体/高值条码规则 (JTTXMSZ)</Divider>
                <Table rowKey="id" size="small" dataSource={lensRules} columns={[
                  { title: '编码', dataIndex: 'rule_code' }, { title: '规则名', dataIndex: 'rule_name' },
                  { title: '前缀', dataIndex: 'barcode_prefix' }, { title: 'DI段', dataIndex: 'di_segment' },
                  { title: 'PI解析模板', dataIndex: 'pi_parser_tpl' }, { title: '备注', dataIndex: 'remark' },
                ]} />
              </>
            ),
          },
          {
            key: 'msgs',
            label: `站内消息公告 (${msgs.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => { msgForm.resetFields(); setMsgModal(true); }}>发布公告</Button>
                <Table rowKey="id" size="small" dataSource={msgs} columns={[
                  { title: '类型', dataIndex: 'msg_type', render: (v, r: any) => <Space><Tag color={r.is_pinned ? 'red' : 'blue'}>{v}</Tag>{r.is_pinned && <Tag color="gold">置顶</Tag>}</Space> },
                  { title: '标题', dataIndex: 'title' }, { title: '内容', dataIndex: 'content', ellipsis: true },
                  { title: '发布人', dataIndex: 'sender_name' },
                  { title: '状态', dataIndex: 'is_read', render: (v) => v ? <Tag color="green">已读</Tag> : <Tag color="orange">未读</Tag> },
                  {
                    title: '操作',
                    render: (_: any, r: any) => !r.is_read ? (
                      <Button size="small" type="link" icon={<CheckOutlined />} onClick={async () => {
                        await api.post(`/api/extra/messages/${r.id}/read`); message.success('已读回执已记录'); refresh();
                      }}>标为已读</Button>
                    ) : '-',
                  },
                ]} />
              </>
            ),
          },
        ]}
      />

      <Modal title="登记营业外收支 / 调拨" open={noModal} onCancel={() => setNoModal(false)} destroyOnHidden onOk={async () => { const v = await noForm.validateFields(); await api.post('/api/extra/non-operating', v); message.success('已保存'); setNoModal(false); refresh(); }}>
        <Form form={noForm} layout="vertical" initialValues={{ entry_type: 'YYSR', account_code: '1002' }}>
          <Form.Item name="entry_type" label="单据类型"><Select options={[{ value: 'YYSR', label: 'YYSR 营业外收入' }, { value: 'YYZC', label: 'YYZC 营业外支出' }, { value: 'SRDB', label: 'SRDB 收入调拨' }, { value: 'ZCDB', label: 'ZCDB 支出调拨' }]} /></Form.Item>
          <Form.Item name="category_name" label="收支类别/摘要" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="amount" label="金额" rules={[{ required: true }]}><InputNumber min={0.01} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="partner_name" label="往来单位"><Input /></Form.Item>
        </Form>
      </Modal>
      <Modal title="登记市场调查单 (SCDC)" open={svModal} onCancel={() => setSvModal(false)} destroyOnHidden onOk={async () => { const v = await svForm.validateFields(); await api.post('/api/extra/market-surveys', v); message.success('已保存'); setSvModal(false); refresh(); }}>
        <Form form={svForm} layout="vertical">
          <Form.Item name="competitor_name" label="竞品企业" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="product_name" label="对标器械" rules={[{ required: true }]}><Input /></Form.Item>
          <Row gutter={12}><Col span={12}><Form.Item name="comp_price" label="竞品价" rules={[{ required: true }]}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col><Col span={12}><Form.Item name="our_price" label="我司价" rules={[{ required: true }]}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col></Row>
          <Form.Item name="market_feedback" label="市场反馈" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新建标签打印作业 (BQDY)" open={lbModal} onCancel={() => setLbModal(false)} destroyOnHidden onOk={async () => { const v = await lbForm.validateFields(); await api.post('/api/extra/labels', v); message.success('已生成'); setLbModal(false); refresh(); }}>
        <Form form={lbForm} layout="vertical" initialValues={{ label_type: 'DEVICE_BARCODE', copies: 1 }}>
          <Form.Item name="label_type" label="标签类型"><Select options={[{ value: 'DEVICE_BARCODE', label: '器械条码标签' }, { value: 'UDI_LABEL', label: 'UDI追溯标签' }, { value: 'BIN_TAG', label: '货位标识签' }, { value: 'PRICE_TAG', label: '门店价签' }]} /></Form.Item>
          <Form.Item name="product_id" label="选择器械"><Select allowClear onChange={(id) => { const p = products.find((x: any) => x.id === id); if (p) lbForm.setFieldsValue({ product_name: p.name, spec_model: p.spec_model }); }} options={products.map((p: any) => ({ value: p.id, label: `${p.code} ${p.name}` }))} /></Form.Item>
          <Form.Item name="product_name" label="品名" rules={[{ required: true }]}><Input /></Form.Item>
          <Row gutter={12}><Col span={12}><Form.Item name="spec_model" label="规格型号"><Input /></Form.Item><Form.Item name="bin_code" label="货位号"><Input /></Form.Item></Col><Col span={12}><Form.Item name="batch_no" label="批号"><Input /></Form.Item><Form.Item name="expiry_date" label="效期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col></Row>
          <Form.Item name="udi_code" label="UDI 码"><Input /></Form.Item>
          <Form.Item name="copies" label="打印份数"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item>
        </Form>
      </Modal>
      <Modal title="标签打印预览 (BQDY)" open={!!lbPreview} onCancel={() => setLbPreview(null)} footer={<Button type="primary" icon={<PrinterOutlined />} onClick={() => window.print()}>调用系统打印</Button>}>
        {lbPreview && (
          <div style={{ border: '2px dashed #0f6e8c', borderRadius: 8, padding: 16, textAlign: 'center' }}>
            <div style={{ fontWeight: 700, fontSize: 16 }}>{lbPreview.product_name}</div>
            <div>规格：{lbPreview.spec_model || '-'} | 货位：{lbPreview.bin_code || '-'}</div>
            <div>批号：{lbPreview.batch_no || '-'} | 效期：{lbPreview.expiry_date || '-'}</div>
            <div style={{ fontFamily: 'monospace', letterSpacing: 2, marginTop: 8, fontSize: 14 }}>||||| {lbPreview.udi_code || lbPreview.job_no} |||||</div>
            <div style={{ fontSize: 12, color: '#64748b', marginTop: 4 }}>深圳市华畅医疗创新有限公司 · {lbPreview.label_type} · {lbPreview.copies} 份</div>
          </div>
        )}
      </Modal>
      <Modal title="晶体/高值条码规则 (JTTXMSZ)" open={lrModal} onCancel={() => setLrModal(false)} destroyOnHidden onOk={async () => { const v = await lrForm.validateFields(); await api.post('/api/extra/lens-rules', v); message.success('已保存'); setLrModal(false); refresh(); }}>
        <Form form={lrForm} layout="vertical">
          <Form.Item name="rule_code" label="规则编码" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="rule_name" label="规则名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="barcode_prefix" label="条码前缀"><Input /></Form.Item>
          <Form.Item name="pi_parser_tpl" label="PI解析模板"><Input /></Form.Item>
          <Form.Item name="remark" label="备注"><Input /></Form.Item>
        </Form>
      </Modal>
      <Modal title="发布站内消息公告" open={msgModal} onCancel={() => setMsgModal(false)} destroyOnHidden onOk={async () => { const v = await msgForm.validateFields(); await api.post('/api/extra/messages', v); message.success('已发布'); setMsgModal(false); refresh(); }}>
        <Form form={msgForm} layout="vertical" initialValues={{ msg_type: 'NOTICE', is_pinned: false }}>
          <Form.Item name="msg_type" label="类型"><Select options={[{ value: 'NOTICE', label: '公告' }, { value: 'POLICY', label: '制度通知' }, { value: 'ALERT', label: '预警提示' }, { value: 'TASK', label: '任务通知' }]} /></Form.Item>
          <Form.Item name="title" label="标题" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="content" label="内容" rules={[{ required: true }]}><Input.TextArea rows={3} /></Form.Item>
          <Form.Item name="is_pinned" label="置顶" valuePropName="checked"><Switch /></Form.Item>
        </Form>
      </Modal>
    </Card>
  );
}
