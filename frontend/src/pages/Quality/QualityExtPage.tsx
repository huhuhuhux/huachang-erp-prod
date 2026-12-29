import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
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
  Switch,
  Table,
  Tabs,
  Tag,
} from 'antd';
import { PlusOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { useAuthStore } from '../../stores/authStore';

export function QualityExtPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [qnOpen, setQnOpen] = useState(false); const [qnForm] = Form.useForm();
  const [qiOpen, setQiOpen] = useState(false); const [qiForm] = Form.useForm();
  const [rcOpen, setRcOpen] = useState(false); const [rcForm] = Form.useForm();
  const [ssOpen, setSsOpen] = useState(false); const [ssForm] = Form.useForm();
  const [spOpen, setSpOpen] = useState(false); const [spForm] = Form.useForm();
  const [kmOpen, setKmOpen] = useState(false); const [kmForm] = Form.useForm();
  const [rvOpen, setRvOpen] = useState(false); const [rvForm] = Form.useForm();
  const [arOpen, setArOpen] = useState(false); const [arForm] = Form.useForm();

  const { data: qnotes = [] } = useQuery({ queryKey: ['q-notes', accountSet], queryFn: () => api.get<any[]>('/api/quality/query-notes') });
  const { data: qinfos = [] } = useQuery({ queryKey: ['q-infos', accountSet], queryFn: () => api.get<any[]>('/api/quality/info-records') });
  const { data: rechecks = [] } = useQuery({ queryKey: ['q-rechecks', accountSet], queryFn: () => api.get<any[]>('/api/quality/recheck-notices') });
  const { data: stops = [] } = useQuery({ queryKey: ['q-stops', accountSet], queryFn: () => api.get<any[]>('/api/quality/stop-sale-notices') });
  const { data: samples = [] } = useQuery({ queryKey: ['q-samples', accountSet], queryFn: () => api.get<any[]>('/api/quality/samplings') });
  const { data: keyMaint = [] } = useQuery({ queryKey: ['q-key-maint', accountSet], queryFn: () => api.get<any[]>('/api/quality/key-maintenance') });
  const { data: recovs = [] } = useQuery({ queryKey: ['q-recovs', accountSet], queryFn: () => api.get<any[]>('/api/quality/device-recoveries') });
  const { data: annuals = [] } = useQuery({ queryKey: ['q-annuals', accountSet], queryFn: () => api.get<any[]>('/api/quality/annual-reviews') });

  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: batches = [] } = useQuery({ queryKey: ['batches', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batches') });
  const { data: customers = [] } = useQuery({ queryKey: ['customers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/customers') });

  const refresh = () => ['q-notes', 'q-infos', 'q-rechecks', 'q-stops', 'q-samples', 'q-key-maint', 'q-recovs', 'q-annuals', 'batches', 'products'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));

  return (
    <Card title="质量进阶 (GSP 76 表补全)：查询便函 / 信息台账 / 复检与停售锁批 / 抽样 / 重点养护 / 追回 / 年度评审">
      <Tabs
        items={[
          {
            key: 'stop',
            label: `停售通知单 (${stops.length})`,
            children: (
              <>
                <Button type="primary" danger icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setSsOpen(true)}>下发停售通知单 (自动锁批)</Button>
                <Table rowKey="id" size="small" dataSource={stops} columns={[
                  { title: '通知单号', dataIndex: 'notice_no' }, { title: '器械', dataIndex: 'product_name' },
                  { title: '批号', dataIndex: 'batch_no' }, { title: '原因', dataIndex: 'reason' },
                  { title: '自动锁批', dataIndex: 'auto_locked', render: (v) => v ? <Tag color="red">已锁批</Tag> : '否' },
                  { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'ACTIVE' ? 'red' : 'green'}>{v}</Tag> },
                  {
                    title: '操作',
                    render: (_, r) => (
                      <Space size={4}>
                        {r.status === 'ACTIVE' && (
                          <Button size="small" onClick={async () => { const res = await api.post<{ message: string }>(`/api/quality/stop-sale-notices/${r.id}/lift`); message.success(res.message); refresh(); }}>解除停售</Button>
                        )}
                        <DocFlowButton docType="STOP_SALE_NOTICE" docId={r.id} docNo={r.notice_no} title="停售通知单" />
                      </Space>
                    ),
                  },
                ]} />
              </>
            ),
          },
          {
            key: 'key-maint',
            label: `重点养护品种目录 (${keyMaint.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setKmOpen(true)}>确定重点养护品种</Button>
                <Table rowKey="id" size="small" dataSource={keyMaint} columns={[
                  { title: '编码', dataIndex: 'product_code' }, { title: '器械', dataIndex: 'product_name' },
                  { title: '确定依据', dataIndex: 'basis_reason' }, { title: '周期(天)', dataIndex: 'cycle_days' },
                  { title: '负责人', dataIndex: 'owner_name' }, { title: '生效日', dataIndex: 'effective_date' },
                ]} />
              </>
            ),
          },
          {
            key: 'query',
            label: `查询便函 (${qnotes.length}) / 信息台账 (${qinfos.length})`,
            children: (
              <Row gutter={16}>
                <Col xs={24} lg={12}>
                  <Card size="small" title="质量查询便函" extra={<Button size="small" onClick={() => setQnOpen(true)}>新增</Button>}>
                    <Table rowKey="id" size="small" pagination={false} dataSource={qnotes} columns={[
                      { title: '单号', dataIndex: 'query_no' }, { title: '对象', dataIndex: 'target_name' },
                      { title: '批号', dataIndex: 'batch_no' }, { title: '状态', dataIndex: 'status' },
                      { title: '操作', render: (_, r) => <DocFlowButton docType="QUALITY_QUERY" docId={r.id} docNo={r.query_no} title="质量查询便函" /> },
                    ]} />
                  </Card>
                </Col>
                <Col xs={24} lg={12}>
                  <Card size="small" title="质量信息台账与反馈" extra={<Button size="small" onClick={() => setQiOpen(true)}>新增</Button>}>
                    <Table rowKey="id" size="small" pagination={false} dataSource={qinfos} columns={[
                      { title: '单号', dataIndex: 'info_no' }, { title: '标题', dataIndex: 'title' },
                      { title: '风险', dataIndex: 'risk_level', render: (v) => <Tag color={v === 'HIGH' ? 'red' : v === 'MEDIUM' ? 'orange' : 'blue'}>{v}</Tag> },
                      { title: '来源', dataIndex: 'source_name' },
                      { title: '操作', render: (_, r) => <DocFlowButton docType="QUALITY_INFO" docId={r.id} docNo={r.info_no} title="质量信息单" /> },
                    ]} />
                  </Card>
                </Col>
              </Row>
            ),
          },
          {
            key: 'recheck',
            label: `复检通知 (${rechecks.length}) / 抽样 (${samples.length})`,
            children: (
              <Row gutter={16}>
                <Col xs={24} lg={12}>
                  <Card size="small" title="质量复检通知单" extra={<Button size="small" onClick={() => setRcOpen(true)}>新增</Button>}>
                    <Table rowKey="id" size="small" pagination={false} dataSource={rechecks} columns={[
                      { title: '单号', dataIndex: 'notice_no' }, { title: '批号', dataIndex: 'batch_no' },
                      { title: '原因', dataIndex: 'reason' }, { title: '状态', dataIndex: 'status' },
                      { title: '操作', render: (_, r) => <DocFlowButton docType="QUALITY_RECHECK" docId={r.id} docNo={r.notice_no} title="复检通知单" /> },
                    ]} />
                  </Card>
                </Col>
                <Col xs={24} lg={12}>
                  <Card size="small" title="抽样记录" extra={<Button size="small" onClick={() => setSpOpen(true)}>新增</Button>}>
                    <Table rowKey="id" size="small" pagination={false} dataSource={samples} columns={[
                      { title: '抽样单号', dataIndex: 'sample_no' }, { title: '批号', dataIndex: 'batch_no' },
                      { title: '数量', dataIndex: 'sample_qty' }, { title: '结论', dataIndex: 'conclusion' },
                      { title: '操作', render: (_, r) => <DocFlowButton docType="QUALITY_SAMPLE" docId={r.id} docNo={r.sample_no} title="抽样记录" /> },
                    ]} />
                  </Card>
                </Col>
              </Row>
            ),
          },
          {
            key: 'recovery',
            label: `器械追回 (${recovs.length}) / 年度评审 (${annuals.length})`,
            children: (
              <Row gutter={16}>
                <Col xs={24} lg={12}>
                  <Card size="small" title="器械追回信息 (QXZHGL222)" extra={<Button size="small" onClick={() => setRvOpen(true)}>新增</Button>}>
                    <Table rowKey="id" size="small" pagination={false} dataSource={recovs} columns={[
                      { title: '单号', dataIndex: 'recovery_no' }, { title: '批号', dataIndex: 'batch_no' },
                      { title: '数量', dataIndex: 'recovery_qty' }, { title: '状态', dataIndex: 'status' },
                      { title: '操作', render: (_, r) => <DocFlowButton docType="DEVICE_RECOVERY" docId={r.id} docNo={r.recovery_no} title="器械追回单" /> },
                    ]} />
                  </Card>
                </Col>
                <Col xs={24} lg={12}>
                  <Card size="small" title="年度内审与管理评审" extra={<Button size="small" onClick={() => setArOpen(true)}>新增</Button>}>
                    <Table rowKey="id" size="small" pagination={false} dataSource={annuals} columns={[
                      { title: '报告号', dataIndex: 'review_no' }, { title: '年度', dataIndex: 'review_year' },
                      { title: '主题', dataIndex: 'topic' }, { title: '批准人', dataIndex: 'approver_name' },
                      { title: '操作', render: (_, r) => <DocFlowButton docType="ANNUAL_REVIEW" docId={r.id} docNo={r.review_no} title="年度评审" /> },
                    ]} />
                  </Card>
                </Col>
              </Row>
            ),
          },
        ]}
      />

      <Modal title="下发停售通知单（自动锁定批次）" open={ssOpen} onCancel={() => setSsOpen(false)} onOk={async () => { const v = await ssForm.validateFields(); const res = await api.post<{ message: string }>('/api/quality/stop-sale-notices', v); message.success(res.message); setSsOpen(false); refresh(); }} destroyOnHidden>
        <Form form={ssForm} layout="vertical" initialValues={{ auto_lock: true }}>
          <Form.Item name="batch_id" label="目标批次（可选）"><Select allowClear options={batches.map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | ${b.status}` }))} onChange={(val) => { const b = batches.find((x: any) => x.id === val); if (b) ssForm.setFieldsValue({ batch_no: b.batch_no, product_id: b.product_id }); }} /></Form.Item>
          <Form.Item name="batch_no" label="批号" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="reason" label="停售原因" rules={[{ required: true }]}><Input.TextArea /></Form.Item>
          <Form.Item name="auto_lock" label="同步锁定库存批次禁止出库" valuePropName="checked"><Switch /></Form.Item>
        </Form>
      </Modal>
      <Modal title="确定重点养护品种" open={kmOpen} onCancel={() => setKmOpen(false)} onOk={async () => { const v = await kmForm.validateFields(); const res = await api.post<{ message: string }>('/api/quality/key-maintenance', v); message.success(res.message); setKmOpen(false); refresh(); }} destroyOnHidden>
        <Form form={kmForm} layout="vertical" initialValues={{ cycle_days: 30 }}>
          <Form.Item name="product_id" label="器械品种" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: `${p.name} (${p.code})` }))} /></Form.Item>
          <Form.Item name="basis_reason" label="确定依据" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="cycle_days" label="养护周期（天）"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新增质量查询便函" open={qnOpen} onCancel={() => setQnOpen(false)} onOk={async () => { const v = await qnForm.validateFields(); await api.post('/api/quality/query-notes', v); message.success('已登记'); setQnOpen(false); refresh(); }} destroyOnHidden>
        <Form form={qnForm} layout="vertical" initialValues={{ target_type: 'SUPPLIER' }}>
          <Form.Item name="target_type" label="查询对象类型"><Select options={[{ value: 'SUPPLIER', label: '供应商' }, { value: 'MANUFACTURER', label: '生产厂家' }, { value: 'INTERNAL', label: '内部' }]} /></Form.Item>
          <Form.Item name="target_name" label="对象名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="batch_no" label="涉及批号"><Input /></Form.Item>
          <Form.Item name="query_reason" label="查询事由" rules={[{ required: true }]}><Input.TextArea /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新增质量信息台账" open={qiOpen} onCancel={() => setQiOpen(false)} onOk={async () => { const v = await qiForm.validateFields(); await api.post('/api/quality/info-records', v); message.success('已登记'); setQiOpen(false); refresh(); }} destroyOnHidden>
        <Form form={qiForm} layout="vertical" initialValues={{ risk_level: 'MEDIUM' }}>
          <Form.Item name="source_name" label="信息来源" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="risk_level" label="风险等级"><Select options={[{ value: 'LOW', label: '低' }, { value: 'MEDIUM', label: '中' }, { value: 'HIGH', label: '高' }]} /></Form.Item>
          <Form.Item name="title" label="信息标题" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="feedback_note" label="反馈说明"><Input.TextArea /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新增质量复检通知单" open={rcOpen} onCancel={() => setRcOpen(false)} onOk={async () => { const v = await rcForm.validateFields(); await api.post('/api/quality/recheck-notices', v); message.success('已下发'); setRcOpen(false); refresh(); }} destroyOnHidden>
        <Form form={rcForm} layout="vertical">
          <Form.Item name="batch_no" label="批号" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="reason" label="复检原因" rules={[{ required: true }]}><Input.TextArea /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新增抽样记录" open={spOpen} onCancel={() => setSpOpen(false)} onOk={async () => { const v = await spForm.validateFields(); await api.post('/api/quality/samplings', v); message.success('已登记'); setSpOpen(false); refresh(); }} destroyOnHidden>
        <Form form={spForm} layout="vertical" initialValues={{ sample_qty: 1, conclusion: 'QUALIFIED' }}>
          <Form.Item name="batch_no" label="批号" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="sample_qty" label="抽样数量" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="test_items" label="检验项目" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="conclusion" label="结论"><Select options={[{ value: 'QUALIFIED', label: '合格' }, { value: 'UNQUALIFIED', label: '不合格' }, { value: 'PENDING', label: '待定' }]} /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新增器械追回记录" open={rvOpen} onCancel={() => setRvOpen(false)} onOk={async () => { const v = await rvForm.validateFields(); await api.post('/api/quality/device-recoveries', v); message.success('已建立'); setRvOpen(false); refresh(); }} destroyOnHidden>
        <Form form={rvForm} layout="vertical" initialValues={{ recovery_qty: 1 }}>
          <Form.Item name="batch_no" label="批号" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="customer_id" label="客户"><Select allowClear options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
          <Form.Item name="recovery_qty" label="追回数量"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="reason" label="追回原因" rules={[{ required: true }]}><Input.TextArea /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新增年度内审与管理评审报告" open={arOpen} onCancel={() => setArOpen(false)} onOk={async () => { const v = await arForm.validateFields(); await api.post('/api/quality/annual-reviews', v); message.success('已归档'); setArOpen(false); refresh(); }} destroyOnHidden>
        <Form form={arForm} layout="vertical" initialValues={{ review_year: 2026 }}>
          <Form.Item name="review_year" label="评审年度" rules={[{ required: true }]}><InputNumber style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="topic" label="评审主题" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="input_summary" label="输入汇总" rules={[{ required: true }]}><Input.TextArea /></Form.Item>
          <Form.Item name="conclusion" label="批准结论"><Input /></Form.Item>
        </Form>
      </Modal>
    </Card>
  );
}
