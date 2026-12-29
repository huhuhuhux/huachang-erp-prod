import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import {
  Alert,
  Button,
  Card,
  Col,
  Descriptions,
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
import { EditOutlined, InboxOutlined, LockOutlined, PlusOutlined, ReloadOutlined, UnlockOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import dayjs from 'dayjs';
import { api } from '../../api/client';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { FlowStepper, KpiStrip, PageHeader } from '../../components/ui';
import { useAuthStore } from '../../stores/authStore';

function cleanDate(v: any) {
  if (!v || String(v).trim() === '') return undefined;
  return String(v).trim();
}

export function InventoryExpiryPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [kw, setKw] = useState('');
  const [expFilter, setExpFilter] = useState<string | undefined>();
  const [activeTab, setActiveTab] = useState('batches');
  const [openStock, setOpenStock] = useState(false);
  const [stockForm] = Form.useForm();
  const [otherInOpen, setOtherInOpen] = useState(false);
  const [otherInForm] = Form.useForm();
  const [otherOutOpen, setOtherOutOpen] = useState(false);
  const [otherOutForm] = Form.useForm();
  const [transferOpen, setTransferOpen] = useState(false);
  const [transferForm] = Form.useForm();
  const [csvOpen, setCsvOpen] = useState(false);
  const [csvText, setCsvText] = useState('product_code,batch_no,expiry_date,qty,unit_cost\nCP-002,OPEN-DEMO-01,2028-12-31,10,18.00');

  // Stocktake actual count modal
  const [countTarget, setCountTarget] = useState<any | null>(null);
  const [countRows, setCountRows] = useState<any[]>([]);

  const qs = new URLSearchParams();
  if (kw.trim()) qs.set('keyword', kw.trim());
  if (expFilter) qs.set('expiry_filter', expFilter);

  const { data: batches = [], isLoading } = useQuery({
    queryKey: ['batches', accountSet, kw, expFilter],
    queryFn: () => api.get<any[]>(`/api/warehouse/batches?${qs.toString()}`),
  });
  const { data: allBatches = [] } = useQuery({
    queryKey: ['batches-all-total', accountSet],
    queryFn: () => api.get<any[]>('/api/warehouse/batches'),
  });
  const { data: ledger = [] } = useQuery({ queryKey: ['ledger', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/ledger') });
  const { data: expiryReport } = useQuery({ queryKey: ['expiry-report', accountSet], queryFn: () => api.get<any>('/api/warehouse/expiry-report') });
  const { data: stocktakes = [] } = useQuery({ queryKey: ['stocktakes', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/stocktakes') });
  const { data: transfers = [] } = useQuery({ queryKey: ['transfers', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/transfers') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: suppliers = [] } = useQuery({ queryKey: ['suppliers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/suppliers') });
  const { data: warehouses = [] } = useQuery({ queryKey: ['warehouses', accountSet], queryFn: () => api.get<any[]>('/api/mdm/warehouses') });

  const refresh = () => {
    ['batches', 'batches-all-total', 'ledger', 'expiry-report', 'stocktakes', 'transfers', 'alerts-summary', 'dashboard-summary'].forEach((k) =>
      qc.invalidateQueries({ queryKey: [k] }),
    );
  };

  const lockExpired = async () => {
    const res = await api.post<{ message: string }>('/api/warehouse/expiry/lock-expired');
    message.success(res.message); refresh();
  };

  const createOpening = async () => {
    const v = await stockForm.validateFields();
    const [whId, zId] = v.target_zone ? String(v.target_zone).split('|') : [undefined, undefined];
    const res = await api.post<{ message: string }>('/api/warehouse/opening-stock', {
      warehouse_id: whId,
      zone_id: zId,
      bin_code: v.bin_code || undefined,
      supplier_id: v.supplier_id || undefined,
      product_id: v.product_id,
      batch_no: v.batch_no,
      serial_no: v.serial_no || undefined,
      sterilization_batch: v.sterilization_batch || undefined,
      sterilization_date: cleanDate(v.sterilization_date),
      sterilization_expiry: cleanDate(v.sterilization_expiry),
      orig_reg_cert_no: v.orig_reg_cert_no || undefined,
      udi_code: v.udi_code || undefined,
      production_date: cleanDate(v.production_date),
      expiry_date: v.expiry_date,
      qty: Number(v.qty),
      case_qty: Number(v.case_qty || 0),
      unit_cost: Number(v.unit_cost),
      tax_rate: Number(v.tax_rate ?? 13),
    });
    message.success(res.message); setOpenStock(false); refresh();
  };

  const importCsv = async () => {
    const res = await api.post<{ message: string }>('/api/warehouse/opening-stock/import-csv', { csv_text: csvText });
    message.success(res.message); setCsvOpen(false); refresh();
  };

  const doOtherIn = async () => {
    const v = await otherInForm.validateFields();
    const res = await api.post<{ message: string }>('/api/warehouse/other-in', v);
    message.success(res.message); setOtherInOpen(false); refresh();
  };

  const doOtherOut = async () => {
    const v = await otherOutForm.validateFields();
    const res = await api.post<{ message: string }>('/api/warehouse/other-out', v);
    message.success(res.message); setOtherOutOpen(false); refresh();
  };

  const doTransfer = async () => {
    const v = await transferForm.validateFields();
    const [whId, zId] = String(v.target).split('|');
    const res = await api.post<{ message: string }>('/api/warehouse/transfers', {
      to_warehouse_id: whId, to_zone_id: zId, reason: v.reason,
      items: [{ batch_id: v.batch_id, qty: v.qty }],
    });
    message.success(res.message); setTransferOpen(false); refresh();
  };

  const createStocktake = async () => {
    if (!warehouses[0]) return;
    const res = await api.post<{ message: string }>('/api/warehouse/stocktakes', { warehouse_id: warehouses[0].id, remark: '库房常规盘点' });
    message.success(res.message); refresh();
  };

  const openCounting = (st: any) => {
    setCountTarget(st);
    setCountRows((st.items || []).map((i: any) => ({
      item_id: i.id,
      product_name: i.product_name,
      batch_no: i.batch_no,
      unit_cost: Number(i.unit_cost || 0),
      book_qty: Number(i.book_qty),
      counted_qty: i.counted_qty != null ? Number(i.counted_qty) : Number(i.book_qty),
      unqualified_qty: Number(i.unqualified_qty || 0),
      unqualified_reason: i.unqualified_reason || '',
      disposal_action: i.disposal_action || '',
    })));
  };

  const updateCountRow = (idx: number, patch: Record<string, any>) => {
    setCountRows((prev) => prev.map((r, i) => (i === idx ? { ...r, ...patch } : r)));
  };

  const saveCounts = async (thenPost: boolean) => {
    if (!countTarget) return;
    await api.put(`/api/warehouse/stocktakes/${countTarget.id}/counts`, {
      counts: countRows.map((r) => ({
        item_id: r.item_id,
        counted_qty: Number(r.counted_qty || 0),
        unqualified_qty: Number(r.unqualified_qty || 0),
        unqualified_reason: r.unqualified_reason || undefined,
        disposal_action: r.disposal_action || undefined,
      })),
    });
    if (thenPost) {
      const res = await api.post<{ message: string }>(`/api/warehouse/stocktakes/${countTarget.id}/post`);
      message.success(res.message);
    } else {
      message.success('实盘数量与金额/质量差异已保存');
    }
    setCountTarget(null);
    refresh();
  };

  const countTotals = countRows.reduce(
    (acc, r) => {
      const bookAmt = Number(r.book_qty) * Number(r.unit_cost);
      const cntAmt = Number(r.counted_qty) * Number(r.unit_cost);
      return { bookAmt: acc.bookAmt + bookAmt, cntAmt: acc.cntAmt + cntAmt };
    },
    { bookAmt: 0, cntAmt: 0 },
  );

  const colorMap: Record<string, string> = { RED: 'red', YELLOW: 'orange', GREEN: 'green' };
  const allZoneOptions = warehouses.flatMap((w: any) => (w.zones || []).map((z: any) => ({ value: `${w.id}|${z.id}`, label: `${w.name} / ${z.name}` })));

  const expiredCnt = expiryReport?.expired_count ?? 0;
  const nearCnt = expiryReport?.near_expiry_count ?? 0;
  const totalBatchCnt = allBatches.length;
  const normalCnt = Math.max(0, totalBatchCnt - expiredCnt - nearCnt);

  const pickExpFilter = (f: string | undefined) => {
    setExpFilter(f);
    setActiveTab('batches');
  };

  return (
    <>
      <PageHeader
        icon={<InboxOutlined />}
        title="批次库存与 180 天效期监控中心"
        subtitle="点击下方 4 色效期健康卡片即可一键联动过滤批次台账；支持盘点盈亏、库区调拨与不可篡改库存流水"
        tags={[{ label: 'QMJY-07 · 180 天效期管控', color: 'gold' }, { label: '红黄绿分区', color: 'green' }]}
        extra={
          <>
            <Button icon={<ReloadOutlined />} onClick={refresh}>刷新</Button>
            <Button onClick={() => { otherInForm.resetFields(); setOtherInOpen(true); }} icon={<PlusOutlined />}>其它入库</Button>
            <Button onClick={() => { otherOutForm.resetFields(); setOtherOutOpen(true); }}>其它出库</Button>
            <Button onClick={() => setCsvOpen(true)}>期初 CSV 导入</Button>
            <Button onClick={() => { stockForm.resetFields(); stockForm.setFieldsValue({ target_zone: allZoneOptions[0]?.value, qty: 10, case_qty: 1, unit_cost: 10, tax_rate: 13, expiry_date: '2028-12-31' }); setOpenStock(true); }} icon={<PlusOutlined />}>录入期初</Button>
            <Button type="primary" danger onClick={lockExpired} icon={<LockOutlined />}>锁定过期批</Button>
          </>
        }
      />

      <KpiStrip
        style={{ marginBottom: 14 }}
        items={[
          { key: 'all', label: '全部在库批次', value: totalBatchCnt, suffix: '批', hint: '点击查看全部批次', tone: 'primary', active: !expFilter && activeTab === 'batches', onClick: () => pickExpFilter(undefined) },
          { key: 'normal', label: '正常效期批次', value: normalCnt, suffix: '批', hint: '剩余效期 > 180 天', tone: 'success', active: expFilter === 'NORMAL', onClick: () => pickExpFilter('NORMAL') },
          { key: 'near', label: `近效期预警（≤${expiryReport?.expiry_near_days ?? 180}天）`, value: nearCnt, suffix: '批', hint: '点击筛选近效期批次', tone: 'warning', active: expFilter === 'NEAR_EXPIRY', onClick: () => pickExpFilter('NEAR_EXPIRY') },
          { key: 'expired', label: '已过期阻断批次', value: expiredCnt, suffix: '批', hint: '出库自动触发 422 硬拦截', tone: 'danger', active: expFilter === 'EXPIRED', onClick: () => pickExpFilter('EXPIRED') },
        ]}
      />

      <Card style={{ borderRadius: 12, borderColor: '#e5e9f0' }}>
        <FlowStepper
          activeKey={activeTab}
          onSelect={setActiveTab}
          style={{ marginBottom: 12 }}
          steps={[
            { key: 'batches', stepNo: '01', label: '批次库存账本', subtitle: 'UDI / 批号 / 货区', count: batches.length, countTone: 'primary' },
            { key: 'expiry', stepNo: '02', label: '效期预警分析', subtitle: '过期/近效期汇总', count: expiredCnt + nearCnt, countTone: expiredCnt > 0 ? 'danger' : nearCnt > 0 ? 'warning' : 'success' },
            { key: 'stocktakes', stepNo: '03', label: '实盘盘点管理', subtitle: '差异金额与质量', count: stocktakes.length },
            { key: 'transfers', stepNo: '04', label: '库存调拨单', subtitle: '库区移动留痕', count: transfers.length },
            { key: 'ledger', stepNo: '05', label: '不可篡改流水', subtitle: '进出存明细账', count: ledger.length },
          ]}
        />
        <Tabs
          activeKey={activeTab}
          onChange={setActiveTab}
          items={[
          {
            key: 'batches',
            label: `批次库存账本（${batches.length}）`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }} wrap>
                  <Input.Search allowClear placeholder="搜索批号/器械/UDI" onSearch={setKw} style={{ width: 220 }} />
                  <Select
                    allowClear style={{ width: 150 }} placeholder="效期筛选" value={expFilter} onChange={setExpFilter}
                    options={[{ value: 'EXPIRED', label: '🔴 已过期' }, { value: 'NEAR_EXPIRY', label: '🟡 近效期(<=180天)' }, { value: 'NORMAL', label: '🟢 正常效期' }]}
                  />
                  <Button onClick={() => { transferForm.resetFields(); setTransferOpen(true); }}>库区调拨</Button>
                </Space>
                <Table
                  rowKey="id" loading={isLoading} dataSource={batches} scroll={{ x: 1400 }}
                  expandable={{
                    expandedRowRender: (r) => (
                      <Descriptions size="small" column={4} bordered style={{ background: '#f8fafc' }}>
                        <Descriptions.Item label="规格/型号">{[r.spec, r.model].filter(Boolean).join(' / ') || '-'}</Descriptions.Item>
                        <Descriptions.Item label="供应商">{r.supplier_name || '-'}</Descriptions.Item>
                        <Descriptions.Item label="生产日期">{r.production_date || '-'}</Descriptions.Item>
                        <Descriptions.Item label="原注册证号">{r.orig_reg_cert_no || '-'}</Descriptions.Item>
                        <Descriptions.Item label="灭菌批号">{r.sterilization_batch || '-'}</Descriptions.Item>
                        <Descriptions.Item label="灭菌日期">{r.sterilization_date || '-'}</Descriptions.Item>
                        <Descriptions.Item label="灭菌效期">{r.sterilization_expiry || '-'}</Descriptions.Item>
                        <Descriptions.Item label="货位编码">{r.bin_code || '-'}</Descriptions.Item>
                        <Descriptions.Item label="序列号">{r.serial_no || '-'}</Descriptions.Item>
                        <Descriptions.Item label="UDI 码">{r.udi_code || '-'}</Descriptions.Item>
                        <Descriptions.Item label="成本/税率">¥{r.unit_cost} / {r.tax_rate ?? 13}%</Descriptions.Item>
                        <Descriptions.Item label="件数/来源单">{r.case_qty ?? 0}件 / {r.source_doc_no || '-'}</Descriptions.Item>
                        <Descriptions.Item label="锁定原因" span={4}>{r.lock_reason || '-'}</Descriptions.Item>
                      </Descriptions>
                    ),
                  }}
                  columns={[
                    { title: '效期状态', width: 150, fixed: 'left', render: (_, r) => <Tag color={colorMap[r.expiry_color]}>{r.expiry_label}</Tag> },
                    { title: '器械名称', dataIndex: 'product_name', width: 185, render: (v) => <strong>{v}</strong> },
                    { title: '批号', dataIndex: 'batch_no', width: 130, render: (v) => <Tag>{v}</Tag> },
                    { title: '库区/货位', width: 170, render: (_, r) => <Space size={4}><Tag color={r.zone_color === 'RED' ? 'red' : r.zone_color === 'YELLOW' ? 'gold' : 'green'}>{r.warehouse_name}/{r.zone_name}</Tag>{r.bin_code && <Tag>{r.bin_code}</Tag>}</Space> },
                    { title: '有效期至', dataIndex: 'expiry_date', width: 105 },
                    { title: '在库 / 可用', width: 115, render: (_, r) => <span><strong>{r.qty_on_hand}</strong> / {r.qty_available}</span> },
                    { title: '单位成本', dataIndex: 'unit_cost', width: 95, render: (v) => `¥${v}` },
                    { title: '批次状态', dataIndex: 'status', width: 105, render: (v) => <Tag color={v === 'NORMAL' ? 'green' : 'red'}>{v}</Tag> },
                    { title: 'UDI 码', dataIndex: 'udi_code', ellipsis: true },
                    {
                      title: '锁定控制', width: 105, fixed: 'right',
                      render: (_, r) => r.status === 'NORMAL' ? (
                        <Popconfirm title="手动锁定后禁止出库？" onConfirm={async () => { await api.post(`/api/warehouse/batches/${r.id}/lock`, { reason: '手动锁定' }); refresh(); }}>
                          <Button size="small" type="link" danger icon={<LockOutlined />}>锁定</Button>
                        </Popconfirm>
                      ) : (
                        <Button size="small" type="link" icon={<UnlockOutlined />} onClick={async () => { await api.post(`/api/warehouse/batches/${r.id}/unlock`); refresh(); }}>解锁</Button>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'stocktakes',
            label: `盘点管理（${stocktakes.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button type="primary" onClick={createStocktake}>创建合格仓盘点快照</Button>
                </div>
                <Table
                  rowKey="id" dataSource={stocktakes}
                  expandable={{
                    expandedRowRender: (st) => (
                      <Table
                        rowKey="id" size="small" pagination={false} dataSource={st.items || []}
                        columns={[
                          { title: '器械', dataIndex: 'product_name' },
                          { title: '批号', dataIndex: 'batch_no' },
                          { title: '单价', dataIndex: 'unit_cost', render: (v) => `¥${v ?? 0}` },
                          { title: '账面(数/额)', render: (_: any, i: any) => `${i.book_qty} / ¥${i.book_amount ?? 0}` },
                          { title: '实盘(数/额)', render: (_: any, i: any) => `${i.counted_qty ?? 0} / ¥${i.counted_amount ?? 0}` },
                          { title: '盈亏(数/额)', render: (_: any, i: any) => `${i.diff_qty ?? 0} / ¥${i.diff_amount ?? 0}` },
                          { title: '不合格数', dataIndex: 'unqualified_qty' },
                          { title: '不合格原因', dataIndex: 'unqualified_reason' },
                          { title: '处置措施', dataIndex: 'disposal_action' },
                        ]}
                      />
                    ),
                  }}
                  columns={[
                    { title: '盘点单号', dataIndex: 'stocktake_no' },
                    { title: '仓库', dataIndex: 'warehouse_name' },
                    { title: '快照批次数', render: (_, r) => (r.items || []).length },
                    { title: '账面总额', render: (_, r) => `¥${(r.items || []).reduce((s: number, i: any) => s + Number(i.book_amount || 0), 0).toFixed(2)}` },
                    { title: '差异总额', render: (_, r) => `¥${(r.items || []).reduce((s: number, i: any) => s + Number(i.diff_amount || 0), 0).toFixed(2)}` },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'POSTED' ? 'green' : 'blue'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          {r.status === 'COUNTING' ? (
                            <>
                              <Button type="link" size="small" icon={<EditOutlined />} onClick={() => openCounting(r)}>录入实盘与质量</Button>
                              <Button type="link" size="small" onClick={async () => { const res = await api.post<{ message: string }>(`/api/warehouse/stocktakes/${r.id}/post`); message.success(res.message); refresh(); }}>直接过账</Button>
                            </>
                          ) : <Tag color="green">已调整库存</Tag>}
                          <DocFlowButton docType="STOCKTAKE" docId={r.id} docNo={r.stocktake_no} title="盘点单" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'expiry',
            label: `效期预警（过期 ${expiryReport?.expired_count ?? 0} / 近效期 ${expiryReport?.near_expiry_count ?? 0}）`,
            children: (
              <Row gutter={[16, 16]}>
                <Col xs={24} lg={12}>
                  <Alert type="error" showIcon message={`🔴 已过期批次（${expiryReport?.expired_count ?? 0} 批，出库将触发硬拦截）`} style={{ marginBottom: 10 }} />
                  <Table rowKey="id" size="small" dataSource={expiryReport?.expired || []} pagination={false} columns={[{ title: '批号', dataIndex: 'batch_no' }, { title: '器械', dataIndex: 'product_name' }, { title: '效期', dataIndex: 'expiry_date' }, { title: '提示', dataIndex: 'label', render: (v) => <Tag color="red">{v}</Tag> }, { title: '数量', dataIndex: 'qty_on_hand' }]} />
                </Col>
                <Col xs={24} lg={12}>
                  <Alert type="warning" showIcon message={`🟡 近效期批次（<= ${expiryReport?.expiry_near_days ?? 180} 天，共 ${expiryReport?.near_expiry_count ?? 0} 批）`} style={{ marginBottom: 10 }} />
                  <Table rowKey="id" size="small" dataSource={expiryReport?.near_expiry || []} pagination={false} columns={[{ title: '批号', dataIndex: 'batch_no' }, { title: '器械', dataIndex: 'product_name' }, { title: '效期', dataIndex: 'expiry_date' }, { title: '提示', dataIndex: 'label', render: (v) => <Tag color="orange">{v}</Tag> }, { title: '数量', dataIndex: 'qty_on_hand' }]} />
                </Col>
              </Row>
            ),
          },
          {
            key: 'ledger',
            label: '不可篡改库存流水',
            children: (
              <Table
                rowKey="id" dataSource={ledger} scroll={{ x: 1100 }}
                columns={[
                  { title: '时间', dataIndex: 'created_at', width: 165, render: (v) => dayjs(v).format('YYYY-MM-DD HH:mm:ss') },
                  { title: '业务类型', dataIndex: 'biz_type', width: 155, render: (v) => <Tag color="blue">{v}</Tag> },
                  { title: '器械', dataIndex: 'product_name', width: 170 },
                  { title: '批号', dataIndex: 'batch_no', width: 130 },
                  { title: '变动数量', dataIndex: 'change_qty', width: 100, render: (v) => <strong style={{ color: Number(v) >= 0 ? '#059669' : '#dc2626' }}>{Number(v) >= 0 ? `+${v}` : v}</strong> },
                  { title: '结存', dataIndex: 'after_qty', width: 85 },
                  { title: '经办人', dataIndex: 'operator_name', width: 90 },
                  { title: '备注', dataIndex: 'remark', ellipsis: true },
                ]}
              />
            ),
          },
          {
            key: 'transfers',
            label: `库存调拨（${transfers.length}）`,
            children: <Table rowKey="id" dataSource={transfers} columns={[{ title: '调拨单号', dataIndex: 'transfer_no' }, { title: '源库区', dataIndex: 'from' }, { title: '目标库区', dataIndex: 'to' }, { title: '原因', dataIndex: 'reason' }, { title: '经办人', dataIndex: 'operator_name' }, { title: '时间', dataIndex: 'created_at', render: (v) => dayjs(v).format('YYYY-MM-DD HH:mm') }, { title: '操作', render: (_, r) => <DocFlowButton docType="TRANSFER" docId={r.id} docNo={r.transfer_no} title="库存调拨单" /> }]} />,
          },
        ]}
      />

      {/* 盘点实盘录入与金额/质量差异弹窗 */}
      <Modal
        title={`实盘数量录入与金额/质量差异核算 — ${countTarget?.stocktake_no || ''}`}
        open={!!countTarget}
        onCancel={() => setCountTarget(null)}
        width={1100}
        footer={[
          <Button key="cancel" onClick={() => setCountTarget(null)}>取消</Button>,
          <Button key="save" onClick={() => saveCounts(false)}>仅保存实盘数与差异</Button>,
          <Button key="post" type="primary" onClick={() => saveCounts(true)}>保存并过账调整库存</Button>,
        ]}
      >
        <Table
          rowKey="item_id" size="small" pagination={false} dataSource={countRows} scroll={{ x: 1020 }}
          columns={[
            { title: '器械名称', dataIndex: 'product_name', width: 145 },
            { title: '批号', dataIndex: 'batch_no', width: 115 },
            { title: '成本单价', dataIndex: 'unit_cost', width: 85, render: (v) => `¥${v}` },
            { title: '账面数/额', width: 115, render: (_, r) => `${r.book_qty} / ¥${(r.book_qty * r.unit_cost).toFixed(2)}` },
            {
              title: '实盘数', width: 95,
              render: (_, r, idx) => (
                <InputNumber min={0} style={{ width: '100%' }} value={r.counted_qty} onChange={(val) => updateCountRow(idx, { counted_qty: val ?? 0 })} />
              ),
            },
            {
              title: '盈亏差异(数/额)', width: 135,
              render: (_, r) => {
                const diff = Number(r.counted_qty) - Number(r.book_qty);
                const diffAmt = diff * Number(r.unit_cost);
                if (diff === 0) return <Tag color="default">账实相符</Tag>;
                return <Tag color={diff > 0 ? 'green' : 'red'}>{diff > 0 ? `盈+${diff}` : `亏${diff}`} / ¥{diffAmt.toFixed(2)}</Tag>;
              },
            },
            {
              title: '不合格数', width: 90,
              render: (_, r, idx) => (
                <InputNumber min={0} style={{ width: '100%' }} value={r.unqualified_qty} onChange={(val) => updateCountRow(idx, { unqualified_qty: val ?? 0 })} />
              ),
            },
            {
              title: '不合格原因', width: 120,
              render: (_, r, idx) => <Input value={r.unqualified_reason} onChange={(e) => updateCountRow(idx, { unqualified_reason: e.target.value })} />,
            },
            {
              title: '处置措施', width: 120,
              render: (_, r, idx) => <Input placeholder="隔离/销毁" value={r.disposal_action} onChange={(e) => updateCountRow(idx, { disposal_action: e.target.value })} />,
            },
          ]}
        />
        <div style={{ marginTop: 10, padding: '8px 14px', background: '#f0f9ff', borderRadius: 6, textAlign: 'right', fontWeight: 600 }}>
          <Space size={24}>
            <span>账面总额：¥{countTotals.bookAmt.toFixed(2)}</span>
            <span>实盘总额：¥{countTotals.cntAmt.toFixed(2)}</span>
            <span style={{ color: countTotals.cntAmt - countTotals.bookAmt >= 0 ? '#059669' : '#dc2626' }}>
              盈亏差额：¥{(countTotals.cntAmt - countTotals.bookAmt).toFixed(2)}
            </span>
          </Space>
        </div>
      </Modal>

      <Modal title="其它入库单 (IN_OTHER)" open={otherInOpen} onCancel={() => setOtherInOpen(false)} onOk={doOtherIn} destroyOnHidden>
        <Form form={otherInForm} layout="vertical" initialValues={{ qty: 1, unit_cost: 10, expiry_date: '2028-12-31' }}>
          <Form.Item name="product_id" label="器械品种" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: `${p.name} (${p.code})` }))} /></Form.Item>
          <Form.Item name="batch_no" label="批号" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="expiry_date" label="有效期至 (YYYY-MM-DD)" rules={[{ required: true }]}><Input /></Form.Item>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="qty" label="入库数量" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={12}><Form.Item name="unit_cost" label="单位成本" rules={[{ required: true }]}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Form.Item name="reason" label="其它入库原因" rules={[{ required: true }]}><Input placeholder="例如 厂家赠品 / 样品入库" /></Form.Item>
        </Form>
      </Modal>

      <Modal title="其它出库单 (OUT_OTHER)" open={otherOutOpen} onCancel={() => setOtherOutOpen(false)} onOk={doOtherOut} destroyOnHidden>
        <Form form={otherOutForm} layout="vertical" initialValues={{ qty: 1 }}>
          <Form.Item name="batch_id" label="出库批次" rules={[{ required: true }]}><Select options={batches.map((b) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | 可用 ${b.qty_available}` }))} /></Form.Item>
          <Form.Item name="qty" label="出库数量" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="reason" label="其它出库原因" rules={[{ required: true }]}><Input placeholder="例如 展会样品领用 / 内部检定消耗" /></Form.Item>
        </Form>
      </Modal>

      <Modal title="录入期初库存批次（全字段 GSP 档案）" open={openStock} onCancel={() => setOpenStock(false)} onOk={createOpening} width={760} destroyOnHidden>
        <Form form={stockForm} layout="vertical">
          <Row gutter={12}>
            <Col span={12}><Form.Item name="product_id" label="器械品种" rules={[{ required: true }]}><Select showSearch optionFilterProp="label" options={products.map((p: any) => ({ value: p.id, label: `${p.name} (${p.code})` }))} /></Form.Item></Col>
            <Col span={12}><Form.Item name="supplier_id" label="来源供应商"><Select allowClear showSearch optionFilterProp="label" options={suppliers.map((s: any) => ({ value: s.id, label: s.name }))} /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={10}><Form.Item name="target_zone" label="目标仓库/库区"><Select options={allZoneOptions} /></Form.Item></Col>
            <Col span={6}><Form.Item name="bin_code" label="货位编码"><Input placeholder="如 A-01-02" /></Form.Item></Col>
            <Col span={8}><Form.Item name="orig_reg_cert_no" label="原注册证号"><Input /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="batch_no" label="批号" rules={[{ required: true }]}><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="production_date" label="生产日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={8}><Form.Item name="expiry_date" label="有效期至 (YYYY-MM-DD)" rules={[{ required: true }]}><Input /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="sterilization_batch" label="灭菌批号"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="sterilization_date" label="灭菌日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={8}><Form.Item name="sterilization_expiry" label="灭菌效期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="serial_no" label="序列号"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="udi_code" label="UDI 码"><Input /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={6}><Form.Item name="qty" label="数量" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="case_qty" label="件数"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="unit_cost" label="单位成本" rules={[{ required: true }]}><InputNumber min={0} precision={4} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="tax_rate" label="税率%"><InputNumber min={0} max={100} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>

      <Modal title="CSV 批量导入期初库存" open={csvOpen} onCancel={() => setCsvOpen(false)} onOk={importCsv} width={620} destroyOnHidden>
        <Input.TextArea rows={7} value={csvText} onChange={(e) => setCsvText(e.target.value)} style={{ fontFamily: 'monospace' }} />
      </Modal>

      <Modal title="库区调拨" open={transferOpen} onCancel={() => setTransferOpen(false)} onOk={doTransfer} destroyOnHidden>
        <Form form={transferForm} layout="vertical" initialValues={{ qty: 1 }}>
          <Form.Item name="batch_id" label="源批次" rules={[{ required: true }]}><Select options={batches.map((b) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | ${b.zone_name} (${b.qty_available})` }))} /></Form.Item>
          <Form.Item name="target" label="目标仓库/库区" rules={[{ required: true }]}><Select options={allZoneOptions} /></Form.Item>
          <Form.Item name="qty" label="调拨数量" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="reason" label="调拨原因"><Input /></Form.Item>
        </Form>
      </Modal>
    </Card>
    </>
  );
}
