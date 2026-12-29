import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import {
  Button,
  Card,
  Col,
  DatePicker,
  Form,
  Input,
  InputNumber,
  Modal,
  Popconfirm,
  Row,
  Select,
  Space,
  Statistic,
  Table,
  Tabs,
  Tag,
} from 'antd';
import { DeleteOutlined, DollarOutlined, DownloadOutlined, PlusOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { KpiStrip, PageHeader } from '../../components/ui';
import { useAuthStore } from '../../stores/authStore';

export function FinancePage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [payOpen, setPayOpen] = useState(false);
  const [payDir, setPayDir] = useState<'PAYABLE' | 'RECEIVABLE'>('PAYABLE');
  const [payForm] = Form.useForm();
  const [invOpen, setInvOpen] = useState(false);
  const [invDir, setInvDir] = useState<'PURCHASE' | 'SALES'>('PURCHASE');
  const [invForm] = Form.useForm();
  const [partnerFilter, setPartnerFilter] = useState('');

  const { data: ledger } = useQuery({ queryKey: ['fin-ledger', accountSet], queryFn: () => api.get<any>('/api/finance/ledger') });
  const { data: payments = [] } = useQuery({ queryKey: ['fin-payments', accountSet], queryFn: () => api.get<any[]>('/api/finance/payments') });
  const { data: invoices = [] } = useQuery({ queryKey: ['fin-invoices', accountSet], queryFn: () => api.get<any[]>('/api/finance/invoices') });
  const { data: suppliers = [] } = useQuery({ queryKey: ['suppliers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/suppliers', { silentError: true }) });
  const { data: customers = [] } = useQuery({ queryKey: ['customers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/customers', { silentError: true }) });

  const refresh = () => {
    ['fin-ledger', 'fin-payments', 'fin-invoices'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));
  };

  const downloadCsv = async () => {
    const token = useAuthStore.getState().token;
    const res = await fetch('/api/finance/ledger?format=csv', {
      headers: { Authorization: `Bearer ${token}`, 'X-Account-Set': accountSet },
    });
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url; a.download = 'finance_ar_ap_ledger.csv'; a.click();
    URL.revokeObjectURL(url);
  };

  const filterRows = (rows: any[]) =>
    partnerFilter.trim() ? rows.filter((r) => String(r.partner_name || '').includes(partnerFilter.trim())) : rows;

  const partnersForPay = payDir === 'PAYABLE' ? suppliers : customers;
  const partnersForInv = invDir === 'PURCHASE' ? suppliers : customers;

  const kindTag = (k: string) => {
    if (k === 'PREPAY') return <Tag color="purple">预收/预付</Tag>;
    if (k === 'OPENING') return <Tag color="gold">期初余额</Tag>;
    return <Tag color="green">正常核销</Tag>;
  };

  return (
    <Space direction="vertical" size={14} style={{ width: '100%' }}>
      <PageHeader
        icon={<DollarOutlined />}
        title="往来账款与发票管理中心"
        subtitle="统筹管理应收应付账龄、收付款核销、预收预付、期初余额及进销项发票登记"
        tags={[{ label: 'QMJY-05 / 08', color: 'cyan' }]}
        extra={
          <>
            <Input.Search allowClear placeholder="按往来单位筛选..." style={{ width: 180 }} value={partnerFilter} onChange={(e) => setPartnerFilter(e.target.value)} />
            <Button type="primary" icon={<PlusOutlined />} onClick={() => { setPayDir('PAYABLE'); payForm.resetFields(); setPayOpen(true); }}>付款/预付/期初应付</Button>
            <Button type="primary" style={{ background: '#0f766e', borderColor: '#0f766e' }} icon={<PlusOutlined />} onClick={() => { setPayDir('RECEIVABLE'); payForm.resetFields(); setPayOpen(true); }}>收款/预收/期初应收</Button>
            <Button icon={<PlusOutlined />} onClick={() => { setInvDir('PURCHASE'); invForm.resetFields(); setInvOpen(true); }}>登记收票/开票</Button>
            <Button icon={<DownloadOutlined />} onClick={downloadCsv}>导出账龄 CSV</Button>
          </>
        }
        style={{ marginBottom: 0 }}
      />

      <KpiStrip
        items={[
          { key: 'ap-bal', label: '应付账款余额（含期初）', value: `¥${Number(ledger?.payable?.balance || 0).toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`, tone: 'danger' },
          { key: 'ap-paid', label: '累计已付（含预付）', value: `¥${Number(ledger?.payable?.paid || 0).toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`, tone: 'neutral' },
          { key: 'ar-bal', label: '应收账款余额（含期初）', value: `¥${Number(ledger?.receivable?.balance || 0).toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`, tone: 'primary' },
          { key: 'ar-recv', label: '累计已收（含预收）', value: `¥${Number(ledger?.receivable?.received || 0).toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`, tone: 'success' },
        ]}
      />

      <Card style={{ borderRadius: 12, borderColor: '#e5e9f0' }}>
        <Tabs
          items={[
            {
              key: 'ap',
              label: `应付账龄（${filterRows(ledger?.payable?.items || []).length}）`,
              children: <Table rowKey="partner_id" size="small" dataSource={filterRows(ledger?.payable?.items || [])} columns={[
                { title: '供应商', dataIndex: 'partner_name' },
                { title: '期初应付', dataIndex: 'opening_amount' },
                { title: '采购发生额', dataIndex: 'doc_amount' },
                { title: '合计应付', dataIndex: 'total_amount' },
                { title: '已付(含预付)', dataIndex: 'settled_amount' },
                { title: '待付余额', dataIndex: 'balance', render: (v) => <Tag color="red">¥{v}</Tag> },
                { title: '账龄区间', dataIndex: 'aging_bucket' },
              ]} />,
            },
            {
              key: 'ar',
              label: `应收账龄（${filterRows(ledger?.receivable?.items || []).length}）`,
              children: <Table rowKey="partner_id" size="small" dataSource={filterRows(ledger?.receivable?.items || [])} columns={[
                { title: '客户', dataIndex: 'partner_name' },
                { title: '期初应收', dataIndex: 'opening_amount' },
                { title: '销售发生额', dataIndex: 'doc_amount' },
                { title: '合计应收', dataIndex: 'total_amount' },
                { title: '已收(含预收)', dataIndex: 'settled_amount' },
                { title: '待收余额', dataIndex: 'balance', render: (v) => <Tag color="blue">¥{v}</Tag> },
                { title: '账龄区间', dataIndex: 'aging_bucket' },
              ]} />,
            },
            {
              key: 'pay',
              label: `收付款/预收付/期初明细（${filterRows(payments).length}）`,
              children: <Table rowKey="id" size="small" dataSource={filterRows(payments)} columns={[
                { title: '单号', dataIndex: 'pay_no' },
                { title: '方向', dataIndex: 'direction', render: (v) => <Tag color={v === 'PAYABLE' ? 'red' : 'green'}>{v === 'PAYABLE' ? '付款' : '收款'}</Tag> },
                { title: '性质', dataIndex: 'pay_kind', render: kindTag },
                { title: '往来单位', dataIndex: 'partner_name' },
                { title: '关联单号', dataIndex: 'ref_doc_no' },
                { title: '金额', dataIndex: 'amount', render: (v) => `¥${v}` },
                { title: '方式', dataIndex: 'pay_method' },
                { title: '日期', dataIndex: 'pay_date' },
                { title: '经办人', dataIndex: 'operator_name' },
                {
                  title: '操作',
                  render: (_, r) => (
                    <Space size={4}>
                      <Popconfirm title="确认冲正删除该收付款单？" onConfirm={async () => { await api.del(`/api/finance/payments/${r.id}`); message.success('已冲正'); refresh(); }}>
                        <Button size="small" type="link" danger icon={<DeleteOutlined />}>冲正</Button>
                      </Popconfirm>
                      <DocFlowButton docType={r.direction === 'PAYABLE' ? 'FIN_PAYMENT' : 'FIN_RECEIPT'} docId={r.id} docNo={r.pay_no} title={r.direction === 'PAYABLE' ? '付款单' : '收款单'} />
                    </Space>
                  ),
                },
              ]} />,
            },
            {
              key: 'inv',
              label: `进销项发票登记（${filterRows(invoices).length}）`,
              children: <Table rowKey="id" size="small" dataSource={filterRows(invoices)} columns={[
                { title: '发票号码', dataIndex: 'invoice_no' },
                { title: '发票代码', dataIndex: 'invoice_code' },
                { title: '类型', dataIndex: 'direction', render: (v) => <Tag color={v === 'PURCHASE' ? 'orange' : 'cyan'}>{v === 'PURCHASE' ? '采购收票' : '销售开票'}</Tag> },
                { title: '往来单位', dataIndex: 'partner_name' },
                { title: '价税合计', dataIndex: 'amount_taxed', render: (v) => `¥${v}` },
                { title: '税率%', dataIndex: 'tax_rate' },
                { title: '开票日期', dataIndex: 'invoice_date' },
                {
                  title: '操作',
                  render: (_, r) => (
                    <Space size={4}>
                      <Popconfirm title="确认作废删除该发票登记？" onConfirm={async () => { await api.del(`/api/finance/invoices/${r.id}`); message.success('已作废'); refresh(); }}>
                        <Button size="small" type="link" danger icon={<DeleteOutlined />}>作废</Button>
                      </Popconfirm>
                      <DocFlowButton docType="FIN_INVOICE" docId={r.id} docNo={r.invoice_no} title={r.direction === 'PURCHASE' ? '采购发票' : '销售发票'} />
                    </Space>
                  ),
                },
              ]} />,
            },
          ]}
        />
      </Card>

      <Modal
        title={payDir === 'PAYABLE' ? '登记付款 / 预付款 / 期初应付' : '登记收款 / 预收款 / 期初应收'}
        open={payOpen}
        onCancel={() => setPayOpen(false)}
        destroyOnHidden
        onOk={async () => {
          const v = await payForm.validateFields();
          const p = partnersForPay.find((x: any) => x.id === v.partner_id);
          const res = await api.post<{ message: string }>('/api/finance/payments', {
            direction: payDir,
            pay_kind: v.pay_kind,
            partner_id: v.partner_id,
            partner_name: p?.name || '',
            ref_doc_no: v.ref_doc_no,
            amount: v.amount,
            pay_method: v.pay_method,
            pay_date: v.pay_date ? v.pay_date.format('YYYY-MM-DD') : undefined,
            remark: v.remark,
          });
          message.success(res.message); setPayOpen(false); refresh();
        }}
      >
        <Form form={payForm} layout="vertical" initialValues={{ pay_kind: 'SETTLE', pay_method: 'BANK' }}>
          <Form.Item name="pay_kind" label="款项性质">
            <Select options={[
              { value: 'SETTLE', label: payDir === 'PAYABLE' ? '正常货款结算付款' : '正常货款结算收款' },
              { value: 'PREPAY', label: payDir === 'PAYABLE' ? '采购预付款' : '销售预收款' },
              { value: 'OPENING', label: payDir === 'PAYABLE' ? '期初应付余额' : '期初应收余额' },
            ]} />
          </Form.Item>
          <Form.Item name="partner_id" label={payDir === 'PAYABLE' ? '供应商' : '客户'} rules={[{ required: true }]}>
            <Select showSearch optionFilterProp="label" options={partnersForPay.map((x: any) => ({ value: x.id, label: `${x.code} ${x.name}` }))} />
          </Form.Item>
          <Form.Item name="amount" label="金额（元）" rules={[{ required: true }]}><InputNumber min={0.01} precision={2} style={{ width: '100%' }} /></Form.Item>
          <Space style={{ width: '100%' }}>
            <Form.Item name="pay_method" label="方式"><Select style={{ width: 120 }} options={[{ value: 'BANK', label: '银行转账' }, { value: 'CASH', label: '现金' }, { value: 'ACCEPT', label: '承兑汇票' }]} /></Form.Item>
            <Form.Item name="pay_date" label="日期"><DatePicker /></Form.Item>
          </Space>
          <Form.Item name="ref_doc_no" label="关联业务单号"><Input placeholder="例如 PO-DEMO-0001 / CK-DEMO-0001" /></Form.Item>
          <Form.Item name="remark" label="备注"><Input /></Form.Item>
        </Form>
      </Modal>

      <Modal
        title="登记进项收票 / 销项开票"
        open={invOpen}
        onCancel={() => setInvOpen(false)}
        destroyOnHidden
        onOk={async () => {
          const v = await invForm.validateFields();
          const p = partnersForInv.find((x: any) => x.id === v.partner_id);
          const res = await api.post<{ message: string }>('/api/finance/invoices', {
            ...v,
            direction: invDir,
            partner_name: p?.name || '',
            invoice_date: v.invoice_date ? v.invoice_date.format('YYYY-MM-DD') : undefined,
          });
          message.success(res.message); setInvOpen(false); refresh();
        }}
      >
        <Form form={invForm} layout="vertical" initialValues={{ tax_rate: 13 }}>
          <Form.Item label="发票类型">
            <Select value={invDir} onChange={(val) => { setInvDir(val); invForm.setFieldValue('partner_id', undefined); }} options={[{ value: 'PURCHASE', label: '采购进项收票' }, { value: 'SALES', label: '销售销项开票' }]} />
          </Form.Item>
          <Form.Item name="partner_id" label="往来单位" rules={[{ required: true }]}>
            <Select showSearch optionFilterProp="label" options={partnersForInv.map((x: any) => ({ value: x.id, label: `${x.code} ${x.name}` }))} />
          </Form.Item>
          <Space style={{ width: '100%' }}>
            <Form.Item name="invoice_no" label="发票号码" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="invoice_code" label="发票代码"><Input /></Form.Item>
          </Space>
          <Space style={{ width: '100%' }}>
            <Form.Item name="amount_taxed" label="价税合计（元）" rules={[{ required: true }]}><InputNumber min={0.01} precision={2} style={{ width: 180 }} /></Form.Item>
            <Form.Item name="tax_rate" label="税率(%)"><InputNumber min={0} max={20} style={{ width: 90 }} /></Form.Item>
          </Space>
          <Form.Item name="invoice_date" label="开票日期"><DatePicker style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="remark" label="备注"><Input /></Form.Item>
        </Form>
      </Modal>
    </Space>
  );
}
