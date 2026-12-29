import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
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
} from 'antd';
import {
  BookOutlined,
  CarOutlined,
  DeleteOutlined,
  EditOutlined,
  EyeOutlined,
  HomeOutlined,
  InboxOutlined,
  PaperClipOutlined,
  PlusOutlined,
  ShopOutlined,
  UserSwitchOutlined,
} from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { AttachmentPanel } from '../../components/AttachmentPanel';
import { LicenseBadge } from '../../components/LicenseBadge';
import { useAuthStore } from '../../stores/authStore';

export function ManufacturersPage() {
  const qc = useQueryClient();
  const { accountSet, hasPermission } = useAuthStore();
  const canManage = hasPermission('mdm:manufacturer:manage');
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<any | null>(null);
  const [detailRow, setDetailRow] = useState<any | null>(null);
  const [attEntity, setAttEntity] = useState<any | null>(null);
  const [form] = Form.useForm();

  const { data: rows = [], isLoading } = useQuery({ queryKey: ['manufacturers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/manufacturers') });

  const save = async () => {
    const v = await form.validateFields();
    if (editing) await api.put(`/api/mdm/manufacturers/${editing.id}`, v);
    else await api.post('/api/mdm/manufacturers', v);
    message.success('生产厂家已保存');
    setOpen(false);
    qc.invalidateQueries({ queryKey: ['manufacturers'] });
    qc.invalidateQueries({ queryKey: ['alerts-summary'] });
  };

  return (
    <Card
      title={<Space><HomeOutlined style={{ color: '#0f6e8c' }} /><span>生产厂家档案（{rows.length}）</span></Space>}
      extra={canManage && <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditing(null); form.resetFields(); form.setFieldsValue({ license_warn_days: 90, is_active: true }); setOpen(true); }}>新增厂家</Button>}
      style={{ borderRadius: 12 }}
    >
      <Table
        rowKey="id" loading={isLoading} dataSource={rows} scroll={{ x: 1200 }}
        columns={[
          { title: '编码', dataIndex: 'code', width: 95, render: (v) => <Tag>{v}</Tag> },
          { title: '厂家名称', dataIndex: 'name', width: 200, render: (v) => <strong>{v}</strong> },
          { title: '信用代码', dataIndex: 'credit_code', width: 170, ellipsis: true },
          { title: '法人', dataIndex: 'legal_rep', width: 85 },
          { title: '生产许可/备案号', dataIndex: 'license_no', width: 170, ellipsis: true },
          { title: '许可证效期', dataIndex: 'license_expiry', width: 175, render: (v, r) => <LicenseBadge expiryDate={v} warnDays={r.license_warn_days} /> },
          { title: '联系人/电话', width: 150, render: (_, r) => [r.contact_name, r.contact_phone].filter(Boolean).join(' / ') || '-' },
          {
            title: '操作', width: 195, fixed: 'right',
            render: (_, r) => (
              <Space size={2}>
                <Button type="link" size="small" icon={<EyeOutlined />} onClick={() => setDetailRow(r)}>详情</Button>
                <Button type="link" size="small" icon={<PaperClipOutlined />} onClick={() => setAttEntity(r)}>附件</Button>
                {canManage && <Button type="link" size="small" icon={<EditOutlined />} onClick={() => { setEditing(r); form.setFieldsValue(r); setOpen(true); }}>编辑</Button>}
                {canManage && <Popconfirm title="确定删除？" onConfirm={async () => { await api.del(`/api/mdm/manufacturers/${r.id}`); qc.invalidateQueries({ queryKey: ['manufacturers'] }); }}><Button type="link" size="small" danger icon={<DeleteOutlined />} /></Popconfirm>}
              </Space>
            ),
          },
        ]}
      />
      <Modal title={editing ? '编辑生产厂家（全字段）' : '新增生产厂家（全字段）'} open={open} onCancel={() => setOpen(false)} onOk={save} width={760} destroyOnHidden>
        <Form form={form} layout="vertical">
          <Row gutter={12}>
            <Col span={8}><Form.Item name="code" label="厂家编码" rules={[{ required: true }]}><Input disabled={!!editing} /></Form.Item></Col>
            <Col span={16}><Form.Item name="name" label="厂家全称" rules={[{ required: true }]}><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="short_name" label="简称"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="credit_code" label="统一社会信用代码"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="legal_rep" label="法定代表人"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="license_no" label="生产许可证号"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="filing_no" label="生产备案凭证号"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="license_expiry" label="许可证有效期 (YYYY-MM-DD)"><Input placeholder="2029-12-31" /></Form.Item></Col>
            <Col span={6}><Form.Item name="license_warn_days" label="到期预警天数"><InputNumber style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="contact_name" label="联系人"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="contact_phone" label="联系电话"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="fax" label="传真"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="email" label="电子邮箱"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="address" label="生产地址"><Input /></Form.Item></Col>
            <Col span={24}><Form.Item name="business_scope" label="生产/经营范围"><Input.TextArea rows={2} /></Form.Item></Col>
            <Col span={24}><Form.Item name="remark" label="备注"><Input /></Form.Item></Col>
          </Row>
          <Form.Item name="is_active" label="启用" valuePropName="checked"><Switch /></Form.Item>
        </Form>
      </Modal>
      <Drawer title={detailRow ? `厂家详情：${detailRow.name}` : '详情'} open={!!detailRow} onClose={() => setDetailRow(null)} width={580}>
        {detailRow && (
          <Descriptions bordered size="small" column={2}>
            <Descriptions.Item label="编码">{detailRow.code}</Descriptions.Item>
            <Descriptions.Item label="简称">{detailRow.short_name || '-'}</Descriptions.Item>
            <Descriptions.Item label="全称" span={2}>{detailRow.name}</Descriptions.Item>
            <Descriptions.Item label="信用代码">{detailRow.credit_code || '-'}</Descriptions.Item>
            <Descriptions.Item label="法定代表人">{detailRow.legal_rep || '-'}</Descriptions.Item>
            <Descriptions.Item label="生产许可号">{detailRow.license_no || '-'}</Descriptions.Item>
            <Descriptions.Item label="备案凭证号">{detailRow.filing_no || '-'}</Descriptions.Item>
            <Descriptions.Item label="效期">{detailRow.license_expiry || '-'}</Descriptions.Item>
            <Descriptions.Item label="联系人 / 电话">{`${detailRow.contact_name || '-'} / ${detailRow.contact_phone || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="传真 / 邮箱" span={2}>{`${detailRow.fax || '-'} / ${detailRow.email || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="地址" span={2}>{detailRow.address || '-'}</Descriptions.Item>
            <Descriptions.Item label="经营范围" span={2}>{detailRow.business_scope || '-'}</Descriptions.Item>
          </Descriptions>
        )}
      </Drawer>
      <Drawer title={`厂家附件：${attEntity?.name || ''}`} open={!!attEntity} onClose={() => setAttEntity(null)} width={520}>
        {attEntity && <AttachmentPanel entityType="manufacturer" entityId={attEntity.id} />}
      </Drawer>
    </Card>
  );
}

export function SuppliersPage() {
  const qc = useQueryClient();
  const { accountSet, hasPermission } = useAuthStore();
  const canManage = hasPermission('mdm:supplier:manage');
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<any | null>(null);
  const [detailRow, setDetailRow] = useState<any | null>(null);
  const [attEntity, setAttEntity] = useState<any | null>(null);
  const [form] = Form.useForm();

  const { data: rows = [], isLoading } = useQuery({ queryKey: ['suppliers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/suppliers') });
  const save = async () => {
    const v = await form.validateFields();
    if (editing) await api.put(`/api/mdm/suppliers/${editing.id}`, v);
    else await api.post('/api/mdm/suppliers', v);
    message.success('供应商已保存');
    setOpen(false);
    qc.invalidateQueries({ queryKey: ['suppliers'] });
    qc.invalidateQueries({ queryKey: ['alerts-summary'] });
  };

  return (
    <Card
      title={<Space><ShopOutlined style={{ color: '#0f6e8c' }} /><span>供应商档案（{rows.length} · 完整 52 字段对标）</span></Space>}
      extra={canManage && <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditing(null); form.resetFields(); form.setFieldsValue({ quality_rating: 'A', company_type: '经营企业', pay_method: 'BANK', is_active: true, has_delivery_note_sample: true }); setOpen(true); }}>新增供应商</Button>}
      style={{ borderRadius: 12 }}
    >
      <Table
        rowKey="id" loading={isLoading} dataSource={rows} scroll={{ x: 1450 }}
        columns={[
          { title: '编码', dataIndex: 'code', width: 90, fixed: 'left', render: (v) => <Tag>{v}</Tag> },
          { title: '供应商名称', dataIndex: 'name', width: 200, fixed: 'left', render: (v) => <strong>{v}</strong> },
          { title: '企业类型', dataIndex: 'company_type', width: 95 },
          { title: '法人/质负', width: 130, render: (_, r) => `${r.legal_rep || '-'} / ${r.qa_director || '-'}` },
          { title: '营业执照效期', dataIndex: 'biz_license_expiry', width: 170, render: (v, r) => <LicenseBadge expiryDate={v} warnDays={r.license_warn_days} /> },
          { title: '经营/生产许可效期', dataIndex: 'med_license_expiry', width: 170, render: (v, r) => <LicenseBadge expiryDate={v} warnDays={r.license_warn_days} /> },
          { title: 'GSP/质保协议效期', dataIndex: 'quality_agreement_expiry', width: 140, render: (v) => v || '-' },
          { title: '业务员授权', dataIndex: 'sales_rep_auth_expiry', width: 160, render: (v, r) => <LicenseBadge expiryDate={v} warnDays={r.license_warn_days} /> },
          { title: '评级', dataIndex: 'quality_rating', width: 65, render: (v) => <Tag color="blue">{v}</Tag> },
          {
            title: '操作', width: 195, fixed: 'right',
            render: (_, r) => (
              <Space size={2}>
                <Button type="link" size="small" icon={<EyeOutlined />} onClick={() => setDetailRow(r)}>详情</Button>
                <Button type="link" size="small" icon={<PaperClipOutlined />} onClick={() => setAttEntity(r)}>附件</Button>
                {canManage && <Button type="link" size="small" icon={<EditOutlined />} onClick={() => { setEditing(r); form.setFieldsValue(r); setOpen(true); }}>编辑</Button>}
                {canManage && <Popconfirm title="确定删除？" onConfirm={async () => { await api.del(`/api/mdm/suppliers/${r.id}`); qc.invalidateQueries({ queryKey: ['suppliers'] }); }}><Button type="link" size="small" danger icon={<DeleteOutlined />} /></Popconfirm>}
              </Space>
            ),
          },
        ]}
      />
      <Modal title={editing ? `编辑供应商：${editing.name}` : '新增供应商（全字段档案）'} open={open} onCancel={() => setOpen(false)} onOk={save} width={880} destroyOnHidden>
        <Form form={form} layout="vertical">
          <Tabs
            items={[
              {
                key: 'base', label: '① 企业基础与联系', forceRender: true,
                children: (
                  <Row gutter={12}>
                    <Col span={6}><Form.Item name="code" label="编码" rules={[{ required: true }]}><Input disabled={!!editing} /></Form.Item></Col>
                    <Col span={6}><Form.Item name="pinyin_code" label="助记码"><Input /></Form.Item></Col>
                    <Col span={12}><Form.Item name="name" label="供应商全称" rules={[{ required: true }]}><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="category_name" label="供方类别"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="company_type" label="企业类型"><Select options={[{ value: '经营企业', label: '经营企业' }, { value: '生产企业', label: '生产企业' }, { value: '总代', label: '总代' }]} /></Form.Item></Col>
                    <Col span={6}><Form.Item name="legal_rep" label="法定代表人"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="qa_director" label="质量负责人"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="contact_name" label="联系人"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="contact_phone" label="联系电话"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="fax" label="传真"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="postal_code" label="邮编"><Input /></Form.Item></Col>
                    <Col span={12}><Form.Item name="address" label="注册/经营地址"><Input /></Form.Item></Col>
                    <Col span={12}><Form.Item name="warehouse_address" label="仓库地址"><Input /></Form.Item></Col>
                    <Col span={24}><Form.Item name="proposed_products" label="拟供品种范围"><Input /></Form.Item></Col>
                    <Col span={24}><Form.Item name="business_scope" label="经营范围"><Input.TextArea rows={2} /></Form.Item></Col>
                  </Row>
                ),
              },
              {
                key: 'lic', label: '② 证照资质与授权', forceRender: true,
                children: (
                  <Row gutter={12}>
                    <Col span={12}><Form.Item name="credit_code" label="统一社会信用代码"><Input /></Form.Item></Col>
                    <Col span={12}><Form.Item name="credit_code_expiry" label="信用代码效期"><Input placeholder="2030-12-31" /></Form.Item></Col>
                    <Col span={12}><Form.Item name="biz_license_no" label="营业执照号"><Input /></Form.Item></Col>
                    <Col span={12}><Form.Item name="biz_license_expiry" label="执照有效期"><Input placeholder="2030-12-31" /></Form.Item></Col>
                    <Col span={12}><Form.Item name="med_license_no" label="经营/生产许可号"><Input /></Form.Item></Col>
                    <Col span={12}><Form.Item name="med_license_expiry" label="许可证有效期"><Input placeholder="2029-12-31" /></Form.Item></Col>
                    <Col span={8}><Form.Item name="gsp_cert_no" label="GSP/质量体系证书号"><Input /></Form.Item></Col>
                    <Col span={8}><Form.Item name="gsp_cert_expiry" label="GSP证书效期"><Input placeholder="2029-12-31" /></Form.Item></Col>
                    <Col span={8}><Form.Item name="quality_agreement_expiry" label="质量保证协议效期"><Input placeholder="2028-12-31" /></Form.Item></Col>
                    <Col span={6}><Form.Item name="sales_rep_name" label="销售业务员"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="sales_rep_phone" label="业务员电话"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="sales_rep_id_card" label="身份证号"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="sales_rep_auth_expiry" label="委托授权效期"><Input placeholder="2027-12-31" /></Form.Item></Col>
                    <Col span={24}>
                      <Space wrap size={24}>
                        <Form.Item name="has_delivery_note_sample" label="已留存随货同行单样式" valuePropName="checked"><Switch /></Form.Item>
                        <Form.Item name="has_seal_sample" label="已留存企业印章样式" valuePropName="checked"><Switch /></Form.Item>
                        <Form.Item name="has_bank_permit" label="已留存开户许可证" valuePropName="checked"><Switch /></Form.Item>
                      </Space>
                    </Col>
                  </Row>
                ),
              },
              {
                key: 'bank', label: '③ 开户行与结算', forceRender: true,
                children: (
                  <Row gutter={12}>
                    <Col span={12}><Form.Item name="bank_name" label="开户银行"><Input /></Form.Item></Col>
                    <Col span={12}><Form.Item name="bank_account_name" label="开户户名"><Input /></Form.Item></Col>
                    <Col span={12}><Form.Item name="bank_account" label="银行账号"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="pay_method" label="默认结算方式"><Select options={[{ value: 'BANK', label: '银行转账' }, { value: 'CASH', label: '现金' }, { value: 'BILL', label: '承兑汇票' }]} /></Form.Item></Col>
                    <Col span={6}><Form.Item name="quality_rating" label="质量评级"><Select options={['A', 'B', 'C'].map((x) => ({ value: x, label: x }))} /></Form.Item></Col>
                    <Col span={24}><Form.Item name="remark" label="备注"><Input.TextArea rows={2} /></Form.Item></Col>
                    <Col span={24}><Form.Item name="is_active" label="启用" valuePropName="checked"><Switch /></Form.Item></Col>
                  </Row>
                ),
              },
            ]}
          />
        </Form>
      </Modal>
      <Drawer title={detailRow ? `供应商完整档案：${detailRow.name}` : '详情'} open={!!detailRow} onClose={() => setDetailRow(null)} width={660}>
        {detailRow && (
          <Descriptions bordered size="small" column={2}>
            <Descriptions.Item label="编码 / 助记码">{`${detailRow.code} / ${detailRow.pinyin_code || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="类别 / 类型">{`${detailRow.category_name || '-'} / ${detailRow.company_type || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="法定代表人">{detailRow.legal_rep || '-'}</Descriptions.Item>
            <Descriptions.Item label="质量负责人">{detailRow.qa_director || '-'}</Descriptions.Item>
            <Descriptions.Item label="统一信用代码">{detailRow.credit_code || '-'}</Descriptions.Item>
            <Descriptions.Item label="信用代码效期">{detailRow.credit_code_expiry || '-'}</Descriptions.Item>
            <Descriptions.Item label="营业执照号">{detailRow.biz_license_no || '-'}</Descriptions.Item>
            <Descriptions.Item label="执照效期">{detailRow.biz_license_expiry || '-'}</Descriptions.Item>
            <Descriptions.Item label="经营/生产许可号">{detailRow.med_license_no || '-'}</Descriptions.Item>
            <Descriptions.Item label="许可效期">{detailRow.med_license_expiry || '-'}</Descriptions.Item>
            <Descriptions.Item label="GSP证书 / 效期">{`${detailRow.gsp_cert_no || '-'} / ${detailRow.gsp_cert_expiry || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="质保协议效期">{detailRow.quality_agreement_expiry || '-'}</Descriptions.Item>
            <Descriptions.Item label="业务员 / 电话">{`${detailRow.sales_rep_name || '-'} / ${detailRow.sales_rep_phone || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="授权效期">{detailRow.sales_rep_auth_expiry || '-'}</Descriptions.Item>
            <Descriptions.Item label="随货/印章/开户证">{`${detailRow.has_delivery_note_sample ? '有' : '无'} / ${detailRow.has_seal_sample ? '有' : '无'} / ${detailRow.has_bank_permit ? '有' : '无'}`}</Descriptions.Item>
            <Descriptions.Item label="结算方式 / 评级">{`${detailRow.pay_method || '-'} / ${detailRow.quality_rating}`}</Descriptions.Item>
            <Descriptions.Item label="开户行 / 户名" span={2}>{`${detailRow.bank_name || '-'} / ${detailRow.bank_account_name || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="银行账号" span={2}>{detailRow.bank_account || '-'}</Descriptions.Item>
            <Descriptions.Item label="仓库地址" span={2}>{detailRow.warehouse_address || '-'}</Descriptions.Item>
            <Descriptions.Item label="拟供品种" span={2}>{detailRow.proposed_products || '-'}</Descriptions.Item>
            <Descriptions.Item label="经营范围" span={2}>{detailRow.business_scope || '-'}</Descriptions.Item>
          </Descriptions>
        )}
      </Drawer>
      <Drawer title={`供应商附件：${attEntity?.name || ''}`} open={!!attEntity} onClose={() => setAttEntity(null)} width={520}>
        {attEntity && <AttachmentPanel entityType="supplier" entityId={attEntity.id} />}
      </Drawer>
    </Card>
  );
}

export function CustomersPage() {
  const qc = useQueryClient();
  const { accountSet, hasPermission } = useAuthStore();
  const canManage = hasPermission('mdm:customer:manage');
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<any | null>(null);
  const [detailRow, setDetailRow] = useState<any | null>(null);
  const [attEntity, setAttEntity] = useState<any | null>(null);
  const [form] = Form.useForm();

  const { data: rows = [], isLoading } = useQuery({ queryKey: ['customers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/customers') });
  const save = async () => {
    const v = await form.validateFields();
    if (editing) await api.put(`/api/mdm/customers/${editing.id}`, v);
    else await api.post('/api/mdm/customers', v);
    message.success('客户档案已保存');
    setOpen(false);
    qc.invalidateQueries({ queryKey: ['customers'] });
    qc.invalidateQueries({ queryKey: ['alerts-summary'] });
  };

  return (
    <Card
      title={<Space><UserSwitchOutlined style={{ color: '#0f6e8c' }} /><span>购货者 / 客户档案（{rows.length} · 完整 52 字段对标）</span></Space>}
      extra={canManage && <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditing(null); form.resetFields(); form.setFieldsValue({ customer_type: 'HOSPITAL', pay_method: 'BANK', payment_days: 30, credit_limit: 0, is_active: true }); setOpen(true); }}>新增客户</Button>}
      style={{ borderRadius: 12 }}
    >
      <Table
        rowKey="id" loading={isLoading} dataSource={rows} scroll={{ x: 1450 }}
        columns={[
          { title: '编码', dataIndex: 'code', width: 90, fixed: 'left', render: (v) => <Tag>{v}</Tag> },
          { title: '客户名称', dataIndex: 'name', width: 200, fixed: 'left', render: (v) => <strong>{v}</strong> },
          { title: '类型', dataIndex: 'customer_type', width: 100, render: (v) => <Tag color="cyan">{v}</Tag> },
          { title: '地区', dataIndex: 'region_name', width: 100, render: (v) => v || '-' },
          { title: '法人/质负', width: 130, render: (_, r) => `${r.legal_rep || '-'} / ${r.qa_director || '-'}` },
          { title: '执照效期', dataIndex: 'biz_license_expiry', width: 170, render: (v, r) => <LicenseBadge expiryDate={v} warnDays={r.license_warn_days} /> },
          { title: '执业/经营许可效期', dataIndex: 'medical_inst_license_expiry', width: 145, render: (v) => v || '-' },
          { title: '账期(天)/额度', width: 125, render: (_, r) => `${r.payment_days}天 / ¥${r.credit_limit}` },
          { title: '采购/提货员', width: 140, render: (_, r) => `${r.buyer_name || '-'} / ${r.picker_name || '-'}` },
          {
            title: '操作', width: 195, fixed: 'right',
            render: (_, r) => (
              <Space size={2}>
                <Button type="link" size="small" icon={<EyeOutlined />} onClick={() => setDetailRow(r)}>详情</Button>
                <Button type="link" size="small" icon={<PaperClipOutlined />} onClick={() => setAttEntity(r)}>附件</Button>
                {canManage && <Button type="link" size="small" icon={<EditOutlined />} onClick={() => { setEditing(r); form.setFieldsValue(r); setOpen(true); }}>编辑</Button>}
                {canManage && <Popconfirm title="确定删除？" onConfirm={async () => { await api.del(`/api/mdm/customers/${r.id}`); qc.invalidateQueries({ queryKey: ['customers'] }); }}><Button type="link" size="small" danger icon={<DeleteOutlined />} /></Popconfirm>}
              </Space>
            ),
          },
        ]}
      />
      <Modal title={editing ? `编辑客户：${editing.name}` : '新增客户（全字段档案）'} open={open} onCancel={() => setOpen(false)} onOk={save} width={880} destroyOnHidden>
        <Form form={form} layout="vertical">
          <Tabs
            items={[
              {
                key: 'base', label: '① 客户基础与联系', forceRender: true,
                children: (
                  <Row gutter={12}>
                    <Col span={6}><Form.Item name="code" label="编码" rules={[{ required: true }]}><Input disabled={!!editing} /></Form.Item></Col>
                    <Col span={6}><Form.Item name="pinyin_code" label="助记码"><Input /></Form.Item></Col>
                    <Col span={12}><Form.Item name="name" label="客户全称" rules={[{ required: true }]}><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="customer_type" label="客户类型"><Select options={[{ value: 'HOSPITAL', label: '医院' }, { value: 'DISTRIBUTOR', label: '经营企业' }, { value: 'MANUFACTURER', label: '生产企业' }, { value: 'RESEARCH', label: '科研机构' }, { value: 'OTHER', label: '其他' }]} /></Form.Item></Col>
                    <Col span={6}><Form.Item name="category_name" label="客户分类"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="region_name" label="所属地区"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="postal_code" label="邮编"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="legal_rep" label="法定代表人"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="qa_director" label="质量负责人"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="contact_name" label="联系人"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="contact_phone" label="联系电话"><Input /></Form.Item></Col>
                    <Col span={8}><Form.Item name="fax" label="传真"><Input /></Form.Item></Col>
                    <Col span={8}><Form.Item name="address" label="注册地址"><Input /></Form.Item></Col>
                    <Col span={8}><Form.Item name="shipping_address" label="收货地址"><Input /></Form.Item></Col>
                    <Col span={24}><Form.Item name="warehouse_address" label="仓库地址"><Input /></Form.Item></Col>
                    <Col span={24}><Form.Item name="usage_requirement" label="使用需求说明（科研/其他单位必填）"><Input.TextArea rows={2} /></Form.Item></Col>
                  </Row>
                ),
              },
              {
                key: 'lic', label: '② 证照与执业许可', forceRender: true,
                children: (
                  <Row gutter={12}>
                    <Col span={12}><Form.Item name="credit_code" label="统一社会信用代码"><Input /></Form.Item></Col>
                    <Col span={12}><Form.Item name="credit_code_expiry" label="信用代码效期"><Input placeholder="2030-12-31" /></Form.Item></Col>
                    <Col span={12}><Form.Item name="biz_license_no" label="营业执照号"><Input /></Form.Item></Col>
                    <Col span={12}><Form.Item name="biz_license_expiry" label="营业执照效期"><Input placeholder="2030-12-31" /></Form.Item></Col>
                    <Col span={12}><Form.Item name="med_license_no" label="经营许可/备案号"><Input /></Form.Item></Col>
                    <Col span={12}><Form.Item name="med_license_expiry" label="经营许可效期"><Input placeholder="2029-12-31" /></Form.Item></Col>
                    <Col span={12}><Form.Item name="medical_inst_license_no" label="医疗机构执业许可证号"><Input /></Form.Item></Col>
                    <Col span={12}><Form.Item name="medical_inst_license_expiry" label="执业许可效期"><Input placeholder="2029-12-31" /></Form.Item></Col>
                    <Col span={8}><Form.Item name="gsp_cert_no" label="GSP证书号"><Input /></Form.Item></Col>
                    <Col span={8}><Form.Item name="gsp_cert_expiry" label="GSP效期"><Input /></Form.Item></Col>
                    <Col span={8}><Form.Item name="filing_no" label="备案凭证号"><Input /></Form.Item></Col>
                    <Col span={24}><Form.Item name="business_scope" label="经营/诊疗范围"><Input.TextArea rows={2} /></Form.Item></Col>
                  </Row>
                ),
              },
              {
                key: 'auth_fin', label: '③ 采购/提货员与信用', forceRender: true,
                children: (
                  <Row gutter={12}>
                    <Col span={6}><Form.Item name="buyer_name" label="授权采购员"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="buyer_phone" label="采购员电话"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="buyer_id_card" label="采购员身份证"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="buyer_auth_expiry" label="采购授权效期"><Input placeholder="2027-12-31" /></Form.Item></Col>
                    <Col span={6}><Form.Item name="picker_name" label="授权提货员"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="picker_phone" label="提货员电话"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="picker_id_card" label="提货员身份证"><Input /></Form.Item></Col>
                    <Col span={6}><Form.Item name="picker_auth_expiry" label="提货授权效期"><Input placeholder="2027-12-31" /></Form.Item></Col>
                    <Col span={8}><Form.Item name="pay_method" label="默认结算方式"><Select options={[{ value: 'BANK', label: '银行转账' }, { value: 'CASH', label: '现金' }, { value: 'BILL', label: '承兑汇票' }]} /></Form.Item></Col>
                    <Col span={8}><Form.Item name="payment_days" label="账期(天)"><InputNumber style={{ width: '100%' }} /></Form.Item></Col>
                    <Col span={8}><Form.Item name="credit_limit" label="信用额度"><InputNumber style={{ width: '100%' }} /></Form.Item></Col>
                    <Col span={24}><Form.Item name="invoice_info" label="开票信息"><Input.TextArea rows={2} /></Form.Item></Col>
                    <Col span={24}><Form.Item name="is_active" label="启用" valuePropName="checked"><Switch /></Form.Item></Col>
                  </Row>
                ),
              },
            ]}
          />
        </Form>
      </Modal>
      <Drawer title={detailRow ? `客户完整档案：${detailRow.name}` : '详情'} open={!!detailRow} onClose={() => setDetailRow(null)} width={660}>
        {detailRow && (
          <Descriptions bordered size="small" column={2}>
            <Descriptions.Item label="编码 / 助记码">{`${detailRow.code} / ${detailRow.pinyin_code || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="类型 / 地区">{`${detailRow.customer_type} / ${detailRow.region_name || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="法定代表人">{detailRow.legal_rep || '-'}</Descriptions.Item>
            <Descriptions.Item label="质量负责人">{detailRow.qa_director || '-'}</Descriptions.Item>
            <Descriptions.Item label="信用代码 / 效期">{`${detailRow.credit_code || '-'} / ${detailRow.credit_code_expiry || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="营业执照 / 效期">{`${detailRow.biz_license_no || '-'} / ${detailRow.biz_license_expiry || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="经营许可 / 效期">{`${detailRow.med_license_no || '-'} / ${detailRow.med_license_expiry || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="执业许可 / 效期">{`${detailRow.medical_inst_license_no || '-'} / ${detailRow.medical_inst_license_expiry || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="授权采购员">{`${detailRow.buyer_name || '-'} (${detailRow.buyer_phone || '-'}) 止:${detailRow.buyer_auth_expiry || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="授权提货员">{`${detailRow.picker_name || '-'} (${detailRow.picker_phone || '-'}) 止:${detailRow.picker_auth_expiry || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="结算 / 账期 / 额度" span={2}>{`${detailRow.pay_method || '-'} / ${detailRow.payment_days}天 / ¥${detailRow.credit_limit}`}</Descriptions.Item>
            <Descriptions.Item label="收货地址" span={2}>{detailRow.shipping_address || '-'}</Descriptions.Item>
            <Descriptions.Item label="经营范围" span={2}>{detailRow.business_scope || '-'}</Descriptions.Item>
            <Descriptions.Item label="使用需求说明" span={2}>{detailRow.usage_requirement || '-'}</Descriptions.Item>
          </Descriptions>
        )}
      </Drawer>
      <Drawer title={`客户附件：${attEntity?.name || ''}`} open={!!attEntity} onClose={() => setAttEntity(null)} width={520}>
        {attEntity && <AttachmentPanel entityType="customer" entityId={attEntity.id} />}
      </Drawer>
    </Card>
  );
}

export function CarriersPage() {
  const qc = useQueryClient();
  const { accountSet, hasPermission } = useAuthStore();
  const canManage = hasPermission('mdm:carrier:manage');
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<any | null>(null);
  const [detailRow, setDetailRow] = useState<any | null>(null);
  const [form] = Form.useForm();

  const { data: rows = [], isLoading } = useQuery({ queryKey: ['carriers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/carriers') });
  const save = async () => {
    const v = await form.validateFields();
    if (editing) await api.put(`/api/mdm/carriers/${editing.id}`, v);
    else await api.post('/api/mdm/carriers', v);
    message.success('承运商已保存');
    setOpen(false);
    qc.invalidateQueries({ queryKey: ['carriers'] });
  };

  return (
    <Card
      title={<Space><CarOutlined style={{ color: '#0f6e8c' }} /><span>承运商档案（{rows.length} · 完整对标）</span></Space>}
      extra={canManage && <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditing(null); form.resetFields(); form.setFieldsValue({ transport_mode: 'NORMAL', tax_rate: 9, insurance_rate: 0, deductible_amount: 0, is_active: true }); setOpen(true); }}>新增承运商</Button>}
      style={{ borderRadius: 12 }}
    >
      <Table
        rowKey="id" loading={isLoading} dataSource={rows} scroll={{ x: 1180 }}
        columns={[
          { title: '编码', dataIndex: 'code', width: 90, render: (v) => <Tag>{v}</Tag> },
          { title: '承运商名称', dataIndex: 'name', width: 190, render: (v) => <strong>{v}</strong> },
          { title: '运输方式', dataIndex: 'transport_mode', width: 90, render: (v) => <Tag color={v === 'COLD' ? 'blue' : 'default'}>{v === 'COLD' ? '冷链' : '常温'}</Tag> },
          { title: '税率/保险费率', width: 130, render: (_, r) => `${r.tax_rate}% / ${r.insurance_rate}` },
          { title: '营业执照效期', dataIndex: 'biz_license_expiry', width: 165, render: (v, r) => <LicenseBadge expiryDate={v} warnDays={r.license_warn_days} /> },
          { title: '运输许可/协议效期', dataIndex: 'transport_license_expiry', width: 165, render: (v, r) => <LicenseBadge expiryDate={v} warnDays={r.license_warn_days} /> },
          { title: '委托效期', dataIndex: 'auth_expiry', width: 110, render: (v) => v || '-' },
          {
            title: '操作', width: 160, fixed: 'right',
            render: (_, r) => (
              <Space size={2}>
                <Button type="link" size="small" icon={<EyeOutlined />} onClick={() => setDetailRow(r)}>详情</Button>
                {canManage && <Button type="link" size="small" icon={<EditOutlined />} onClick={() => { setEditing(r); form.setFieldsValue(r); setOpen(true); }}>编辑</Button>}
                {canManage && <Popconfirm title="确定删除？" onConfirm={async () => { await api.del(`/api/mdm/carriers/${r.id}`); qc.invalidateQueries({ queryKey: ['carriers'] }); }}><Button type="link" size="small" danger icon={<DeleteOutlined />} /></Popconfirm>}
              </Space>
            ),
          },
        ]}
      />
      <Modal title={editing ? '编辑承运商（全字段）' : '新增承运商（全字段）'} open={open} onCancel={() => setOpen(false)} onOk={save} width={760} destroyOnHidden>
        <Form form={form} layout="vertical">
          <Row gutter={12}>
            <Col span={8}><Form.Item name="code" label="编码" rules={[{ required: true }]}><Input disabled={!!editing} /></Form.Item></Col>
            <Col span={10}><Form.Item name="name" label="名称" rules={[{ required: true }]}><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="transport_mode" label="运输方式"><Select options={[{ value: 'NORMAL', label: '常温' }, { value: 'COLD', label: '冷链' }]} /></Form.Item></Col>
            <Col span={8}><Form.Item name="contact_name" label="联系人"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="contact_phone" label="联系电话"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="fax" label="传真"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="email" label="邮箱"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="reg_address" label="注册地址"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="biz_license_no" label="营业执照号"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="biz_license_expiry" label="营业执照效期"><Input placeholder="2030-12-31" /></Form.Item></Col>
            <Col span={12}><Form.Item name="transport_license_no" label="运输许可/协议号"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="transport_license_expiry" label="运输协议效期"><Input placeholder="2028-12-31" /></Form.Item></Col>
            <Col span={6}><Form.Item name="insurance_rate" label="保险费率"><InputNumber min={0} step={0.0005} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="deductible_amount" label="免赔金额"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="tax_rate" label="税率(%)"><InputNumber min={0} max={100} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="auth_expiry" label="委托效期"><Input placeholder="2027-12-31" /></Form.Item></Col>
            <Col span={24}><Form.Item name="contract_info" label="承运合同说明"><Input.TextArea rows={2} /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>
      <Drawer title={detailRow ? `承运商详情：${detailRow.name}` : '详情'} open={!!detailRow} onClose={() => setDetailRow(null)} width={560}>
        {detailRow && (
          <Descriptions bordered size="small" column={2}>
            <Descriptions.Item label="编码">{detailRow.code}</Descriptions.Item>
            <Descriptions.Item label="运输方式">{detailRow.transport_mode}</Descriptions.Item>
            <Descriptions.Item label="联系人 / 电话">{`${detailRow.contact_name || '-'} / ${detailRow.contact_phone || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="传真 / 邮箱">{`${detailRow.fax || '-'} / ${detailRow.email || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="保险费率 / 免赔">{`${detailRow.insurance_rate} / ¥${detailRow.deductible_amount}`}</Descriptions.Item>
            <Descriptions.Item label="税率 / 委托效期">{`${detailRow.tax_rate}% / ${detailRow.auth_expiry || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="注册地址" span={2}>{detailRow.reg_address || '-'}</Descriptions.Item>
            <Descriptions.Item label="承运合同" span={2}>{detailRow.contract_info || '-'}</Descriptions.Item>
          </Descriptions>
        )}
      </Drawer>
    </Card>
  );
}

export function WarehousesPage() {
  const { accountSet } = useAuthStore();
  const { data: whs = [], isLoading } = useQuery({ queryKey: ['warehouses', accountSet], queryFn: () => api.get<any[]>('/api/mdm/warehouses') });

  const colorStyle: Record<string, { bg: string; border: string; badge: string; label: string }> = {
    GREEN: { bg: '#ecfdf5', border: '#6ee7b7', badge: 'green', label: '绿区 · 合格/可售' },
    YELLOW: { bg: '#fffbeb', border: '#fcd34d', badge: 'gold', label: '黄区 · 待验/退货' },
    RED: { bg: '#fef2f2', border: '#fca5a5', badge: 'red', label: '红区 · 不合格禁出' },
  };

  return (
    <Space direction="vertical" size={16} style={{ width: '100%' }}>
      {whs.map((w) => (
        <Card
          key={w.id} loading={isLoading} style={{ borderRadius: 12 }}
          title={<Space><InboxOutlined style={{ color: '#0f6e8c' }} /><strong>{w.code} {w.name}</strong><Tag color="cyan">库管：{w.manager_name || '-'}</Tag></Space>}
          extra={<span style={{ fontSize: 12, color: '#64748b' }}>{w.address}</span>}
        >
          <Row gutter={[14, 14]}>
            {(w.zones || []).map((z: any) => {
              const st = colorStyle[z.color_label] || colorStyle.YELLOW;
              return (
                <Col xs={24} sm={12} md={6} key={z.id}>
                  <div style={{ padding: 14, borderRadius: 10, background: st.bg, border: `1.5px solid ${st.border}` }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', marginBottom: 6 }}>
                      <strong style={{ fontSize: 15 }}>{z.name}</strong>
                      <Tag color={st.badge} style={{ margin: 0 }}>{z.is_sellable ? '可出库' : '锁定禁售'}</Tag>
                    </div>
                    <div style={{ fontSize: 12, color: '#475569' }}>{z.code} · {st.label}</div>
                    <div style={{ fontSize: 12, color: '#64748b', marginTop: 4 }}>温控：{z.temp_min_c ?? 10} ~ {z.temp_max_c ?? 30} ℃</div>
                  </div>
                </Col>
              );
            })}
          </Row>
        </Card>
      ))}
    </Space>
  );
}

export function DictsPage() {
  const { accountSet } = useAuthStore();
  const { data: dicts = [], isLoading } = useQuery({ queryKey: ['dicts', accountSet], queryFn: () => api.get<any[]>('/api/mdm/dicts') });

  return (
    <Row gutter={[16, 16]}>
      {dicts.map((d) => (
        <Col xs={24} md={12} key={d.id}>
          <Card loading={isLoading} style={{ borderRadius: 12 }} title={<Space><BookOutlined style={{ color: '#0f6e8c' }} /><strong>{d.name}</strong><Tag>{d.code}</Tag></Space>}>
            <div style={{ fontSize: 12, color: '#64748b', marginBottom: 10 }}>{d.description}</div>
            <Space wrap size={[6, 8]}>
              {(d.items || []).map((i: any) => (
                <Tag key={i.id} color="cyan" style={{ padding: '2px 10px' }}>{i.item_label} <span style={{ opacity: 0.6 }}>({i.item_code})</span></Tag>
              ))}
            </Space>
          </Card>
        </Col>
      ))}
    </Row>
  );
}
