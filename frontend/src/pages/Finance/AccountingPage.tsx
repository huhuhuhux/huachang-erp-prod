import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { FlowStepper, KpiStrip, PageHeader } from '../../components/ui';
import {
  Alert,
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
  Table,
  Tabs,
  Tag,
} from 'antd';
import { CheckOutlined, DownloadOutlined, MinusCircleOutlined, PlusOutlined, RollbackOutlined, ThunderboltOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function AccountingPage() {
  const qc = useQueryClient();
  const { accountSet, token } = useAuthStore();

  const [vOpen, setVOpen] = useState(false);
  const [vForm] = Form.useForm();
  const [openTarget, setOpenTarget] = useState<any | null>(null);
  const [openVal, setOpenVal] = useState<number>(0);
  const [acctOpen, setAcctOpen] = useState(false);
  const [acctForm] = Form.useForm();
  const [detailCode, setDetailCode] = useState<string>('');
  const [activeTab, setActiveTab] = useState('vouchers');

  const watchedLines = Form.useWatch('lines', vForm) || [];
  const totalDebit = watchedLines.reduce((s: number, l: any) => s + Number(l?.debit_amount || 0), 0);
  const totalCredit = watchedLines.reduce((s: number, l: any) => s + Number(l?.credit_amount || 0), 0);
  const balanced = totalDebit > 0 && Math.abs(totalDebit - totalCredit) < 0.005;

  const { data: accounts = [] } = useQuery({ queryKey: ['acc-accounts', accountSet], queryFn: () => api.get<any[]>('/api/accounting/accounts') });
  const { data: openingTrial } = useQuery({ queryKey: ['acc-op-trial', accountSet], queryFn: () => api.get<any>('/api/accounting/opening-trial') });
  const { data: vouchers = [] } = useQuery({ queryKey: ['acc-vouchers', accountSet], queryFn: () => api.get<any[]>('/api/accounting/vouchers') });
  const { data: trial } = useQuery({ queryKey: ['acc-trial', accountSet], queryFn: () => api.get<any>('/api/accounting/trial-balance') });
  const { data: gl = [] } = useQuery({ queryKey: ['acc-gl', accountSet], queryFn: () => api.get<any[]>('/api/accounting/general-ledger') });
  const { data: dl = [] } = useQuery({ queryKey: ['acc-dl', accountSet, detailCode], queryFn: () => api.get<any[]>(`/api/accounting/detail-ledger${detailCode ? `?account_code=${detailCode}` : ''}`) });
  const { data: bs } = useQuery({ queryKey: ['acc-bs', accountSet], queryFn: () => api.get<any>('/api/accounting/statements/balance-sheet') });
  const { data: inc } = useQuery({ queryKey: ['acc-inc', accountSet], queryFn: () => api.get<any>('/api/accounting/statements/income') });
  const { data: cf } = useQuery({ queryKey: ['acc-cf', accountSet], queryFn: () => api.get<any>('/api/accounting/statements/cash-flow') });

  const refresh = () => ['acc-accounts', 'acc-op-trial', 'acc-vouchers', 'acc-trial', 'acc-gl', 'acc-dl', 'acc-bs', 'acc-inc', 'acc-cf'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));

  const exportCsv = async (url: string, name: string) => {
    const res = await fetch(url, { headers: { Authorization: `Bearer ${token}`, 'X-Account-Set': accountSet } });
    const blob = await res.blob();
    const u = URL.createObjectURL(blob);
    const a = document.createElement('a'); a.href = u; a.download = name; a.click(); URL.revokeObjectURL(u);
  };

  const postedVoucherCount = vouchers.filter((v: any) => v.status === 'POSTED').length;

  return (
    <>
      <PageHeader
        icon={<ThunderboltOutlined />}
        title="财务总账与月结闭环中心"
        subtitle="科目树期初试算 → 复式记账凭证录入/审核/过账 → 期末损益结转 → 总账/明细账 → 三大法定财务报表"
        tags={[{ label: 'CWPZ · 借贷平衡校验', color: 'cyan' }, { label: '三大财务报表', color: 'blue' }]}
        extra={
          <>
            <Button icon={<ThunderboltOutlined />} onClick={async () => { const res = await api.post<{ message: string }>('/api/accounting/close-profit-loss', { period_code: '2026-12' }); message.success(res.message); refresh(); }}>
              一键结转损益
            </Button>
            <Button type="primary" icon={<PlusOutlined />} onClick={() => { vForm.resetFields(); vForm.setFieldsValue({ voucher_type: '记', lines: [{ summary: '', account_code: '1002', debit_amount: 0, credit_amount: 0 }, { summary: '', account_code: '6001', debit_amount: 0, credit_amount: 0 }] }); setVOpen(true); }}>
              录入记账凭证
            </Button>
          </>
        }
      />

      <KpiStrip
        style={{ marginBottom: 14 }}
        items={[
          { key: 'accounts', label: '会计科目总数', value: accounts.length, suffix: '个', hint: '金博 INFO_KEMU 同步', tone: 'primary', onClick: () => setActiveTab('accounts') },
          { key: 'vouchers', label: '记账凭证', value: vouchers.length, suffix: '张', hint: `已过账 ${postedVoucherCount} 张`, tone: 'info', onClick: () => setActiveTab('vouchers') },
          { key: 'net', label: '本期净利润', value: `¥${Number(inc?.net_profit ?? 0).toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`, hint: `营业收入 ¥${Number(inc?.revenue_total ?? 0).toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`, tone: Number(inc?.net_profit ?? 0) >= 0 ? 'success' : 'danger', onClick: () => setActiveTab('statements') },
          { key: 'asset', label: '资产总额', value: `¥${Number(bs?.asset_total ?? 0).toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`, hint: `净现金流 ¥${Number(cf?.net_cash_flow ?? 0).toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`, tone: 'teal', onClick: () => setActiveTab('statements') },
        ]}
      />

      <Card style={{ borderRadius: 12, borderColor: '#e5e9f0' }}>
        <FlowStepper
          activeKey={activeTab}
          onSelect={setActiveTab}
          style={{ marginBottom: 12 }}
          steps={[
            { key: 'accounts', stepNo: '01', label: '会计科目与期初', subtitle: '科目树 / 期初试算', count: accounts.length },
            { key: 'vouchers', stepNo: '02', label: '记账凭证与结转', subtitle: 'CWPZ 制单/审核/过账', count: vouchers.length, countTone: 'primary' },
            { key: 'books', stepNo: '03', label: '试算平衡 / 账簿', subtitle: '总账 / 明细账查询', count: gl.length },
            { key: 'statements', stepNo: '04', label: '三大法定报表', subtitle: '资产负债/利润/现金流', count: 3, countTone: 'success' },
          ]}
        />
        <Tabs
          activeKey={activeTab}
          onChange={setActiveTab}
          items={[
          {
            key: 'vouchers',
            label: `财务凭证 (${vouchers.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { vForm.resetFields(); vForm.setFieldsValue({ voucher_type: '记', lines: [{ summary: '', account_code: '1002', debit_amount: 0, credit_amount: 0 }, { summary: '', account_code: '6001', debit_amount: 0, credit_amount: 0 }] }); setVOpen(true); }}>录入记账凭证</Button>
                  <Button icon={<ThunderboltOutlined />} onClick={async () => { const res = await api.post<{ message: string }>('/api/accounting/close-profit-loss', { period_code: '2026-12' }); message.success(res.message); refresh(); }}>一键结转损益</Button>
                </Space>
                <Table
                  rowKey="id" size="small" dataSource={vouchers}
                  expandable={{
                    expandedRowRender: (r) => (
                      <Table rowKey="id" size="small" pagination={false} dataSource={r.lines || []} columns={[
                        { title: '行号', dataIndex: 'line_no', width: 60 },
                        { title: '摘要', dataIndex: 'summary' },
                        { title: '科目', render: (_: any, l: any) => `${l.account_code} ${l.account_name || ''}` },
                        { title: '币种/汇率', render: (_: any, l: any) => `${l.currency || 'CNY'} / ${l.exchange_rate ?? 1}` },
                        { title: '结算/项目', render: (_: any, l: any) => `${l.pay_method || '-'} / ${l.project_name || '-'}` },
                        { title: '数量/单价', render: (_: any, l: any) => `${l.aux_qty ?? 0} / ${l.aux_price ?? 0}` },
                        { title: '借方', dataIndex: 'debit_amount', render: (v) => `￥${v}` },
                        { title: '贷方', dataIndex: 'credit_amount', render: (v) => `￥${v}` },
                      ]} />
                    ),
                  }}
                  columns={[
                    { title: '凭证号', dataIndex: 'voucher_no' },
                    { title: '字', dataIndex: 'voucher_type', width: 50 },
                    { title: '日期', dataIndex: 'voucher_date' },
                    { title: '期间', dataIndex: 'period_code' },
                    { title: '借方合计', dataIndex: 'total_debit', render: (v) => `￥${v}` },
                    { title: '贷方合计', dataIndex: 'total_credit', render: (v) => `￥${v}` },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'POSTED' ? 'green' : v === 'REVIEWED' ? 'blue' : 'default'}>{v}</Tag> },
                    { title: '制单/审核/过账', render: (_, r) => `${r.maker_name || '-'} / ${r.reviewer_name || '-'} / ${r.poster_name || '-'}` },
                    {
                      title: '操作', width: 250,
                      render: (_, r) => (
                        <Space size={2}>
                          {r.status === 'DRAFT' && <Button size="small" icon={<CheckOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/accounting/vouchers/${r.id}/review`); message.success(res.message); refresh(); }}>审核</Button>}
                          {r.status === 'REVIEWED' && (
                            <>
                              <Button size="small" type="primary" onClick={async () => { const res = await api.post<{ message: string }>(`/api/accounting/vouchers/${r.id}/post`); message.success(res.message); refresh(); }}>过账登账</Button>
                              <Button size="small" icon={<RollbackOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/accounting/vouchers/${r.id}/unreview`); message.success(res.message); refresh(); }}>反审核</Button>
                            </>
                          )}
                          <DocFlowButton docType="FIN_VOUCHER" docId={r.id} docNo={r.voucher_no} title="记账凭证" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'accounts',
            label: `会计科目与期初 (${accounts.length})`,
            children: (
              <>
                <Alert
                  type={openingTrial?.is_balanced ? 'success' : 'error'} showIcon style={{ marginBottom: 12 }}
                  message={`期初试算平衡：借方合计 ￥${openingTrial?.debit_total ?? 0} | 贷方合计 ￥${openingTrial?.credit_total ?? 0} | ${openingTrial?.is_balanced ? '借贷绝对平衡' : `差额 ￥${openingTrial?.diff}`}`}
                />
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setAcctOpen(true)}>新增会计科目</Button>
                <Table rowKey="id" size="small" dataSource={accounts} columns={[
                  { title: '编码', dataIndex: 'code', width: 100 }, { title: '科目名称', dataIndex: 'name' },
                  { title: '类别', dataIndex: 'category', render: (v) => <Tag>{v}</Tag> },
                  { title: '方向', dataIndex: 'balance_direction', render: (v) => <Tag color={v === 'DEBIT' ? 'blue' : 'orange'}>{v === 'DEBIT' ? '借' : '贷'}</Tag> },
                  { title: '期初余额', dataIndex: 'opening_balance', render: (v) => `￥${v}` },
                  {
                    title: '操作',
                    render: (_, r) => <Button size="small" onClick={() => { setOpenTarget(r); setOpenVal(Number(r.opening_balance)); }}>修改期初</Button>,
                  },
                ]} />
              </>
            ),
          },
          {
            key: 'statements',
            label: '三大法定财务报表',
            children: (
              <Tabs
                type="card"
                items={[
                  {
                    key: 'bs',
                    label: '资产负债表',
                    children: (
                      <>
                        <Space style={{ marginBottom: 12 }}>
                          <Alert type={bs?.is_balanced ? 'success' : 'error'} showIcon message={`资产总计 ￥${bs?.asset_total ?? 0}  ${bs?.is_balanced ? '==' : '!='}  负债+权益合计 ￥${bs?.liability_plus_equity ?? 0}`} />
                          <Button icon={<DownloadOutlined />} onClick={() => exportCsv('/api/accounting/statements/balance-sheet?format=csv', 'balance_sheet.csv')}>导出 CSV</Button>
                        </Space>
                        <Row gutter={16}>
                          <Col span={8}><Card size="small" title={`资产 (￥${bs?.asset_total ?? 0})`}><Table rowKey="code" size="small" pagination={false} dataSource={bs?.assets || []} columns={[{ title: '科目', dataIndex: 'name' }, { title: '金额', dataIndex: 'amount' }]} /></Card></Col>
                          <Col span={8}><Card size="small" title={`负债 (￥${bs?.liability_total ?? 0})`}><Table rowKey="code" size="small" pagination={false} dataSource={bs?.liabilities || []} columns={[{ title: '科目', dataIndex: 'name' }, { title: '金额', dataIndex: 'amount' }]} /></Card></Col>
                          <Col span={8}><Card size="small" title={`所有者权益 (￥${bs?.equity_total ?? 0})`}><Table rowKey="code" size="small" pagination={false} dataSource={bs?.equities || []} columns={[{ title: '科目', dataIndex: 'name' }, { title: '金额', dataIndex: 'amount' }]} /></Card></Col>
                        </Row>
                      </>
                    ),
                  },
                  {
                    key: 'inc',
                    label: '利润表',
                    children: (
                      <>
                        <Row gutter={12} style={{ marginBottom: 12 }}>
                          <Col span={6}><Card size="small"><Statistic title="营业收入" value={inc?.revenue_total ?? 0} prefix="￥" /></Card></Col>
                          <Col span={6}><Card size="small"><Statistic title="营业成本" value={inc?.cogs_total ?? 0} prefix="￥" /></Card></Col>
                          <Col span={6}><Card size="small"><Statistic title="期间费用" value={inc?.expense_total ?? 0} prefix="￥" /></Card></Col>
                          <Col span={6}><Card size="small"><Statistic title="净利润" value={inc?.net_profit ?? 0} prefix="￥" valueStyle={{ color: Number(inc?.net_profit ?? 0) >= 0 ? '#3f8600' : '#cf1322' }} /></Card></Col>
                        </Row>
                        <Button icon={<DownloadOutlined />} style={{ marginBottom: 8 }} onClick={() => exportCsv('/api/accounting/statements/income?format=csv', 'income_statement.csv')}>导出 CSV</Button>
                        <Table rowKey="code" size="small" pagination={false} dataSource={inc?.items || []} columns={[{ title: '分组', dataIndex: 'group' }, { title: '编码', dataIndex: 'code' }, { title: '科目', dataIndex: 'name' }, { title: '金额', dataIndex: 'amount' }]} />
                      </>
                    ),
                  },
                  {
                    key: 'cf',
                    label: '现金流量表',
                    children: (
                      <>
                        <Row gutter={12} style={{ marginBottom: 12 }}>
                          <Col span={8}><Card size="small"><Statistic title="现金流入" value={cf?.cash_inflow ?? 0} prefix="￥" /></Card></Col>
                          <Col span={8}><Card size="small"><Statistic title="现金流出" value={cf?.cash_outflow ?? 0} prefix="￥" /></Card></Col>
                          <Col span={8}><Card size="small"><Statistic title="净现金流" value={cf?.net_cash_flow ?? 0} prefix="￥" /></Card></Col>
                        </Row>
                        <Button icon={<DownloadOutlined />} style={{ marginBottom: 8 }} onClick={() => exportCsv('/api/accounting/statements/cash-flow?format=csv', 'cash_flow.csv')}>导出 CSV</Button>
                        <Table rowKey={(_, i) => String(i)} size="small" dataSource={cf?.details || []} columns={[{ title: '科目', dataIndex: 'account_code' }, { title: '摘要', dataIndex: 'summary' }, { title: '流入', dataIndex: 'inflow' }, { title: '流出', dataIndex: 'outflow' }]} />
                      </>
                    ),
                  },
                ]}
              />
            ),
          },
          {
            key: 'books',
            label: '试算平衡 / 总账 / 明细账',
            children: (
              <Tabs
                type="card"
                items={[
                  {
                    key: 'tb',
                    label: '试算平衡表',
                    children: (
                      <>
                        <Space style={{ marginBottom: 10 }}>
                          <Alert type={trial?.is_balanced ? 'success' : 'error'} showIcon message={`本期借方 ￥${trial?.period_debit ?? 0} / 贷方 ￥${trial?.period_credit ?? 0} | 期末借方 ￥${trial?.ending_debit ?? 0} / 贷方 ￥${trial?.ending_credit ?? 0}`} />
                          <Button icon={<DownloadOutlined />} onClick={() => exportCsv('/api/accounting/trial-balance?format=csv', 'trial_balance.csv')}>导出 CSV</Button>
                        </Space>
                        <Table rowKey="code" size="small" dataSource={trial?.rows || []} columns={[
                          { title: '编码', dataIndex: 'code' }, { title: '科目', dataIndex: 'name' }, { title: '期初', dataIndex: 'opening' },
                          { title: '本期借', dataIndex: 'period_debit' }, { title: '本期贷', dataIndex: 'period_credit' }, { title: '期末', dataIndex: 'ending' },
                        ]} />
                      </>
                    ),
                  },
                  {
                    key: 'gl',
                    label: '总分类账',
                    children: (
                      <>
                        <Button icon={<DownloadOutlined />} style={{ marginBottom: 8 }} onClick={() => exportCsv('/api/accounting/general-ledger?format=csv', 'general_ledger.csv')}>导出 CSV</Button>
                        <Table rowKey="code" size="small" dataSource={gl} columns={[
                          { title: '编码', dataIndex: 'code' }, { title: '科目', dataIndex: 'name' }, { title: '方向', dataIndex: 'direction' },
                          { title: '期初', dataIndex: 'opening' }, { title: '借方发生', dataIndex: 'debit' }, { title: '贷方发生', dataIndex: 'credit' }, { title: '期末', dataIndex: 'ending' },
                        ]} />
                      </>
                    ),
                  },
                  {
                    key: 'dl',
                    label: '明细分类账',
                    children: (
                      <>
                        <Space style={{ marginBottom: 8 }}>
                          <Select allowClear placeholder="按科目筛选" style={{ width: 220 }} value={detailCode || undefined} onChange={(v) => setDetailCode(v || '')} options={accounts.map((a: any) => ({ value: a.code, label: `${a.code} ${a.name}` }))} />
                          <Button icon={<DownloadOutlined />} onClick={() => exportCsv(`/api/accounting/detail-ledger?format=csv${detailCode ? `&account_code=${detailCode}` : ''}`, 'detail_ledger.csv')}>导出 CSV</Button>
                        </Space>
                        <Table rowKey={(_, i) => String(i)} size="small" dataSource={dl} columns={[
                          { title: '日期', dataIndex: 'voucher_date' }, { title: '凭证号', dataIndex: 'voucher_no' },
                          { title: '科目', render: (_, r) => `${r.account_code} ${r.account_name}` }, { title: '摘要', dataIndex: 'summary' },
                          { title: '借方', dataIndex: 'debit_amount' }, { title: '贷方', dataIndex: 'credit_amount' },
                        ]} />
                      </>
                    ),
                  },
                ]}
              />
            ),
          },
        ]}
      />

      <Modal
        title="录入记账凭证 (CWPZ)" open={vOpen} onCancel={() => setVOpen(false)} width={1120} destroyOnHidden
        onOk={async () => {
          const v = await vForm.validateFields();
          const res = await api.post<{ message: string }>('/api/accounting/vouchers', v);
          message.success(res.message); setVOpen(false); refresh();
        }}
      >
        <Form form={vForm} layout="vertical">
          <Row gutter={12}>
            <Col span={6}><Form.Item name="voucher_type" label="凭证字"><Select options={[{ value: '记', label: '记' }, { value: '收', label: '收' }, { value: '付', label: '付' }, { value: '转', label: '转' }]} /></Form.Item></Col>
            <Col span={6}><Form.Item name="period_code" label="会计期间" initialValue="2026-12"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="voucher_date" label="日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={6}><Form.Item name="attachment_count" label="附单据数" initialValue={0}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Divider orientation="left">分录明细（实时借贷平衡校验，含币种汇率/结算/项目/数量单价辅助核算）</Divider>
          <Form.List name="lines">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" wrap style={{ display: 'flex', marginBottom: 8, paddingBottom: 8, borderBottom: '1px dashed #eee' }}>
                    <Form.Item {...rest} name={[name, 'summary']} rules={[{ required: true }]}><Input placeholder="摘要" style={{ width: 150 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'account_code']} rules={[{ required: true }]}><Select showSearch optionFilterProp="label" placeholder="科目" style={{ width: 200 }} options={accounts.map((a: any) => ({ value: a.code, label: `${a.code} ${a.name}` }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'debit_amount']}><InputNumber placeholder="借方" min={0} style={{ width: 105 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'credit_amount']}><InputNumber placeholder="贷方" min={0} style={{ width: 105 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'currency']}><Select placeholder="币种" allowClear style={{ width: 80 }} options={[{ value: 'CNY', label: 'CNY' }, { value: 'USD', label: 'USD' }, { value: 'EUR', label: 'EUR' }]} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'exchange_rate']}><InputNumber placeholder="汇率" min={0} step={0.01} style={{ width: 80 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'pay_method']}><Input placeholder="结算方式" style={{ width: 95 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'project_name']}><Input placeholder="核算项目" style={{ width: 110 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'aux_qty']}><InputNumber placeholder="数量" min={0} style={{ width: 75 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'aux_price']}><InputNumber placeholder="单价" min={0} style={{ width: 85 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ summary: '', debit_amount: 0, credit_amount: 0, currency: 'CNY', exchange_rate: 1 })} icon={<PlusOutlined />}>添加分录</Button>
              </>
            )}
          </Form.List>
          <Alert
            style={{ marginTop: 12 }} showIcon type={balanced ? 'success' : 'warning'}
            message={`借方合计：￥${totalDebit.toFixed(2)} | 贷方合计：￥${totalCredit.toFixed(2)} | 差额：￥${(totalDebit - totalCredit).toFixed(2)} ${balanced ? '（借贷已平衡）' : '（借贷不平将被后端422拦截）'}`}
          />
        </Form>
      </Modal>

      <Modal title={`修改期初余额 — ${openTarget?.code || ''} ${openTarget?.name || ''}`} open={!!openTarget} onCancel={() => setOpenTarget(null)} onOk={async () => {
        await api.put(`/api/accounting/accounts/${openTarget.id}/opening`, { opening_balance: openVal });
        message.success('已更新'); setOpenTarget(null); refresh();
      }} destroyOnHidden>
        <InputNumber value={openVal} onChange={(v) => setOpenVal(v ?? 0)} style={{ width: '100%' }} />
      </Modal>

      <Modal title="新增会计科目" open={acctOpen} onCancel={() => setAcctOpen(false)} onOk={async () => {
        const v = await acctForm.validateFields();
        await api.post('/api/accounting/accounts', v);
        message.success('已新增'); setAcctOpen(false); acctForm.resetFields(); refresh();
      }} destroyOnHidden>
        <Form form={acctForm} layout="vertical" initialValues={{ category: 'ASSET', balance_direction: 'DEBIT', level_no: 2 }}>
          <Form.Item name="code" label="科目编码" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="name" label="科目名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="category" label="类别"><Select options={[{ value: 'ASSET', label: '资产' }, { value: 'LIABILITY', label: '负债' }, { value: 'EQUITY', label: '权益' }, { value: 'COST', label: '成本' }, { value: 'INCOME', label: '收入' }, { value: 'EXPENSE', label: '费用' }]} /></Form.Item></Col>
            <Col span={12}><Form.Item name="balance_direction" label="余额方向"><Select options={[{ value: 'DEBIT', label: '借' }, { value: 'CREDIT', label: '贷' }]} /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>
    </Card>
    </>
  );
}
