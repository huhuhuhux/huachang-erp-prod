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
  Statistic,
  Table,
  Tabs,
  Tag,
} from 'antd';
import { PlusOutlined, UserSwitchOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

const STAGES = [
  { value: 'LEAD', label: '线索 LEAD' },
  { value: 'QUALIFIED', label: '确认需求 QUALIFIED' },
  { value: 'PROPOSAL', label: '方案报价 PROPOSAL' },
  { value: 'NEGOTIATION', label: '商务谈判 NEGOTIATION' },
  { value: 'WON', label: '赢单 WON' },
  { value: 'LOST', label: '输单 LOST' },
];

export function CrmPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [ctModal, setCtModal] = useState(false); const [ctForm] = Form.useForm();
  const [oppModal, setOppModal] = useState(false); const [oppForm] = Form.useForm();
  const [fuModal, setFuModal] = useState(false); const [fuForm] = Form.useForm();

  const { data: contacts = [] } = useQuery({ queryKey: ['crm-ct', accountSet], queryFn: () => api.get<any[]>('/api/crm/contacts') });
  const { data: opps = [] } = useQuery({ queryKey: ['crm-opp', accountSet], queryFn: () => api.get<any[]>('/api/crm/opportunities') });
  const { data: funnel = [] } = useQuery({ queryKey: ['crm-funnel', accountSet], queryFn: () => api.get<any[]>('/api/crm/funnel-summary') });
  const { data: followups = [] } = useQuery({ queryKey: ['crm-fu', accountSet], queryFn: () => api.get<any[]>('/api/crm/followups') });
  const { data: customers = [] } = useQuery({ queryKey: ['customers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/customers') });

  const refresh = () => ['crm-ct', 'crm-opp', 'crm-funnel', 'crm-fu'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));

  return (
    <Card title={<Space><UserSwitchOutlined style={{ color: '#0f6e8c' }} /><span>客户关系管理 CRM（XCEXE_CRM — 多联系人 / 商机漏斗 / 拜访跟进与分级）</span></Space>} style={{ borderRadius: 12 }}>
      <Row gutter={12} style={{ marginBottom: 16 }}>
        {funnel.map((f: any) => (
          <Col xs={12} md={4} key={f.stage}>
            <Card size="small">
              <Statistic title={`${f.stage} (${f.opp_count}单)`} value={f.total_amount} prefix="￥" />
              <div style={{ fontSize: 12, color: '#64748b' }}>加权预测：￥{f.weighted_amount}</div>
            </Card>
          </Col>
        ))}
      </Row>

      <Tabs
        items={[
          {
            key: 'opps',
            label: `销售商机漏斗 (${opps.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => { oppForm.resetFields(); setOppModal(true); }}>新建商机</Button>
                <Table rowKey="id" size="small" dataSource={opps} columns={[
                  { title: '单号', dataIndex: 'opp_no' },
                  { title: '商机名称', dataIndex: 'opp_name' },
                  { title: '客户', dataIndex: 'customer_name' },
                  { title: '预计金额', dataIndex: 'expected_amount', render: (v) => <b>￥{v}</b> },
                  { title: '赢率', dataIndex: 'win_prob_pct', render: (v) => `${v}%` },
                  { title: '阶段', dataIndex: 'stage', render: (v) => <Tag color={v === 'WON' ? 'green' : v === 'LOST' ? 'red' : 'blue'}>{v}</Tag> },
                  { title: '负责人', dataIndex: 'owner_name' },
                  { title: '下一步', dataIndex: 'next_step' },
                  {
                    title: '阶段流转',
                    render: (_: any, r: any) => (
                      <Select size="small" style={{ width: 130 }} value={r.stage} options={STAGES}
                        onChange={async (stage) => { await api.put(`/api/crm/opportunities/${r.id}/stage`, { stage }); message.success('阶段已更新'); refresh(); }}
                      />
                    ),
                  },
                ]} />
              </>
            ),
          },
          {
            key: 'contacts',
            label: `客户多联系人 (${contacts.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => { ctForm.resetFields(); setCtModal(true); }}>新增联系人</Button>
                <Table rowKey="id" size="small" dataSource={contacts} columns={[
                  { title: '客户', dataIndex: 'customer_name' },
                  { title: '姓名', dataIndex: 'contact_name' },
                  { title: '职务', dataIndex: 'title' },
                  { title: '决策角色', dataIndex: 'decision_role', render: (v) => v ? <Tag color="purple">{v}</Tag> : '-' },
                  { title: '手机/微信', render: (_: any, r: any) => `${r.phone || '-'} / ${r.wechat || '-'}` },
                  { title: '偏好', dataIndex: 'preferences' },
                ]} />
              </>
            ),
          },
          {
            key: 'followups',
            label: `拜访跟进与分级 (${followups.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => { fuForm.resetFields(); setFuModal(true); }}>新增跟进记录</Button>
                <Table rowKey="id" size="small" dataSource={followups} columns={[
                  { title: '日期', dataIndex: 'follow_date' },
                  { title: '客户', dataIndex: 'customer_name' },
                  { title: '分级', dataIndex: 'customer_grade', render: (v) => <Tag color={v === 'A' ? 'gold' : 'blue'}>{v}级</Tag> },
                  { title: '方式', dataIndex: 'follow_method' },
                  { title: '关联商机', dataIndex: 'opp_name', render: (v) => v || '-' },
                  { title: '跟进内容', dataIndex: 'summary', ellipsis: true },
                  { title: '下次计划', dataIndex: 'next_plan' },
                  { title: '跟进人', dataIndex: 'operator_name' },
                ]} />
              </>
            ),
          },
        ]}
      />

      <Modal title="新建销售商机" open={oppModal} onCancel={() => setOppModal(false)} destroyOnHidden onOk={async () => { const v = await oppForm.validateFields(); await api.post('/api/crm/opportunities', v); message.success('已建立'); setOppModal(false); refresh(); }}>
        <Form form={oppForm} layout="vertical" initialValues={{ stage: 'LEAD', win_prob_pct: 20 }}>
          <Form.Item name="opp_name" label="商机名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="customer_id" label="客户" rules={[{ required: true }]}><Select options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="expected_amount" label="预计金额" rules={[{ required: true }]}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="stage" label="阶段"><Select options={STAGES} /></Form.Item></Col>
            <Col span={8}><Form.Item name="win_prob_pct" label="赢率%"><InputNumber min={0} max={100} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Form.Item name="expected_close_on" label="预计成交日"><Input placeholder="YYYY-MM-DD" /></Form.Item>
          <Form.Item name="next_step" label="下一步动作"><Input /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新增客户联系人" open={ctModal} onCancel={() => setCtModal(false)} destroyOnHidden onOk={async () => { const v = await ctForm.validateFields(); await api.post('/api/crm/contacts', v); message.success('已保存'); setCtModal(false); refresh(); }}>
        <Form form={ctForm} layout="vertical">
          <Form.Item name="customer_id" label="客户" rules={[{ required: true }]}><Select options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="contact_name" label="姓名" rules={[{ required: true }]}><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="title" label="职务"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="decision_role" label="决策角色"><Select allowClear options={[{ value: '关键决策人', label: '关键决策人' }, { value: '技术把关', label: '技术把关' }, { value: '使用科室', label: '使用科室' }, { value: '商务经办', label: '商务经办' }]} /></Form.Item></Col>
            <Col span={12}><Form.Item name="phone" label="手机"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="wechat" label="微信"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="email" label="邮箱"><Input /></Form.Item></Col>
          </Row>
          <Form.Item name="preferences" label="偏好备注"><Input /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新增拜访跟进记录" open={fuModal} onCancel={() => setFuModal(false)} destroyOnHidden onOk={async () => { const v = await fuForm.validateFields(); await api.post('/api/crm/followups', v); message.success('已登记'); setFuModal(false); refresh(); }}>
        <Form form={fuForm} layout="vertical" initialValues={{ customer_grade: 'B', follow_method: 'VISIT' }}>
          <Form.Item name="customer_id" label="客户" rules={[{ required: true }]}><Select options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
          <Form.Item name="opp_id" label="关联商机(可选)"><Select allowClear options={opps.map((o: any) => ({ value: o.id, label: o.opp_name }))} /></Form.Item>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="customer_grade" label="客户分级"><Select options={[{ value: 'A', label: 'A级重点' }, { value: 'B', label: 'B级常规' }, { value: 'C', label: 'C级培育' }, { value: 'D', label: 'D级观望' }]} /></Form.Item></Col>
            <Col span={12}><Form.Item name="follow_method" label="跟进方式"><Select options={[{ value: 'VISIT', label: '上门拜访' }, { value: 'PHONE', label: '电话沟通' }, { value: 'WECHAT', label: '微信' }, { value: 'MEETING', label: '方案会议' }]} /></Form.Item></Col>
          </Row>
          <Form.Item name="summary" label="内容摘要" rules={[{ required: true }]}><Input.TextArea rows={3} /></Form.Item>
          <Form.Item name="next_plan" label="下次跟进计划"><Input /></Form.Item>
        </Form>
      </Modal>
    </Card>
  );
}
