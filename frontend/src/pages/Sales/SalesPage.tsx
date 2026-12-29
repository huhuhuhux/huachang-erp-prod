import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { DocumentDrawer, FlowStepper, KpiStrip, PageHeader, SectionCard } from '../../components/ui';
import {
  Alert,
  Button,
  Card,
  Col,
  Descriptions,
  Divider,
  Form,
  Input,
  InputNumber,
  Modal,
  Popconfirm,
  Row,
  Select,
  Space,
  Switch,
  Table,
  Tabs,
  Tag,
} from 'antd';
import {
  ArrowRightOutlined,
  CheckCircleOutlined,
  CloseCircleOutlined,
  DeleteOutlined,
  DownloadOutlined,
  EditOutlined,
  MinusCircleOutlined,
  PlusOutlined,
  PrinterOutlined,
  ReloadOutlined,
  ThunderboltOutlined,
  TruckOutlined,
} from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import dayjs from 'dayjs';
import { api } from '../../api/client';
import { PrintPreviewModal, fetchRealPrintDoc, type PrintDocData } from '../../components/PrintPreviewModal';
import { useAuthStore } from '../../stores/authStore';

const PAY_METHOD_OPTIONS = [
  { value: 'BANK', label: '银行转账' },
  { value: 'CASH', label: '现金' },
  { value: 'ACCEPTANCE', label: '承兑汇票' },
  { value: 'CREDIT', label: '赊销月结' },
  { value: 'ONLINE', label: '线上支付' },
];

const TAX_TYPE_OPTIONS = [
  { value: '增值税专用发票', label: '增值税专用发票' },
  { value: '增值税普通发票', label: '增值税普通发票' },
  { value: '收据/无票', label: '收据/无票' },
];

const CURRENCY_OPTIONS = [
  { value: 'CNY', label: 'CNY 人民币' },
  { value: 'USD', label: 'USD 美元' },
  { value: 'EUR', label: 'EUR 欧元' },
];

function calcLineTax(qty: number, unitPrice: number, discountRate = 100, taxRate = 13) {
  const gross = Math.round(qty * unitPrice * 100) / 100;
  const lineAmount = Math.round(qty * unitPrice * (discountRate / 100) * 100) / 100;
  const discountAmount = Math.round((gross - lineAmount) * 100) / 100;
  const divisor = 1 + taxRate / 100;
  const amountExclTax = divisor > 0 ? Math.round((lineAmount / divisor) * 100) / 100 : lineAmount;
  const taxAmount = Math.round((lineAmount - amountExclTax) * 100) / 100;
  return { lineAmount, discountAmount, amountExclTax, taxAmount };
}

function cleanDate(v: any) {
  if (!v || String(v).trim() === '') return undefined;
  return String(v).trim();
}

export function SalesPage() {
  const qc = useQueryClient();
  const { accountSet, token } = useAuthStore();
  const [soOpen, setSoOpen] = useState(false);
  const [editingSo, setEditingSo] = useState<any | null>(null);
  const [soForm] = Form.useForm();
  const [obOpen, setObOpen] = useState(false);
  const [obForm] = Form.useForm();
  const [activeTab, setActiveTab] = useState('orders');
  const [blockedModal, setBlockedModal] = useState<any | null>(null);
  const [reviewTarget, setReviewTarget] = useState<any | null>(null);
  const [reviewComment, setReviewComment] = useState('');
  const [revChecks, setRevChecks] = useState({
    check_qty_ok: true,
    check_batch_ok: true,
    check_cert_ok: true,
    check_pack_ok: true,
    check_temp_ok: true,
  });
  const [printDoc, setPrintDoc] = useState<PrintDocData | null>(null);

  const { data: orders = [] } = useQuery({ queryKey: ['so-list', accountSet], queryFn: () => api.get<any[]>('/api/sales/orders') });
  const { data: outbounds = [] } = useQuery({ queryKey: ['so-outbounds', accountSet], queryFn: () => api.get<any[]>('/api/sales/outbounds') });
  const { data: reviews = [] } = useQuery({ queryKey: ['so-reviews', accountSet], queryFn: () => api.get<any[]>('/api/sales/reviews') });
  const { data: deliveryNotes = [] } = useQuery({ queryKey: ['delivery-notes', accountSet], queryFn: () => api.get<any[]>('/api/sales/delivery-notes') });
  const { data: gspRecords = [] } = useQuery({ queryKey: ['gsp-sales', accountSet], queryFn: () => api.get<any[]>('/api/sales/gsp-records') });
  const { data: customers = [] } = useQuery({ queryKey: ['customers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/customers') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: warehouses = [] } = useQuery({ queryKey: ['warehouses', accountSet], queryFn: () => api.get<any[]>('/api/mdm/warehouses') });
  const { data: batches = [] } = useQuery({ queryKey: ['batches', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batches') });

  const prodMap = new Map<string, any>(products.map((p: any) => [p.id, p]));
  const batchMap = new Map<string, any>(batches.map((b: any) => [b.id, b]));

  const soWatched: any[] = Form.useWatch('items', soForm) || [];
  const soTotals = soWatched.reduce(
    (acc, i) => {
      const c = calcLineTax(Number(i?.qty || 0), Number(i?.unit_price || 0), Number(i?.discount_rate ?? 100), Number(i?.tax_rate ?? 13));
      return {
        qty: acc.qty + Number(i?.qty || 0),
        cases: acc.cases + Number(i?.case_qty || 0),
        excl: acc.excl + c.amountExclTax,
        tax: acc.tax + c.taxAmount,
        discount: acc.discount + c.discountAmount,
        total: acc.total + c.lineAmount,
      };
    },
    { qty: 0, cases: 0, excl: 0, tax: 0, discount: 0, total: 0 },
  );

  const obWatched: any[] = Form.useWatch('items', obForm) || [];
  const obTotals = obWatched.reduce(
    (acc, i) => {
      const qty = Number(i?.qty || 0);
      const b = batchMap.get(i?.batch_id);
      const c = calcLineTax(qty, Number(i?.unit_price || 0), Number(i?.discount_rate ?? 100), Number(i?.tax_rate ?? 13));
      const cost = qty * Number(b?.unit_cost || 0);
      return {
        qty: acc.qty + qty,
        cases: acc.cases + Number(i?.case_qty || 0),
        excl: acc.excl + c.amountExclTax,
        tax: acc.tax + c.taxAmount,
        total: acc.total + c.lineAmount,
        cost: acc.cost + cost,
      };
    },
    { qty: 0, cases: 0, excl: 0, tax: 0, total: 0, cost: 0 },
  );

  const refresh = () => {
    ['so-list', 'so-outbounds', 'so-reviews', 'delivery-notes', 'gsp-sales', 'batches', 'alerts-summary', 'dashboard-summary'].forEach((k) =>
      qc.invalidateQueries({ queryKey: [k] }),
    );
  };

  const handlePrint = async (code: string, docId?: string) => {
    const data = await fetchRealPrintDoc(code, docId);
    if (data) setPrintDoc(data);
  };

  const onSoCustomerChange = (cid: string) => {
    const cust = customers.find((c: any) => c.id === cid);
    if (cust) {
      soForm.setFieldsValue({
        shipping_address: cust.shipping_address || cust.address || undefined,
        contact_name: cust.contact_name || cust.buyer_name || undefined,
        contact_phone: cust.contact_phone || cust.buyer_phone || undefined,
        pay_method: cust.pay_method || 'BANK',
        has_usage_req: ['RESEARCH', 'OTHER'].includes(cust.customer_type),
        usage_requirement: cust.usage_requirement || undefined,
      });
    }
  };

  const onObCustomerChange = (cid: string) => {
    const cust = customers.find((c: any) => c.id === cid);
    if (cust) {
      obForm.setFieldsValue({
        shipping_address: cust.shipping_address || cust.address || undefined,
        contact_name: cust.contact_name || cust.buyer_name || undefined,
        contact_phone: cust.contact_phone || cust.buyer_phone || undefined,
        pay_method: cust.pay_method || 'BANK',
        has_usage_req: ['RESEARCH', 'OTHER'].includes(cust.customer_type),
      });
    }
  };

  const openCreateSo = () => {
    setEditingSo(null);
    soForm.resetFields();
    const p0 = products[0];
    soForm.setFieldsValue({
      order_date: dayjs().format('YYYY-MM-DD'),
      expected_ship_date: dayjs().add(2, 'day').format('YYYY-MM-DD'),
      warehouse_id: warehouses[0]?.id,
      pay_method: 'BANK',
      tax_type: '增值税专用发票',
      currency: 'CNY',
      exchange_rate: 1,
      pre_receive_amount: 0,
      has_usage_req: false,
      items: [{ product_id: p0?.id, qty: 1, case_qty: 0, unit_price: Number(p0?.sale_price || 32), discount_rate: 100, tax_rate: Number(p0?.default_tax_rate ?? 13) }],
    });
    setSoOpen(true);
  };

  const openEditSo = (r: any) => {
    setEditingSo(r);
    soForm.setFieldsValue({
      customer_id: r.customer_id,
      warehouse_id: r.warehouse_id,
      order_date: r.order_date,
      expected_ship_date: r.expected_ship_date,
      shipping_address: r.shipping_address,
      contact_name: r.contact_name,
      contact_phone: r.contact_phone,
      pay_method: r.pay_method || 'BANK',
      tax_type: r.tax_type || '增值税专用发票',
      currency: r.currency || 'CNY',
      exchange_rate: Number(r.exchange_rate ?? 1),
      pre_receive_amount: Number(r.pre_receive_amount ?? 0),
      has_usage_req: !!r.has_usage_req,
      usage_requirement: r.usage_requirement,
      approver_name: r.approver_name,
      remark: r.remark,
      items: (r.items || []).map((i: any) => ({
        product_id: i.product_id,
        qty: Number(i.qty),
        case_qty: Number(i.case_qty ?? 0),
        unit_price: Number(i.unit_price),
        discount_rate: Number(i.discount_rate ?? 100),
        tax_rate: Number(i.tax_rate ?? 13),
        preferred_batch_no: i.preferred_batch_no,
        remark: i.remark,
      })),
    });
    setSoOpen(true);
  };

  const saveSo = async () => {
    const v = await soForm.validateFields();
    const payload = {
      ...v,
      order_date: cleanDate(v.order_date),
      expected_ship_date: cleanDate(v.expected_ship_date),
    };
    if (editingSo) {
      await api.put(`/api/sales/orders/${editingSo.id}`, payload);
      message.success('销售订单已更新');
    } else {
      await api.post('/api/sales/orders', payload);
      message.success('销售订单草稿已创建');
    }
    setSoOpen(false);
    refresh();
  };

  const submitSo = async (id: string) => {
    const res = await api.post<{ message: string }>(`/api/sales/orders/${id}/submit`);
    message.success(res.message);
    refresh();
  };

  const voidSo = async (id: string) => {
    const res = await api.post<{ message: string }>(`/api/sales/orders/${id}/void`, { reason: '销售列表人工取消作废' });
    message.success(res.message);
    refresh();
  };

  const pushOutboundFefo = async (soId: string) => {
    try {
      const res = await api.post<{ message: string; warnings?: string[] }>(`/api/sales/orders/${soId}/push-outbound`, undefined, { silentError: true });
      if (res.warnings?.length) {
        Modal.warning({ title: 'FEFO 一键出库含近效期提醒', content: res.warnings.join('\n') });
      } else {
        message.success(res.message);
      }
      refresh();
    } catch (e: any) {
      setBlockedModal({ title: `FEFO 一键下推被拦截（HTTP ${e?.status || 422}）`, message: e?.message || '可用合格批次不足' });
    }
  };

  const autoPickFirstRowFefo = async () => {
    const items = obForm.getFieldValue('items') || [];
    const prodId = products[0]?.id;
    if (!prodId) return;
    const cands = await api.get<any[]>(`/api/warehouse/fefo/${prodId}`);
    if (cands.length === 0) {
      message.warning('无合格可售未过期批次');
      return;
    }
    const next = items.length ? [...items] : [{ qty: 1, unit_price: 32, discount_rate: 100, tax_rate: 13 }];
    next[0] = { ...next[0], batch_id: cands[0].batch_id };
    obForm.setFieldsValue({ items: next });
    message.success(`FEFO 已自动推荐批号：${cands[0].batch_no}`);
  };

  const openOutboundModal = () => {
    obForm.resetFields();
    const c0 = customers[0];
    obForm.setFieldsValue({
      customer_id: c0?.id,
      warehouse_id: warehouses[0]?.id,
      outbound_date: dayjs().format('YYYY-MM-DD'),
      shipping_address: c0?.shipping_address || c0?.address,
      contact_name: c0?.contact_name,
      contact_phone: c0?.contact_phone,
      pay_method: c0?.pay_method || 'BANK',
      tax_type: '增值税专用发票',
      currency: 'CNY',
      exchange_rate: 1,
      cash_received: 0,
      transport_mode: '常温厢式货车',
      items: [{ qty: 1, case_qty: 0, unit_price: 32, discount_rate: 100, tax_rate: 13, pack_status: '完好', quality_status: '合格' }],
    });
    setObOpen(true);
  };

  const submitOutbound = async () => {
    const v = await obForm.validateFields();
    for (const row of v.items || []) {
      const chosen = batches.find((b: any) => b.id === row.batch_id);
      if (chosen && chosen.expiry_status === 'EXPIRED') {
        setBlockedModal({
          title: '过期批次禁止出库（前端硬拦截）',
          message: `批次「${chosen.batch_no}」${chosen.expiry_label}，严禁出库！请改选未过期批次。`,
        });
        return;
      }
    }
    const payload = {
      ...v,
      outbound_date: cleanDate(v.outbound_date),
      due_settle_date: cleanDate(v.due_settle_date),
    };
    try {
      const res = await api.post<{ message: string; has_near_expiry: boolean; warnings: string[] }>(
        '/api/sales/outbounds',
        payload,
        { silentError: true },
      );
      if (res.has_near_expiry && res.warnings?.length) {
        Modal.warning({ title: '近效期出库提醒（已放行过账）', content: res.warnings.join('\n') });
      } else {
        message.success(res.message);
      }
      setObOpen(false);
      refresh();
    } catch (e: any) {
      setBlockedModal({ title: `出库被拦截（HTTP ${e?.status || 422}）`, message: e?.message || '出库校验失败' });
    }
  };

  const openReview = (ob: any) => {
    setReviewTarget(ob);
    setReviewComment('');
    setRevChecks({
      check_qty_ok: true,
      check_batch_ok: true,
      check_cert_ok: true,
      check_pack_ok: true,
      check_temp_ok: true,
    });
  };

  const doReview = async (result: 'PASS' | 'FAIL') => {
    if (!reviewTarget) return;
    const res = await api.post<{ message: string; same_as_maker_warning?: string }>(
      `/api/sales/outbounds/${reviewTarget.id}/review`,
      { result, ...revChecks, comment: reviewComment || undefined, lock_on_fail: result === 'FAIL' },
    );
    message.success(res.message);
    if (res.same_as_maker_warning) message.warning(res.same_as_maker_warning);
    setReviewTarget(null);
    setReviewComment('');
    refresh();
  };

  const exportCsv = async () => {
    const res = await fetch('/api/sales/gsp-records?format=csv', {
      headers: { Authorization: `Bearer ${token}`, 'X-Account-Set': accountSet },
    });
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url; a.download = 'GSP_销售出库记录台账.csv'; a.click();
    URL.revokeObjectURL(url);
  };

  const salesTotalAmount = outbounds
    .filter((o: any) => o.status !== 'VOID')
    .reduce((s: number, o: any) => s + Number(o.total_amount || 0), 0);
  const grossProfitTotal = outbounds
    .filter((o: any) => o.status !== 'VOID')
    .reduce((s: number, o: any) => s + Number(o.gross_profit || 0), 0);

  return (
    <>
      <PageHeader
        icon={<TruckOutlined />}
        title="销售订单与 FEFO 出库复核中枢"
        subtitle="支持多行销售订单、FEFO 先到期先出自动推荐、过期批次 422 硬拦截、5 项质量复核与随货同行单打印"
        tags={[{ label: 'QR-006 / 009 / 012 / 015', color: 'cyan' }, { label: 'FEFO · 过期硬拦截', color: 'green' }]}
        extra={
          <>
            <Button icon={<ReloadOutlined />} onClick={refresh}>刷新</Button>
            <Button onClick={openCreateSo} icon={<PlusOutlined />}>新建销售订单(多行)</Button>
            <Button type="primary" onClick={openOutboundModal} icon={<ThunderboltOutlined />}>销售出库开单(多行)</Button>
          </>
        }
      />

      <KpiStrip
        style={{ marginBottom: 14 }}
        items={[
          { key: 'orders', label: '销售订单', value: orders.length, suffix: '张', hint: 'QR-015 客户订货', tone: 'primary', onClick: () => setActiveTab('orders') },
          { key: 'outbounds', label: '销售出库单', value: outbounds.length, suffix: '张', hint: 'QR-009 含过期硬拦截', tone: 'info', onClick: () => setActiveTab('outbounds') },
          { key: 'reviews', label: '出库 5 项复核', value: reviews.length, suffix: '张', hint: 'QR-012 质量放行', tone: 'success', onClick: () => setActiveTab('reviews') },
          { key: 'delivery', label: '随货同行单', value: deliveryNotes.length, suffix: '张', hint: 'QR-006 随货交付', tone: 'teal', onClick: () => setActiveTab('delivery') },
          { key: 'amount', label: '累计出库金额', value: `¥${salesTotalAmount.toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`, hint: `累计毛利 ¥${grossProfitTotal.toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`, tone: 'teal', onClick: () => setActiveTab('gsp') },
        ]}
      />

      <Card style={{ borderRadius: 12, borderColor: '#e5e9f0' }}>
        <FlowStepper
          activeKey={activeTab}
          onSelect={setActiveTab}
          style={{ marginBottom: 12 }}
          steps={[
            { key: 'orders', stepNo: '01', label: '销售订单', subtitle: 'QR-015 订货审批', count: orders.length, countTone: 'primary' },
            { key: 'outbounds', stepNo: '02', label: 'FEFO 销售出库', subtitle: 'QR-009 过期硬拦截', count: outbounds.length, countTone: 'primary' },
            { key: 'reviews', stepNo: '03', label: '出库质量复核', subtitle: 'QR-012 五项核对', count: reviews.length, countTone: 'success' },
            { key: 'delivery', stepNo: '04', label: '随货同行单打印', subtitle: 'QR-006 交付凭证', count: deliveryNotes.length },
            { key: 'gsp', stepNo: '05', label: 'GSP 销售台账', subtitle: '合规追溯导出', count: gspRecords.length },
          ]}
        />
        <Tabs
          activeKey={activeTab}
          onChange={setActiveTab}
          items={[
          {
            key: 'orders',
            label: `销售订单 QR-015（${orders.length}）`,
            children: (
              <Table
                rowKey="id"
                dataSource={orders}
                scroll={{ x: 1320 }}
                expandable={{
                  expandedRowRender: (r) => (
                    <div style={{ background: '#f8fafc', padding: 12, borderRadius: 8 }}>
                      <Descriptions size="small" column={4} style={{ marginBottom: 8 }}>
                        <Descriptions.Item label="发货仓库">{r.warehouse_name || '-'}</Descriptions.Item>
                        <Descriptions.Item label="交货日期">{r.expected_ship_date || '-'}</Descriptions.Item>
                        <Descriptions.Item label="收货地址">{r.shipping_address || '-'}</Descriptions.Item>
                        <Descriptions.Item label="联系人/电话">{r.contact_name || '-'} {r.contact_phone || ''}</Descriptions.Item>
                        <Descriptions.Item label="结算/税种">{r.pay_method} / {r.tax_type}</Descriptions.Item>
                        <Descriptions.Item label="币别/汇率">{r.currency} / {r.exchange_rate}</Descriptions.Item>
                        <Descriptions.Item label="预收款">¥{r.pre_receive_amount ?? 0}</Descriptions.Item>
                        <Descriptions.Item label="使用需求">{r.usage_requirement || '-'}</Descriptions.Item>
                      </Descriptions>
                      <Table
                        size="small" pagination={false} rowKey="id" dataSource={r.items || []} scroll={{ x: 1120 }}
                        columns={[
                          { title: '编码', dataIndex: 'product_code', width: 90 },
                          { title: '器械名称', dataIndex: 'product_name', width: 160 },
                          { title: '规格/型号', width: 125, render: (_: any, i: any) => [i.spec, i.model].filter(Boolean).join('/') || '-' },
                          { title: '注册证号', dataIndex: 'reg_cert_no', width: 145, ellipsis: true },
                          { title: '订货/件数', width: 100, render: (_: any, i: any) => `${i.qty} / ${i.case_qty ?? 0}件` },
                          { title: '已发', dataIndex: 'shipped_qty', width: 65 },
                          { title: '单价', dataIndex: 'unit_price', width: 85, render: (v: any) => `¥${v}` },
                          { title: '扣%/税%', width: 90, render: (_: any, i: any) => `${i.discount_rate ?? 100}/${i.tax_rate ?? 13}%` },
                          { title: '不含税/税额', width: 135, render: (_: any, i: any) => `¥${i.amount_excl_tax ?? 0} / ¥${i.tax_amount ?? 0}` },
                          { title: '价税合计', dataIndex: 'line_amount', width: 95, render: (v: any) => <strong>¥{v}</strong> },
                        ]}
                      />
                    </div>
                  ),
                }}
                columns={[
                  { title: '销售单号', dataIndex: 'so_no', width: 160, fixed: 'left', render: (v) => <Tag>{v}</Tag> },
                  { title: '客户', dataIndex: 'customer_name', width: 185, ellipsis: true },
                  { title: '仓库', dataIndex: 'warehouse_name', width: 105 },
                  { title: '日期', dataIndex: 'order_date', width: 105 },
                  { title: '数量/件数', width: 100, render: (_, r) => `${r.total_qty ?? 0} / ${r.total_cases ?? 0}` },
                  { title: '不含税/税额', width: 140, render: (_, r) => `¥${r.subtotal_excl_tax ?? 0} / ¥${r.total_tax ?? 0}` },
                  { title: '价税合计', dataIndex: 'total_amount', width: 105, render: (v) => <strong>¥{v}</strong> },
                  { title: '状态', dataIndex: 'status', width: 105, render: (v) => <Tag color={v === 'APPROVED' ? 'green' : v === 'SHIPPED' ? 'blue' : v === 'VOID' ? 'red' : 'default'}>{v}</Tag> },
                  {
                    title: '操作', width: 310, fixed: 'right',
                    render: (_, r) => (
                      <Space size={2}>
                        {['DRAFT', 'RETURNED', 'REJECTED'].includes(r.status) && (
                          <>
                            <Button type="link" size="small" icon={<EditOutlined />} onClick={() => openEditSo(r)}>编辑</Button>
                            <Button type="link" size="small" onClick={() => submitSo(r.id)}>提交</Button>
                          </>
                        )}
                        {r.status === 'APPROVED' && (
                          <Button type="link" size="small" icon={<ArrowRightOutlined />} onClick={() => pushOutboundFefo(r.id)}>一键下推FEFO出库</Button>
                        )}
                        {!['SHIPPED', 'VOID'].includes(r.status) && (
                          <Popconfirm title="确认作废该销售订单？" onConfirm={() => voidSo(r.id)}>
                            <Button type="link" size="small" danger icon={<DeleteOutlined />}>作废</Button>
                          </Popconfirm>
                        )}
                        <Button type="link" size="small" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-015', r.id)}>打印</Button>
                        <DocFlowButton docType="SALES_ORDER" docId={r.id} docNo={r.so_no} title="销售订单" />
                      </Space>
                    ),
                  },
                ]}
              />
            ),
          },
          {
            key: 'outbounds',
            label: `销售出库单 QR-009（${outbounds.length}）`,
            children: (
              <Table
                rowKey="id"
                dataSource={outbounds}
                scroll={{ x: 1360 }}
                expandable={{
                  expandedRowRender: (r) => (
                    <div style={{ background: '#f8fafc', padding: 12, borderRadius: 8 }}>
                      <Descriptions size="small" column={4} style={{ marginBottom: 8 }}>
                        <Descriptions.Item label="收货地址">{r.shipping_address || '-'}</Descriptions.Item>
                        <Descriptions.Item label="联系人/电话">{r.contact_name || '-'} {r.contact_phone || ''}</Descriptions.Item>
                        <Descriptions.Item label="结算/现收">{r.pay_method} / ¥{r.cash_received ?? 0}</Descriptions.Item>
                        <Descriptions.Item label="发票号">{r.invoice_no || '-'}</Descriptions.Item>
                        <Descriptions.Item label="运输方式/设备">{r.transport_mode || '-'} / {r.transport_equipment || '-'}</Descriptions.Item>
                        <Descriptions.Item label="温控方式/记录">{r.temp_control_mode || '-'} / {r.temp_record || '-'}</Descriptions.Item>
                        <Descriptions.Item label="总成本/毛利">¥{r.total_cost ?? 0} / <strong style={{ color: Number(r.gross_profit || 0) >= 0 ? '#059669' : '#dc2626' }}>¥{r.gross_profit ?? 0}</strong></Descriptions.Item>
                        <Descriptions.Item label="复核人">{r.reviewer_name || '-'}</Descriptions.Item>
                      </Descriptions>
                      <Table
                        size="small" pagination={false} rowKey="id" dataSource={r.items || []} scroll={{ x: 1200 }}
                        columns={[
                          { title: '器械名称', dataIndex: 'product_name', width: 150 },
                          { title: '批号/序列号', width: 130, render: (_: any, i: any) => [i.batch_no, i.serial_no].filter(Boolean).join('/') },
                          { title: '灭菌批号/效期', width: 145, render: (_: any, i: any) => [i.sterilization_batch, i.sterilization_expiry].filter(Boolean).join(' / ') || '-' },
                          { title: '原注册证号', dataIndex: 'orig_reg_cert_no', width: 140, ellipsis: true },
                          { title: 'UDI', dataIndex: 'udi_code', width: 130, ellipsis: true },
                          { title: '效期', dataIndex: 'expiry_date', width: 100 },
                          { title: '出库/已退', width: 95, render: (_: any, i: any) => `${i.qty} / ${i.returned_qty}` },
                          { title: '含税额/税额', width: 125, render: (_: any, i: any) => `¥${i.line_amount ?? 0} / ¥${i.tax_amount ?? 0}` },
                          { title: '成本/毛利', width: 125, render: (_: any, i: any) => `¥${i.cost_amount ?? 0} / ¥${i.profit_amount ?? 0}` },
                          { title: '包装/质量', width: 95, render: (_: any, i: any) => `${i.pack_status || '-'}/${i.quality_status || '-'}` },
                        ]}
                      />
                    </div>
                  ),
                }}
                columns={[
                  { title: '出库单号', dataIndex: 'outbound_no', width: 160, fixed: 'left', render: (v) => <Tag color="cyan">{v}</Tag> },
                  { title: '客户', dataIndex: 'customer_name', width: 180, ellipsis: true },
                  { title: '出库日期', dataIndex: 'outbound_date', width: 105 },
                  { title: '税额', dataIndex: 'total_tax', width: 85, render: (v) => `¥${v ?? 0}` },
                  { title: '价税合计', dataIndex: 'total_amount', width: 100, render: (v) => <strong>¥{v}</strong> },
                  { title: '总成本', dataIndex: 'total_cost', width: 95, render: (v) => `¥${v ?? 0}` },
                  { title: '估算毛利', dataIndex: 'gross_profit', width: 95, render: (v) => <span style={{ color: Number(v || 0) >= 0 ? '#059669' : '#dc2626', fontWeight: 600 }}>¥{v ?? 0}</span> },
                  { title: '近效期', dataIndex: 'has_near_expiry', width: 80, render: (v) => (v ? <Tag color="orange">近效期</Tag> : <Tag color="green">正常</Tag>) },
                  { title: '复核状态', dataIndex: 'review_status', width: 95, render: (v) => <Tag color={v === 'PASS' ? 'green' : v === 'FAIL' ? 'red' : 'gold'}>{v}</Tag> },
                  {
                    title: '操作', width: 220, fixed: 'right',
                    render: (_, r) => (
                      <Space size={4}>
                        {r.review_status === 'PENDING' && <Button type="link" size="small" onClick={() => openReview(r)}>5项复核</Button>}
                        <Button type="link" size="small" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-009', r.id)}>QR-009</Button>
                        <DocFlowButton docType="SALES_OUTBOUND" docId={r.id} docNo={r.outbound_no} title="销售出库单" />
                      </Space>
                    ),
                  },
                ]}
              />
            ),
          },
          {
            key: 'delivery',
            label: `随货同行单 QR-006（${deliveryNotes.length}）`,
            children: (
              <Table
                rowKey="id"
                dataSource={deliveryNotes}
                columns={[
                  { title: '随货单号', dataIndex: 'note_no', width: 165, render: (v) => <Tag color="green">{v}</Tag> },
                  { title: '关联出库', dataIndex: 'outbound_no', width: 155 },
                  { title: '购货单位', dataIndex: 'customer_name' },
                  { title: '发货日期', dataIndex: 'ship_date', width: 110 },
                  { title: '制单 / 复核', width: 140, render: (_, r) => `${r.maker_name || '-'} / ${r.reviewer_name || '-'}` },
                  { title: '操作', width: 195, render: (_, r) => (
                    <Space size={2}>
                      <Button type="primary" size="small" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-006', r.id)}>打印 QR-006</Button>
                      <DocFlowButton docType="SALES_OUTBOUND" docId={r.outbound_id} docNo={r.outbound_no} title="随货同行单" />
                    </Space>
                  ) },
                ]}
              />
            ),
          },
          {
            key: 'reviews',
            label: `复核记录 QR-012（${reviews.length}）`,
            children: (
              <Table
                rowKey="id" dataSource={reviews}
                columns={[
                  { title: '复核单号', dataIndex: 'review_no' },
                  { title: '出库单号', dataIndex: 'outbound_no' },
                  { title: '复核员', dataIndex: 'reviewer_name' },
                  {
                    title: '5项GSP复核', width: 210,
                    render: (_, r) => (
                      <Space size={2} wrap>
                        <Tag color={r.check_qty_ok ? 'green' : 'red'}>数</Tag>
                        <Tag color={r.check_batch_ok ? 'green' : 'red'}>批</Tag>
                        <Tag color={r.check_cert_ok ? 'green' : 'red'}>证</Tag>
                        <Tag color={r.check_pack_ok ? 'green' : 'red'}>包</Tag>
                        <Tag color={r.check_temp_ok ? 'green' : 'red'}>温</Tag>
                      </Space>
                    ),
                  },
                  { title: '结论', dataIndex: 'result', render: (v) => <Tag color={v === 'PASS' ? 'green' : 'red'}>{v}</Tag> },
                  { title: '意见', dataIndex: 'comment' },
                  { title: '打印', render: (_, r) => <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-012', r.id)}>QR-012</Button> },
                ]}
              />
            ),
          },
          {
            key: 'gsp',
            label: 'GSP 销售出库台账',
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button icon={<DownloadOutlined />} onClick={exportCsv}>导出 CSV</Button>
                </div>
                <Table
                  rowKey={(r, i) => `${r.outbound_no}-${r.batch_no}-${i}`} dataSource={gspRecords} scroll={{ x: 1150 }}
                  columns={[
                    { title: '出库单号', dataIndex: 'outbound_no' }, { title: '日期', dataIndex: 'outbound_date' },
                    { title: '客户', dataIndex: 'customer_name' }, { title: '器械', dataIndex: 'product_name' },
                    { title: '批号', dataIndex: 'batch_no' }, { title: '灭菌批号', dataIndex: 'sterilization_batch' },
                    { title: '注册证号', dataIndex: 'reg_cert_no', ellipsis: true },
                    { title: '有效期至', dataIndex: 'expiry_date' }, { title: '数量', dataIndex: 'qty' },
                    { title: '复核状态', dataIndex: 'review_status' },
                  ]}
                />
              </>
            ),
          },
        ]}
      />

      {/* 1. 全高宽屏销售订单抽屉 */}
      <DocumentDrawer
        open={soOpen}
        onClose={() => setSoOpen(false)}
        width={1180}
        title={editingSo ? `编辑销售订单 (${editingSo.so_no})` : '新建销售订单'}
        subtitle="QR-015 / XSDD 全字段 — 自动带出参考售价与客户历史价格记忆"
        statusTag={{ label: editingSo ? editingSo.status : 'QR-015 · 草稿', color: editingSo ? 'blue' : 'cyan' }}
        footerSummary={
          <Space size={18} wrap>
            <span>总数量：<strong>{soTotals.qty}</strong></span>
            <span>总件数：<strong>{soTotals.cases}</strong></span>
            <span>折扣额：<strong>¥{soTotals.discount.toFixed(2)}</strong></span>
            <span>不含税：<strong>¥{soTotals.excl.toFixed(2)}</strong></span>
            <span>税额：<strong>¥{soTotals.tax.toFixed(2)}</strong></span>
            <span style={{ fontSize: 15, color: '#0d5c75' }}>价税合计：<strong>¥{soTotals.total.toFixed(2)}</strong></span>
          </Space>
        }
        footerActions={
          <>
            <Button onClick={() => setSoOpen(false)}>取消</Button>
            <Button type="primary" onClick={saveSo}>保存销售订单</Button>
          </>
        }
      >
        <Form form={soForm} layout="vertical">
          <SectionCard title="核心客户与交期信息" badge="必填高频">
            <Row gutter={12}>
              <Col span={6}>
                <Form.Item name="customer_id" label="客户" rules={[{ required: true }]}>
                  <Select showSearch optionFilterProp="label" onChange={onSoCustomerChange} options={customers.map((c: any) => ({ value: c.id, label: `${c.name} (${c.customer_type})` }))} />
                </Form.Item>
              </Col>
              <Col span={4}><Form.Item name="warehouse_id" label="发货仓库"><Select allowClear options={warehouses.map((w: any) => ({ value: w.id, label: w.name }))} /></Form.Item></Col>
              <Col span={4}><Form.Item name="order_date" label="订单日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
              <Col span={4}><Form.Item name="expected_ship_date" label="预计交货日"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
              <Col span={3}><Form.Item name="contact_name" label="客户联系人"><Input /></Form.Item></Col>
              <Col span={3}><Form.Item name="contact_phone" label="联系电话"><Input /></Form.Item></Col>
            </Row>
          </SectionCard>

          <SectionCard title="结算、税种、收货地址与使用说明" badge="点击展开" collapsible defaultOpen={false}>
            <Row gutter={12}>
              <Col span={6}><Form.Item name="shipping_address" label="收货地址"><Input /></Form.Item></Col>
              <Col span={3}><Form.Item name="pay_method" label="结算方式"><Select options={PAY_METHOD_OPTIONS} /></Form.Item></Col>
              <Col span={4}><Form.Item name="tax_type" label="税种"><Select options={TAX_TYPE_OPTIONS} /></Form.Item></Col>
              <Col span={3}><Form.Item name="currency" label="币别"><Select options={CURRENCY_OPTIONS} /></Form.Item></Col>
              <Col span={2}><Form.Item name="exchange_rate" label="汇率"><InputNumber min={0.0001} step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={3}><Form.Item name="pre_receive_amount" label="预收款"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={3}><Form.Item name="has_usage_req" label="需使用说明" valuePropName="checked"><Switch /></Form.Item></Col>
            </Row>
            <Row gutter={12}>
              <Col span={10}><Form.Item name="usage_requirement" label="使用需求说明（科研/其他客户必填）"><Input /></Form.Item></Col>
              <Col span={4}><Form.Item name="approver_name" label="拟审批人"><Input /></Form.Item></Col>
              <Col span={10}><Form.Item name="remark" label="备注"><Input /></Form.Item></Col>
            </Row>
          </SectionCard>

          <SectionCard title="销售器械明细行" subtitle="自动带出参考售价/客户价格记忆与默认税率">
            <Form.List name="items">
              {(fields, { add, remove }) => (
                <>
                  {fields.map(({ key, name, ...rest }) => {
                    const row = soWatched[name] || {};
                    const p = prodMap.get(row.product_id);
                    const line = calcLineTax(Number(row.qty || 0), Number(row.unit_price || 0), Number(row.discount_rate ?? 100), Number(row.tax_rate ?? 13));
                    return (
                      <Card size="small" key={key} style={{ marginBottom: 8, background: '#fcfdfe', borderColor: '#e5e9f0' }}>
                        <Row gutter={8} align="middle">
                          <Col span={7}>
                            <Form.Item {...rest} name={[name, 'product_id']} label="器械品种" rules={[{ required: true }]} style={{ marginBottom: 4 }}>
                              <Select
                                showSearch optionFilterProp="label" placeholder="选择器械"
                                options={products.map((pr: any) => ({ value: pr.id, label: `${pr.name} (${pr.code})` }))}
                                onChange={async (pid) => {
                                  const pr = prodMap.get(pid);
                                  const items = [...(soForm.getFieldValue('items') || [])];
                                  if (pr && items[name]) {
                                    items[name] = { ...items[name], unit_price: Number(pr.sale_price || items[name].unit_price || 0), tax_rate: Number(pr.default_tax_rate ?? 13) };
                                    soForm.setFieldsValue({ items });
                                  }
                                  const cid = soForm.getFieldValue('customer_id');
                                  if (!cid || !pid) return;
                                  try {
                                    const mems = await api.get<any[]>(`/api/sales/price-memory?customer_id=${cid}&product_id=${pid}`);
                                    if (mems?.length) {
                                      const refPrice = Number(mems[0].agreed_price ?? mems[0].last_price ?? 0);
                                      if (refPrice > 0) {
                                        const latest = [...(soForm.getFieldValue('items') || [])];
                                        if (latest[name]) {
                                          latest[name] = { ...latest[name], unit_price: refPrice };
                                          soForm.setFieldsValue({ items: latest });
                                          message.info(`已自动带出客户历史参考价 ¥${refPrice}`);
                                        }
                                      }
                                    }
                                  } catch { /* ignore */ }
                                }}
                              />
                            </Form.Item>
                          </Col>
                          <Col span={3}><Form.Item {...rest} name={[name, 'qty']} label="数量" rules={[{ required: true }]} style={{ marginBottom: 4 }}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
                          <Col span={2}><Form.Item {...rest} name={[name, 'case_qty']} label="件数" style={{ marginBottom: 4 }}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
                          <Col span={3}><Form.Item {...rest} name={[name, 'unit_price']} label="含税单价" rules={[{ required: true }]} style={{ marginBottom: 4 }}><InputNumber min={0} precision={4} style={{ width: '100%' }} /></Form.Item></Col>
                          <Col span={2}><Form.Item {...rest} name={[name, 'discount_rate']} label="扣率%" style={{ marginBottom: 4 }}><InputNumber min={0} max={100} style={{ width: '100%' }} /></Form.Item></Col>
                          <Col span={2}><Form.Item {...rest} name={[name, 'tax_rate']} label="税率%" style={{ marginBottom: 4 }}><InputNumber min={0} max={100} style={{ width: '100%' }} /></Form.Item></Col>
                          <Col span={3}><Form.Item {...rest} name={[name, 'preferred_batch_no']} label="指定批号" style={{ marginBottom: 4 }}><Input /></Form.Item></Col>
                          <Col span={2} style={{ textAlign: 'right', paddingTop: 18 }}>{fields.length > 1 && <Button type="text" danger icon={<MinusCircleOutlined />} onClick={() => remove(name)}>删行</Button>}</Col>
                        </Row>
                        <Row justify="space-between" style={{ fontSize: 12, color: '#64748b' }}>
                          <Col>{p ? <Space size={8}><span>规格：{p.spec || '-'}</span><span>厂家：{p.manufacturer_name || '-'}</span><span>注册证：{p.reg_cert_no || '-'}</span></Space> : '请选择器械'}</Col>
                          <Col className="hc-num"><Space size={12}><span>不含税：¥{line.amountExclTax.toFixed(2)}</span><span>税额：¥{line.taxAmount.toFixed(2)}</span><strong style={{ color: '#0d5c75' }}>价税合计：¥{line.lineAmount.toFixed(2)}</strong></Space></Col>
                        </Row>
                      </Card>
                    );
                  })}
                  <Button type="dashed" block icon={<PlusOutlined />} onClick={() => add({ qty: 1, case_qty: 0, unit_price: 0, discount_rate: 100, tax_rate: 13 })}>添加明细行</Button>
                </>
              )}
            </Form.List>
          </SectionCard>
        </Form>
      </DocumentDrawer>

      {/* 2. 全高宽屏销售出库抽屉（FEFO + 实时算税与毛利） */}
      <DocumentDrawer
        open={obOpen}
        onClose={() => setObOpen(false)}
        width={1200}
        title="销售出库开单（FEFO + 实时毛利）"
        subtitle="QR-009 / XSCK 全字段 — 过期批次将触发前后端双重 HTTP 422 硬拦截"
        statusTag={{ label: 'FEFO 先到期先出', color: 'teal' }}
        headerExtra={
          <Button icon={<ThunderboltOutlined />} onClick={autoPickFirstRowFefo}>FEFO 推荐批号</Button>
        }
        footerSummary={
          <Space size={16} wrap>
            <span>总数量：<strong>{obTotals.qty}</strong></span>
            <span>总件数：<strong>{obTotals.cases}</strong></span>
            <span>不含税：<strong>¥{obTotals.excl.toFixed(2)}</strong></span>
            <span>税额：<strong>¥{obTotals.tax.toFixed(2)}</strong></span>
            <span>总成本：<strong>¥{obTotals.cost.toFixed(2)}</strong></span>
            <span style={{ color: obTotals.total - obTotals.cost >= 0 ? '#059669' : '#dc2626' }}>预估毛利：<strong>¥{(obTotals.total - obTotals.cost).toFixed(2)}</strong></span>
            <span style={{ fontSize: 15, color: '#0d5c75' }}>出库合计：<strong>¥{obTotals.total.toFixed(2)}</strong></span>
          </Space>
        }
        footerActions={
          <>
            <Button onClick={() => setObOpen(false)}>取消</Button>
            <Button type="primary" onClick={submitOutbound}>提交过账出库</Button>
          </>
        }
      >
        <Alert type="info" showIcon style={{ marginBottom: 12 }} message="选择红标「已过期」批次将被前后端双重 HTTP 422 硬拦截；灭菌批号/效期/序列号/原注册证号自动从批次库存穿透带出，实时核算总成本与毛利。" />
        <Form form={obForm} layout="vertical">
          <SectionCard title="核心出库客户信息" badge="必填高频">
            <Row gutter={10}>
              <Col span={6}><Form.Item name="customer_id" label="购货客户" rules={[{ required: true }]}><Select showSearch optionFilterProp="label" onChange={onObCustomerChange} options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item></Col>
              <Col span={4}><Form.Item name="warehouse_id" label="出库仓库"><Select allowClear options={warehouses.map((w: any) => ({ value: w.id, label: w.name }))} /></Form.Item></Col>
              <Col span={4}><Form.Item name="outbound_date" label="出库日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
              <Col span={4}><Form.Item name="contact_name" label="联系人"><Input /></Form.Item></Col>
              <Col span={3}><Form.Item name="contact_phone" label="联系电话"><Input /></Form.Item></Col>
              <Col span={3}><Form.Item label="快捷选批"><Button icon={<ThunderboltOutlined />} onClick={autoPickFirstRowFefo}>FEFO推荐</Button></Form.Item></Col>
            </Row>
          </SectionCard>

          <SectionCard title="结算发票与冷链运输温控记录" badge="点击展开" collapsible defaultOpen={false}>
            <Row gutter={10}>
              <Col span={6}><Form.Item name="shipping_address" label="收货地址"><Input /></Form.Item></Col>
              <Col span={3}><Form.Item name="pay_method" label="结算方式"><Select options={PAY_METHOD_OPTIONS} /></Form.Item></Col>
              <Col span={3}><Form.Item name="due_settle_date" label="应结日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
              <Col span={4}><Form.Item name="tax_type" label="税种"><Select options={TAX_TYPE_OPTIONS} /></Form.Item></Col>
              <Col span={3}><Form.Item name="cash_received" label="现收金额"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={5}><Form.Item name="invoice_no" label="销售发票号"><Input /></Form.Item></Col>
            </Row>
            <Row gutter={10}>
              <Col span={4}><Form.Item name="transport_mode" label="运输方式"><Input /></Form.Item></Col>
              <Col span={4}><Form.Item name="temp_control_mode" label="温控方式"><Input /></Form.Item></Col>
              <Col span={4}><Form.Item name="transport_equipment" label="运输设备/车牌"><Input /></Form.Item></Col>
              <Col span={4}><Form.Item name="temp_record" label="出库温度记录"><Input placeholder="如 21.5℃ 正常" /></Form.Item></Col>
              <Col span={8}><Form.Item name="remark" label="备注"><Input /></Form.Item></Col>
            </Row>
          </SectionCard>

          <SectionCard title="出库批次明细行" subtitle="自动穿透灭菌批号、注册证与成本价">
            <Form.List name="items">
              {(fields, { add, remove }) => (
                <>
                  {fields.map(({ key, name, ...rest }) => {
                    const row = obWatched[name] || {};
                    const b = batchMap.get(row.batch_id);
                    const qty = Number(row.qty || 0);
                    const line = calcLineTax(qty, Number(row.unit_price || 0), Number(row.discount_rate ?? 100), Number(row.tax_rate ?? 13));
                    const cost = qty * Number(b?.unit_cost || 0);
                    const profit = line.lineAmount - cost;
                    return (
                      <Card size="small" key={key} style={{ marginBottom: 8 }}>
                        <Row gutter={8} align="middle">
                          <Col span={8}>
                            <Form.Item {...rest} name={[name, 'batch_id']} label="出库批次" rules={[{ required: true }]} style={{ marginBottom: 4 }}>
                              <Select showSearch optionFilterProp="label" placeholder="选择批次" options={batches.map((bt: any) => ({
                                value: bt.id,
                                label: `${bt.expiry_status === 'EXPIRED' ? '🔴[过期]' : bt.expiry_status === 'NEAR_EXPIRY' ? '🟡[近效期]' : '🟢[正常]'} ${bt.product_name} | ${bt.batch_no} | 效期${bt.expiry_date} | 可用${bt.qty_available}`,
                              }))} />
                            </Form.Item>
                          </Col>
                          <Col span={2}><Form.Item {...rest} name={[name, 'qty']} label="数量" rules={[{ required: true }]} style={{ marginBottom: 4 }}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
                          <Col span={2}><Form.Item {...rest} name={[name, 'case_qty']} label="件数" style={{ marginBottom: 4 }}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
                          <Col span={3}><Form.Item {...rest} name={[name, 'unit_price']} label="含税单价" rules={[{ required: true }]} style={{ marginBottom: 4 }}><InputNumber min={0} precision={4} style={{ width: '100%' }} /></Form.Item></Col>
                          <Col span={2}><Form.Item {...rest} name={[name, 'discount_rate']} label="扣率%" style={{ marginBottom: 4 }}><InputNumber min={0} max={100} style={{ width: '100%' }} /></Form.Item></Col>
                          <Col span={2}><Form.Item {...rest} name={[name, 'tax_rate']} label="税率%" style={{ marginBottom: 4 }}><InputNumber min={0} max={100} style={{ width: '100%' }} /></Form.Item></Col>
                          <Col span={2}><Form.Item {...rest} name={[name, 'pack_status']} label="包装" style={{ marginBottom: 4 }}><Input /></Form.Item></Col>
                          <Col span={2}><Form.Item {...rest} name={[name, 'quality_status']} label="质量" style={{ marginBottom: 4 }}><Input /></Form.Item></Col>
                          <Col span={1} style={{ textAlign: 'right', paddingTop: 18 }}>{fields.length > 1 && <Button type="text" danger icon={<MinusCircleOutlined />} onClick={() => remove(name)} />}</Col>
                        </Row>
                        <Row justify="space-between" style={{ fontSize: 12, color: '#64748b' }}>
                          <Col>{b ? <Space size={8}><span>灭菌：{b.sterilization_batch || '-'}</span><span>注册证：{b.orig_reg_cert_no || '-'}</span><span>成本价：¥{b.unit_cost}</span></Space> : '请选择批次自动穿透灭菌/成本属性'}</Col>
                          <Col className="hc-num"><Space size={12}><span>不含税：¥{line.amountExclTax.toFixed(2)}</span><span>税额：¥{line.taxAmount.toFixed(2)}</span><span>成本：¥{cost.toFixed(2)}</span><strong style={{ color: profit >= 0 ? '#059669' : '#dc2626' }}>毛利：¥{profit.toFixed(2)}</strong><strong style={{ color: '#0d5c75' }}>价税：¥{line.lineAmount.toFixed(2)}</strong></Space></Col>
                        </Row>
                      </Card>
                    );
                  })}
                  <Button type="dashed" block icon={<PlusOutlined />} onClick={() => add({ qty: 1, case_qty: 0, unit_price: 0, discount_rate: 100, tax_rate: 13, pack_status: '完好', quality_status: '合格' })}>添加出库批次行</Button>
                </>
              )}
            </Form.List>
          </SectionCard>
        </Form>
      </DocumentDrawer>

      <Modal open={!!blockedModal} onCancel={() => setBlockedModal(null)} title={<Space><CloseCircleOutlined style={{ color: '#dc2626' }} /><span>{blockedModal?.title}</span></Space>} footer={<Button type="primary" danger onClick={() => setBlockedModal(null)}>知道了，返回更换批号</Button>}>
        <Alert type="error" showIcon message={blockedModal?.message} />
      </Modal>

      {/* 3. 出库 5 项 GSP 复核弹窗 */}
      <Modal
        open={!!reviewTarget} onCancel={() => setReviewTarget(null)}
        title={`出库双人 5 项 GSP 复核 (QR-012)：${reviewTarget?.outbound_no || ''}`}
        width={620}
        footer={[
          <Button key="fail" danger onClick={() => doReview('FAIL')}>复核不通过并锁批</Button>,
          <Button key="pass" type="primary" icon={<CheckCircleOutlined />} onClick={() => doReview('PASS')}>复核通过并生成随货同行单</Button>,
        ]}
      >
        <div style={{ background: '#f8fafc', padding: 12, borderRadius: 8, marginBottom: 12 }}>
          <Space size={16} wrap>
            <span>① 数量核对一致：<Switch size="small" checked={revChecks.check_qty_ok} onChange={(v) => setRevChecks((p) => ({ ...p, check_qty_ok: v }))} /></span>
            <span>② 批号效期合规：<Switch size="small" checked={revChecks.check_batch_ok} onChange={(v) => setRevChecks((p) => ({ ...p, check_batch_ok: v }))} /></span>
            <span>③ 注册证资质相符：<Switch size="small" checked={revChecks.check_cert_ok} onChange={(v) => setRevChecks((p) => ({ ...p, check_cert_ok: v }))} /></span>
            <span>④ 外包装完好标识清：<Switch size="small" checked={revChecks.check_pack_ok} onChange={(v) => setRevChecks((p) => ({ ...p, check_pack_ok: v }))} /></span>
            <span>⑤ 冷链/储运温控合规：<Switch size="small" checked={revChecks.check_temp_ok} onChange={(v) => setRevChecks((p) => ({ ...p, check_temp_ok: v }))} /></span>
          </Space>
        </div>
        <Input.TextArea rows={3} placeholder="复核意见（核对批号、效期、注册证、外包装、冷链温控）" value={reviewComment} onChange={(e) => setReviewComment(e.target.value)} />
      </Modal>

      <PrintPreviewModal open={!!printDoc} onClose={() => setPrintDoc(null)} doc={printDoc} />
    </Card>
    </>
  );
}
