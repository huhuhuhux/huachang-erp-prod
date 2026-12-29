import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { Button, Card, Col, Form, Input, InputNumber, Modal, Row, Select, Space, Table, Tabs, Tag } from 'antd';
import { PlusOutlined, ThunderboltOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function CashierAssetsPayrollPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [cnOpen, setCnOpen] = useState(false); const [cnForm] = Form.useForm();
  const [faOpen, setFaOpen] = useState(false); const [faForm] = Form.useForm();
  const [gzOpen, setGzOpen] = useState(false); const [gzForm] = Form.useForm();

  const { data: cashier = [] } = useQuery({ queryKey: ['acc-cashier', accountSet], queryFn: () => api.get<any[]>('/api/accounting/cashier') });
  const { data: assets = [] } = useQuery({ queryKey: ['acc-assets', accountSet], queryFn: () => api.get<any[]>('/api/accounting/assets') });
  const { data: payrolls = [] } = useQuery({ queryKey: ['acc-payroll', accountSet], queryFn: () => api.get<any[]>('/api/accounting/payroll') });

  const refresh = () => ['acc-cashier', 'acc-assets', 'acc-payroll', 'acc-vouchers'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));

  return (
    <Card title="出纳日记账 (CWCN) / 固定资产折旧 (GDZC) / 工资管理 (GZ)">
      <Tabs
        items={[
          {
            key: 'cashier',
            label: `出纳日记账 (${cashier.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setCnOpen(true)}>登记收支</Button>
                <Table rowKey="id" size="small" dataSource={cashier} columns={[
                  { title: '单号', dataIndex: 'entry_no' }, { title: '日期', dataIndex: 'entry_date' },
                  { title: '科目', dataIndex: 'account_code' }, { title: '摘要', dataIndex: 'summary' },
                  { title: '收入', dataIndex: 'income_amount', render: (v) => `￥${v}` },
                  { title: '支出', dataIndex: 'expense_amount', render: (v) => `￥${v}` },
                  { title: '结余', dataIndex: 'balance_after', render: (v) => <b>￥{v}</b> },
                  {
                    title: '操作',
                    render: (_, r) => (
                      <Space size={2}>
                        {r.linked_voucher_id ? <Tag color="green">已转凭证</Tag> : (
                          <Button size="small" icon={<ThunderboltOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/accounting/cashier/${r.id}/to-voucher`); message.success(res.message); refresh(); }}>一键转凭证</Button>
                        )}
                        <DocFlowButton docType="CASHIER_ENTRY" docId={r.id} docNo={r.entry_no} title="出纳日记账" />
                      </Space>
                    ),
                  },
                ]} />
              </>
            ),
          },
          {
            key: 'assets',
            label: `固定资产 (${assets.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setFaOpen(true)}>新增资产卡片</Button>
                <Table rowKey="id" size="small" dataSource={assets} columns={[
                  { title: '编码', dataIndex: 'asset_code' }, { title: '资产名称', dataIndex: 'name' },
                  { title: '规格型号', dataIndex: 'spec_model', render: (v) => v || '-' },
                  { title: '使用部门/保管人', render: (_, r) => `${r.use_dept || '-'} / ${r.custodian_name || '-'}` },
                  { title: '增加方式/状态', render: (_, r) => `${r.add_method || '外购'} / ${r.usage_status || '在用'}` },
                  { title: '原值', dataIndex: 'original_value', render: (v) => `￥${v}` },
                  { title: '月折旧额', dataIndex: 'monthly_dep', render: (v) => `￥${v ?? 0}` },
                  { title: '累计折旧', dataIndex: 'accumulated_depreciation', render: (v) => `￥${v}` },
                  { title: '净值', dataIndex: 'net_value', render: (v) => <b>￥{v}</b> },
                  { title: '月数', dataIndex: 'useful_months' },
                  {
                    title: '操作',
                    render: (_, r) => (
                      <Button size="small" type="primary" onClick={async () => { const res = await api.post<{ message: string }>(`/api/accounting/assets/${r.id}/depreciate`, {}); message.success(res.message); refresh(); }}>计提折旧并转凭证</Button>
                    ),
                  },
                ]} />
              </>
            ),
          },
          {
            key: 'payroll',
            label: `工资表 (${payrolls.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setGzOpen(true)}>按在职员工生成月度工资表</Button>
                <Table
                  rowKey="id" size="small" dataSource={payrolls}
                  expandable={{
                    expandedRowRender: (r) => (
                      <Table rowKey="id" size="small" pagination={false} dataSource={r.items || []} columns={[
                        { title: '员工', dataIndex: 'employee_name' }, { title: '部门', dataIndex: 'dept_name' },
                        { title: '基本', dataIndex: 'base_salary' }, { title: '岗位津贴', dataIndex: 'position_allowance' },
                        { title: '加班费', dataIndex: 'overtime_pay' }, { title: '绩效', dataIndex: 'performance_pay' },
                        { title: '计件', dataIndex: 'piece_rate_pay' }, { title: '扣社保', dataIndex: 'social_deduction' },
                        { title: '请假扣款', dataIndex: 'leave_deduction' }, { title: '个税', dataIndex: 'tax_deduction' },
                        { title: '银行卡号', dataIndex: 'bank_card_no', render: (v) => v || '-' },
                        { title: '实发', dataIndex: 'net_pay', render: (v) => <b>￥{v}</b> },
                      ]} />
                    ),
                  }}
                  columns={[
                    { title: '单号', dataIndex: 'sheet_no' }, { title: '期间', dataIndex: 'period_code' },
                    { title: '标题', dataIndex: 'title' }, { title: '应发合计', dataIndex: 'total_gross', render: (v) => `￥${v}` },
                    { title: '实发合计', dataIndex: 'total_net', render: (v) => <b>￥{v}</b> },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'VOUCHERED' ? 'green' : 'default'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={2}>
                          {r.status === 'DRAFT' ? (
                            <Button size="small" icon={<ThunderboltOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/accounting/payroll/${r.id}/to-voucher`); message.success(res.message); refresh(); }}>一键转工资凭证</Button>
                          ) : <Tag color="green">已入凭证</Tag>}
                          <DocFlowButton docType="PAYROLL_SHEET" docId={r.id} docNo={r.sheet_no} title="工资表" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
        ]}
      />

      <Modal title="登记出纳日记账" open={cnOpen} onCancel={() => setCnOpen(false)} onOk={async () => { const v = await cnForm.validateFields(); const res = await api.post<{ message: string }>('/api/accounting/cashier', v); message.success(res.message); setCnOpen(false); refresh(); }} destroyOnHidden>
        <Form form={cnForm} layout="vertical" initialValues={{ account_code: '1002', income_amount: 0, expense_amount: 0 }}>
          <Form.Item name="account_code" label="资金科目"><Select options={[{ value: '1001', label: '1001 库存现金' }, { value: '1002', label: '1002 银行存款' }]} /></Form.Item>
          <Form.Item name="summary" label="摘要" rules={[{ required: true }]}><Input /></Form.Item>
          <Row gutter={12}><Col span={12}><Form.Item name="income_amount" label="收入"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col><Col span={12}><Form.Item name="expense_amount" label="支出"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col></Row>
        </Form>
      </Modal>
      <Modal title="新增固定资产卡片" width={740} open={faOpen} onCancel={() => setFaOpen(false)} onOk={async () => { const v = await faForm.validateFields(); await api.post('/api/accounting/assets', v); message.success('已登记'); setFaOpen(false); refresh(); }} destroyOnHidden>
        <Form form={faForm} layout="vertical" initialValues={{ original_value: 30000, residual_rate: 0.05, useful_months: 60, add_method: '外购', usage_status: '在用' }}>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="asset_code" label="资产编码" rules={[{ required: true }]}><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="name" label="资产名称" rules={[{ required: true }]}><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="spec_model" label="规格型号"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="use_dept" label="使用部门"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="custodian_name" label="保管人"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="supplier_name" label="供应商"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="add_method" label="增加方式"><Select options={[{ value: '外购', label: '外购' }, { value: '自建', label: '自建' }, { value: '融资租赁', label: '融资租赁' }, { value: '捐赠', label: '捐赠' }]} /></Form.Item></Col>
            <Col span={8}><Form.Item name="usage_status" label="使用状态"><Select options={[{ value: '在用', label: '在用' }, { value: '闲置', label: '闲置' }, { value: '维修中', label: '维修中' }, { value: '已报废', label: '已报废' }]} /></Form.Item></Col>
            <Col span={8}><Form.Item name="start_dep_date" label="开始折旧日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={8}><Form.Item name="original_value" label="原值"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="residual_rate" label="残值率"><InputNumber min={0} max={0.5} step={0.01} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="useful_months" label="使用月数"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>
      <Modal title="生成月度工资表" width={640} open={gzOpen} onCancel={() => setGzOpen(false)} onOk={async () => { const v = await gzForm.validateFields(); const res = await api.post<{ message: string }>('/api/accounting/payroll', v); message.success(res.message); setGzOpen(false); refresh(); }} destroyOnHidden>
        <Form form={gzForm} layout="vertical" initialValues={{ period_code: '2026-12', default_base: 8000, default_piece: 500, default_allowance: 300, default_overtime: 0, default_leave_deduction: 0, default_tax_deduction: 0 }}>
          <Form.Item name="period_code" label="工资期间"><Input /></Form.Item>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="default_base" label="默认基本工资"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="default_allowance" label="默认岗位津贴"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="default_overtime" label="默认加班费"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="default_piece" label="默认计件工资"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="default_leave_deduction" label="默认请假扣款"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="default_tax_deduction" label="默认个税代扣"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>
    </Card>
  );
}
