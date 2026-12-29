import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { FlowStepper, KpiStrip, PageHeader } from '../../components/ui';
import {
  Button,
  Card,
  Drawer,
  Form,
  Input,
  InputNumber,
  Modal,
  Select,
  Space,
  Table,
  Tabs,
  Tag,
} from 'antd';
import { CheckCircleOutlined, EditOutlined, PlusOutlined, PrinterOutlined, SendOutlined, WarningOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { PermissionGate } from '../../components/PermissionGate';
import { PrintPreviewModal, fetchRealPrintDoc, type PrintDocData } from '../../components/PrintPreviewModal';
import { useAuthStore } from '../../stores/authStore';

export function QualityPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [printDoc, setPrintDoc] = useState<PrintDocData | null>(null);

  // Returns (QR-038 / 037 / 043)
  const [retOpen, setRetOpen] = useState(false);
  const [retForm] = Form.useForm();
  const [selObId, setSelObId] = useState<string | null>(null);
  const [disDrawer, setDisDrawer] = useState<any | null>(null);
  const [disForm] = Form.useForm();
  const [inspTarget, setInspTarget] = useState<any | null>(null);
  const [inspForm] = Form.useForm();

  // Holds (QR-008)
  const [holdOpen, setHoldOpen] = useState(false);
  const [holdForm] = Form.useForm();
  const [releaseTarget, setReleaseTarget] = useState<any | null>(null);
  const [releaseForm] = Form.useForm();

  // Disposals (QR-039)
  const [dispOpen, setDispOpen] = useState(false);
  const [dispForm] = Form.useForm();

  // Recalls (QR-020 / 040)
  const [recallOpen, setRecallOpen] = useState(false);
  const [recallForm] = Form.useForm();
  const [recallEdit, setRecallEdit] = useState<any | null>(null);
  const [recallEditForm] = Form.useForm();

  // Adverse events (QR-019)
  const [aeOpen, setAeOpen] = useState(false);
  const [editingAe, setEditingAe] = useState<any | null>(null);
  const [aeForm] = Form.useForm();

  // Accidents (QR-029)
  const [accOpen, setAccOpen] = useState(false);
  const [editingAcc, setEditingAcc] = useState<any | null>(null);
  const [accForm] = Form.useForm();

  // Risk consultations (QR-045)
  const [riskOpen, setRiskOpen] = useState(false);
  const [editingRisk, setEditingRisk] = useState<any | null>(null);
  const [riskForm] = Form.useForm();
  const [activeTab, setActiveTab] = useState('returns');

  const { data: returns = [] } = useQuery({ queryKey: ['q-returns', accountSet], queryFn: () => api.get<any[]>('/api/quality/return-applies') });
  const { data: outbounds = [] } = useQuery({ queryKey: ['sales-obs', accountSet], queryFn: () => api.get<any[]>('/api/sales/outbounds', { silentError: true }) });
  const { data: holds = [] } = useQuery({ queryKey: ['q-holds', accountSet], queryFn: () => api.get<any[]>('/api/quality/holds') });
  const { data: disposals = [] } = useQuery({ queryKey: ['q-disposals', accountSet], queryFn: () => api.get<any[]>('/api/quality/disposals') });
  const { data: adverse = [] } = useQuery({ queryKey: ['q-adverse', accountSet], queryFn: () => api.get<any[]>('/api/quality/adverse-events') });
  const { data: recalls = [] } = useQuery({ queryKey: ['q-recalls', accountSet], queryFn: () => api.get<any[]>('/api/quality/recalls') });
  const { data: accidents = [] } = useQuery({ queryKey: ['q-accidents', accountSet], queryFn: () => api.get<any[]>('/api/quality/accidents') });
  const { data: risks = [] } = useQuery({ queryKey: ['q-risks', accountSet], queryFn: () => api.get<any[]>('/api/quality/risk-consultations') });
  const { data: batches = [] } = useQuery({ queryKey: ['batches', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batches') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: warehouses = [] } = useQuery({ queryKey: ['warehouses', accountSet], queryFn: () => api.get<any[]>('/api/mdm/warehouses') });

  const { data: disLogs = [], refetch: refetchDis } = useQuery({
    queryKey: ['q-dis-logs', disDrawer?.id],
    queryFn: () => api.get<any[]>(`/api/quality/return-applies/${disDrawer.id}/disinfections`),
    enabled: Boolean(disDrawer?.id),
  });

  const refresh = () => {
    ['q-returns', 'q-holds', 'q-disposals', 'q-adverse', 'q-recalls', 'q-accidents', 'q-risks', 'batches', 'sales-obs', 'alerts-summary'].forEach((k) =>
      qc.invalidateQueries({ queryKey: [k] }),
    );
  };

  const handlePrint = async (code: string, docId?: string) => {
    const data = await fetchRealPrintDoc(code, docId);
    if (data) setPrintDoc(data);
  };

  const selectedOb = outbounds.find((o: any) => o.id === selObId);

  return (
    <>
      <PageHeader
        icon={<WarningOutlined />}
        title="质量事件闭环与风险会商中心"
        subtitle="覆盖销后退货消毒、不合格品控制、监督销毁、产品召回、不良事件上报、质量事故与风险会商全流程"
        tags={[{ label: 'QR-008 / 019 / 020 / 037~045', color: 'orange' }]}
        extra={
          <Button type="primary" icon={<PlusOutlined />} onClick={() => { setActiveTab('returns'); retForm.resetFields(); setSelObId(null); setRetOpen(true); }}>
            新建销售退回申请
          </Button>
        }
      />

      <KpiStrip
        style={{ marginBottom: 14 }}
        items={[
          { key: 'returns', label: '销售退回申请', value: returns.length, suffix: '张', hint: 'QR-038 / 037 / 043', tone: 'primary', onClick: () => setActiveTab('returns') },
          { key: 'holds', label: '不合格品锁定', value: holds.length, suffix: '批', hint: 'QR-008 隔离控制', tone: holds.length > 0 ? 'danger' : 'success', onClick: () => setActiveTab('holds') },
          { key: 'disposals', label: '监督销毁记录', value: disposals.length, suffix: '单', hint: 'QR-039 三级审批', tone: 'warning', onClick: () => setActiveTab('disposals') },
          { key: 'recalls', label: '召回 / 不良事件', value: recalls.length + adverse.length, suffix: '起', hint: `召回 ${recalls.length} · 不良 ${adverse.length}`, tone: recalls.length + adverse.length > 0 ? 'danger' : 'neutral', onClick: () => setActiveTab('recalls') },
          { key: 'risks', label: '事故调查 / 会商', value: accidents.length + risks.length, suffix: '份', hint: `事故 ${accidents.length} · 会商 ${risks.length}`, tone: 'info', onClick: () => setActiveTab('risks') },
        ]}
      />

      <Card style={{ borderRadius: 12, borderColor: '#e5e9f0' }}>
        <FlowStepper
          activeKey={activeTab}
          onSelect={setActiveTab}
          style={{ marginBottom: 12 }}
          steps={[
            { key: 'returns', stepNo: '01', label: '销后退货/消毒', subtitle: 'QR-038/037/043', count: returns.length, countTone: 'primary' },
            { key: 'holds', stepNo: '02', label: '不合格品控制', subtitle: 'QR-008 锁定隔离', count: holds.length, countTone: holds.length > 0 ? 'danger' : 'default' },
            { key: 'disposals', stepNo: '03', label: '销毁处理', subtitle: 'QR-039 报废销毁', count: disposals.length, countTone: 'warning' },
            { key: 'recalls', stepNo: '04', label: '产品召回', subtitle: 'QR-020 召回通知', count: recalls.length, countTone: recalls.length > 0 ? 'danger' : 'default' },
            { key: 'adverse', stepNo: '05', label: '不良事件', subtitle: 'QR-019 监测报告', count: adverse.length },
            { key: 'accidents', stepNo: '06', label: '质量事故', subtitle: 'QR-029 根因分析', count: accidents.length },
            { key: 'risks', stepNo: '07', label: '风险会商', subtitle: 'QR-045 预防决策', count: risks.length },
          ]}
        />
        <Tabs
          activeKey={activeTab}
          onChange={setActiveTab}
          items={[
          {
            key: 'returns',
            label: `销售退回 QR-038/037/043（${returns.length}）`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { retForm.resetFields(); setSelObId(null); setRetOpen(true); }}>新建销售退回申请</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-037')}>打印清洁消毒汇总 (QR-037)</Button>
                </Space>
                <Table
                  rowKey="id"
                  size="small"
                  dataSource={returns}
                  columns={[
                    { title: '退回单号', dataIndex: 'return_no' },
                    { title: '原出库单', dataIndex: 'outbound_no' },
                    { title: '客户', dataIndex: 'customer_name' },
                    { title: '结算/运费', render: (_, r) => `${r.pay_method || 'BANK'} / ￥${r.freight_amount ?? 0}` },
                    { title: '温控设备/温度', render: (_, r) => `${r.transport_equipment || '-'} / ${r.temp_record || '-'}` },
                    { title: '消毒次数', dataIndex: 'disinfection_count' },
                    { title: '原因', dataIndex: 'reason', ellipsis: true },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'INSPECTED' ? 'green' : v === 'APPROVED' ? 'blue' : v === 'IN_APPROVAL' ? 'processing' : 'default'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          {(r.status === 'DRAFT' || r.status === 'RETURNED') && (
                            <Button size="small" type="link" icon={<SendOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/quality/return-applies/${r.id}/submit`); message.success(res.message); refresh(); }}>提交审批</Button>
                          )}
                          <Button size="small" type="link" onClick={() => { setDisDrawer(r); disForm.resetFields(); }}>消毒</Button>
                          {r.status === 'APPROVED' && (
                            <Button size="small" type="link" onClick={() => {
                              const qty = Number(r.items?.[0]?.return_qty || 0);
                              setInspTarget(r); inspForm.setFieldsValue({ qualified_qty: qty, unqualified_qty: 0 });
                            }}>重验入库</Button>
                          )}
                          <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-038', r.id)}>QR-038</Button>
                          {r.status === 'INSPECTED' && (
                            <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-043', r.id)}>QR-043</Button>
                          )}
                          <DocFlowButton docType="SALES_RETURN_APPLY" docId={r.id} docNo={r.return_no} title="销售退回申请" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'holds',
            label: `不合格/疑问控制 QR-008（${holds.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button type="primary" danger icon={<PlusOutlined />} onClick={() => { holdForm.resetFields(); setHoldOpen(true); }}>登记锁定不合格批</Button>
                </div>
                <Table
                  rowKey="id"
                  size="small"
                  dataSource={holds}
                  columns={[
                    { title: '报告单号', dataIndex: 'hold_no' },
                    { title: '器械', dataIndex: 'product_name' },
                    { title: '批号', dataIndex: 'batch_no' },
                    { title: '仓库/供应商', render: (_, r) => `${r.warehouse_name || '-'} / ${r.source_supplier || '-'}` },
                    { title: '数量/损失额', render: (_, r) => `${r.qty} / ￥${r.loss_amount ?? 0}` },
                    { title: '原因', dataIndex: 'reason' },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'RELEASED' ? 'green' : v === 'DISPOSED' ? 'default' : v === 'PENDING_RELEASE' ? 'processing' : 'red'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          {(r.status === 'LOCKED' || r.status === 'PENDING_RELEASE' || r.status === 'RETURNED') && (
                            <PermissionGate permission="quality:doubt:manage">
                              <Button size="small" type="link" icon={<CheckCircleOutlined />} onClick={() => { setReleaseTarget(r); releaseForm.resetFields(); }}>
                                审批/解锁
                              </Button>
                            </PermissionGate>
                          )}
                          <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-008', r.id)}>打印</Button>
                          <DocFlowButton docType="QUALITY_HOLD" docId={r.id} docNo={r.hold_no} title="疑问器械控制" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'disposals',
            label: `报废销毁 QR-039（${disposals.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button danger icon={<PlusOutlined />} onClick={() => { dispForm.resetFields(); setDispOpen(true); }}>新建双人监销销毁单</Button>
                </div>
                <Table
                  rowKey="id"
                  size="small"
                  dataSource={disposals}
                  columns={[
                    { title: '销毁单号', dataIndex: 'disposal_no' },
                    { title: '器械', dataIndex: 'product_name' },
                    { title: '批号', dataIndex: 'batch_no' },
                    { title: '数量/损失', render: (_, r) => `${r.qty} / ￥${r.loss_amount ?? 0}` },
                    { title: '销毁日期/机构', render: (_, r) => `${r.disposal_date || '-'} / ${r.disposal_org || '-'}` },
                    { title: '销毁人', dataIndex: 'destroyer_name' },
                    { title: '监销人', dataIndex: 'supervisor_name' },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'POSTED' ? 'green' : v === 'IN_APPROVAL' ? 'processing' : 'default'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          {(r.status === 'DRAFT' || r.status === 'RETURNED') && (
                            <Button size="small" type="link" icon={<SendOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/quality/disposals/${r.id}/submit`); message.success(res.message); refresh(); }}>提交审批并扣库</Button>
                          )}
                          <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-039', r.id)}>打印</Button>
                          <DocFlowButton docType="DISPOSAL" docId={r.id} docNo={r.disposal_no} title="报废销毁单" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'recalls',
            label: `召回反查与实施 QR-020/040（${recalls.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button type="primary" danger icon={<PlusOutlined />} onClick={() => { recallForm.resetFields(); setRecallOpen(true); }}>发起召回(自动反查客户)</Button>
                </div>
                <Table
                  rowKey="id"
                  size="small"
                  dataSource={recalls}
                  columns={[
                    { title: '召回单号', dataIndex: 'recall_no', render: (v) => <Tag color="red">{v}</Tag> },
                    { title: '级别/发起方', render: (_, r) => `${r.recall_level} / ${r.initiator || '企业主动'}` },
                    { title: '器械/批号', render: (_, r) => `${r.product_name || ''} / ${r.batch_no}` },
                    { title: '备案号/方式', render: (_, r) => `${r.authority_filing_no || '-'} / ${r.notify_method || '-'}` },
                    { title: '受影响客户', render: (_, r) => (r.affected_customers || []).map((c: any) => `${c.customer_name}(${c.qty})`).join('、') || '无出库' },
                    { title: '实收数量', dataIndex: 'actual_recovered_qty' },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'COMPLETED' ? 'green' : 'orange'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setRecallEdit(r); recallEditForm.setFieldsValue(r); }}>实施报告</Button>
                          <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-020', r.id)}>QR-020</Button>
                          <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-040', r.id)}>QR-040</Button>
                          <DocFlowButton docType="RECALL" docId={r.id} docNo={r.recall_no} title="器械召回单" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'adverse',
            label: `不良事件 QR-019（${adverse.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditingAe(null); aeForm.resetFields(); setAeOpen(true); }}>上报不良事件</Button>
                </div>
                <Table rowKey="id" size="small" dataSource={adverse} columns={[
                  { title: '单号', dataIndex: 'event_no' }, { title: '严重度/伤害', render: (_, r) => `${r.severity} / ${r.injury_level || '-'}` },
                  { title: '器械/注册证', render: (_, r) => `${r.product_name || '-'} / ${r.reg_cert_no || '-'}` }, { title: '批号', dataIndex: 'batch_no' },
                  { title: '使用单位', dataIndex: 'use_unit_name', render: (v) => v || '-' },
                  { title: '国家报告号', dataIndex: 'national_report_no', render: (v) => v || '-' },
                  { title: '描述', dataIndex: 'description', ellipsis: true },
                  { title: '上报状态', dataIndex: 'report_status', render: (v) => <Tag color={v === 'CLOSED' ? 'green' : v === 'REPORTED' ? 'blue' : 'orange'}>{v}</Tag> },
                  {
                    title: '操作',
                    render: (_, r) => (
                      <Space size={4}>
                        <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditingAe(r); aeForm.setFieldsValue(r); setAeOpen(true); }}>流转/编辑</Button>
                        <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-019', r.id)}>打印</Button>
                        <DocFlowButton docType="ADVERSE_EVENT" docId={r.id} docNo={r.event_no} title="不良事件" />
                      </Space>
                    ),
                  },
                ]} />
              </>
            ),
          },
          {
            key: 'accidents',
            label: `质量事故调查 QR-029（${accidents.length}）`,
            children: (
              <>
                <div style={{ marginBottom: 12, textAlign: 'right' }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditingAcc(null); accForm.resetFields(); setAccOpen(true); }}>登记质量事故</Button>
                </div>
                <Table rowKey="id" size="small" dataSource={accidents} columns={[
                  { title: '单号', dataIndex: 'accident_no' }, { title: '日期', dataIndex: 'occur_date' },
                  { title: '标题', dataIndex: 'title' }, { title: '原因分析', dataIndex: 'root_cause', ellipsis: true },
                  { title: 'CAPA', dataIndex: 'capa_plan', ellipsis: true },
                  { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'CLOSED' ? 'green' : 'red'}>{v}</Tag> },
                  {
                    title: '操作',
                    render: (_, r) => (
                      <Space size={4}>
                        <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditingAcc(r); accForm.setFieldsValue(r); setAccOpen(true); }}>编辑/结案</Button>
                        <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-029', r.id)}>打印</Button>
                        <DocFlowButton docType="QUALITY_ACCIDENT" docId={r.id} docNo={r.accident_no} title="质量事故" />
                      </Space>
                    ),
                  },
                ]} />
              </>
            ),
          },
          {
            key: 'risks',
            label: `风险会商 QR-045（${risks.length}）`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditingRisk(null); riskForm.resetFields(); setRiskOpen(true); }}>新增风险会商</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-045')}>打印汇总 (QR-045)</Button>
                </Space>
                <Table rowKey="id" size="small" dataSource={risks} columns={[
                  { title: '单号', dataIndex: 'consult_no' }, { title: '日期', dataIndex: 'consult_date' },
                  { title: '议题', dataIndex: 'topic' }, { title: '参会人', dataIndex: 'attendees' },
                  { title: '评估', dataIndex: 'assessment', ellipsis: true }, { title: '决策', dataIndex: 'decision', ellipsis: true },
                  {
                    title: '操作',
                    render: (_, r) => (
                      <Space size={4}>
                        <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditingRisk(r); riskForm.setFieldsValue(r); setRiskOpen(true); }}>编辑</Button>
                        <DocFlowButton docType="RISK_CONSULT" docId={r.id} docNo={r.consult_no} title="风险会商" />
                      </Space>
                    ),
                  },
                ]} />
              </>
            ),
          },
        ]}
      />

      {/* 新建退货申请 */}
      <Modal title="新建销售退回申请 (QR-038 防超退)" width={680} open={retOpen} onCancel={() => setRetOpen(false)} destroyOnHidden onOk={async () => {
        const v = await retForm.validateFields();
        const res = await api.post<{ message: string }>('/api/quality/return-applies', v);
        message.success(res.message); setRetOpen(false); refresh();
      }}>
        <Form form={retForm} layout="vertical" initialValues={{ return_qty: 1, pay_method: 'BANK', freight_amount: 0 }}>
          <Form.Item name="outbound_id" label="关联原销售出库单" rules={[{ required: true }]}>
            <Select showSearch optionFilterProp="label" onChange={(val) => { setSelObId(val); retForm.setFieldValue('outbound_item_id', undefined); }}
              options={outbounds.map((o: any) => ({ value: o.id, label: `${o.outbound_no} | ${o.customer_name || ''}` }))} />
          </Form.Item>
          <Form.Item name="outbound_item_id" label="原出库明细批次" rules={[{ required: true }]}>
            <Select options={(selectedOb?.items || []).map((i: any) => ({
              value: i.id,
              label: `${i.product_name} | 批号 ${i.batch_no} | 可退 ${Number(i.qty) - Number(i.returned_qty || 0)}`,
            }))} />
          </Form.Item>
          <Space wrap style={{ width: '100%' }}>
            <Form.Item name="return_qty" label="退货数量" rules={[{ required: true }]}><InputNumber min={0.01} style={{ width: 120 }} /></Form.Item>
            <Form.Item name="warehouse_id" label="退入仓库"><Select allowClear style={{ width: 170 }} options={warehouses.map((w: any) => ({ value: w.id, label: w.name }))} /></Form.Item>
            <Form.Item name="pay_method" label="结算方式"><Select style={{ width: 130 }} options={[{ value: 'BANK', label: '对公转账' }, { value: 'MONTHLY', label: '月结' }, { value: 'CASH', label: '现金' }]} /></Form.Item>
            <Form.Item name="freight_amount" label="退货运费(元)"><InputNumber min={0} style={{ width: 130 }} /></Form.Item>
          </Space>
          <Space wrap style={{ width: '100%' }}>
            <Form.Item name="transport_equipment" label="运输/温控设备"><Input placeholder="如 冷藏箱LCX-01" style={{ width: 280 }} /></Form.Item>
            <Form.Item name="temp_record" label="退回温度记录"><Input placeholder="如 到货5.2℃ 正常" style={{ width: 280 }} /></Form.Item>
          </Space>
          <Form.Item name="reason" label="退货原因" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>

      {/* 消毒记录抽屉 */}
      <Drawer title={`退换货清洁消毒记录 QR-037 — ${disDrawer?.return_no || ''}`} width={600} open={!!disDrawer} onClose={() => setDisDrawer(null)}>
        <Form form={disForm} layout="inline" initialValues={{ method: '75%医用酒精擦拭外包装', area_name: '退货消毒区' }} onFinish={async (v) => {
          await api.post(`/api/quality/return-applies/${disDrawer.id}/disinfect`, v);
          message.success('消毒记录已保存'); disForm.resetFields(); refetchDis(); refresh();
        }} style={{ marginBottom: 16, rowGap: 8 }}>
          <Form.Item name="method" rules={[{ required: true }]}><Input placeholder="消毒方法" style={{ width: 200 }} /></Form.Item>
          <Form.Item name="area_name"><Input placeholder="区域" style={{ width: 120 }} /></Form.Item>
          <Button type="primary" htmlType="submit">记录消毒</Button>
        </Form>
        <Table rowKey="id" size="small" dataSource={disLogs} columns={[
          { title: '日期', dataIndex: 'disinfect_date' }, { title: '方法', dataIndex: 'method' },
          { title: '区域', dataIndex: 'area_name' }, { title: '操作人', dataIndex: 'operator_name' },
        ]} />
      </Drawer>

      {/* 退货重验入库 */}
      <Modal title={`退货重验入库 (QR-043) — ${inspTarget?.return_no || ''}`} open={!!inspTarget} onCancel={() => setInspTarget(null)} destroyOnHidden onOk={async () => {
        const v = await inspForm.validateFields();
        const res = await api.post<{ message: string }>(`/api/quality/return-applies/${inspTarget.id}/inspect`, v);
        message.success(res.message); setInspTarget(null); refresh();
      }}>
        <Form form={inspForm} layout="vertical">
          <Form.Item name="qualified_qty" label="重验合格数量（回合格品区）" rules={[{ required: true }]}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="unqualified_qty" label="重验不合格数量（隔离至不合格品区）" rules={[{ required: true }]}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item>
        </Form>
      </Modal>

      {/* 锁定/解锁 */}
      <Modal title="不合格/疑问器械锁定 (QR-008)" width={680} open={holdOpen} onCancel={() => setHoldOpen(false)} onOk={async () => {
        const v = await holdForm.validateFields();
        const res = await api.post<{ message: string }>('/api/quality/holds', v);
        message.success(res.message); setHoldOpen(false); refresh();
      }} destroyOnHidden>
        <Form form={holdForm} layout="vertical" initialValues={{ loss_amount: 0 }}>
          <Form.Item name="batch_id" label="锁定批次" rules={[{ required: true }]}><Select options={batches.map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} (${b.qty_on_hand})` }))} /></Form.Item>
          <Space wrap>
            <Form.Item name="warehouse_name" label="所在仓库"><Input style={{ width: 170 }} /></Form.Item>
            <Form.Item name="source_supplier" label="来源供应商"><Input style={{ width: 200 }} /></Form.Item>
            <Form.Item name="sterilization_batch" label="灭菌批号"><Input style={{ width: 150 }} /></Form.Item>
            <Form.Item name="loss_amount" label="预估损失(元)"><InputNumber min={0} style={{ width: 130 }} /></Form.Item>
          </Space>
          <Form.Item name="reason" label="不合格/疑问原因" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
          <Form.Item name="investigation_result" label="调查结果"><Input.TextArea rows={2} /></Form.Item>
          <Form.Item name="corrective_action" label="纠正措施"><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>

      <Modal
        title={`批准/提交解锁疑问报告单${releaseTarget ? `（${releaseTarget.hold_no}）` : ''}`}
        open={Boolean(releaseTarget)}
        onCancel={() => setReleaseTarget(null)}
        footer={[
          <Button key="cancel" onClick={() => setReleaseTarget(null)}>取消</Button>,
          <Button key="wf" onClick={async () => {
            const v = await releaseForm.validateFields();
            const res = await api.post<{ message: string }>(`/api/quality/holds/${releaseTarget.id}/submit-release`, v);
            message.success(res.message); setReleaseTarget(null); refresh();
          }}>提交放行审批流</Button>,
          <Button key="ok" type="primary" onClick={async () => {
            const v = await releaseForm.validateFields();
            const res = await api.post<{ message: string }>(`/api/quality/holds/${releaseTarget.id}/release`, v);
            message.success(res.message); setReleaseTarget(null); refresh();
          }}>质量负责人直接解锁</Button>,
        ]}
        destroyOnHidden
      >
        <Form form={releaseForm} layout="vertical">
          <Form.Item name="comment" label="质量负责人调查与放行意见" rules={[{ required: true, message: '请填写解锁放行意见' }]}>
            <Input.TextArea rows={3} placeholder="例如：经质量部复查包装与检验报告无异常，批准解锁恢复可售" />
          </Form.Item>
        </Form>
      </Modal>

      {/* 销毁单 */}
      <Modal title="新建双人监销报废销毁单 (QR-039，审批通过后扣库)" width={680} open={dispOpen} onCancel={() => setDispOpen(false)} onOk={async () => {
        const v = await dispForm.validateFields();
        const res = await api.post<{ message: string }>('/api/quality/disposals', v);
        message.success(res.message); setDispOpen(false); refresh();
      }} destroyOnHidden>
        <Form form={dispForm} layout="vertical" initialValues={{ qty: 1, supervisor_name: '黄铖荣', loss_amount: 0 }}>
          <Form.Item name="batch_id" label="销毁批次" rules={[{ required: true }]}><Select options={batches.map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} (${b.qty_on_hand})` }))} /></Form.Item>
          <Space wrap>
            <Form.Item name="qty" label="销毁数量" rules={[{ required: true }]}><InputNumber min={1} style={{ width: 120 }} /></Form.Item>
            <Form.Item name="loss_amount" label="损失金额(元)"><InputNumber min={0} style={{ width: 130 }} /></Form.Item>
            <Form.Item name="disposal_date" label="销毁日期"><Input placeholder="YYYY-MM-DD" style={{ width: 140 }} /></Form.Item>
            <Form.Item name="evidence_no" label="联单/凭证号"><Input style={{ width: 160 }} /></Form.Item>
          </Space>
          <Space wrap>
            <Form.Item name="supervisor_name" label="监销人（双人留痕必填）" rules={[{ required: true }]}><Input style={{ width: 160 }} /></Form.Item>
            <Form.Item name="supervisor_dept" label="监销部门"><Input style={{ width: 150 }} /></Form.Item>
            <Form.Item name="approver_name" label="审批人"><Input style={{ width: 140 }} /></Form.Item>
            <Form.Item name="disposal_org" label="处置机构"><Input style={{ width: 220 }} /></Form.Item>
          </Space>
          <Form.Item name="method" label="销毁方式"><Input placeholder="专业医疗废物无害化销毁" /></Form.Item>
          <Form.Item name="location" label="销毁地点"><Input placeholder="指定危废处置点" /></Form.Item>
          <Form.Item name="reason" label="销毁原因" rules={[{ required: true }]}><Input /></Form.Item>
        </Form>
      </Modal>

      {/* 召回新建 & 实施报告 */}
      <Modal title="发起器械召回并自动反查客户 (QR-020)" width={680} open={recallOpen} onCancel={() => setRecallOpen(false)} onOk={async () => {
        const v = await recallForm.validateFields();
        const res = await api.post<{ message: string }>('/api/quality/recalls', v);
        message.success(res.message); setRecallOpen(false); refresh();
      }} destroyOnHidden>
        <Form form={recallForm} layout="vertical" initialValues={{ recall_level: 'LEVEL_2', initiator: '企业主动' }}>
          <Space wrap>
            <Form.Item name="recall_level" label="召回级别"><Select style={{ width: 150 }} options={[{ value: 'LEVEL_1', label: '一级（最严重）' }, { value: 'LEVEL_2', label: '二级' }, { value: 'LEVEL_3', label: '三级' }]} /></Form.Item>
            <Form.Item name="initiator" label="发起方"><Select style={{ width: 140 }} options={[{ value: '企业主动', label: '企业主动' }, { value: '生产企业通知', label: '生产企业通知' }, { value: '药监责令', label: '药监责令' }]} /></Form.Item>
            <Form.Item name="notify_date" label="通知日期"><Input placeholder="YYYY-MM-DD" style={{ width: 140 }} /></Form.Item>
            <Form.Item name="plan_complete_date" label="计划完成日"><Input placeholder="YYYY-MM-DD" style={{ width: 140 }} /></Form.Item>
          </Space>
          <Space wrap>
            <Form.Item name="authority_filing_no" label="药监备案号"><Input style={{ width: 220 }} /></Form.Item>
            <Form.Item name="notify_method" label="通知方式"><Input placeholder="书面函/电话/微信/公告" style={{ width: 240 }} /></Form.Item>
          </Space>
          <Form.Item name="product_id" label="器械品种" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
          <Form.Item name="batch_no" label="召回批号" rules={[{ required: true }]}><Input placeholder="请输入批号" /></Form.Item>
          <Form.Item name="reason" label="召回原因" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>

      <Modal title={`召回计划实施情况报告 (QR-040) — ${recallEdit?.recall_no || ''}`} open={!!recallEdit} onCancel={() => setRecallEdit(null)} destroyOnHidden onOk={async () => {
        const v = await recallEditForm.validateFields();
        const res = await api.put<{ message: string }>(`/api/quality/recalls/${recallEdit.id}`, v);
        message.success(res.message); setRecallEdit(null); refresh();
      }}>
        <Form form={recallEditForm} layout="vertical">
          <Form.Item name="notify_count" label="已通知客户家数"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="actual_recovered_qty" label="实际召回数量"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="disposal_method" label="处置方式"><Input placeholder="例如 退回厂家升级 / 监督销毁" /></Form.Item>
          <Form.Item name="plan_summary" label="实施进度与结果总结"><Input.TextArea rows={3} /></Form.Item>
          <Form.Item name="conclusion" label="结案结论"><Input /></Form.Item>
          <Form.Item name="status" label="状态"><Select options={[{ value: 'IN_PROGRESS', label: '实施中' }, { value: 'COMPLETED', label: '已完成结案' }]} /></Form.Item>
        </Form>
      </Modal>

      {/* 不良事件 */}
      <Modal title={editingAe ? '编辑/流转不良事件 (QR-019)' : '上报不良事件 (QR-019)'} width={720} open={aeOpen} onCancel={() => setAeOpen(false)} destroyOnHidden onOk={async () => {
        const v = await aeForm.validateFields();
        if (editingAe) await api.put(`/api/quality/adverse-events/${editingAe.id}`, v);
        else await api.post('/api/quality/adverse-events', v);
        message.success('已保存'); setAeOpen(false); refresh();
      }}>
        <Form form={aeForm} layout="vertical" initialValues={{ severity: 'GENERAL', report_status: 'PENDING' }}>
          <Space wrap>
            <Form.Item name="severity" label="严重程度"><Select style={{ width: 120 }} options={[{ value: 'GENERAL', label: '一般' }, { value: 'SERIOUS', label: '严重' }, { value: 'DEATH', label: '死亡' }]} /></Form.Item>
            <Form.Item name="injury_level" label="伤害程度"><Select allowClear style={{ width: 140 }} options={[{ value: '无伤害', label: '无伤害' }, { value: '轻度伤害', label: '轻度伤害' }, { value: '严重伤害', label: '严重伤害' }, { value: '死亡', label: '死亡' }]} /></Form.Item>
            <Form.Item name="report_status" label="上报状态"><Select style={{ width: 130 }} options={[{ value: 'PENDING', label: '待上报' }, { value: 'REPORTED', label: '已上报药监' }, { value: 'CLOSED', label: '已闭环' }]} /></Form.Item>
            <Form.Item name="reported_date" label="上报日期"><Input placeholder="YYYY-MM-DD" style={{ width: 140 }} /></Form.Item>
          </Space>
          <Space wrap>
            <Form.Item name="product_id" label="关联器械"><Select allowClear style={{ width: 220 }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
            <Form.Item name="batch_no" label="批号"><Input style={{ width: 160 }} /></Form.Item>
            <Form.Item name="reg_cert_no" label="注册证号"><Input style={{ width: 200 }} /></Form.Item>
          </Space>
          <Space wrap>
            <Form.Item name="manufacturer_name" label="生产企业"><Input style={{ width: 220 }} /></Form.Item>
            <Form.Item name="use_unit_name" label="使用单位"><Input style={{ width: 200 }} /></Form.Item>
            <Form.Item name="occur_place" label="发生场所"><Input style={{ width: 160 }} /></Form.Item>
          </Space>
          <Form.Item name="national_report_no" label="国家监测系统报告编号"><Input /></Form.Item>
          <Form.Item name="description" label="事件描述" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
          <Form.Item name="follow_up_action" label="后续跟踪处置措施"><Input.TextArea rows={2} /></Form.Item>
          <Form.Item name="conclusion" label="调查结论"><Input /></Form.Item>
        </Form>
      </Modal>

      {/* 质量事故调查 (QR-029) */}
      <Modal title={editingAcc ? '编辑/结案质量事故 (QR-029)' : '登记质量事故调查 (QR-029)'} open={accOpen} onCancel={() => setAccOpen(false)} destroyOnHidden onOk={async () => {
        const v = await accForm.validateFields();
        if (editingAcc) await api.put(`/api/quality/accidents/${editingAcc.id}`, v);
        else await api.post('/api/quality/accidents', v);
        message.success('已保存'); setAccOpen(false); refresh();
      }}>
        <Form form={accForm} layout="vertical" initialValues={{ status: 'OPEN' }}>
          <Form.Item name="title" label="事故标题" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="description" label="经过描述" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
          <Form.Item name="root_cause" label="根本原因分析"><Input.TextArea rows={2} /></Form.Item>
          <Form.Item name="capa_plan" label="纠正预防措施 (CAPA)"><Input.TextArea rows={2} /></Form.Item>
          <Form.Item name="status" label="状态"><Select options={[{ value: 'OPEN', label: '调查中' }, { value: 'CLOSED', label: '已结案' }]} /></Form.Item>
        </Form>
      </Modal>

      {/* 风险会商 (QR-045) */}
      <Modal title={editingRisk ? '编辑风险会商记录' : '新增风险会商记录 (QR-045)'} open={riskOpen} onCancel={() => setRiskOpen(false)} destroyOnHidden onOk={async () => {
        const v = await riskForm.validateFields();
        if (editingRisk) await api.put(`/api/quality/risk-consultations/${editingRisk.id}`, v);
        else await api.post('/api/quality/risk-consultations', v);
        message.success('已保存'); setRiskOpen(false); refresh();
      }}>
        <Form form={riskForm} layout="vertical">
          <Form.Item name="topic" label="会商议题" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="attendees" label="参会人员" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="assessment" label="风险评估结论" rules={[{ required: true }]}><Input.TextArea rows={3} /></Form.Item>
          <Form.Item name="decision" label="控制措施与决策"><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>

      <PrintPreviewModal open={!!printDoc} onClose={() => setPrintDoc(null)} doc={printDoc} />
    </Card>
    </>
  );
}
