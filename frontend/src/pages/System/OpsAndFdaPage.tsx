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
  Modal,
  Row,
  Space,
  Steps,
  Switch,
  Table,
  Tabs,
  Tag,
} from 'antd';
import { CheckCircleOutlined, CloudUploadOutlined, PlusOutlined, SettingOutlined, SyncOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function OpsAndFdaPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [compForm] = Form.useForm();
  const [prefForm] = Form.useForm();
  const [btModal, setBtModal] = useState(false); const [btForm] = Form.useForm();
  const [xmlPreview, setXmlPreview] = useState<string | null>(null);

  const { data: wizard } = useQuery({ queryKey: ['ops-wiz', accountSet], queryFn: () => api.get<any>('/api/system-ops/init-wizard-status') });
  const { data: billTypes = [] } = useQuery({ queryKey: ['ops-bt', accountSet], queryFn: () => api.get<any[]>('/api/system-ops/bill-types') });
  const { data: company } = useQuery({ queryKey: ['ops-comp', accountSet], queryFn: () => api.get<any>('/api/system-ops/company-profile') });
  const { data: codeStrus = [] } = useQuery({ queryKey: ['ops-cs', accountSet], queryFn: () => api.get<any[]>('/api/system-ops/code-structures') });
  const { data: prefs } = useQuery({ queryKey: ['ops-pref', accountSet], queryFn: () => api.get<any>('/api/system-ops/preferences') });
  const { data: auxInfos = [] } = useQuery({ queryKey: ['ops-aux', accountSet], queryFn: () => api.get<any[]>('/api/system-ops/other-aux') });
  const { data: fdaReports = [] } = useQuery({ queryKey: ['ops-fda', accountSet], queryFn: () => api.get<any[]>('/api/system-ops/fda-reports') });

  const refresh = () => ['ops-wiz', 'ops-bt', 'ops-comp', 'ops-cs', 'ops-pref', 'ops-aux', 'ops-fda'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));
  const doneCount = (wizard?.steps || []).filter((s: any) => s.done).length;

  return (
    <Card title={<Space><SettingOutlined style={{ color: '#0f6e8c' }} /><span>系统治理 / 初始化向导 / 运维工具箱 / 省药监数据上报中心 (YJJXXGL / BILL_JXFDA)</span></Space>} style={{ borderRadius: 12 }}>
      <Tabs
        items={[
          {
            key: 'wizard',
            label: `初始化向导与运维工具 (${doneCount}/6)`,
            children: (
              <>
                <Card size="small" title="StartWizard 业务初始化 6 步就绪检测" style={{ marginBottom: 16 }}>
                  <Steps current={doneCount} items={(wizard?.steps || []).map((s: any) => ({ title: s.name, description: `${s.count} 条记录`, status: s.done ? 'finish' : 'wait' }))} />
                </Card>
                <Space wrap>
                  <Button type="primary" icon={<SyncOutlined />} onClick={async () => { const r = await api.post<{ message: string }>('/api/system-ops/recount-orders'); message.success(r.message); refresh(); }}>重算采销订单已收/已发数量 (ReCountDD)</Button>
                  <Button icon={<CheckCircleOutlined />} onClick={async () => { const r = await api.post<{ message: string }>('/api/system-ops/tidy-data'); message.success(r.message); }}>整理数据与刷新缓存 (TidyData)</Button>
                  <Button icon={<CloudUploadOutlined />} onClick={async () => { const r = await api.post<{ message: string }>('/api/system-ops/archive-history'); message.success(r.message); }}>生成历史归档快照 (CopyHisData)</Button>
                </Space>
              </>
            ),
          },
          {
            key: 'fda',
            label: `省药监数据上报中心 (${fdaReports.length})`,
            children: (
              <>
                <Button type="primary" icon={<CloudUploadOutlined />} style={{ marginBottom: 12 }} onClick={async () => {
                  const r = await api.post<{ message: string }>('/api/system-ops/fda-reports/generate', { report_type: 'PURCHASE_SALES_TRACE' });
                  message.success(r.message); refresh();
                }}>从采/销真实数据一键生成上报包</Button>
                <Table rowKey="id" size="small" dataSource={fdaReports} columns={[
                  { title: '上报包号', dataIndex: 'report_no' }, { title: '类型', dataIndex: 'report_type' },
                  { title: '周期', render: (_: any, r: any) => `${r.period_start} ~ ${r.period_end}` },
                  { title: '记录数', dataIndex: 'record_count' },
                  { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'SUBMITTED' ? 'green' : 'blue'}>{v}</Tag> },
                  { title: '经办人', dataIndex: 'operator_name' },
                  {
                    title: '操作',
                    render: (_: any, r: any) => (
                      <Space size={4}>
                        <Button size="small" type="link" onClick={() => setXmlPreview(r.xml_payload)}>预览 XML</Button>
                        {r.status === 'GENERATED' && <Button size="small" type="link" onClick={async () => { await api.post(`/api/system-ops/fda-reports/${r.id}/submit`); message.success('已标记上报'); refresh(); }}>标记已上报</Button>}
                        <DocFlowButton docType="FDA_REPORT" docId={r.id} docNo={r.report_no} title="省药监上报包" />
                      </Space>
                    ),
                  },
                ]} />
              </>
            ),
          },
          {
            key: 'bill-types',
            label: `单据类型规则 SetBillType (${billTypes.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => { btForm.resetFields(); setBtModal(true); }}>新增/修改规则</Button>
                <Table rowKey="id" size="small" dataSource={billTypes} columns={[
                  { title: '模块', dataIndex: 'module_group', render: (v) => <Tag color="blue">{v}</Tag> },
                  { title: '单据代码', dataIndex: 'bill_code' }, { title: '名称', dataIndex: 'bill_name' },
                  { title: '前缀', dataIndex: 'prefix' }, { title: '日期格式', dataIndex: 'date_format' },
                  { title: '流水位数', dataIndex: 'seq_digits' },
                  { title: '需审批', dataIndex: 'need_approval', render: (v) => v ? <Tag color="orange">是</Tag> : '免审' },
                ]} />
              </>
            ),
          },
          {
            key: 'company',
            label: '企业档案 / 编码结构 / 偏好',
            children: (
              <Row gutter={16}>
                <Col xs={24} lg={12}>
                  <Card size="small" title="企业档案 (SetUserCompInfo)">
                    <Form form={compForm} layout="vertical" key={company?.company_name || 'c'} initialValues={company} onFinish={async (v) => {
                      await api.put('/api/system-ops/company-profile', v); message.success('已保存'); refresh();
                    }}>
                      <Form.Item name="company_name" label="企业全称" rules={[{ required: true }]}><Input /></Form.Item>
                      <Row gutter={12}><Col span={12}><Form.Item name="credit_code" label="统一社会信用代码"><Input /></Form.Item></Col><Col span={12}><Form.Item name="legal_person" label="法定代表人"><Input /></Form.Item></Col></Row>
                      <Row gutter={12}><Col span={12}><Form.Item name="quality_leader" label="质量负责人"><Input /></Form.Item></Col><Col span={12}><Form.Item name="phone" label="联系电话"><Input /></Form.Item></Col></Row>
                      <Form.Item name="business_scope" label="经营范围"><Input.TextArea rows={2} /></Form.Item>
                      <Button type="primary" htmlType="submit">保存企业档案</Button>
                    </Form>
                  </Card>
                </Col>
                <Col xs={24} lg={12}>
                  <Card size="small" title="操作员个性化偏好 (SetOpePara / SetMCC)" style={{ marginBottom: 16 }}>
                    <Form form={prefForm} layout="inline" key={prefs?.theme_color || 'p'} initialValues={prefs} onFinish={async (v) => {
                      await api.put('/api/system-ops/preferences', v); message.success('已保存'); refresh();
                    }}>
                      <Form.Item name="theme_color" label="主题色"><Input style={{ width: 110 }} /></Form.Item>
                      <Form.Item name="table_density" label="表格密度"><Input style={{ width: 90 }} /></Form.Item>
                      <Form.Item name="sidebar_open" label="侧栏展开" valuePropName="checked"><Switch /></Form.Item>
                      <Button type="primary" htmlType="submit">保存偏好</Button>
                    </Form>
                  </Card>
                  <Card size="small" title="编码结构规则 (ModStrus)">
                    <Table rowKey="id" size="small" pagination={false} dataSource={codeStrus} columns={[
                      { title: '对象', dataIndex: 'entity_name' }, { title: '掩码', dataIndex: 'mask_pattern' },
                      { title: '示例', dataIndex: 'example_code' },
                    ]} />
                  </Card>
                  <Divider />
                  <Table rowKey="id" size="small" pagination={false} dataSource={auxInfos} columns={[
                    { title: '分组', dataIndex: 'info_group' }, { title: '名称', dataIndex: 'info_name' }, { title: '值', dataIndex: 'info_value' },
                  ]} />
                </Col>
              </Row>
            ),
          },
        ]}
      />

      <Modal title="单据类型与编号规则" open={btModal} onCancel={() => setBtModal(false)} destroyOnHidden onOk={async () => { const v = await btForm.validateFields(); await api.post('/api/system-ops/bill-types', v); message.success('已保存'); setBtModal(false); refresh(); }}>
        <Form form={btForm} layout="vertical" initialValues={{ date_format: 'YYYYMMDD', seq_digits: 4, need_approval: true, module_group: '综合' }}>
          <Form.Item name="bill_code" label="单据代码" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="bill_name" label="单据名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="prefix" label="编号前缀" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="module_group" label="模块分组"><Input /></Form.Item>
          <Form.Item name="need_approval" label="需要审批" valuePropName="checked"><Switch /></Form.Item>
        </Form>
      </Modal>
      <Modal title="省药监 XML 上报报文预览" width={680} open={!!xmlPreview} onCancel={() => setXmlPreview(null)} footer={<Button onClick={() => setXmlPreview(null)}>关闭</Button>}>
        <pre style={{ background: '#0f172a', color: '#e2e8f0', padding: 16, borderRadius: 8, overflowX: 'auto' }}>{xmlPreview}</pre>
      </Modal>
    </Card>
  );
}
