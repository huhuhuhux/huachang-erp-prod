import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import {
  Alert,
  Button,
  Card,
  Col,
  Input,
  InputNumber,
  Row,
  Space,
  Statistic,
  Table,
  Tabs,
  Tag,
} from 'antd';
import { AuditOutlined, DownloadOutlined, LockOutlined, SearchOutlined, UnlockOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import dayjs from 'dayjs';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function ReportsCenterPage() {
  const qc = useQueryClient();
  const { accountSet, token } = useAuthStore();
  const [billKw, setBillKw] = useState('');
  const [idleDays, setIdleDays] = useState(30);
  const [reconcileRes, setReconcileRes] = useState<any | null>(null);

  const { data: overview } = useQuery({ queryKey: ['rep-mgr', accountSet], queryFn: () => api.get<any>('/api/reports/manager-overview') });
  const { data: bills = [] } = useQuery({ queryKey: ['rep-bills', accountSet, billKw], queryFn: () => api.get<any[]>(`/api/reports/look-bill?keyword=${encodeURIComponent(billKw)}`) });
  const { data: flow = [] } = useQuery({ queryKey: ['rep-flow', accountSet], queryFn: () => api.get<any[]>('/api/reports/device-flow') });
  const { data: slow = [] } = useQuery({ queryKey: ['rep-slow', accountSet, idleDays], queryFn: () => api.get<any[]>(`/api/reports/slow-moving?days=${idleDays}`) });
  const { data: periods = [] } = useQuery({ queryKey: ['rep-periods', accountSet], queryFn: () => api.get<any[]>('/api/reports/periods') });
  const { data: logs = [] } = useQuery({ queryKey: ['rep-logs', accountSet], queryFn: () => api.get<any[]>('/api/reports/backup-logs') });

  const refresh = () => ['rep-mgr', 'rep-periods', 'rep-logs'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));

  const downloadFile = async (url: string, filename: string) => {
    const res = await fetch(url, { headers: { Authorization: `Bearer ${token}`, 'X-Account-Set': accountSet } });
    const blob = await res.blob();
    const u = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = u;
    a.download = filename;
    a.click();
    URL.revokeObjectURL(u);
  };

  return (
    <Card title="综合报表与期末结转中心 (MANARep / LookBill / LIUXIANG / XTZXB / JieTerm2 / HeAllKu)">
      <Tabs
        items={[
          {
            key: 'manager',
            label: '经理查询报表 (MANARep)',
            children: (
              <Row gutter={[16, 16]}>
                <Col xs={12} md={6}><Card size="small"><Statistic title="采购总额" value={overview?.purchase_total ?? 0} prefix="￥" /></Card></Col>
                <Col xs={12} md={6}><Card size="small"><Statistic title="批发销售总额" value={overview?.sales_total ?? 0} prefix="￥" /></Card></Col>
                <Col xs={12} md={6}><Card size="small"><Statistic title="POS零售总额" value={overview?.pos_total ?? 0} prefix="￥" /></Card></Col>
                <Col xs={12} md={6}><Card size="small"><Statistic title="估算毛利" value={overview?.estimated_gross_profit ?? 0} prefix="￥" /></Card></Col>
                <Col xs={12} md={6}><Card size="small"><Statistic title="在库总数量" value={overview?.inventory_qty ?? 0} /></Card></Col>
                <Col xs={12} md={6}><Card size="small"><Statistic title="在库货值" value={overview?.inventory_value ?? 0} prefix="￥" /></Card></Col>
                <Col xs={12} md={6}><Card size="small"><Statistic title="应付余额" value={overview?.ap_balance ?? 0} prefix="￥" /></Card></Col>
                <Col xs={12} md={6}><Card size="small"><Statistic title="应收余额" value={overview?.ar_balance ?? 0} prefix="￥" /></Card></Col>
                <Col xs={12} md={8}><Card size="small"><Statistic title="已过期批次数" value={overview?.expired_batches ?? 0} valueStyle={{ color: '#cf1322' }} /></Card></Col>
                <Col xs={12} md={8}><Card size="small"><Statistic title="近效期批次数" value={overview?.near_expiry_batches ?? 0} valueStyle={{ color: '#d48806' }} /></Card></Col>
                <Col xs={12} md={8}><Card size="small"><Statistic title="待审批流数量" value={overview?.pending_approvals ?? 0} /></Card></Col>
              </Row>
            ),
          },
          {
            key: 'lookbill',
            label: `单据全链路跟踪 (${bills.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Input prefix={<SearchOutlined />} placeholder="输入单号/客户/供应商穿透查询" value={billKw} onChange={(e) => setBillKw(e.target.value)} style={{ width: 280 }} allowClear />
                </Space>
                <Table rowKey={(r) => `${r.doc_type}-${r.id}`} size="small" dataSource={bills} columns={[
                  { title: '单据类型', dataIndex: 'doc_type', render: (v) => <Tag color="blue">{v}</Tag> },
                  { title: '单号', dataIndex: 'doc_no' }, { title: '往来单位', dataIndex: 'partner_name' },
                  { title: '金额', dataIndex: 'amount', render: (v) => `￥${v}` },
                  { title: '状态', dataIndex: 'status' }, { title: '日期', dataIndex: 'doc_date' },
                ]} />
              </>
            ),
          },
          {
            key: 'flow',
            label: `器械流向表 LIUXIANG (${flow.length})`,
            children: (
              <>
                <Button icon={<DownloadOutlined />} style={{ marginBottom: 12 }} onClick={() => downloadFile('/api/reports/device-flow?format=csv', 'device_flow_liuxiang.csv')}>导出 CSV</Button>
                <Table rowKey={(_, i) => String(i)} size="small" dataSource={flow} columns={[
                  { title: '出库单号', dataIndex: 'outbound_no' }, { title: '日期', dataIndex: 'outbound_date' },
                  { title: '流向客户', dataIndex: 'customer_name' }, { title: '器械', dataIndex: 'product_name' },
                  { title: '批号', dataIndex: 'batch_no' }, { title: '数量', dataIndex: 'qty' }, { title: '金额', dataIndex: 'line_amount' },
                ]} />
              </>
            ),
          },
          {
            key: 'slow',
            label: `器械滞销表 XTZXB (${slow.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <span>未动销天数阈值：</span>
                  <InputNumber min={1} value={idleDays} onChange={(v) => setIdleDays(v || 30)} />
                </Space>
                <Table rowKey="batch_id" size="small" dataSource={slow} columns={[
                  { title: '器械编码', dataIndex: 'product_code' }, { title: '器械名称', dataIndex: 'product_name' },
                  { title: '批号', dataIndex: 'batch_no' }, { title: '在库量', dataIndex: 'qty_on_hand' },
                  { title: '货值', dataIndex: 'stock_value', render: (v) => `￥${v}` },
                  { title: '效期', dataIndex: 'expiry_date' }, { title: '最近销售日', dataIndex: 'last_sale_date', render: (v) => v || <Tag color="red">从未销售</Tag> },
                ]} />
              </>
            ),
          },
          {
            key: 'periods',
            label: '期末结转 / 反结转 (JieTerm2)',
            children: (
              <Table rowKey="id" size="small" dataSource={periods} columns={[
                { title: '会计期间', dataIndex: 'period_code' },
                { title: '起止日期', render: (_, r) => `${r.start_date} ~ ${r.end_date}` },
                { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'OPEN' ? 'green' : 'blue'}>{v}</Tag> },
                { title: '结转人', dataIndex: 'closed_by', render: (v) => v || '-' },
                { title: '期末快照', dataIndex: 'snapshot_json', render: (v) => v ? `库存${v.inventory_qty} / 货值￥${v.inventory_value} / 应收￥${v.ar_balance} / 应付￥${v.ap_balance}` : '-' },
                {
                  title: '操作',
                  render: (_, r) => r.status === 'OPEN' ? (
                    <Button size="small" type="primary" icon={<LockOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/reports/periods/${r.id}/close`); message.success(res.message); refresh(); }}>期末结转</Button>
                  ) : (
                    <Button size="small" icon={<UnlockOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/reports/periods/${r.id}/reopen`); message.success(res.message); refresh(); }}>反结转重开</Button>
                  ),
                },
              ]} />
            ),
          },
          {
            key: 'reconcile',
            label: '库存资金核算 (HeAllKu) & 备份快照',
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<AuditOutlined />} onClick={async () => { const res = await api.post<any>('/api/reports/reconcile'); setReconcileRes(res); message.success(res.is_consistent ? '核算通过：库存账实100%一致！' : '发现差异，请查看详情'); refresh(); }}>执行库存流水一致性核算</Button>
                  <Button icon={<DownloadOutlined />} onClick={() => downloadFile('/api/reports/backup-snapshot', 'huachang_backup_snapshot.json')}>导出数据快照 JSON (BackAllData)</Button>
                </Space>
                {reconcileRes && (
                  <Alert
                    type={reconcileRes.is_consistent ? 'success' : 'error'} showIcon style={{ marginBottom: 12 }}
                    message={`批次汇总 ${reconcileRes.batch_total_qty} | 流水汇总 ${reconcileRes.ledger_total_qty} | 差异批次 ${reconcileRes.mismatch_count}`}
                  />
                )}
                <Table rowKey="id" size="small" dataSource={logs} columns={[
                  { title: '日志号', dataIndex: 'log_no' }, { title: '类型', dataIndex: 'log_type', render: (v) => <Tag>{v}</Tag> },
                  { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'OK' ? 'green' : 'red'}>{v}</Tag> },
                  { title: '摘要', dataIndex: 'summary_json', render: (v) => JSON.stringify(v) },
                  { title: '操作人', dataIndex: 'operator_name' },
                  { title: '时间', dataIndex: 'created_at', render: (v) => dayjs(v).format('YYYY-MM-DD HH:mm:ss') },
                ]} />
              </>
            ),
          },
        ]}
      />
    </Card>
  );
}
