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
  Typography,
} from 'antd';
import {
  ArrowRightOutlined,
  DeleteOutlined,
  DownloadOutlined,
  EditOutlined,
  MinusCircleOutlined,
  PlusOutlined,
  PrinterOutlined,
  ReloadOutlined,
  ShoppingCartOutlined,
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
  { value: 'CREDIT', label: '赊购月结' },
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

export function PurchasePage() {
  const qc = useQueryClient();
  const { accountSet, token } = useAuthStore();

  const [poOpen, setPoOpen] = useState(false);
  const [editingPo, setEditingPo] = useState<any | null>(null);
  const [poForm] = Form.useForm();

  // 下推收货弹窗
  const [recTargetPo, setRecTargetPo] = useState<any | null>(null);
  const [recForm] = Form.useForm();
  const [recRows, setRecRows] = useState<any[]>([]);

  // 进货查验验收入库弹窗
  const [inspReceipt, setInspReceipt] = useState<any | null>(null);
  const [inspRows, setInspRows] = useState<any[]>([]);
  const [coldForm] = Form.useForm();

  // 采购退货弹窗（支持多行）
  const [retOpen, setRetOpen] = useState(false);
  const [retForm] = Form.useForm();

  const [rejOpen, setRejOpen] = useState(false);
  const [rejForm] = Form.useForm();
  const [rtaOpen, setRtaOpen] = useState(false);
  const [rtaForm] = Form.useForm();
  const [adjOpen, setAdjOpen] = useState(false);
  const [adjForm] = Form.useForm();
  const [dsOpen, setDsOpen] = useState(false);
  const [dsForm] = Form.useForm();
  const [activeTab, setActiveTab] = useState('orders');
  const [licenseErr, setLicenseErr] = useState<any | null>(null);
  const [printDoc, setPrintDoc] = useState<PrintDocData | null>(null);

  const { data: orders = [] } = useQuery({ queryKey: ['po-list', accountSet], queryFn: () => api.get<any[]>('/api/purchase/orders') });
  const { data: receipts = [] } = useQuery({ queryKey: ['po-receipts', accountSet], queryFn: () => api.get<any[]>('/api/purchase/receipts') });
  const { data: inspections = [] } = useQuery({ queryKey: ['po-inspections', accountSet], queryFn: () => api.get<any[]>('/api/purchase/inspections') });
  const { data: returns = [] } = useQuery({ queryKey: ['po-returns', accountSet], queryFn: () => api.get<any[]>('/api/purchase/returns') });
  const { data: rejections = [] } = useQuery({ queryKey: ['po-rejections', accountSet], queryFn: () => api.get<any[]>('/api/purchase/rejections') });
  const { data: purRetApplies = [] } = useQuery({ queryKey: ['po-ret-applies', accountSet], queryFn: () => api.get<any[]>('/api/purchase/return-applies') });
  const { data: priceAdjs = [] } = useQuery({ queryKey: ['po-adjs', accountSet], queryFn: () => api.get<any[]>('/api/purchase/price-adjustments') });
  const { data: directShips = [] } = useQuery({ queryKey: ['po-direct', accountSet], queryFn: () => api.get<any[]>('/api/purchase/direct-ships') });
  const { data: gspRecords = [] } = useQuery({ queryKey: ['gsp-records', accountSet], queryFn: () => api.get<any[]>('/api/purchase/gsp-records') });
  const { data: suppliers = [] } = useQuery({ queryKey: ['suppliers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/suppliers') });
  const { data: customers = [] } = useQuery({ queryKey: ['customers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/customers') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: warehouses = [] } = useQuery({ queryKey: ['warehouses', accountSet], queryFn: () => api.get<any[]>('/api/mdm/warehouses') });
  const { data: batches = [] } = useQuery({ queryKey: ['batches', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batches') });

  const prodMap = new Map<string, any>(products.map((p: any) => [p.id, p]));
  const watchedItems: any[] = Form.useWatch('items', poForm) || [];
  const poTotals = watchedItems.reduce(
    (acc, it) => {
      const qty = Number(it?.qty || 0);
      const price = Number(it?.unit_price || 0);
      const disc = Number(it?.discount_rate ?? 100);
      const taxR = Number(it?.tax_rate ?? 13);
      const c = calcLineTax(qty, price, disc, taxR);
      return {
        qty: acc.qty + qty,
        cases: acc.cases + Number(it?.case_qty || 0),
        excl: acc.excl + c.amountExclTax,
        tax: acc.tax + c.taxAmount,
        discount: acc.discount + c.discountAmount,
        total: acc.total + c.lineAmount,
      };
    },
    { qty: 0, cases: 0, excl: 0, tax: 0, discount: 0, total: 0 },
  );

  const inspTotals = inspRows.reduce(
    (acc, r) => {
      const c = calcLineTax(Number(r.arrived_qty || 0), Number(r.unit_cost || 0), Number(r.discount_rate ?? 100), Number(r.tax_rate ?? 13));
      return {
        cases: acc.cases + Number(r.case_qty || 0),
        qty: acc.qty + Number(r.arrived_qty || 0),
        excl: acc.excl + c.amountExclTax,
        tax: acc.tax + c.taxAmount,
        total: acc.total + c.lineAmount,
      };
    },
    { cases: 0, qty: 0, excl: 0, tax: 0, total: 0 },
  );

  const refreshAll = () => {
    ['po-list', 'po-receipts', 'po-inspections', 'po-returns', 'po-rejections', 'po-ret-applies', 'po-adjs', 'po-direct', 'gsp-records', 'batches', 'alerts-summary', 'fin-ledger', 'price-mem'].forEach((k) =>
      qc.invalidateQueries({ queryKey: [k] }),
    );
  };

  const onSupplierChange = (supId: string) => {
    const sup = suppliers.find((s: any) => s.id === supId);
    if (sup) {
      poForm.setFieldsValue({
        supplier_contact: sup.sales_rep_name || sup.contact_name || undefined,
        supplier_phone: sup.sales_rep_phone || sup.contact_phone || undefined,
        pay_method: sup.pay_method || 'BANK',
      });
    }
  };

  const onPoProductChange = async (rowIdx: number, productId: string) => {
    const p = prodMap.get(productId);
    const items = [...(poForm.getFieldValue('items') || [])];
    if (p && items[rowIdx]) {
      items[rowIdx] = {
        ...items[rowIdx],
        unit_price: Number(p.purchase_price || items[rowIdx].unit_price || 0),
        tax_rate: Number(p.default_tax_rate ?? 13),
        discount_rate: items[rowIdx].discount_rate ?? 100,
      };
      poForm.setFieldsValue({ items });
    }
    const supId = poForm.getFieldValue('supplier_id');
    if (!supId || !productId) return;
    try {
      const mems = await api.get<any[]>(`/api/purchase/price-memory?supplier_id=${supId}&product_id=${productId}`, { silentError: true });
      if (mems.length > 0 && Number(mems[0].last_price) > 0) {
        const latest = [...(poForm.getFieldValue('items') || [])];
        if (latest[rowIdx]) {
          latest[rowIdx] = { ...latest[rowIdx], unit_price: Number(mems[0].last_price) };
          poForm.setFieldsValue({ items: latest });
          message.info(`已自动带出供商价格记忆最近成交价 ¥${mems[0].last_price}`);
        }
      }
    } catch {
      // ignore
    }
  };

  const exportDirectCsv = async () => {
    const res = await fetch('/api/purchase/direct-ships?format=csv', {
      headers: { Authorization: `Bearer ${token}`, 'X-Account-Set': accountSet },
    });
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a'); a.href = url; a.download = 'GSP_直调采购与查验记录.csv'; a.click();
    URL.revokeObjectURL(url);
  };

  const handlePrint = async (code: string, docId?: string) => {
    const data = await fetchRealPrintDoc(code, docId);
    if (data) setPrintDoc(data);
  };

  const openCreatePo = () => {
    setEditingPo(null);
    poForm.resetFields();
    const p0 = products[0];
    poForm.setFieldsValue({
      order_date: dayjs().format('YYYY-MM-DD'),
      expected_date: dayjs().add(3, 'day').format('YYYY-MM-DD'),
      warehouse_id: warehouses[0]?.id,
      pay_method: 'BANK',
      tax_type: '增值税专用发票',
      currency: 'CNY',
      exchange_rate: 1,
      prepay_amount: 0,
      items: [
        {
          product_id: p0?.id,
          qty: 10,
          case_qty: 1,
          pack_qty: 10,
          unit_price: Number(p0?.purchase_price || 18),
          discount_rate: 100,
          tax_rate: Number(p0?.default_tax_rate ?? 13),
        },
      ],
    });
    setPoOpen(true);
  };

  const openEditPo = (r: any) => {
    setEditingPo(r);
    poForm.setFieldsValue({
      supplier_id: r.supplier_id,
      warehouse_id: r.warehouse_id,
      order_date: r.order_date,
      expected_date: r.expected_date,
      delivery_address: r.delivery_address,
      supplier_contact: r.supplier_contact,
      supplier_phone: r.supplier_phone,
      pay_method: r.pay_method || 'BANK',
      tax_type: r.tax_type || '增值税专用发票',
      currency: r.currency || 'CNY',
      exchange_rate: Number(r.exchange_rate ?? 1),
      prepay_amount: Number(r.prepay_amount ?? 0),
      linked_so_no: r.linked_so_no,
      approver_name: r.approver_name,
      remark: r.remark,
      items: (r.items || []).map((i: any) => ({
        product_id: i.product_id,
        qty: Number(i.qty),
        case_qty: Number(i.case_qty ?? 0),
        pack_qty: Number(i.pack_qty ?? 0),
        unit_price: Number(i.unit_price),
        discount_rate: Number(i.discount_rate ?? 100),
        tax_rate: Number(i.tax_rate ?? 13),
        expected_batch_no: i.expected_batch_no,
        remark: i.remark,
      })),
    });
    setPoOpen(true);
  };

  const savePo = async () => {
    const v = await poForm.validateFields();
    const payload = {
      ...v,
      order_date: cleanDate(v.order_date),
      expected_date: cleanDate(v.expected_date),
    };
    if (editingPo) {
      await api.put(`/api/purchase/orders/${editingPo.id}`, payload);
      message.success('采购订单已更新');
    } else {
      await api.post('/api/purchase/orders', payload);
      message.success('采购订单草稿已创建');
    }
    setPoOpen(false);
    refreshAll();
  };

  const submitPo = async (id: string) => {
    try {
      const res = await api.post<{ message: string }>(`/api/purchase/orders/${id}/submit`);
      message.success(res.message);
      refreshAll();
    } catch (e: any) {
      if (e?.status === 422 && e?.details?.blockers) setLicenseErr(e);
    }
  };

  const voidPo = async (id: string) => {
    const res = await api.post<{ message: string }>(`/api/purchase/orders/${id}/void`, { reason: '采购列表人工取消作废' });
    message.success(res.message);
    refreshAll();
  };

  // 打开采购收货登记弹窗（替代静默直推）
  const openPushReceiptModal = (po: any) => {
    setRecTargetPo(po);
    recForm.resetFields();
    recForm.setFieldsValue({
      delivery_note_no: `DN-${dayjs().format('MMDDHHmm')}`,
      receipt_date: dayjs().format('YYYY-MM-DD'),
      warehouse_id: po.warehouse_id || warehouses[0]?.id,
      supplier_contact: po.supplier_contact,
      shipper_name: po.supplier_name,
      transport_mode: '常温厢式货车',
      transit_temp_ok: true,
    });
    setRecRows(
      (po.items || []).map((i: any) => ({
        po_item_id: i.id,
        product_name: i.product_name,
        spec: i.spec,
        reg_cert_no: i.reg_cert_no,
        arrived_qty: Math.max(0, Number(i.qty) - Number(i.received_qty || 0)) || Number(i.qty),
        rejected_qty: 0,
        reject_reason: '',
        batch_no: i.expected_batch_no || `LOT-${dayjs().format('YYMMDD')}`,
        serial_no: '',
        production_date: dayjs().format('YYYY-MM-DD'),
        expiry_date: dayjs().add(2, 'year').format('YYYY-MM-DD'),
        sterilization_batch: '',
        sterilization_date: '',
        sterilization_expiry: '',
        orig_reg_cert_no: i.reg_cert_no || '',
        udi_code: '',
        case_qty: Number(i.case_qty || 0),
        tax_rate: Number(i.tax_rate ?? 13),
        remark: i.remark || '',
      })),
    );
  };

  const confirmPushReceipt = async () => {
    if (!recTargetPo) return;
    const h = await recForm.validateFields();
    const payload = {
      ...h,
      receipt_date: cleanDate(h.receipt_date),
      ship_depart_time: h.ship_depart_time ? dayjs(h.ship_depart_time).toISOString() : undefined,
      arrive_time: h.arrive_time ? dayjs(h.arrive_time).toISOString() : undefined,
      items: recRows.map((r) => ({
        po_item_id: r.po_item_id,
        arrived_qty: Number(r.arrived_qty || 0),
        rejected_qty: Number(r.rejected_qty || 0),
        reject_reason: r.reject_reason || undefined,
        batch_no: r.batch_no || undefined,
        serial_no: r.serial_no || undefined,
        production_date: cleanDate(r.production_date),
        expiry_date: cleanDate(r.expiry_date),
        sterilization_batch: r.sterilization_batch || undefined,
        sterilization_date: cleanDate(r.sterilization_date),
        sterilization_expiry: cleanDate(r.sterilization_expiry),
        orig_reg_cert_no: r.orig_reg_cert_no || undefined,
        udi_code: r.udi_code || undefined,
        case_qty: Number(r.case_qty || 0),
        tax_rate: Number(r.tax_rate ?? 13),
        remark: r.remark || undefined,
      })),
    };
    const res = await api.post<{ message: string }>(`/api/purchase/orders/${recTargetPo.id}/push-receipt`, payload);
    message.success(res.message);
    setRecTargetPo(null);
    refreshAll();
  };

  const openInspect = (rec: any) => {
    setInspReceipt(rec);
    coldForm.resetFields();
    coldForm.setFieldsValue({
      inspect_date: dayjs().format('YYYY-MM-DD'),
      warehouse_id: rec.warehouse_id || warehouses[0]?.id,
      delivery_note_no: rec.delivery_note_no,
      supplier_contact: rec.supplier_contact,
      pay_method: 'BANK',
      tax_type: '增值税专用发票',
      currency: 'CNY',
      exchange_rate: 1,
      cash_paid: 0,
      is_cold_chain: false,
      shipper_name: rec.shipper_name || rec.supplier_name,
      ship_origin: rec.ship_origin,
      carrier_name: rec.carrier_name,
      transport_mode: rec.transport_mode || '常温厢式货车',
      transport_equipment: rec.transport_equipment,
      temp_control_mode: rec.temp_control_mode,
      ship_temp_c: rec.ship_temp_c != null ? Number(rec.ship_temp_c) : undefined,
      arrival_temp_c: rec.arrival_temp_c != null ? Number(rec.arrival_temp_c) : undefined,
      transit_temp_note: rec.transit_temp_note,
      transit_temp_ok: rec.transit_temp_ok ?? true,
    });
    setInspRows(
      (rec.items || []).map((it: any) => {
        const p = prodMap.get(it.product_id);
        return {
          receipt_item_id: it.id,
          product_id: it.product_id,
          product_name: it.product_name,
          spec: it.spec || p?.spec,
          reg_cert_no: it.orig_reg_cert_no || it.reg_cert_no || p?.reg_cert_no || '',
          batch_no: it.batch_no || `LOT-${dayjs().format('YYMMDD')}`,
          serial_no: it.serial_no || '',
          production_date: it.production_date || dayjs().format('YYYY-MM-DD'),
          expiry_date: it.expiry_date || dayjs().add(2, 'year').format('YYYY-MM-DD'),
          sterilization_batch: it.sterilization_batch || '',
          sterilization_date: it.sterilization_date || '',
          sterilization_expiry: it.sterilization_expiry || '',
          orig_reg_cert_no: it.orig_reg_cert_no || it.reg_cert_no || p?.reg_cert_no || '',
          udi_code: it.udi_code || '',
          bin_code: p?.default_bin_code || '',
          case_qty: Number(it.case_qty || 0),
          sample_qty: 0,
          rejected_qty: Number(it.rejected_qty || 0),
          unit_cost: Number(it.unit_price || 0),
          discount_rate: 100,
          tax_rate: Number(it.tax_rate ?? p?.default_tax_rate ?? 13),
          suggested_sale_price: Number(p?.sale_price || 0),
          arrived_qty: Number(it.arrived_qty),
          qualified_qty: Number(it.arrived_qty),
          unqualified_qty: 0,
          appearance_ok: true,
          label_ok: true,
          manual_ok: true,
          cert_ok: true,
          delivery_note_ok: true,
          unqualified_reason: '',
          disposition: '',
          remark: it.remark || '',
        };
      }),
    );
  };

  const submitInspect = async () => {
    if (!inspReceipt) return;
    const h = await coldForm.validateFields();
    const res = await api.post<{ message: string; near_expiry_warnings?: string[] }>(
      `/api/purchase/receipts/${inspReceipt.id}/inspect`,
      {
        ...h,
        inspect_date: cleanDate(h.inspect_date),
        due_settle_date: cleanDate(h.due_settle_date),
        items: inspRows.map((r) => ({
          receipt_item_id: r.receipt_item_id,
          product_id: r.product_id,
          batch_no: r.batch_no,
          serial_no: r.serial_no || undefined,
          sterilization_batch: r.sterilization_batch || undefined,
          sterilization_date: cleanDate(r.sterilization_date),
          sterilization_expiry: cleanDate(r.sterilization_expiry),
          orig_reg_cert_no: r.orig_reg_cert_no || undefined,
          udi_code: r.udi_code || undefined,
          bin_code: r.bin_code || undefined,
          production_date: cleanDate(r.production_date),
          expiry_date: r.expiry_date,
          unit_cost: Number(r.unit_cost || 0),
          discount_rate: Number(r.discount_rate ?? 100),
          tax_rate: Number(r.tax_rate ?? 13),
          suggested_sale_price: Number(r.suggested_sale_price || 0),
          case_qty: Number(r.case_qty || 0),
          sample_qty: Number(r.sample_qty || 0),
          rejected_qty: Number(r.rejected_qty || 0),
          arrived_qty: Number(r.arrived_qty || 0),
          qualified_qty: Number(r.qualified_qty || 0),
          unqualified_qty: Number(r.unqualified_qty || 0),
          appearance_ok: !!r.appearance_ok,
          label_ok: !!r.label_ok,
          manual_ok: !!r.manual_ok,
          cert_ok: !!r.cert_ok,
          delivery_note_ok: !!r.delivery_note_ok,
          unqualified_reason: r.unqualified_reason || undefined,
          disposition: r.disposition || undefined,
          remark: r.remark || undefined,
        })),
      },
    );
    message.success(res.message);
    if (res.near_expiry_warnings?.length) {
      Modal.warning({ title: '近效期入库提醒', content: res.near_expiry_warnings.join('\n') });
    }
    setInspReceipt(null);
    refreshAll();
  };

  const createReturn = async () => {
    const v = await retForm.validateFields();
    const res = await api.post<{ message: string }>('/api/purchase/returns', {
      supplier_id: v.supplier_id,
      warehouse_id: v.warehouse_id,
      pay_method: v.pay_method,
      freight_amount: Number(v.freight_amount || 0),
      refund_now: Number(v.refund_now || 0),
      reviewer_name: v.reviewer_name,
      transport_equipment: v.transport_equipment,
      temp_record: v.temp_record,
      reason: v.reason,
      items: (v.items || []).map((it: any) => ({
        batch_id: it.batch_id,
        return_qty: Number(it.return_qty),
        reason: it.reason || v.reason,
      })),
    });
    message.success(res.message);
    setRetOpen(false);
    refreshAll();
  };

  const exportCsv = async () => {
    const res = await fetch('/api/purchase/gsp-records?format=csv', {
      headers: { Authorization: `Bearer ${token}`, 'X-Account-Set': accountSet },
    });
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url; a.download = 'GSP_采购查验入库台账.csv'; a.click();
    URL.revokeObjectURL(url);
  };

  const updateRecRow = (idx: number, patch: Record<string, any>) => {
    setRecRows((prev) => prev.map((r, i) => (i === idx ? { ...r, ...patch } : r)));
  };

  const updateInspRow = (idx: number, patch: Record<string, any>) => {
    setInspRows((prev) => prev.map((r, i) => (i === idx ? { ...r, ...patch } : r)));
  };

  const pendingReceiptsCount = receipts.filter((r: any) => r.status === 'PENDING_INSPECT').length;
  const approvedPoCount = orders.filter((o: any) => o.status === 'APPROVED').length;
  const poTotalAmount = orders.reduce((s: number, o: any) => s + Number(o.total_amount || 0), 0);

  return (
    <>
      <PageHeader
        icon={<ShoppingCartOutlined />}
        title="采购全链路与进货查验中枢"
        subtitle="采购订单审批通过后点击「收货登记」，收货后在「进货查验验收」自动按合格/不合格分区入库"
        tags={[{ label: 'QR-007 / QR-036 / QR-046', color: 'cyan' }, { label: 'JSLJ · JTSQ · JHBT', color: 'blue' }]}
        extra={
          <>
            <Button icon={<ReloadOutlined />} onClick={refreshAll}>刷新</Button>
            <Button type="primary" icon={<PlusOutlined />} onClick={openCreatePo}>新建采购订单(多行)</Button>
          </>
        }
      />

      <KpiStrip
        style={{ marginBottom: 14 }}
        items={[
          { key: 'orders', label: '采购订单总数', value: orders.length, suffix: '张', hint: `已批准待收 ${approvedPoCount} 张`, tone: 'primary', onClick: () => setActiveTab('orders') },
          { key: 'amount', label: '采购订单总额', value: `¥${poTotalAmount.toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`, hint: '不含作废逻辑外汇总', tone: 'teal', onClick: () => setActiveTab('orders') },
          { key: 'receipts', label: '采购收货单', value: receipts.length, suffix: '张', hint: pendingReceiptsCount > 0 ? `待查验验收 ${pendingReceiptsCount} 张` : '全部已验收', tone: pendingReceiptsCount > 0 ? 'warning' : 'success', onClick: () => setActiveTab('receipts') },
          { key: 'inspections', label: '进货查验验收单', value: inspections.length, suffix: '张', hint: 'QR-007 分区入库完成', tone: 'success', onClick: () => setActiveTab('inspections') },
          { key: 'returns', label: '退货 / 拒收单', value: returns.length + rejections.length, suffix: '张', hint: `退货 ${returns.length} · 拒收 ${rejections.length}`, tone: returns.length + rejections.length > 0 ? 'danger' : 'neutral', onClick: () => setActiveTab('returns') },
        ]}
      />

      <Card style={{ borderRadius: 12, borderColor: '#e5e9f0' }}>
        <FlowStepper
          activeKey={activeTab}
          onSelect={setActiveTab}
          style={{ marginBottom: 12 }}
          steps={[
            { key: 'orders', stepNo: '01', label: '采购订单', subtitle: 'QR-036 下单/审批', count: orders.length, countTone: approvedPoCount > 0 ? 'primary' : 'default' },
            { key: 'receipts', stepNo: '02', label: '采购收货', subtitle: '到货登记/冷链', count: receipts.length, countTone: pendingReceiptsCount > 0 ? 'warning' : 'success' },
            { key: 'inspections', stepNo: '03', label: '进货查验入库', subtitle: 'QR-007 合格分区', count: inspections.length, countTone: 'success' },
            { key: 'returns', stepNo: '04', label: '采购退货', subtitle: 'QR-046 退厂出库', count: returns.length },
            { key: 'rejections', stepNo: '05', label: '拒收 / 异常', subtitle: 'JSLJ 来货拒收', count: rejections.length, countTone: rejections.length > 0 ? 'danger' : 'default' },
            { key: 'direct', stepNo: '06', label: '直调采购', subtitle: 'GSPJL209/210', count: directShips.length },
            { key: 'gsp', stepNo: '07', label: 'GSP 购进台账', subtitle: '合规记录导出', count: gspRecords.length },
          ]}
        />
        <Tabs
          activeKey={activeTab}
          onChange={setActiveTab}
          items={[
          {
            key: 'orders',
            label: `采购订单 QR-036（${orders.length}）`,
            children: (
              <Table
                rowKey="id"
                dataSource={orders}
                scroll={{ x: 1320 }}
                expandable={{
                  expandedRowRender: (r) => (
                    <div style={{ background: '#f8fafc', padding: 12, borderRadius: 8 }}>
                      <Descriptions size="small" column={4} style={{ marginBottom: 10 }}>
                        <Descriptions.Item label="仓库">{r.warehouse_name || '-'}</Descriptions.Item>
                        <Descriptions.Item label="交货日期">{r.expected_date || '-'}</Descriptions.Item>
                        <Descriptions.Item label="交货地点">{r.delivery_address || '-'}</Descriptions.Item>
                        <Descriptions.Item label="结算/税种">{r.pay_method} / {r.tax_type}</Descriptions.Item>
                        <Descriptions.Item label="供商业务员">{r.supplier_contact || '-'} {r.supplier_phone || ''}</Descriptions.Item>
                        <Descriptions.Item label="币别/汇率">{r.currency} / {r.exchange_rate}</Descriptions.Item>
                        <Descriptions.Item label="预付款">¥{r.prepay_amount ?? 0}</Descriptions.Item>
                        <Descriptions.Item label="已收金额">¥{r.received_amount ?? 0}</Descriptions.Item>
                        <Descriptions.Item label="关联销售单">{r.linked_so_no || '-'}</Descriptions.Item>
                        <Descriptions.Item label="期间">{r.period_code || '-'}</Descriptions.Item>
                        <Descriptions.Item label="审批人">{r.approver_name || '-'}</Descriptions.Item>
                        <Descriptions.Item label="备注">{r.remark || '-'}</Descriptions.Item>
                      </Descriptions>
                      <Table
                        size="small"
                        pagination={false}
                        rowKey="id"
                        scroll={{ x: 1200 }}
                        dataSource={r.items || []}
                        columns={[
                          { title: '编码', dataIndex: 'product_code', width: 95 },
                          { title: '器械名称', dataIndex: 'product_name', width: 165 },
                          { title: '规格/型号', width: 130, render: (_: any, i: any) => [i.spec, i.model].filter(Boolean).join(' / ') || '-' },
                          { title: '注册证号', dataIndex: 'reg_cert_no', width: 150, ellipsis: true },
                          { title: '数量/件数', width: 105, render: (_: any, i: any) => `${i.qty} / ${i.case_qty ?? 0}件` },
                          { title: '已收', dataIndex: 'received_qty', width: 70 },
                          { title: '含税单价', dataIndex: 'unit_price', width: 90, render: (v: any) => `¥${v}` },
                          { title: '扣率%/税率%', width: 105, render: (_: any, i: any) => `${i.discount_rate ?? 100}% / ${i.tax_rate ?? 13}%` },
                          { title: '不含税额', dataIndex: 'amount_excl_tax', width: 95, render: (v: any) => `¥${v ?? 0}` },
                          { title: '税额', dataIndex: 'tax_amount', width: 85, render: (v: any) => `¥${v ?? 0}` },
                          { title: '价税合计', dataIndex: 'line_amount', width: 95, render: (v: any) => <strong>¥{v}</strong> },
                          { title: '预计批号', dataIndex: 'expected_batch_no', width: 110 },
                        ]}
                      />
                    </div>
                  ),
                }}
                columns={[
                  { title: '采购单号', dataIndex: 'po_no', width: 160, fixed: 'left', render: (v) => <Tag color="cyan">{v}</Tag> },
                  { title: '供应商', dataIndex: 'supplier_name', width: 190, ellipsis: true },
                  { title: '仓库', dataIndex: 'warehouse_name', width: 110 },
                  { title: '日期', dataIndex: 'order_date', width: 105 },
                  { title: '数量/件数', width: 105, render: (_, r) => `${r.total_qty ?? 0} / ${r.total_cases ?? 0}` },
                  { title: '不含税额', dataIndex: 'subtotal_excl_tax', width: 105, render: (v) => `¥${v ?? 0}` },
                  { title: '税额', dataIndex: 'total_tax', width: 90, render: (v) => `¥${v ?? 0}` },
                  { title: '价税合计', dataIndex: 'total_amount', width: 110, render: (v) => <strong>¥{v}</strong> },
                  { title: '状态', dataIndex: 'status', width: 105, render: (v) => <Tag color={v === 'APPROVED' ? 'green' : v === 'RECEIVED' ? 'blue' : v === 'VOID' ? 'red' : 'default'}>{v}</Tag> },
                  { title: '采购员', dataIndex: 'buyer_name', width: 80 },
                  {
                    title: '操作', width: 270, fixed: 'right',
                    render: (_, r) => (
                      <Space size={2}>
                        {['DRAFT', 'RETURNED', 'REJECTED'].includes(r.status) && (
                          <>
                            <Button type="link" size="small" icon={<EditOutlined />} onClick={() => openEditPo(r)}>编辑</Button>
                            <Button type="link" size="small" onClick={() => submitPo(r.id)}>提交</Button>
                          </>
                        )}
                        {r.status === 'APPROVED' && (
                          <Button type="link" size="small" icon={<ArrowRightOutlined />} onClick={() => openPushReceiptModal(r)}>收货登记</Button>
                        )}
                        {!['RECEIVED', 'VOID'].includes(r.status) && (
                          <Popconfirm title="确认作废该采购订单？" onConfirm={() => voidPo(r.id)}>
                            <Button type="link" size="small" danger icon={<DeleteOutlined />}>作废</Button>
                          </Popconfirm>
                        )}
                        <Button type="link" size="small" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-036', r.id)}>打印</Button>
                        <DocFlowButton docType="PURCHASE_ORDER" docId={r.id} docNo={r.po_no} title="采购订单" />
                      </Space>
                    ),
                  },
                ]}
              />
            ),
          },
          {
            key: 'receipts',
            label: `采购收货（${receipts.length}）`,
            children: (
              <Table
                rowKey="id"
                dataSource={receipts}
                scroll={{ x: 1150 }}
                expandable={{
                  expandedRowRender: (r) => (
                    <div style={{ background: '#f8fafc', padding: 12, borderRadius: 8 }}>
                      <Descriptions size="small" column={4} style={{ marginBottom: 8 }}>
                        <Descriptions.Item label="发货单位">{r.shipper_name || '-'}</Descriptions.Item>
                        <Descriptions.Item label="发货地点">{r.ship_origin || '-'}</Descriptions.Item>
                        <Descriptions.Item label="承运单位">{r.carrier_name || '-'}</Descriptions.Item>
                        <Descriptions.Item label="运输方式/设备">{r.transport_mode || '-'} / {r.transport_equipment || '-'}</Descriptions.Item>
                        <Descriptions.Item label="温控方式">{r.temp_control_mode || '-'}</Descriptions.Item>
                        <Descriptions.Item label="发运/到货温度">{r.ship_temp_c ?? '-'}℃ / {r.arrival_temp_c ?? '-'}℃</Descriptions.Item>
                        <Descriptions.Item label="在途温控状态">{r.transit_temp_ok ? '合规' : '异常'} {r.transit_temp_note || ''}</Descriptions.Item>
                        <Descriptions.Item label="备注">{r.remark || '-'}</Descriptions.Item>
                      </Descriptions>
                      <Table
                        size="small"
                        pagination={false}
                        rowKey="id"
                        dataSource={r.items || []}
                        columns={[
                          { title: '器械', dataIndex: 'product_name' },
                          { title: '批号/序列号', render: (_: any, i: any) => [i.batch_no, i.serial_no].filter(Boolean).join(' / ') || '-' },
                          { title: '生产/效期', render: (_: any, i: any) => `${i.production_date || '-'} ~ ${i.expiry_date || '-'}` },
                          { title: '灭菌批号', dataIndex: 'sterilization_batch' },
                          { title: 'UDI', dataIndex: 'udi_code', ellipsis: true },
                          { title: '到货/拒收', render: (_: any, i: any) => `${i.arrived_qty} / ${i.rejected_qty}` },
                          { title: '件数', dataIndex: 'case_qty' },
                        ]}
                      />
                    </div>
                  ),
                }}
                columns={[
                  { title: '收货单号', dataIndex: 'receipt_no', width: 160, render: (v) => <Tag>{v}</Tag> },
                  { title: '关联 PO', dataIndex: 'po_no', width: 150 },
                  { title: '供应商', dataIndex: 'supplier_name', width: 185, ellipsis: true },
                  { title: '仓库', dataIndex: 'warehouse_name', width: 105 },
                  { title: '随货单号', dataIndex: 'delivery_note_no', width: 130 },
                  { title: '温度(发/到)', width: 110, render: (_, r) => `${r.ship_temp_c ?? '-'} / ${r.arrival_temp_c ?? '-'}℃` },
                  { title: '状态', dataIndex: 'status', width: 105, render: (v) => <Tag color={v === 'INSPECTED' ? 'green' : 'gold'}>{v === 'INSPECTED' ? '已验收' : '待验收'}</Tag> },
                  { title: '收货人', dataIndex: 'receiver_name', width: 85 },
                  {
                    title: '操作', width: 205,
                    render: (_, r) => (
                      <Space size={2}>
                        {r.status === 'PENDING_INSPECT' && (
                          <Button type="link" size="small" icon={<ArrowRightOutlined />} onClick={() => openInspect(r)}>冷链/进货查验</Button>
                        )}
                        <DocFlowButton docType="PURCHASE_RECEIPT" docId={r.id} docNo={r.receipt_no} title="采购收货单" />
                      </Space>
                    ),
                  },
                ]}
              />
            ),
          },
          {
            key: 'inspections',
            label: `进货查验验收 QR-007（${inspections.length}）`,
            children: (
              <Table
                rowKey="id"
                dataSource={inspections}
                scroll={{ x: 1280 }}
                expandable={{
                  expandedRowRender: (r) => (
                    <div style={{ background: '#f8fafc', padding: 12, borderRadius: 8 }}>
                      <Descriptions size="small" column={4} style={{ marginBottom: 8 }}>
                        <Descriptions.Item label="随货同行单">{r.delivery_note_no || '-'}</Descriptions.Item>
                        <Descriptions.Item label="发票号">{r.invoice_no || '-'}</Descriptions.Item>
                        <Descriptions.Item label="结算/现付">{r.pay_method} / ¥{r.cash_paid ?? 0}</Descriptions.Item>
                        <Descriptions.Item label="复核人">{r.reviewer_name || '-'}</Descriptions.Item>
                        <Descriptions.Item label="发货单位/地">{r.shipper_name || '-'} / {r.ship_origin || '-'}</Descriptions.Item>
                        <Descriptions.Item label="承运/设备">{r.carrier_name || '-'} / {r.transport_equipment || '-'}</Descriptions.Item>
                        <Descriptions.Item label="温控方式/状态">{r.temp_control_mode || '-'} / {r.temp_control_status || '-'}</Descriptions.Item>
                        <Descriptions.Item label="备注">{r.remark || '-'}</Descriptions.Item>
                      </Descriptions>
                      <Table
                        size="small"
                        pagination={false}
                        rowKey="id"
                        scroll={{ x: 1200 }}
                        dataSource={r.items || []}
                        columns={[
                          { title: '器械', dataIndex: 'product_name', width: 150 },
                          { title: '批号/序列号', width: 135, render: (_: any, i: any) => [i.batch_no, i.serial_no].filter(Boolean).join('/') },
                          { title: '灭菌批号/效期', width: 150, render: (_: any, i: any) => [i.sterilization_batch, i.sterilization_expiry].filter(Boolean).join(' / ') || '-' },
                          { title: '原注册证号', dataIndex: 'orig_reg_cert_no', width: 140, ellipsis: true },
                          { title: '货位', dataIndex: 'bin_code', width: 75 },
                          { title: '抽样/合格/不合格/拒收', width: 150, render: (_: any, i: any) => `${i.sample_qty ?? 0} / ${i.qualified_qty} / ${i.unqualified_qty} / ${i.rejected_qty ?? 0}` },
                          { title: '税额/含税额', width: 130, render: (_: any, i: any) => `¥${i.tax_amount ?? 0} / ¥${i.line_amount ?? 0}` },
                          { title: '5项GSP', width: 155, render: (_: any, i: any) => (
                            <Space size={2} wrap>
                              <Tag color={i.appearance_ok ? 'green' : 'red'}>外</Tag>
                              <Tag color={i.label_ok ? 'green' : 'red'}>标</Tag>
                              <Tag color={i.manual_ok ? 'green' : 'red'}>说</Tag>
                              <Tag color={i.cert_ok ? 'green' : 'red'}>证</Tag>
                              <Tag color={i.delivery_note_ok ? 'green' : 'red'}>单</Tag>
                            </Space>
                          ) },
                          { title: '处置', dataIndex: 'disposition', width: 100 },
                        ]}
                      />
                    </div>
                  ),
                }}
                columns={[
                  { title: '验收单号', dataIndex: 'inspect_no', width: 160, render: (v) => <Tag color="blue">{v}</Tag> },
                  { title: '来源收货单', dataIndex: 'receipt_no', width: 150 },
                  { title: '供应商', dataIndex: 'supplier_name', width: 185, ellipsis: true },
                  { title: '冷链记录', width: 115, render: (_, r) => r.is_cold_chain ? <Tag color={r.transit_temp_ok ? 'cyan' : 'red'}>冷链 {r.arrival_temp_c ?? '-'}℃</Tag> : <Tag>常温</Tag> },
                  { title: '不含税/税额', width: 140, render: (_, r) => `¥${r.subtotal_excl_tax ?? 0} / ¥${r.total_tax ?? 0}` },
                  { title: '价税合计', dataIndex: 'total_amount', width: 105, render: (v) => <strong>¥{v ?? 0}</strong> },
                  { title: '总体结论', dataIndex: 'overall_result', width: 105, render: (v) => <Tag color={v === 'QUALIFIED' ? 'green' : v === 'PARTIAL' ? 'orange' : 'red'}>{v}</Tag> },
                  { title: '验收员', dataIndex: 'inspector_name', width: 85 },
                  { title: '操作', width: 150, render: (_, r) => (
                    <Space size={2}>
                      <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-007', r.id)}>QR-007</Button>
                      <DocFlowButton docType="PURCHASE_INSPECTION" docId={r.id} docNo={r.inspect_no} title="进货查验验收单" />
                    </Space>
                  ) },
                ]}
              />
            ),
          },
          {
            key: 'returns',
            label: `采购退货 QR-046（${returns.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button
                    type="primary"
                    icon={<PlusOutlined />}
                    onClick={() => {
                      retForm.resetFields();
                      retForm.setFieldsValue({
                        warehouse_id: warehouses[0]?.id,
                        pay_method: 'BANK',
                        freight_amount: 0,
                        refund_now: 0,
                        items: [{ return_qty: 1 }],
                      });
                      setRetOpen(true);
                    }}
                  >
                    新建采购退货(多行)
                  </Button>
                </div>
                <Table
                  rowKey="id"
                  dataSource={returns}
                  expandable={{
                    expandedRowRender: (r) => (
                      <Table
                        size="small"
                        pagination={false}
                        rowKey="id"
                        dataSource={r.items || []}
                        columns={[
                          { title: '器械', dataIndex: 'product_name' },
                          { title: '批号', dataIndex: 'batch_no' },
                          { title: '退货数', dataIndex: 'return_qty' },
                          { title: '单价', dataIndex: 'unit_cost', render: (v) => `¥${v}` },
                          { title: '金额', dataIndex: 'line_amount', render: (v) => `¥${v}` },
                          { title: '原因', dataIndex: 'reason' },
                        ]}
                      />
                    ),
                  }}
                  columns={[
                    { title: '退货单号', dataIndex: 'return_no', width: 160, render: (v) => <Tag color="volcano">{v}</Tag> },
                    { title: '供应商', dataIndex: 'supplier_name' },
                    { title: '仓库', dataIndex: 'warehouse_name', width: 105 },
                    { title: '退货日期', dataIndex: 'return_date', width: 110 },
                    { title: '退货金额', dataIndex: 'total_amount', width: 105, render: (v) => `¥${v}` },
                    { title: '运费/现退', width: 125, render: (_, r) => `¥${r.freight_amount ?? 0} / ¥${r.refund_now ?? 0}` },
                    { title: '温控', dataIndex: 'temp_record', width: 100 },
                    { title: '复核/经办', width: 120, render: (_, r) => `${r.reviewer_name || '-'} / ${r.operator_name}` },
                    { title: '操作', width: 150, render: (_, r) => (
                      <Space size={2}>
                        <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-046', r.id)}>QR-046</Button>
                        <DocFlowButton docType="PURCHASE_RETURN" docId={r.id} docNo={r.return_no} title="采购退货单" />
                      </Space>
                    ) },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'rejections',
            label: `采购拒收 JSLJ（${rejections.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}><Button danger icon={<PlusOutlined />} onClick={() => { rejForm.resetFields(); rejForm.setFieldsValue({ reject_qty: 1, unit_price: 18 }); setRejOpen(true); }}>登记采购拒收</Button></div>
                <Table rowKey={(r, i) => `${r.id}-${i}`} size="small" dataSource={rejections} scroll={{ x: 1050 }} columns={[
                  { title: '拒收单号', dataIndex: 'reject_no', render: (v) => <Tag color="red">{v}</Tag> },
                  { title: '关联PO', dataIndex: 'po_no' },
                  { title: '供应商', dataIndex: 'supplier_name' }, { title: '器械', dataIndex: 'product_name' },
                  { title: '批号/灭菌批', render: (_: any, r: any) => [r.batch_no, r.sterilization_batch].filter(Boolean).join(' / ') || '-' },
                  { title: '注册证号', dataIndex: 'reg_cert_no', ellipsis: true },
                  { title: '拒收数', dataIndex: 'reject_qty' }, { title: '处置建议', dataIndex: 'disposal_suggestion' },
                  { title: '原因', dataIndex: 'reason' }, { title: '验收员/经办', render: (_: any, r: any) => `${r.inspector_name || '-'}/${r.handler_name}` },
                  { title: '流程', width: 75, render: (_: any, r: any) => <DocFlowButton docType="PURCHASE_REJECTION" docId={r.id} docNo={r.reject_no} title="采购拒收单" /> },
                ]} />
              </>
            ),
          },
          {
            key: 'ret-applies',
            label: `退回申请 JTSQ（${purRetApplies.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}><Button type="primary" icon={<PlusOutlined />} onClick={() => { rtaForm.resetFields(); rtaForm.setFieldsValue({ return_qty: 1 }); setRtaOpen(true); }}>新建采购退回申请</Button></div>
                <Table rowKey={(r, i) => `${r.id}-${i}`} size="small" dataSource={purRetApplies} columns={[
                  { title: '申请单号', dataIndex: 'apply_no', render: (v) => <Tag color="orange">{v}</Tag> },
                  { title: '供应商', dataIndex: 'supplier_name' }, { title: '批号', dataIndex: 'batch_no' },
                  { title: '数量', dataIndex: 'return_qty' }, { title: '原因', dataIndex: 'reason' },
                  { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'CONVERTED' ? 'green' : v === 'APPROVED' ? 'blue' : 'default'}>{v}</Tag> },
                  { title: '操作', render: (_, r) => (
                    <Space size={4}>
                      {['DRAFT', 'RETURNED'].includes(r.status) && <Button size="small" type="link" onClick={async () => { const res = await api.post<{ message: string }>(`/api/purchase/return-applies/${r.id}/submit`); message.success(res.message); refreshAll(); }}>提交审批</Button>}
                      {r.status === 'APPROVED' && <Button size="small" type="link" onClick={async () => { const res = await api.post<{ message: string }>(`/api/purchase/return-applies/${r.id}/push-return`); message.success(res.message); refreshAll(); }}>下推采购退货扣库</Button>}
                      <DocFlowButton docType="PURCHASE_RETURN_APPLY" docId={r.id} docNo={r.apply_no} title="采购退回申请" />
                    </Space>
                  ) },
                ]} />
              </>
            ),
          },
          {
            key: 'adjs',
            label: `采购退补单 JHBT（${priceAdjs.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}><Button type="primary" icon={<PlusOutlined />} onClick={() => { adjForm.resetFields(); adjForm.setFieldsValue({ adj_type: 'REBATE', qty: 1, diff_price: 50 }); setAdjOpen(true); }}>新建退补单(调应付)</Button></div>
                <Table rowKey="id" size="small" dataSource={priceAdjs} columns={[
                  { title: '退补单号', dataIndex: 'adj_no', render: (v) => <Tag color="purple">{v}</Tag> },
                  { title: '供应商', dataIndex: 'supplier_name' },
                  { title: '类型', dataIndex: 'adj_type', render: (v) => <Tag color={v === 'REBATE' ? 'green' : 'red'}>{v === 'REBATE' ? '退差(减应付)' : '补差(加应付)'}</Tag> },
                  { title: '差额总额', dataIndex: 'total_diff_amount', render: (v) => `¥${v}` },
                  { title: '日期', dataIndex: 'adj_date' }, { title: '经办', dataIndex: 'operator_name' }, { title: '备注', dataIndex: 'remark' },
                  { title: '流程', width: 75, render: (_: any, r: any) => <DocFlowButton docType="PURCHASE_PRICE_ADJ" docId={r.id} docNo={r.adj_no} title="采购退补单" /> },
                ]} />
              </>
            ),
          },
          {
            key: 'direct',
            label: `直调采购查验 GSPJL209/210（${directShips.length}）`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { dsForm.resetFields(); dsForm.setFieldsValue({ qty: 1, purchase_price: 100, sales_price: 150, inspect_result: 'QUALIFIED', expiry_date: '2028-12-31' }); setDsOpen(true); }}>登记直调采购查验</Button>
                  <Button icon={<DownloadOutlined />} onClick={exportDirectCsv}>导出 CSV</Button>
                </Space>
                <Table rowKey="id" size="small" dataSource={directShips} scroll={{ x: 1180 }} columns={[
                  { title: '直调单号', dataIndex: 'direct_no', render: (v) => <Tag color="geekblue">{v}</Tag> },
                  { title: '供货商', dataIndex: 'supplier_name' }, { title: '终端客户', dataIndex: 'customer_name' },
                  { title: '器械', dataIndex: 'product_name' },
                  { title: '批号/灭菌批', render: (_: any, r: any) => [r.batch_no, r.sterilization_batch].filter(Boolean).join(' / ') },
                  { title: '注册证号', dataIndex: 'reg_cert_no', ellipsis: true },
                  { title: '数量', dataIndex: 'qty' },
                  { title: '温度(发/到)', render: (_: any, r: any) => `${r.ship_temp_c ?? '-'}/${r.arrival_temp_c ?? '-'}℃` },
                  { title: '签收人', dataIndex: 'signer_name' },
                  { title: '结论', dataIndex: 'inspect_result', render: (v) => <Tag color={v === 'QUALIFIED' ? 'green' : 'red'}>{v}</Tag> },
                  { title: '查验员', dataIndex: 'inspector_name' },
                  { title: '流程', width: 75, render: (_: any, r: any) => <DocFlowButton docType="DIRECT_SHIP" docId={r.id} docNo={r.direct_no} title="直调采购单" /> },
                ]} />
              </>
            ),
          },
          {
            key: 'gsp',
            label: 'GSP 采验入台账',
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button icon={<DownloadOutlined />} onClick={exportCsv}>导出 GSP 台账 CSV</Button>
                </div>
                <Table
                  rowKey={(r, i) => `${r.inspect_no}-${r.batch_no}-${i}`}
                  dataSource={gspRecords}
                  scroll={{ x: 1250 }}
                  columns={[
                    { title: '验收单号', dataIndex: 'inspect_no', width: 155 },
                    { title: '日期', dataIndex: 'inspect_date', width: 105 },
                    { title: '供应商', dataIndex: 'supplier_name', width: 170 },
                    { title: '器械名称', dataIndex: 'product_name', width: 170 },
                    { title: '批号', dataIndex: 'batch_no', width: 125 },
                    { title: '灭菌批号', dataIndex: 'sterilization_batch', width: 115 },
                    { title: '注册证号', dataIndex: 'reg_cert_no', width: 150, ellipsis: true },
                    { title: '有效期至', dataIndex: 'expiry_date', width: 105 },
                    { title: '合格', dataIndex: 'qualified_qty', width: 70 },
                    { title: '不合格', dataIndex: 'unqualified_qty', width: 70 },
                    { title: '结论', dataIndex: 'conclusion', width: 95 },
                    { title: '验收员', dataIndex: 'inspector_name', width: 85 },
                  ]}
                />
              </>
            ),
          },
        ]}
      />

      {/* 1. 全高宽屏采购订单抽屉（渐进披露 + 吸底实时合计） */}
      <DocumentDrawer
        open={poOpen}
        onClose={() => setPoOpen(false)}
        width={1180}
        title={editingPo ? `编辑采购订单 (${editingPo.po_no})` : '新建采购订单'}
        subtitle="自动带出供商业务员、参考价与默认税率；扩展商务/税务字段可按需展开"
        statusTag={{ label: editingPo ? editingPo.status : 'QR-036 · 草稿', color: editingPo ? 'blue' : 'cyan' }}
        footerSummary={
          <Space size={18} wrap>
            <span>总数量：<strong>{poTotals.qty}</strong></span>
            <span>总件数：<strong>{poTotals.cases}</strong></span>
            <span>折扣额：<strong>¥{poTotals.discount.toFixed(2)}</strong></span>
            <span>不含税：<strong>¥{poTotals.excl.toFixed(2)}</strong></span>
            <span>税额：<strong>¥{poTotals.tax.toFixed(2)}</strong></span>
            <span style={{ fontSize: 15, color: '#0d5c75' }}>价税合计：<strong>¥{poTotals.total.toFixed(2)}</strong></span>
          </Space>
        }
        footerActions={
          <>
            <Button onClick={() => setPoOpen(false)}>取消</Button>
            <Button type="primary" onClick={savePo}>保存采购订单</Button>
          </>
        }
      >
        <Form form={poForm} layout="vertical">
          <SectionCard title="核心订单信息" badge="必填高频">
            <Row gutter={12}>
              <Col span={6}>
                <Form.Item name="supplier_id" label="供应商" rules={[{ required: true, message: '请选择供应商' }]}>
                  <Select showSearch optionFilterProp="label" onChange={onSupplierChange} options={suppliers.map((s) => ({ value: s.id, label: `${s.name} (${s.code})` }))} />
                </Form.Item>
              </Col>
              <Col span={4}>
                <Form.Item name="warehouse_id" label="入库仓库">
                  <Select allowClear options={warehouses.map((w: any) => ({ value: w.id, label: w.name }))} />
                </Form.Item>
              </Col>
              <Col span={4}><Form.Item name="order_date" label="订单日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
              <Col span={4}><Form.Item name="expected_date" label="预计交货日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
              <Col span={3}><Form.Item name="supplier_contact" label="供商业务员"><Input /></Form.Item></Col>
              <Col span={3}><Form.Item name="supplier_phone" label="联系电话"><Input /></Form.Item></Col>
            </Row>
          </SectionCard>

          <SectionCard title="商务、税务、运输与合规扩展字段" badge="点击展开" collapsible defaultOpen={false}>
            <Row gutter={12}>
              <Col span={6}><Form.Item name="delivery_address" label="交货地点"><Input placeholder="仓库收货地址" /></Form.Item></Col>
              <Col span={3}><Form.Item name="pay_method" label="结算方式"><Select options={PAY_METHOD_OPTIONS} /></Form.Item></Col>
              <Col span={4}><Form.Item name="tax_type" label="税种/票据"><Select options={TAX_TYPE_OPTIONS} /></Form.Item></Col>
              <Col span={3}><Form.Item name="currency" label="币别"><Select options={CURRENCY_OPTIONS} /></Form.Item></Col>
              <Col span={2}><Form.Item name="exchange_rate" label="汇率"><InputNumber min={0.0001} step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={3}><Form.Item name="prepay_amount" label="预付款"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={3}><Form.Item name="linked_so_no" label="关联销售单"><Input /></Form.Item></Col>
            </Row>
            <Row gutter={12}>
              <Col span={6}><Form.Item name="approver_name" label="拟审批人"><Input /></Form.Item></Col>
              <Col span={18}><Form.Item name="remark" label="订单备注/摘要"><Input /></Form.Item></Col>
            </Row>
          </SectionCard>

          <SectionCard title="采购器械明细行" subtitle="自动带出参考价与税率，实时核算不含税价税额">
            <Form.List name="items">
              {(fields, { add, remove }) => (
                <>
                  {fields.map(({ key, name, ...rest }) => {
                    const row = watchedItems[name] || {};
                    const p = prodMap.get(row.product_id);
                    const line = calcLineTax(Number(row.qty || 0), Number(row.unit_price || 0), Number(row.discount_rate ?? 100), Number(row.tax_rate ?? 13));
                    return (
                      <Card size="small" key={key} style={{ marginBottom: 8, background: '#fcfdfe', borderColor: '#e5e9f0' }}>
                        <Row gutter={8} align="middle">
                          <Col span={7}>
                            <Form.Item {...rest} name={[name, 'product_id']} label="采购器械" rules={[{ required: true, message: '选择器械' }]} style={{ marginBottom: 4 }}>
                              <Select showSearch optionFilterProp="label" placeholder="选择器械" onChange={(val) => onPoProductChange(name, val)} options={products.map((pr) => ({ value: pr.id, label: `${pr.name} (${pr.code})` }))} />
                            </Form.Item>
                          </Col>
                          <Col span={3}>
                            <Form.Item {...rest} name={[name, 'qty']} label="数量" rules={[{ required: true }]} style={{ marginBottom: 4 }}>
                              <InputNumber min={1} style={{ width: '100%' }} />
                            </Form.Item>
                          </Col>
                          <Col span={2}>
                            <Form.Item {...rest} name={[name, 'case_qty']} label="件数" style={{ marginBottom: 4 }}>
                              <InputNumber min={0} style={{ width: '100%' }} />
                            </Form.Item>
                          </Col>
                          <Col span={3}>
                            <Form.Item {...rest} name={[name, 'unit_price']} label="含税单价" rules={[{ required: true }]} style={{ marginBottom: 4 }}>
                              <InputNumber min={0} precision={4} style={{ width: '100%' }} />
                            </Form.Item>
                          </Col>
                          <Col span={2}>
                            <Form.Item {...rest} name={[name, 'discount_rate']} label="扣率%" style={{ marginBottom: 4 }}>
                              <InputNumber min={0} max={100} style={{ width: '100%' }} />
                            </Form.Item>
                          </Col>
                          <Col span={2}>
                            <Form.Item {...rest} name={[name, 'tax_rate']} label="税率%" style={{ marginBottom: 4 }}>
                              <InputNumber min={0} max={100} style={{ width: '100%' }} />
                            </Form.Item>
                          </Col>
                          <Col span={3}>
                            <Form.Item {...rest} name={[name, 'expected_batch_no']} label="预计批号" style={{ marginBottom: 4 }}>
                              <Input />
                            </Form.Item>
                          </Col>
                          <Col span={2} style={{ textAlign: 'right', paddingTop: 18 }}>
                            {fields.length > 1 && <Button type="text" danger icon={<MinusCircleOutlined />} onClick={() => remove(name)}>删行</Button>}
                          </Col>
                        </Row>
                        <Row justify="space-between" align="middle" style={{ fontSize: 12, color: '#64748b' }}>
                          <Col>
                            {p ? (
                              <Space size={8} wrap>
                                <span>规格：{p.spec || '-'}</span>
                                <span>厂家：{p.manufacturer_name || '-'}</span>
                                <span>注册证：{p.reg_cert_no || '-'}</span>
                                <span>单位：{p.unit || '-'}</span>
                              </Space>
                            ) : <span>请选择器械自动带出规格与注册证</span>}
                          </Col>
                          <Col className="hc-num">
                            <Space size={12}>
                              <span>不含税：¥{line.amountExclTax.toFixed(2)}</span>
                              <span>税额：¥{line.taxAmount.toFixed(2)}</span>
                              <span>折扣：¥{line.discountAmount.toFixed(2)}</span>
                              <strong style={{ color: '#0d5c75' }}>价税合计：¥{line.lineAmount.toFixed(2)}</strong>
                            </Space>
                          </Col>
                        </Row>
                      </Card>
                    );
                  })}
                  <Button type="dashed" block icon={<PlusOutlined />} onClick={() => add({ qty: 1, case_qty: 0, pack_qty: 0, unit_price: 0, discount_rate: 100, tax_rate: 13 })}>添加明细行</Button>
                </>
              )}
            </Form.List>
          </SectionCard>
        </Form>
      </DocumentDrawer>

      {/* 2. 全高宽屏采购收货登记抽屉 */}
      <DocumentDrawer
        open={!!recTargetPo}
        onClose={() => setRecTargetPo(null)}
        width={1180}
        title={`采购收货登记 — 采购单 ${recTargetPo?.po_no || ''}`}
        subtitle="登记随货同行单号、冷链发运/到货温度及每行批号、灭菌信息与 UDI 码"
        statusTag={{ label: '待收货登记', color: 'gold' }}
        footerSummary={
          <Space size={18} wrap>
            <span>明细行数：<strong>{recRows.length}</strong></span>
            <span>实到总数量：<strong>{recRows.reduce((s, r) => s + Number(r.arrived_qty || 0), 0)}</strong></span>
            <span>现场拒收：<strong>{recRows.reduce((s, r) => s + Number(r.rejected_qty || 0), 0)}</strong></span>
            <span>总件数：<strong>{recRows.reduce((s, r) => s + Number(r.case_qty || 0), 0)}</strong></span>
          </Space>
        }
        footerActions={
          <>
            <Button onClick={() => setRecTargetPo(null)}>取消</Button>
            <Button type="primary" onClick={confirmPushReceipt}>确认收货登记</Button>
          </>
        }
      >
        <Form form={recForm} layout="vertical">
          <SectionCard title="核心收货信息" badge="随货单必填">
            <Row gutter={12}>
              <Col span={6}><Form.Item name="delivery_note_no" label="随货同行单号" rules={[{ required: true }]}><Input /></Form.Item></Col>
              <Col span={4}><Form.Item name="receipt_date" label="收货日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
              <Col span={5}><Form.Item name="warehouse_id" label="收货仓库"><Select options={warehouses.map((w: any) => ({ value: w.id, label: w.name }))} /></Form.Item></Col>
              <Col span={4}><Form.Item name="supplier_contact" label="供商业务员"><Input /></Form.Item></Col>
              <Col span={5}><Form.Item name="carrier_name" label="承运单位"><Input /></Form.Item></Col>
            </Row>
          </SectionCard>

          <SectionCard title="冷链运输与在途温控记录" badge="点击展开" collapsible defaultOpen={false}>
            <Row gutter={12}>
              <Col span={6}><Form.Item name="shipper_name" label="发货单位"><Input /></Form.Item></Col>
              <Col span={5}><Form.Item name="ship_origin" label="发货地点"><Input /></Form.Item></Col>
              <Col span={4}><Form.Item name="transport_mode" label="运输方式"><Input placeholder="常温/冷藏车" /></Form.Item></Col>
              <Col span={5}><Form.Item name="transport_equipment" label="运输设备/车牌"><Input /></Form.Item></Col>
              <Col span={4}><Form.Item name="temp_control_mode" label="温控方式"><Input placeholder="主动制冷/冰袋" /></Form.Item></Col>
            </Row>
            <Row gutter={12}>
              <Col span={4}><Form.Item name="ship_temp_c" label="发运温度(℃)"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={4}><Form.Item name="arrival_temp_c" label="到货温度(℃)"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={4}><Form.Item name="transit_temp_ok" label="在途温控合规" valuePropName="checked"><Switch /></Form.Item></Col>
              <Col span={6}><Form.Item name="transit_temp_note" label="在途温度说明"><Input /></Form.Item></Col>
              <Col span={6}><Form.Item name="remark" label="收货备注"><Input /></Form.Item></Col>
            </Row>
          </SectionCard>
        </Form>

        <SectionCard title="收货明细行（批号 / 效期 / 灭菌三字段 / UDI）">
          {recRows.map((row, idx) => (
            <Card size="small" key={row.po_item_id} title={`${row.product_name}  (${row.spec || '无规格'})`} style={{ marginBottom: 10 }}>
              <Row gutter={8} style={{ marginBottom: 8 }}>
                <Col span={4}><Typography.Text type="secondary">实到数量</Typography.Text><InputNumber min={0} style={{ width: '100%' }} value={row.arrived_qty} onChange={(v) => updateRecRow(idx, { arrived_qty: v ?? 0 })} /></Col>
                <Col span={4}><Typography.Text type="secondary">现场拒收数</Typography.Text><InputNumber min={0} style={{ width: '100%' }} value={row.rejected_qty} onChange={(v) => updateRecRow(idx, { rejected_qty: v ?? 0 })} /></Col>
                <Col span={3}><Typography.Text type="secondary">件数</Typography.Text><InputNumber min={0} style={{ width: '100%' }} value={row.case_qty} onChange={(v) => updateRecRow(idx, { case_qty: v ?? 0 })} /></Col>
                <Col span={5}><Typography.Text type="secondary">批号</Typography.Text><Input value={row.batch_no} onChange={(e) => updateRecRow(idx, { batch_no: e.target.value })} /></Col>
                <Col span={4}><Typography.Text type="secondary">生产日期</Typography.Text><Input value={row.production_date} onChange={(e) => updateRecRow(idx, { production_date: e.target.value })} /></Col>
                <Col span={4}><Typography.Text type="secondary">有效期至</Typography.Text><Input value={row.expiry_date} onChange={(e) => updateRecRow(idx, { expiry_date: e.target.value })} /></Col>
              </Row>
              <Row gutter={8}>
                <Col span={4}><Typography.Text type="secondary">灭菌批号</Typography.Text><Input value={row.sterilization_batch} onChange={(e) => updateRecRow(idx, { sterilization_batch: e.target.value })} /></Col>
                <Col span={4}><Typography.Text type="secondary">灭菌日期</Typography.Text><Input placeholder="YYYY-MM-DD" value={row.sterilization_date} onChange={(e) => updateRecRow(idx, { sterilization_date: e.target.value })} /></Col>
                <Col span={4}><Typography.Text type="secondary">灭菌效期</Typography.Text><Input placeholder="YYYY-MM-DD" value={row.sterilization_expiry} onChange={(e) => updateRecRow(idx, { sterilization_expiry: e.target.value })} /></Col>
                <Col span={4}><Typography.Text type="secondary">序列号</Typography.Text><Input value={row.serial_no} onChange={(e) => updateRecRow(idx, { serial_no: e.target.value })} /></Col>
                <Col span={4}><Typography.Text type="secondary">UDI 码</Typography.Text><Input value={row.udi_code} onChange={(e) => updateRecRow(idx, { udi_code: e.target.value })} /></Col>
                <Col span={4}><Typography.Text type="secondary">拒收原因/备注</Typography.Text><Input value={row.reject_reason} onChange={(e) => updateRecRow(idx, { reject_reason: e.target.value })} /></Col>
              </Row>
            </Card>
          ))}
        </SectionCard>
      </DocumentDrawer>

      {/* 3. 全高宽屏进货查验验收入库抽屉 */}
      <DocumentDrawer
        open={!!inspReceipt}
        onClose={() => setInspReceipt(null)}
        width={1200}
        title={`进货查验验收入库：${inspReceipt?.receipt_no || ''}`}
        subtitle="QR-007 / GSPLLJL / JHRK 全字段 — 合格数入合格品区，不合格数隔离锁定"
        statusTag={{ label: '查验待过账', color: 'cyan' }}
        footerSummary={
          <Space size={18} wrap>
            <span>总件数：<strong>{inspTotals.cases}</strong></span>
            <span>总到货数：<strong>{inspTotals.qty}</strong></span>
            <span>不含税额：<strong>¥{inspTotals.excl.toFixed(2)}</strong></span>
            <span>税额：<strong>¥{inspTotals.tax.toFixed(2)}</strong></span>
            <span style={{ fontSize: 15, color: '#0d5c75' }}>验收入库合计：<strong>¥{inspTotals.total.toFixed(2)}</strong></span>
          </Space>
        }
        footerActions={
          <>
            <Button onClick={() => setInspReceipt(null)}>取消</Button>
            <Button type="primary" onClick={submitInspect}>确认验收入库</Button>
          </>
        }
      >
        <Alert type="info" showIcon style={{ marginBottom: 12 }} message="合格数量自动入「合格品区」；不合格数量自动隔离至「不合格品区」并锁定。灭菌三字段/原注册证号/货位/UDI 会穿透写入批次库存！" />
        <Form form={coldForm} layout="vertical">
          <SectionCard title="验收结算与发票信息" badge="核心必填">
            <Row gutter={10}>
              <Col span={4}><Form.Item name="inspect_date" label="验收日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
              <Col span={4}><Form.Item name="warehouse_id" label="入库仓库"><Select options={warehouses.map((w: any) => ({ value: w.id, label: w.name }))} /></Form.Item></Col>
              <Col span={4}><Form.Item name="delivery_note_no" label="随货同行单号"><Input /></Form.Item></Col>
              <Col span={4}><Form.Item name="invoice_no" label="采购发票号"><Input /></Form.Item></Col>
              <Col span={4}><Form.Item name="pay_method" label="结算方式"><Select options={PAY_METHOD_OPTIONS} /></Form.Item></Col>
              <Col span={4}><Form.Item name="due_settle_date" label="应结日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            </Row>
          </SectionCard>

          <SectionCard title="税务币别、复核备注与冷链温控记录（GSPLLJL）" badge="点击展开" collapsible defaultOpen={false}>
            <Row gutter={10}>
              <Col span={4}><Form.Item name="tax_type" label="税种"><Select options={TAX_TYPE_OPTIONS} /></Form.Item></Col>
              <Col span={3}><Form.Item name="currency" label="币别"><Select options={CURRENCY_OPTIONS} /></Form.Item></Col>
              <Col span={2}><Form.Item name="exchange_rate" label="汇率"><InputNumber min={0.0001} step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={3}><Form.Item name="cash_paid" label="现付金额"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={3}><Form.Item name="supplier_contact" label="供商联系人"><Input /></Form.Item></Col>
              <Col span={3}><Form.Item name="reviewer_name" label="复核人"><Input /></Form.Item></Col>
              <Col span={6}><Form.Item name="remark" label="查验备注"><Input /></Form.Item></Col>
            </Row>
            <Divider orientation="left" style={{ margin: '4px 0 10px', fontSize: 12.5 }}>冷链与运输温控记录</Divider>
            <Row gutter={10}>
              <Col span={3}><Form.Item name="is_cold_chain" label="冷链器械" valuePropName="checked"><Switch /></Form.Item></Col>
              <Col span={5}><Form.Item name="shipper_name" label="发货单位"><Input /></Form.Item></Col>
              <Col span={4}><Form.Item name="ship_origin" label="发货地点"><Input /></Form.Item></Col>
              <Col span={4}><Form.Item name="carrier_name" label="承运单位"><Input /></Form.Item></Col>
              <Col span={4}><Form.Item name="transport_mode" label="运输方式"><Input placeholder="冷藏车/常温厢车" /></Form.Item></Col>
              <Col span={4}><Form.Item name="transport_equipment" label="运输设备/车牌"><Input /></Form.Item></Col>
            </Row>
            <Row gutter={10}>
              <Col span={4}><Form.Item name="temp_control_mode" label="温控方式"><Input placeholder="主动制冷/冰袋" /></Form.Item></Col>
              <Col span={4}><Form.Item name="temp_control_status" label="温控设备状态"><Input placeholder="正常/运行良好" /></Form.Item></Col>
              <Col span={3}><Form.Item name="ship_temp_c" label="发运温度(℃)"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={3}><Form.Item name="arrival_temp_c" label="到货温度(℃)"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={3}><Form.Item name="transit_temp_ok" label="在途合规" valuePropName="checked"><Switch /></Form.Item></Col>
              <Col span={7}><Form.Item name="transit_temp_note" label="在途温度说明"><Input /></Form.Item></Col>
            </Row>
          </SectionCard>
        </Form>

        <SectionCard title="逐批查验验收明细" subtitle="核对外观、标签、说明书、合格证与随货单">
          {inspRows.map((row, idx) => {
            const line = calcLineTax(Number(row.arrived_qty || 0), Number(row.unit_cost || 0), Number(row.discount_rate ?? 100), Number(row.tax_rate ?? 13));
            return (
              <Card size="small" key={idx} title={`${row.product_name}  (${row.spec || '-'})`} extra={<Space size={10} className="hc-num"><span>不含税：¥{line.amountExclTax.toFixed(2)}</span><span>税额：¥{line.taxAmount.toFixed(2)}</span><strong style={{ color: '#0d5c75' }}>¥{line.lineAmount.toFixed(2)}</strong></Space>} style={{ marginBottom: 10 }}>
                <Row gutter={8} style={{ marginBottom: 6 }}>
                  <Col span={4}><Typography.Text type="secondary">批号</Typography.Text><Input value={row.batch_no} onChange={(e) => updateInspRow(idx, { batch_no: e.target.value })} /></Col>
                  <Col span={3}><Typography.Text type="secondary">序列号</Typography.Text><Input value={row.serial_no} onChange={(e) => updateInspRow(idx, { serial_no: e.target.value })} /></Col>
                  <Col span={3}><Typography.Text type="secondary">生产日期</Typography.Text><Input value={row.production_date} onChange={(e) => updateInspRow(idx, { production_date: e.target.value })} /></Col>
                  <Col span={3}><Typography.Text type="secondary">有效期至</Typography.Text><Input value={row.expiry_date} onChange={(e) => updateInspRow(idx, { expiry_date: e.target.value })} /></Col>
                  <Col span={4}><Typography.Text type="secondary">灭菌批号</Typography.Text><Input value={row.sterilization_batch} onChange={(e) => updateInspRow(idx, { sterilization_batch: e.target.value })} /></Col>
                  <Col span={3}><Typography.Text type="secondary">灭菌日期</Typography.Text><Input placeholder="YYYY-MM-DD" value={row.sterilization_date} onChange={(e) => updateInspRow(idx, { sterilization_date: e.target.value })} /></Col>
                  <Col span={4}><Typography.Text type="secondary">灭菌效期</Typography.Text><Input placeholder="YYYY-MM-DD" value={row.sterilization_expiry} onChange={(e) => updateInspRow(idx, { sterilization_expiry: e.target.value })} /></Col>
                </Row>
                <Row gutter={8} style={{ marginBottom: 6 }}>
                  <Col span={5}><Typography.Text type="secondary">原注册证号</Typography.Text><Input value={row.orig_reg_cert_no} onChange={(e) => updateInspRow(idx, { orig_reg_cert_no: e.target.value })} /></Col>
                  <Col span={5}><Typography.Text type="secondary">UDI 码</Typography.Text><Input value={row.udi_code} onChange={(e) => updateInspRow(idx, { udi_code: e.target.value })} /></Col>
                  <Col span={2}><Typography.Text type="secondary">货位</Typography.Text><Input value={row.bin_code} onChange={(e) => updateInspRow(idx, { bin_code: e.target.value })} /></Col>
                  <Col span={2}><Typography.Text type="secondary">件数</Typography.Text><InputNumber min={0} style={{ width: '100%' }} value={row.case_qty} onChange={(v) => updateInspRow(idx, { case_qty: v ?? 0 })} /></Col>
                  <Col span={2}><Typography.Text type="secondary">抽样数</Typography.Text><InputNumber min={0} style={{ width: '100%' }} value={row.sample_qty} onChange={(v) => updateInspRow(idx, { sample_qty: v ?? 0 })} /></Col>
                  <Col span={2}><Typography.Text type="secondary">到货数</Typography.Text><InputNumber min={0} disabled style={{ width: '100%' }} value={row.arrived_qty} /></Col>
                  <Col span={2}><Typography.Text type="secondary">合格数</Typography.Text><InputNumber min={0} style={{ width: '100%' }} value={row.qualified_qty} onChange={(v) => { const q = v ?? 0; updateInspRow(idx, { qualified_qty: q, unqualified_qty: Math.max(0, row.arrived_qty - q) }); }} /></Col>
                  <Col span={2}><Typography.Text type="secondary">不合格数</Typography.Text><InputNumber min={0} style={{ width: '100%' }} value={row.unqualified_qty} onChange={(v) => updateInspRow(idx, { unqualified_qty: v ?? 0 })} /></Col>
                  <Col span={2}><Typography.Text type="secondary">现场拒收</Typography.Text><InputNumber min={0} style={{ width: '100%' }} value={row.rejected_qty} onChange={(v) => updateInspRow(idx, { rejected_qty: v ?? 0 })} /></Col>
                </Row>
                <Row gutter={8} style={{ marginBottom: 6 }}>
                  <Col span={3}><Typography.Text type="secondary">含税成本价</Typography.Text><InputNumber min={0} precision={4} style={{ width: '100%' }} value={row.unit_cost} onChange={(v) => updateInspRow(idx, { unit_cost: v ?? 0 })} /></Col>
                  <Col span={2}><Typography.Text type="secondary">扣率%</Typography.Text><InputNumber min={0} max={100} style={{ width: '100%' }} value={row.discount_rate} onChange={(v) => updateInspRow(idx, { discount_rate: v ?? 100 })} /></Col>
                  <Col span={2}><Typography.Text type="secondary">税率%</Typography.Text><InputNumber min={0} max={100} style={{ width: '100%' }} value={row.tax_rate} onChange={(v) => updateInspRow(idx, { tax_rate: v ?? 13 })} /></Col>
                  <Col span={3}><Typography.Text type="secondary">建议售价</Typography.Text><InputNumber min={0} style={{ width: '100%' }} value={row.suggested_sale_price} onChange={(v) => updateInspRow(idx, { suggested_sale_price: v ?? 0 })} /></Col>
                  <Col span={5}><Typography.Text type="secondary">不合格原因</Typography.Text><Input value={row.unqualified_reason} onChange={(e) => updateInspRow(idx, { unqualified_reason: e.target.value })} /></Col>
                  <Col span={5}><Typography.Text type="secondary">处置意见</Typography.Text><Input placeholder="退货/隔离/报损" value={row.disposition} onChange={(e) => updateInspRow(idx, { disposition: e.target.value })} /></Col>
                  <Col span={4}><Typography.Text type="secondary">行备注</Typography.Text><Input value={row.remark} onChange={(e) => updateInspRow(idx, { remark: e.target.value })} /></Col>
                </Row>
                <Space size={16} wrap style={{ background: '#f8fafc', padding: '6px 10px', borderRadius: 6, width: '100%' }}>
                  <span>外观包装：<Switch size="small" checked={row.appearance_ok} onChange={(v) => updateInspRow(idx, { appearance_ok: v })} /></span>
                  <span>标签标识：<Switch size="small" checked={row.label_ok} onChange={(v) => updateInspRow(idx, { label_ok: v })} /></span>
                  <span>说明书：<Switch size="small" checked={row.manual_ok} onChange={(v) => updateInspRow(idx, { manual_ok: v })} /></span>
                  <span>合格证/报告：<Switch size="small" checked={row.cert_ok} onChange={(v) => updateInspRow(idx, { cert_ok: v })} /></span>
                  <span>随货单一致：<Switch size="small" checked={row.delivery_note_ok} onChange={(v) => updateInspRow(idx, { delivery_note_ok: v })} /></span>
                </Space>
              </Card>
            );
          })}
        </SectionCard>
      </DocumentDrawer>

      {/* 4. 多行采购退货弹窗 */}
      <Modal title="新建采购退货单 (QR-046 / 多行)" open={retOpen} onCancel={() => setRetOpen(false)} onOk={createReturn} width={860} destroyOnHidden>
        <Form form={retForm} layout="vertical">
          <Row gutter={12}>
            <Col span={8}><Form.Item name="supplier_id" label="供应商" rules={[{ required: true }]}><Select showSearch optionFilterProp="label" options={suppliers.map((s) => ({ value: s.id, label: s.name }))} /></Form.Item></Col>
            <Col span={5}><Form.Item name="warehouse_id" label="退货仓库"><Select options={warehouses.map((w: any) => ({ value: w.id, label: w.name }))} /></Form.Item></Col>
            <Col span={5}><Form.Item name="pay_method" label="结算方式"><Select options={PAY_METHOD_OPTIONS} /></Form.Item></Col>
            <Col span={6}><Form.Item name="reviewer_name" label="复核人"><Input /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={5}><Form.Item name="freight_amount" label="退货运费"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={5}><Form.Item name="refund_now" label="现退金额"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={7}><Form.Item name="transport_equipment" label="运输设备/车牌"><Input /></Form.Item></Col>
            <Col span={7}><Form.Item name="temp_record" label="温度记录"><Input placeholder="如 18.5℃ 正常" /></Form.Item></Col>
          </Row>
          <Form.Item name="reason" label="整单退货原因"><Input /></Form.Item>
          <Divider orientation="left" style={{ margin: '6px 0 10px' }}>退货批次明细</Divider>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Row gutter={8} key={key} align="middle" style={{ marginBottom: 8 }}>
                    <Col span={12}>
                      <Form.Item {...rest} name={[name, 'batch_id']} noStyle rules={[{ required: true, message: '选择批次' }]}>
                        <Select showSearch optionFilterProp="label" placeholder="选择退货批次" style={{ width: '100%' }} options={batches.map((b) => ({ value: b.id, label: `${b.product_name} | 批号 ${b.batch_no} | 可用 ${b.qty_available}` }))} />
                      </Form.Item>
                    </Col>
                    <Col span={4}>
                      <Form.Item {...rest} name={[name, 'return_qty']} noStyle rules={[{ required: true }]}>
                        <InputNumber min={1} placeholder="数量" style={{ width: '100%' }} />
                      </Form.Item>
                    </Col>
                    <Col span={6}>
                      <Form.Item {...rest} name={[name, 'reason']} noStyle>
                        <Input placeholder="行原因" />
                      </Form.Item>
                    </Col>
                    <Col span={2}>{fields.length > 1 && <Button type="text" danger icon={<MinusCircleOutlined />} onClick={() => remove(name)} />}</Col>
                  </Row>
                ))}
                <Button type="dashed" block icon={<PlusOutlined />} onClick={() => add({ return_qty: 1 })}>添加退货行</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      <Modal title="证照合规硬拦截（HTTP 422）" open={!!licenseErr} onCancel={() => setLicenseErr(null)} footer={<Button type="primary" onClick={() => setLicenseErr(null)}>知道了</Button>}>
        <Alert type="error" showIcon message={licenseErr?.message} style={{ marginBottom: 12 }} />
        {(licenseErr?.details?.blockers || []).map((b: any, idx: number) => (
          <div key={idx} style={{ padding: '6px 10px', background: '#fef2f2', borderRadius: 6, marginBottom: 6, fontSize: 13 }}>{b.message}</div>
        ))}
      </Modal>

      <Modal title="登记采购拒收报告单 (JSLJ)" open={rejOpen} onCancel={() => setRejOpen(false)} width={680} destroyOnHidden onOk={async () => {
        const v = await rejForm.validateFields();
        const res = await api.post<{ message: string }>('/api/purchase/rejections', v); message.success(res.message); setRejOpen(false); refreshAll();
      }}>
        <Form form={rejForm} layout="vertical">
          <Row gutter={12}>
            <Col span={10}><Form.Item name="supplier_id" label="供应商" rules={[{ required: true }]}><Select options={suppliers.map((s) => ({ value: s.id, label: s.name }))} /></Form.Item></Col>
            <Col span={7}><Form.Item name="po_no" label="关联采购单"><Input /></Form.Item></Col>
            <Col span={7}><Form.Item name="inspector_name" label="查验验收员"><Input /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="product_id" label="器械" rules={[{ required: true }]}><Select options={products.map((p) => ({ value: p.id, label: p.name }))} /></Form.Item></Col>
            <Col span={6}><Form.Item name="batch_no" label="批号"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="sterilization_batch" label="灭菌批号"><Input /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="reg_cert_no" label="注册证号"><Input /></Form.Item></Col>
            <Col span={5}><Form.Item name="reject_qty" label="拒收数" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={11}><Form.Item name="disposal_suggestion" label="处置建议"><Input placeholder="退回供方 / 更换批号" /></Form.Item></Col>
          </Row>
          <Form.Item name="reason" label="拒收原因" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>

      <Modal title="新建采购退回申请 (JTSQ)" open={rtaOpen} onCancel={() => setRtaOpen(false)} destroyOnHidden onOk={async () => {
        const v = await rtaForm.validateFields();
        const res = await api.post<{ message: string }>('/api/purchase/return-applies', v); message.success(res.message); setRtaOpen(false); refreshAll();
      }}>
        <Form form={rtaForm} layout="vertical">
          <Form.Item name="supplier_id" label="供应商" rules={[{ required: true }]}><Select options={suppliers.map((s) => ({ value: s.id, label: s.name }))} /></Form.Item>
          <Form.Item name="batch_id" label="退回批次" rules={[{ required: true }]}><Select options={batches.map((b) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} (${b.qty_available})` }))} /></Form.Item>
          <Form.Item name="return_qty" label="退回数量" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="reason" label="原因" rules={[{ required: true }]}><Input /></Form.Item>
        </Form>
      </Modal>

      <Modal title="新建采购退补单 (JHBT — 实时调整应付账本)" open={adjOpen} onCancel={() => setAdjOpen(false)} destroyOnHidden onOk={async () => {
        const v = await adjForm.validateFields();
        const res = await api.post<{ message: string }>('/api/purchase/price-adjustments', v); message.success(res.message); setAdjOpen(false); refreshAll();
      }}>
        <Form form={adjForm} layout="vertical">
          <Form.Item name="supplier_id" label="供应商" rules={[{ required: true }]}><Select options={suppliers.map((s) => ({ value: s.id, label: s.name }))} /></Form.Item>
          <Form.Item name="adj_type" label="退补类型"><Select options={[{ value: 'REBATE', label: '退差/返利（减少应付）' }, { value: 'SUPPLEMENT', label: '补差（增加应付）' }]} /></Form.Item>
          <Form.Item name="product_id" label="关联器械" rules={[{ required: true }]}><Select options={products.map((p) => ({ value: p.id, label: p.name }))} /></Form.Item>
          <Row gutter={12}><Col span={12}><Form.Item name="qty" label="数量" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col><Col span={12}><Form.Item name="diff_price" label="单价差额" rules={[{ required: true }]}><InputNumber min={0.01} style={{ width: '100%' }} /></Form.Item></Col></Row>
          <Form.Item name="remark" label="备注"><Input /></Form.Item>
        </Form>
      </Modal>

      <Modal title="登记直调采购与进货查验 (GSPJL209/210)" open={dsOpen} onCancel={() => setDsOpen(false)} width={760} destroyOnHidden onOk={async () => {
        const v = await dsForm.validateFields();
        const res = await api.post<{ message: string }>('/api/purchase/direct-ships', v); message.success(res.message); setDsOpen(false); refreshAll();
      }}>
        <Form form={dsForm} layout="vertical">
          <Row gutter={12}><Col span={12}><Form.Item name="supplier_id" label="供货商" rules={[{ required: true }]}><Select options={suppliers.map((s) => ({ value: s.id, label: s.name }))} /></Form.Item></Col><Col span={12}><Form.Item name="customer_id" label="直发终端客户" rules={[{ required: true }]}><Select options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item></Col></Row>
          <Row gutter={12}>
            <Col span={10}><Form.Item name="product_id" label="器械" rules={[{ required: true }]}><Select options={products.map((p) => ({ value: p.id, label: p.name }))} /></Form.Item></Col>
            <Col span={7}><Form.Item name="reg_cert_no" label="注册证号"><Input /></Form.Item></Col>
            <Col span={7}><Form.Item name="manufacturer_name" label="生产厂家"><Input /></Form.Item></Col>
          </Row>
          <Row gutter={12}><Col span={6}><Form.Item name="batch_no" label="批号" rules={[{ required: true }]}><Input /></Form.Item></Col><Col span={6}><Form.Item name="sterilization_batch" label="灭菌批号"><Input /></Form.Item></Col><Col span={6}><Form.Item name="expiry_date" label="效期" rules={[{ required: true }]}><Input placeholder="2028-12-31" /></Form.Item></Col><Col span={6}><Form.Item name="qty" label="数量" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col></Row>
          <Row gutter={12}><Col span={6}><Form.Item name="purchase_price" label="采购价"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col><Col span={6}><Form.Item name="sales_price" label="销售价"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col><Col span={6}><Form.Item name="ship_temp_c" label="发运温度℃"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col><Col span={6}><Form.Item name="arrival_temp_c" label="到货温度℃"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col></Row>
          <Row gutter={12}><Col span={6}><Form.Item name="temp_control_mode" label="温控方式"><Input /></Form.Item></Col><Col span={6}><Form.Item name="carrier_name" label="承运单位"><Input /></Form.Item></Col><Col span={6}><Form.Item name="signer_name" label="终端签收人"><Input /></Form.Item></Col><Col span={6}><Form.Item name="inspect_result" label="查验结论"><Select options={[{ value: 'QUALIFIED', label: '合格' }, { value: 'UNQUALIFIED', label: '不合格' }]} /></Form.Item></Col></Row>
          <Form.Item name="shipping_address" label="直发收货地址"><Input /></Form.Item>
        </Form>
      </Modal>

      <PrintPreviewModal open={!!printDoc} onClose={() => setPrintDoc(null)} doc={printDoc} />
    </Card>
    </>
  );
}
