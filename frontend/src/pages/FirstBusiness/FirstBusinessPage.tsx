import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { FlowStepper, KpiStrip, PageHeader } from '../../components/ui';
import {
  Button,
  Card,
  Col,
  Descriptions,
  Drawer,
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
  EditOutlined,
  EyeOutlined,
  FileProtectOutlined,
  PlusOutlined,
  PrinterOutlined,
  ReloadOutlined,
  SendOutlined,
} from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import dayjs from 'dayjs';
import { api } from '../../api/client';
import { AttachmentPanel } from '../../components/AttachmentPanel';
import { PrintPreviewModal, fetchRealPrintDoc, type PrintDocData } from '../../components/PrintPreviewModal';
import { useAuthStore } from '../../stores/authStore';

interface FbAppRow {
  id: string;
  app_no: string;
  app_type: 'SUPPLIER' | 'PRODUCT' | 'CUSTOMER' | 'CARRIER';
  title: string;
  applicant_name: string;
  status: string;
  payload_json: Record<string, any>;
  workflow_instance_id: string | null;
  linked_entity_id: string | null;
  remark: string | null;
  created_at: string;
}

const APP_TYPES = [
  { key: 'PRODUCT', label: '首营产品 (QR-034)', qr: 'QR-034' },
  { key: 'SUPPLIER', label: '首营企业 (QR-035)', qr: 'QR-035' },
  { key: 'CUSTOMER', label: '客户资质 (QR-042)', qr: 'QR-042' },
  { key: 'CARRIER', label: '承运商准入 (QR-033)', qr: 'QR-033' },
];

const FIELD_LABELS: Record<string, string> = {
  code: '档案编码',
  pinyin_code: '助记码',
  name: '正式名称',
  generic_name: '通用名',
  spec: '规格',
  model: '型号',
  unit: '基本单位',
  pack_spec: '包装规格',
  pack_unit: '大包装单位',
  pack_rate: '包装换算率',
  manage_class: '管理类别',
  device_type: '器械类型',
  registrant_name: '注册人/备案人',
  contract_manufacturer: '受托生产企业',
  mfg_license_no: '生产许可证号',
  mfg_license_expiry: '生产许可效期',
  quality_standard: '质量标准',
  business_scope: '经营范围',
  intended_use: '适用范围',
  storage_condition: '储运条件',
  reg_cert_no: '注册证/备案凭证号',
  reg_cert_expiry: '注册证有效期',
  di_code: 'DI/UDI 产品标识',
  default_tax_rate: '默认税率(%)',
  purchase_price: '参考进价',
  sale_price: '参考售价',
  retail_price: '零售指导价',
  is_cold_chain: '是否冷链',
  is_implantable: '是否植介入',
  expiry_near_days: '近效期预警天数',
  shelf_life_months: '保质期(月)',
  company_type: '企业类型',
  legal_rep: '法定代表人',
  qa_director: '质量负责人',
  credit_code: '统一信用代码',
  credit_code_expiry: '信用代码效期',
  biz_license_no: '营业执照号',
  biz_license_expiry: '执照有效期',
  med_license_no: '经营/生产许可证号',
  med_license_expiry: '许可证有效期',
  gsp_cert_no: 'GSP证书号',
  gsp_cert_expiry: 'GSP效期',
  quality_agreement_expiry: '质保协议效期',
  medical_inst_license_no: '医疗机构执业许可号',
  medical_inst_license_expiry: '执业许可效期',
  has_delivery_note_sample: '随货同行单样式留存',
  has_seal_sample: '企业印章样式留存',
  has_bank_permit: '开户许可证留存',
  sales_rep_name: '业务员姓名',
  sales_rep_phone: '业务员电话',
  sales_rep_auth_expiry: '授权效期',
  buyer_name: '授权采购员',
  buyer_auth_expiry: '采购授权效期',
  picker_name: '授权提货员',
  picker_auth_expiry: '提货授权效期',
  customer_type: '客户类型',
  region_name: '所属地区',
  usage_requirement: '使用需求说明',
  transport_license_no: '运输许可/委托协议号',
  transport_license_expiry: '运输协议效期',
  transport_mode: '运输方式',
  insurance_rate: '保险费率',
  deductible_amount: '免赔金额',
  tax_rate: '税率(%)',
  auth_expiry: '委托效期',
};

const STATUS_TAGS: Record<string, { label: string; color: string }> = {
  DRAFT: { label: '草稿', color: 'default' },
  IN_APPROVAL: { label: '审批中', color: 'processing' },
  APPROVED: { label: '已批准入库', color: 'green' },
  REJECTED: { label: '已拒绝', color: 'red' },
  RETURNED: { label: '已驳回', color: 'orange' },
};

export function FirstBusinessPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [appType, setAppType] = useState<'PRODUCT' | 'SUPPLIER' | 'CUSTOMER' | 'CARRIER'>('PRODUCT');
  const [createOpen, setCreateOpen] = useState(false);
  const [editingApp, setEditingApp] = useState<FbAppRow | null>(null);
  const [form] = Form.useForm();
  const [saving, setSaving] = useState(false);
  const [detailApp, setDetailApp] = useState<FbAppRow | null>(null);
  const [printDoc, setPrintDoc] = useState<PrintDocData | null>(null);

  const { data: rows = [], isLoading } = useQuery({
    queryKey: ['fb-apps', accountSet, appType],
    queryFn: () => api.get<FbAppRow[]>(`/api/first-business/applications?app_type=${appType}`),
  });

  const handleSave = async () => {
    const v = await form.validateFields();
    const { title, remark, ...payload } = v;
    setSaving(true);
    try {
      if (editingApp) {
        await api.put(`/api/first-business/applications/${editingApp.id}`, { title, remark, payload_json: payload });
        message.success(`首营申报 ${editingApp.app_no} 已更新`);
      } else {
        const res = await api.post<{ id: string; app_no: string }>('/api/first-business/applications', {
          app_type: appType, title, remark, payload_json: payload,
        });
        message.success(`首营草稿已创建：${res.app_no}`);
      }
      setCreateOpen(false); setEditingApp(null); form.resetFields();
      qc.invalidateQueries({ queryKey: ['fb-apps'] });
    } finally {
      setSaving(false);
    }
  };

  const handleSubmit = async (id: string) => {
    const res = await api.post<{ message: string }>(`/api/first-business/applications/${id}/submit`);
    message.success(res.message);
    qc.invalidateQueries({ queryKey: ['fb-apps'] });
    qc.invalidateQueries({ queryKey: ['alerts-summary'] });
    qc.invalidateQueries({ queryKey: ['wf-tasks'] });
  };

  const handlePrint = async (r: FbAppRow) => {
    const qr = APP_TYPES.find((t) => t.key === r.app_type)?.qr || 'QR-034';
    const data = await fetchRealPrintDoc(qr, r.id);
    if (data) setPrintDoc(data);
  };

  const approvedFbCount = rows.filter((r) => r.status === 'APPROVED').length;
  const inApprovalFbCount = rows.filter((r) => r.status === 'IN_APPROVAL').length;
  const draftOrReturnCount = rows.filter((r) => ['DRAFT', 'RETURNED', 'REJECTED'].includes(r.status)).length;

  return (
    <>
      <PageHeader
        icon={<FileProtectOutlined />}
        title="首营与资质准入审批中心"
        subtitle="提交首营四表 → 质管部审核 → 质量负责人审批 → 通过后自动写入正式主数据档案与合格名录"
        tags={[{ label: 'QR-033 / 034 / 035 / 042', color: 'cyan' }, { label: '审批通过自动建档', color: 'green' }]}
        extra={
          <>
            <Button icon={<ReloadOutlined />} onClick={() => qc.invalidateQueries({ queryKey: ['fb-apps'] })}>刷新</Button>
            <Button type="primary" icon={<PlusOutlined />} onClick={() => {
              setEditingApp(null);
              form.resetFields();
              form.setFieldsValue({ unit: '盒', storage_condition: 'NORMAL', customer_type: 'HOSPITAL', transport_mode: 'NORMAL', expiry_near_days: 180, has_delivery_note_sample: true });
              setCreateOpen(true);
            }}>新建申报</Button>
          </>
        }
      />

      <KpiStrip
        style={{ marginBottom: 14 }}
        items={[
          { key: 'total', label: '当前类别申请总数', value: rows.length, suffix: '份', hint: APP_TYPES.find((t) => t.key === appType)?.label, tone: 'primary' },
          { key: 'in-approval', label: '审批中单据', value: inApprovalFbCount, suffix: '份', hint: '质管审核 / 质量负责人批准', tone: inApprovalFbCount > 0 ? 'info' : 'neutral' },
          { key: 'approved', label: '已批准写入主数据', value: approvedFbCount, suffix: '份', hint: '自动转入合格名录', tone: 'success' },
          { key: 'draft', label: '待提交 / 驳回', value: draftOrReturnCount, suffix: '份', hint: '编辑完善后提交审批', tone: draftOrReturnCount > 0 ? 'warning' : 'neutral' },
        ]}
      />

      <Card style={{ borderRadius: 12, borderColor: '#e5e9f0' }}>
        <FlowStepper
          activeKey={appType}
          onSelect={(k) => setAppType(k as any)}
          style={{ marginBottom: 12 }}
          steps={[
            { key: 'PRODUCT', stepNo: '01', label: '首营产品', subtitle: 'QR-034 注册证/DI', count: appType === 'PRODUCT' ? rows.length : undefined, countTone: 'primary' },
            { key: 'SUPPLIER', stepNo: '02', label: '首营企业(供方)', subtitle: 'QR-035 质保协议', count: appType === 'SUPPLIER' ? rows.length : undefined, countTone: 'primary' },
            { key: 'CUSTOMER', stepNo: '03', label: '客户资质', subtitle: 'QR-042 执业许可', count: appType === 'CUSTOMER' ? rows.length : undefined, countTone: 'primary' },
            { key: 'CARRIER', stepNo: '04', label: '承运商准入', subtitle: 'QR-033 冷链评估', count: appType === 'CARRIER' ? rows.length : undefined, countTone: 'primary' },
          ]}
        />
        <Tabs activeKey={appType} onChange={(k) => setAppType(k as any)} items={APP_TYPES.map((t) => ({ key: t.key, label: t.label }))} />

      <Table<FbAppRow>
        rowKey="id" loading={isLoading} dataSource={rows} pagination={{ pageSize: 20 }}
        columns={[
          { title: '申请单号', dataIndex: 'app_no', width: 175, render: (v) => <Tag color="cyan">{v}</Tag> },
          { title: '申报标题', dataIndex: 'title', render: (v) => <strong>{v}</strong> },
          { title: '申请人', dataIndex: 'applicant_name', width: 95 },
          { title: '审批状态', dataIndex: 'status', width: 120, render: (v) => <Tag color={STATUS_TAGS[v]?.color}>{STATUS_TAGS[v]?.label || v}</Tag> },
          { title: '正式档案联动', dataIndex: 'linked_entity_id', width: 120, render: (v) => (v ? <Tag color="green">已写入主数据</Tag> : <Typography.Text type="secondary">-</Typography.Text>) },
          { title: '创建时间', dataIndex: 'created_at', width: 155, render: (v) => dayjs(v).format('YYYY-MM-DD HH:mm') },
          {
            title: '操作', width: 260, fixed: 'right',
            render: (_, r) => (
              <Space size={2}>
                <Button type="link" size="small" icon={<EyeOutlined />} onClick={() => setDetailApp(r)}>详情</Button>
                {['DRAFT', 'RETURNED', 'REJECTED'].includes(r.status) && (
                  <>
                    <Button type="link" size="small" icon={<EditOutlined />} onClick={() => {
                      setEditingApp(r);
                      form.resetFields();
                      form.setFieldsValue({ title: r.title, remark: r.remark, ...(r.payload_json || {}) });
                      setCreateOpen(true);
                    }}>编辑</Button>
                    <Popconfirm title="提交后将进入统一审批流，确定提交？" onConfirm={() => handleSubmit(r.id)}>
                      <Button type="link" size="small" icon={<SendOutlined />}>提交</Button>
                    </Popconfirm>
                  </>
                )}
                <Button type="link" size="small" icon={<PrinterOutlined />} onClick={() => handlePrint(r)}>打印</Button>
                <DocFlowButton docType={r.app_type} docId={r.id} docNo={r.app_no} title={r.title} />
              </Space>
            ),
          },
        ]}
      />

      <Modal
        title={editingApp ? `编辑首营申报：${editingApp.app_no}` : `新建${APP_TYPES.find((t) => t.key === appType)?.label}`}
        open={createOpen} onCancel={() => { setCreateOpen(false); setEditingApp(null); }} onOk={handleSave} confirmLoading={saving} width={680} destroyOnHidden
      >
        <Form form={form} layout="vertical">
          <Form.Item name="title" label="申报标题" rules={[{ required: true }]}><Input placeholder="例如：首营产品申报：便携式除颤仪" /></Form.Item>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="code" label="档案编码（留空自动生成）"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="name" label="正式名称" rules={[{ required: true }]}><Input /></Form.Item></Col>
          </Row>
          {appType === 'PRODUCT' && (
            <>
              <Row gutter={12}>
                <Col span={6}><Form.Item name="pinyin_code" label="助记码"><Input /></Form.Item></Col>
                <Col span={6}><Form.Item name="generic_name" label="通用名"><Input /></Form.Item></Col>
                <Col span={6}><Form.Item name="spec" label="规格"><Input /></Form.Item></Col>
                <Col span={6}><Form.Item name="model" label="型号"><Input /></Form.Item></Col>
                <Col span={6}><Form.Item name="unit" label="单位"><Input /></Form.Item></Col>
                <Col span={6}><Form.Item name="pack_spec" label="包装规格"><Input /></Form.Item></Col>
                <Col span={6}><Form.Item name="manage_class" label="管理类别" initialValue="II"><Select options={[{ value: 'I', label: 'Ⅰ类' }, { value: 'II', label: 'Ⅱ类' }, { value: 'III', label: 'Ⅲ类' }]} /></Form.Item></Col>
                <Col span={6}><Form.Item name="storage_condition" label="储运条件"><Select options={[{ value: 'NORMAL', label: '常温' }, { value: 'COOL', label: '阴凉' }, { value: 'COLD', label: '冷藏' }, { value: 'FROZEN', label: '冷冻' }]} /></Form.Item></Col>
              </Row>
              <Row gutter={12}>
                <Col span={8}><Form.Item name="reg_cert_no" label="注册证/备案凭证号" rules={[{ required: true }]}><Input /></Form.Item></Col>
                <Col span={8}><Form.Item name="reg_cert_expiry" label="注册证有效期" rules={[{ required: true }]}><Input placeholder="2029-12-31" /></Form.Item></Col>
                <Col span={8}><Form.Item name="registrant_name" label="注册人/备案人"><Input /></Form.Item></Col>
                <Col span={8}><Form.Item name="mfg_license_no" label="生产许可证号"><Input /></Form.Item></Col>
                <Col span={8}><Form.Item name="di_code" label="DI/UDI 产品标识"><Input /></Form.Item></Col>
                <Col span={8}><Form.Item name="default_tax_rate" label="税率(%)" initialValue={13}><InputNumber min={0} max={100} style={{ width: '100%' }} /></Form.Item></Col>
                <Col span={8}><Form.Item name="purchase_price" label="参考进价"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
                <Col span={8}><Form.Item name="sale_price" label="参考售价"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
                <Col span={8}><Form.Item name="is_cold_chain" label="是否冷链" valuePropName="checked"><Switch /></Form.Item></Col>
              </Row>
            </>
          )}
          {appType === 'SUPPLIER' && (
            <>
              <Row gutter={12}>
                <Col span={8}><Form.Item name="company_type" label="企业类型" initialValue="经营企业"><Select options={[{ value: '经营企业', label: '经营企业' }, { value: '生产企业', label: '生产企业' }]} /></Form.Item></Col>
                <Col span={8}><Form.Item name="legal_rep" label="法定代表人"><Input /></Form.Item></Col>
                <Col span={8}><Form.Item name="qa_director" label="质量负责人"><Input /></Form.Item></Col>
                <Col span={12}><Form.Item name="credit_code" label="统一社会信用代码"><Input /></Form.Item></Col>
                <Col span={12}><Form.Item name="biz_license_no" label="营业执照号" rules={[{ required: true }]}><Input /></Form.Item></Col>
                <Col span={12}><Form.Item name="biz_license_expiry" label="执照有效期"><Input placeholder="2030-12-31" /></Form.Item></Col>
                <Col span={12}><Form.Item name="med_license_no" label="经营/生产许可证号" rules={[{ required: true }]}><Input /></Form.Item></Col>
                <Col span={12}><Form.Item name="med_license_expiry" label="许可证有效期"><Input placeholder="2029-12-31" /></Form.Item></Col>
                <Col span={12}><Form.Item name="quality_agreement_expiry" label="质保协议效期"><Input placeholder="2028-12-31" /></Form.Item></Col>
                <Col span={8}><Form.Item name="sales_rep_name" label="业务员"><Input /></Form.Item></Col>
                <Col span={8}><Form.Item name="sales_rep_phone" label="业务员电话"><Input /></Form.Item></Col>
                <Col span={8}><Form.Item name="sales_rep_auth_expiry" label="授权效期"><Input placeholder="2027-12-31" /></Form.Item></Col>
              </Row>
              <Space wrap size={20}>
                <Form.Item name="has_delivery_note_sample" label="随货同行单样式" valuePropName="checked"><Switch /></Form.Item>
                <Form.Item name="has_seal_sample" label="企业印章样式" valuePropName="checked"><Switch /></Form.Item>
                <Form.Item name="has_bank_permit" label="开户许可证" valuePropName="checked"><Switch /></Form.Item>
              </Space>
            </>
          )}
          {appType === 'CUSTOMER' && (
            <>
              <Row gutter={12}>
                <Col span={8}><Form.Item name="customer_type" label="客户类型"><Select options={[{ value: 'HOSPITAL', label: '医疗机构/医院' }, { value: 'DISTRIBUTOR', label: '经营企业' }, { value: 'RESEARCH', label: '科研机构' }, { value: 'OTHER', label: '其他' }]} /></Form.Item></Col>
                <Col span={8}><Form.Item name="legal_rep" label="法定代表人"><Input /></Form.Item></Col>
                <Col span={8}><Form.Item name="region_name" label="所属地区"><Input /></Form.Item></Col>
                <Col span={12}><Form.Item name="biz_license_no" label="营业执照/执业许可号" rules={[{ required: true }]}><Input /></Form.Item></Col>
                <Col span={12}><Form.Item name="biz_license_expiry" label="执照有效期"><Input placeholder="2030-12-31" /></Form.Item></Col>
                <Col span={12}><Form.Item name="medical_inst_license_no" label="医疗机构执业许可号"><Input /></Form.Item></Col>
                <Col span={12}><Form.Item name="medical_inst_license_expiry" label="执业许可效期"><Input placeholder="2029-12-31" /></Form.Item></Col>
                <Col span={6}><Form.Item name="buyer_name" label="采购员"><Input /></Form.Item></Col>
                <Col span={6}><Form.Item name="buyer_auth_expiry" label="采购授权止"><Input placeholder="2027-12-31" /></Form.Item></Col>
                <Col span={6}><Form.Item name="picker_name" label="提货员"><Input /></Form.Item></Col>
                <Col span={6}><Form.Item name="picker_auth_expiry" label="提货授权止"><Input placeholder="2027-12-31" /></Form.Item></Col>
              </Row>
              <Form.Item name="usage_requirement" label="使用需求说明（科研/其他必填）"><Input.TextArea rows={2} /></Form.Item>
            </>
          )}
          {appType === 'CARRIER' && (
            <Row gutter={12}>
              <Col span={8}><Form.Item name="transport_mode" label="运输方式"><Select options={[{ value: 'NORMAL', label: '常温' }, { value: 'COLD', label: '冷链' }]} /></Form.Item></Col>
              <Col span={8}><Form.Item name="biz_license_no" label="营业执照号" rules={[{ required: true }]}><Input /></Form.Item></Col>
              <Col span={8}><Form.Item name="biz_license_expiry" label="执照效期"><Input placeholder="2030-12-31" /></Form.Item></Col>
              <Col span={12}><Form.Item name="transport_license_no" label="运输许可/委托协议号" rules={[{ required: true }]}><Input /></Form.Item></Col>
              <Col span={12}><Form.Item name="transport_license_expiry" label="协议效期"><Input placeholder="2028-12-31" /></Form.Item></Col>
              <Col span={8}><Form.Item name="insurance_rate" label="保险费率"><InputNumber min={0} step={0.0005} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={8}><Form.Item name="deductible_amount" label="免赔金额"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={8}><Form.Item name="tax_rate" label="税率(%)" initialValue={9}><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            </Row>
          )}
          <Form.Item name="remark" label="备注"><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>

      <Drawer
        title={detailApp ? `首营详情：${detailApp.app_no}` : '首营详情'}
        extra={detailApp && <Button size="small" type="primary" icon={<PrinterOutlined />} onClick={() => handlePrint(detailApp)}>打印标准表</Button>}
        open={!!detailApp} onClose={() => setDetailApp(null)} width={600}
      >
        {detailApp && (
          <Space direction="vertical" size={16} style={{ width: '100%' }}>
            <Descriptions bordered size="small" column={2} title="申报基本信息">
              <Descriptions.Item label="申请单号">{detailApp.app_no}</Descriptions.Item>
              <Descriptions.Item label="状态"><Tag color={STATUS_TAGS[detailApp.status]?.color}>{STATUS_TAGS[detailApp.status]?.label || detailApp.status}</Tag></Descriptions.Item>
              <Descriptions.Item label="申报标题" span={2}>{detailApp.title}</Descriptions.Item>
              <Descriptions.Item label="申请人">{detailApp.applicant_name}</Descriptions.Item>
              <Descriptions.Item label="申报时间">{dayjs(detailApp.created_at).format('YYYY-MM-DD HH:mm')}</Descriptions.Item>
              {Object.entries(detailApp.payload_json || {}).map(([k, v]) => (
                <Descriptions.Item key={k} label={FIELD_LABELS[k] || k}>
                  {typeof v === 'boolean' ? (v ? '是' : '否') : String(v ?? '-')}
                </Descriptions.Item>
              ))}
              {detailApp.remark && <Descriptions.Item label="备注" span={2}>{detailApp.remark}</Descriptions.Item>}
            </Descriptions>
            <Card size="small" title="首营电子档案附件">
              <AttachmentPanel entityType="first_business" entityId={detailApp.id} readonly={detailApp.status === 'APPROVED'} />
            </Card>
          </Space>
        )}
      </Drawer>

      <PrintPreviewModal open={!!printDoc} onClose={() => setPrintDoc(null)} doc={printDoc} />
    </Card>
    </>
  );
}
