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
  Tag,
} from 'antd';
import {
  DeleteOutlined,
  DownloadOutlined,
  EditOutlined,
  EyeOutlined,
  MedicineBoxOutlined,
  PaperClipOutlined,
  PlusOutlined,
  UploadOutlined,
} from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { AttachmentPanel } from '../../components/AttachmentPanel';
import { LicenseBadge } from '../../components/LicenseBadge';
import { DocumentDrawer, PageHeader, SectionCard } from '../../components/ui';
import { useAuthStore } from '../../stores/authStore';

export function ProductsPage() {
  const qc = useQueryClient();
  const { accountSet, token, hasPermission } = useAuthStore();
  const canManage = hasPermission('mdm:product:manage');
  const [kw, setKw] = useState('');
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<any | null>(null);
  const [detailRow, setDetailRow] = useState<any | null>(null);
  const [attEntity, setAttEntity] = useState<any | null>(null);
  const [form] = Form.useForm();
  const [impOpen, setImpOpen] = useState(false);
  const [csvText, setCsvText] = useState('code,name,spec,unit,reg_cert_no,reg_cert_expiry,di_code,storage_condition,tax_code,purchase_price,sale_price\nIMP-001,医用无菌纱布块,10cm*10cm,包,粤械注准20262140001,2030-12-31,06909999000011,NORMAL,1090601140000000000,12.50,25.00');
  const [impPreview, setImpPreview] = useState<any | null>(null);

  const { data: rows = [], isLoading } = useQuery({
    queryKey: ['products', accountSet, kw],
    queryFn: () => api.get<any[]>(`/api/mdm/products${kw ? `?keyword=${encodeURIComponent(kw)}` : ''}`),
  });
  const { data: mfgs = [] } = useQuery({ queryKey: ['manufacturers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/manufacturers') });
  const { data: taxCodes = [] } = useQuery({ queryKey: ['tax-codes', accountSet], queryFn: () => api.get<any[]>('/api/mdm/tax-codes', { silentError: true }) });

  const downloadTemplate = async () => {
    const res = await fetch('/api/mdm/products/import-template', { headers: { Authorization: `Bearer ${token}`, 'X-Account-Set': accountSet } });
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a'); a.href = url; a.download = 'products_import_template.csv'; a.click();
    URL.revokeObjectURL(url);
  };

  const openCreate = () => {
    setEditing(null);
    form.resetFields();
    form.setFieldsValue({
      unit: '盒', pack_rate: 1, pack_discount: 100, manage_class: 'II', device_type: '普通器械',
      storage_condition: 'NORMAL', expiry_near_days: 180, reg_cert_warn_days: 90,
      reject_days: 0, maintain_cycle_days: 90, maintain_warn_days: 15, pack_level: 'BASE',
      default_tax_rate: 13, retail_price: 0, disable_expiry_offset: false, is_active: true,
    });
    setOpen(true);
  };

  const openEdit = (r: any) => {
    setEditing(r);
    form.resetFields();
    form.setFieldsValue({
      ...r,
      pack_rate: r.pack_rate != null ? Number(r.pack_rate) : 1,
      pack_discount: r.pack_discount != null ? Number(r.pack_discount) : 100,
      default_tax_rate: r.default_tax_rate != null ? Number(r.default_tax_rate) : 13,
      purchase_price: r.purchase_price != null ? Number(r.purchase_price) : undefined,
      sale_price: r.sale_price != null ? Number(r.sale_price) : undefined,
      retail_price: r.retail_price != null ? Number(r.retail_price) : 0,
      transport_hours: r.transport_hours != null ? Number(r.transport_hours) : undefined,
    });
    setOpen(true);
  };

  const save = async () => {
    const v = await form.validateFields();
    if (editing) {
      await api.put(`/api/mdm/products/${editing.id}`, v);
      message.success('器械品种已更新');
    } else {
      await api.post('/api/mdm/products', v);
      message.success('器械品种已创建');
    }
    setOpen(false);
    qc.invalidateQueries({ queryKey: ['products'] });
    qc.invalidateQueries({ queryKey: ['alerts-summary'] });
  };

  const exportCsv = async () => {
    const res = await fetch('/api/mdm/products/export', { headers: { Authorization: `Bearer ${token}`, 'X-Account-Set': accountSet } });
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a'); a.href = url; a.download = '器械品种档案.csv'; a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <>
      <PageHeader
        icon={<MedicineBoxOutlined />}
        title="器械品种档案"
        subtitle={`当前共 ${rows.length} 条记录，完整对标 56 项 GSP 注册证、UDI、冷链与税收分类字段`}
        tags={[{ label: '全字段主数据', color: 'cyan' }]}
        extra={
          <>
            <Input.Search allowClear placeholder="名称/助记码/编码/注册证/DI/条码" onSearch={setKw} style={{ width: 250 }} />
            <Button icon={<DownloadOutlined />} onClick={exportCsv}>导出 CSV</Button>
            {canManage && <Button icon={<UploadOutlined />} onClick={() => { setImpPreview(null); setImpOpen(true); }}>批量导入 CSV</Button>}
            {canManage && <Button type="primary" icon={<PlusOutlined />} onClick={openCreate}>新增器械</Button>}
          </>
        }
      />

      <Card style={{ borderRadius: 12, borderColor: '#e5e9f0' }}>
      <Table
        rowKey="id"
        loading={isLoading}
        dataSource={rows}
        scroll={{ x: 1680 }}
        columns={[
          { title: '编码', dataIndex: 'code', width: 95, fixed: 'left', render: (v) => <Tag>{v}</Tag> },
          { title: '器械名称', dataIndex: 'name', width: 200, fixed: 'left', render: (v) => <strong>{v}</strong> },
          { title: '通用名', dataIndex: 'generic_name', width: 150, ellipsis: true, render: (v) => v || '-' },
          { title: '规格 / 型号', width: 150, render: (_, r) => [r.spec, r.model].filter(Boolean).join(' / ') || '-' },
          { title: '管理/类型', width: 130, render: (_, r) => <Space size={4}><Tag color={r.manage_class === 'III' ? 'red' : r.manage_class === 'II' ? 'blue' : 'green'}>{r.manage_class}类</Tag><span>{r.device_type}</span></Space> },
          { title: '包装/换算', width: 125, render: (_, r) => `${r.pack_spec || '-'} (${r.pack_rate}${r.unit}/${r.pack_unit || '件'})` },
          { title: '参考进/售价', width: 140, render: (_, r) => `¥${r.purchase_price ?? '-'} / ¥${r.sale_price ?? '-'}` },
          { title: '税率', dataIndex: 'default_tax_rate', width: 70, render: (v) => `${v ?? 13}%` },
          { title: '生产厂家', dataIndex: 'manufacturer_name', width: 180, ellipsis: true },
          { title: '注册证号', dataIndex: 'reg_cert_no', width: 170, ellipsis: true },
          { title: '注册证有效期', dataIndex: 'reg_cert_expiry', width: 175, render: (v, r) => <LicenseBadge expiryDate={v} warnDays={r.reg_cert_warn_days} /> },
          { title: '默认货位', dataIndex: 'default_bin_code', width: 95, render: (v) => v || '-' },
          { title: '属性标识', width: 165, render: (_, r) => <Space wrap size={[4, 4]}>{r.is_cold_chain && <Tag color="blue">冷链</Tag>}{r.is_implantable && <Tag color="purple">植介入</Tag>}{r.is_key_maintenance && <Tag color="gold">重点养护</Tag>}<Tag>{r.storage_condition}</Tag></Space> },
          {
            title: '操作', width: 205, fixed: 'right',
            render: (_, r) => (
              <Space size={2}>
                <Button type="link" size="small" icon={<EyeOutlined />} onClick={() => setDetailRow(r)}>详情</Button>
                <Button type="link" size="small" icon={<PaperClipOutlined />} onClick={() => setAttEntity(r)}>附件</Button>
                {canManage && <Button type="link" size="small" icon={<EditOutlined />} onClick={() => openEdit(r)}>编辑</Button>}
                {canManage && (
                  <Popconfirm title="确定删除？" onConfirm={async () => { await api.del(`/api/mdm/products/${r.id}`); qc.invalidateQueries({ queryKey: ['products'] }); }}>
                    <Button type="link" size="small" danger icon={<DeleteOutlined />} />
                  </Popconfirm>
                )}
              </Space>
            ),
          },
        ]}
      />

      <DocumentDrawer
        open={open}
        onClose={() => setOpen(false)}
        width={1040}
        title={editing ? `编辑器械档案：${editing.name}` : '新增器械品种'}
        subtitle="按 4 个合规维度清晰分组呈现全部 56 项字段，折叠组内容自动保留参与提交"
        statusTag={{ label: editing ? editing.code : '新建档案', color: editing ? 'blue' : 'cyan' }}
        footerActions={
          <>
            <Button onClick={() => setOpen(false)}>取消</Button>
            <Button type="primary" onClick={save}>保存器械档案</Button>
          </>
        }
      >
        <Form form={form} layout="vertical">
          <SectionCard title="① 基础标识与分类包装" badge="核心必填">
            <Row gutter={12}>
              <Col span={6}><Form.Item name="code" label="品种编码" rules={[{ required: true }]}><Input disabled={!!editing} /></Form.Item></Col>
              <Col span={6}><Form.Item name="pinyin_code" label="助记码"><Input placeholder="如 YY-SB" /></Form.Item></Col>
              <Col span={12}><Form.Item name="name" label="器械名称" rules={[{ required: true }]}><Input /></Form.Item></Col>
              <Col span={10}><Form.Item name="generic_name" label="通用名"><Input /></Form.Item></Col>
              <Col span={7}><Form.Item name="spec" label="规格"><Input /></Form.Item></Col>
              <Col span={7}><Form.Item name="model" label="型号"><Input /></Form.Item></Col>
              <Col span={6}><Form.Item name="unit" label="基本单位"><Input /></Form.Item></Col>
              <Col span={6}><Form.Item name="pack_unit" label="大包装单位"><Input placeholder="箱/件" /></Form.Item></Col>
              <Col span={6}><Form.Item name="pack_spec" label="包装规格"><Input placeholder="100支/盒" /></Form.Item></Col>
              <Col span={6}><Form.Item name="pack_rate" label="包装对换率(单件数)"><InputNumber min={0.0001} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={6}><Form.Item name="pack_discount" label="包装扣率(%)"><InputNumber min={0} max={200} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={6}><Form.Item name="barcode" label="商品条形码"><Input /></Form.Item></Col>
              <Col span={6}><Form.Item name="category_code" label="分类编码"><Input /></Form.Item></Col>
              <Col span={6}><Form.Item name="inner_pack_material" label="内包装材料"><Input /></Form.Item></Col>
              <Col span={24}><Form.Item name="intended_use" label="适用范围 / 适应症 / 功能主治"><Input.TextArea rows={2} /></Form.Item></Col>
              <Col span={24}><Form.Item name="remark" label="备注"><Input.TextArea rows={2} /></Form.Item></Col>
            </Row>
          </SectionCard>

          <SectionCard title="② 注册证与生产合规" badge="GSP 监管" collapsible defaultOpen={true}>
            <Row gutter={12}>
              <Col span={6}><Form.Item name="manage_class" label="管理类别"><Select options={[{ value: 'I', label: 'Ⅰ类' }, { value: 'II', label: 'Ⅱ类' }, { value: 'III', label: 'Ⅲ类' }]} /></Form.Item></Col>
              <Col span={6}><Form.Item name="device_type" label="器械类型"><Select options={['普通器械', '无菌器械', '植入器械', '体外诊断', '有源器械'].map((x) => ({ value: x, label: x }))} /></Form.Item></Col>
              <Col span={12}><Form.Item name="manufacturer_id" label="生产厂家"><Select allowClear showSearch optionFilterProp="label" options={mfgs.map((m) => ({ value: m.id, label: m.name }))} /></Form.Item></Col>
              <Col span={12}><Form.Item name="registrant_name" label="医疗器械注册人/备案人"><Input /></Form.Item></Col>
              <Col span={12}><Form.Item name="contract_manufacturer" label="受托生产企业"><Input /></Form.Item></Col>
              <Col span={8}><Form.Item name="reg_cert_no" label="注册证/备案凭证号"><Input /></Form.Item></Col>
              <Col span={8}><Form.Item name="reg_cert_expiry" label="注册证有效期 (YYYY-MM-DD)"><Input placeholder="2029-12-31" /></Form.Item></Col>
              <Col span={8}><Form.Item name="reg_cert_warn_days" label="注册证预警天数"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={12}><Form.Item name="mfg_license_no" label="生产许可证号"><Input /></Form.Item></Col>
              <Col span={12}><Form.Item name="mfg_license_expiry" label="生产许可证有效期 (YYYY-MM-DD)"><Input placeholder="2029-12-31" /></Form.Item></Col>
              <Col span={12}><Form.Item name="quality_standard" label="质量标准 / 产品技术要求"><Input /></Form.Item></Col>
              <Col span={12}><Form.Item name="business_scope" label="所属经营范围"><Input /></Form.Item></Col>
              <Col span={24}><Form.Item name="approval_doc_note" label="批准证明文件及附件说明"><Input.TextArea rows={2} /></Form.Item></Col>
            </Row>
          </SectionCard>

          <SectionCard title="③ 储运冷链与效期控制" badge="180 天预警" collapsible defaultOpen={true}>
            <Row gutter={12}>
              <Col span={8}><Form.Item name="storage_condition" label="储运条件"><Select options={[{ value: 'NORMAL', label: '常温' }, { value: 'COOL', label: '阴凉' }, { value: 'COLD', label: '冷藏(2~8℃)' }, { value: 'FROZEN', label: '冷冻' }]} /></Form.Item></Col>
              <Col span={8}><Form.Item name="default_zone_name" label="默认库区"><Input placeholder="合格品区" /></Form.Item></Col>
              <Col span={8}><Form.Item name="default_bin_code" label="默认货位"><Input placeholder="A-01-01" /></Form.Item></Col>
              <Col span={6}><Form.Item name="shelf_life_months" label="保质期 (月)"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={6}><Form.Item name="expiry_near_days" label="近效期预警 (天)"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={6}><Form.Item name="reject_days" label="近效期拒收天数"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={6}><Form.Item name="transport_hours" label="标准运输时长(h)"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={8}><Form.Item name="maintain_cycle_days" label="养护周期 (天)"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={8}><Form.Item name="maintain_warn_days" label="养护预警 (天)"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={24}>
                <Space wrap size={24} style={{ marginTop: 8 }}>
                  <Form.Item name="is_cold_chain" label="冷链品种" valuePropName="checked"><Switch /></Form.Item>
                  <Form.Item name="is_key_maintenance" label="重点养护" valuePropName="checked"><Switch /></Form.Item>
                  <Form.Item name="is_implantable" label="植介入器械" valuePropName="checked"><Switch /></Form.Item>
                  <Form.Item name="disable_expiry_offset" label="不启用效期偏移" valuePropName="checked"><Switch /></Form.Item>
                  <Form.Item name="is_active" label="启用" valuePropName="checked"><Switch /></Form.Item>
                </Space>
              </Col>
            </Row>
          </SectionCard>

          <SectionCard title="④ 价格税务与辅助参数（UDI / 包装层级）" badge="点击展开" collapsible defaultOpen={false}>
            <Row gutter={12}>
              <Col span={6}><Form.Item name="purchase_price" label="参考进价 (元)"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={6}><Form.Item name="sale_price" label="参考售价 (元)"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={6}><Form.Item name="retail_price" label="零售指导价 (元)"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={6}><Form.Item name="default_tax_rate" label="默认税率 (%)"><InputNumber min={0} max={100} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={24}><Form.Item name="tax_code" label="税收分类编码 (Ssbh)"><Select allowClear showSearch optionFilterProp="label" options={taxCodes.map((t: any) => ({ value: t.code, label: `${t.code} - ${t.name} (${t.default_tax_rate}%)` }))} /></Form.Item></Col>
              <Col span={12}><Form.Item name="di_code" label="DI / UDI 产品标识"><Input /></Form.Item></Col>
              <Col span={6}><Form.Item name="udi_rule_code" label="UDI 规则编码"><Input placeholder="GS1-AI / MA" /></Form.Item></Col>
              <Col span={6}><Form.Item name="pack_level" label="包装级别"><Select options={[{ value: 'BASE', label: '最小销售单元' }, { value: 'INNER', label: '中包装' }, { value: 'CASE', label: '外箱大包装' }]} /></Form.Item></Col>
              <Col span={8}><Form.Item name="next_pack_qty" label="内含下一级数量"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={16}><Form.Item name="next_pack_di" label="内含下一级包装产品标识 (DI)"><Input /></Form.Item></Col>
            </Row>
          </SectionCard>
        </Form>
      </DocumentDrawer>

      <Drawer title={detailRow ? `器械完整档案：${detailRow.name}` : '器械详情'} open={!!detailRow} onClose={() => setDetailRow(null)} width={720}>
        {detailRow && (
          <Descriptions bordered size="small" column={2}>
            <Descriptions.Item label="编码">{detailRow.code}</Descriptions.Item>
            <Descriptions.Item label="助记码">{detailRow.pinyin_code || '-'}</Descriptions.Item>
            <Descriptions.Item label="器械名称">{detailRow.name}</Descriptions.Item>
            <Descriptions.Item label="通用名">{detailRow.generic_name || '-'}</Descriptions.Item>
            <Descriptions.Item label="规格">{detailRow.spec || '-'}</Descriptions.Item>
            <Descriptions.Item label="型号">{detailRow.model || '-'}</Descriptions.Item>
            <Descriptions.Item label="包装规格">{detailRow.pack_spec || '-'}</Descriptions.Item>
            <Descriptions.Item label="换算关系">{`1${detailRow.pack_unit || '件'} = ${detailRow.pack_rate}${detailRow.unit} (扣率${detailRow.pack_discount}%)`}</Descriptions.Item>
            <Descriptions.Item label="管理类别">{detailRow.manage_class}类</Descriptions.Item>
            <Descriptions.Item label="器械类型">{detailRow.device_type}</Descriptions.Item>
            <Descriptions.Item label="生产厂家">{detailRow.manufacturer_name || '-'}</Descriptions.Item>
            <Descriptions.Item label="受托生产企业">{detailRow.contract_manufacturer || '-'}</Descriptions.Item>
            <Descriptions.Item label="注册人/备案人">{detailRow.registrant_name || '-'}</Descriptions.Item>
            <Descriptions.Item label="质量标准">{detailRow.quality_standard || '-'}</Descriptions.Item>
            <Descriptions.Item label="注册证号">{detailRow.reg_cert_no || '-'}</Descriptions.Item>
            <Descriptions.Item label="注册证效期">{detailRow.reg_cert_expiry || '-'}</Descriptions.Item>
            <Descriptions.Item label="生产许可证号">{detailRow.mfg_license_no || '-'}</Descriptions.Item>
            <Descriptions.Item label="生产许可效期">{detailRow.mfg_license_expiry || '-'}</Descriptions.Item>
            <Descriptions.Item label="参考进价">¥{detailRow.purchase_price ?? '-'}</Descriptions.Item>
            <Descriptions.Item label="参考售价 / 零售价">¥{detailRow.sale_price ?? '-'} / ¥{detailRow.retail_price ?? '-'}</Descriptions.Item>
            <Descriptions.Item label="默认税率">{detailRow.default_tax_rate}%</Descriptions.Item>
            <Descriptions.Item label="税收编码">{detailRow.tax_code || '-'}</Descriptions.Item>
            <Descriptions.Item label="DI / UDI">{detailRow.di_code || '-'}</Descriptions.Item>
            <Descriptions.Item label="UDI 规则 / 级别">{`${detailRow.udi_rule_code || '-'} / ${detailRow.pack_level || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="下级包装数量 / DI">{`${detailRow.next_pack_qty ?? '-'} / ${detailRow.next_pack_di || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="储运条件">{detailRow.storage_condition}</Descriptions.Item>
            <Descriptions.Item label="默认库区 / 货位">{`${detailRow.default_zone_name || '-'} / ${detailRow.default_bin_code || '-'}`}</Descriptions.Item>
            <Descriptions.Item label="保质期(月) / 预警 / 拒收">{`${detailRow.shelf_life_months ?? '-'}月 / ${detailRow.expiry_near_days}天 / ${detailRow.reject_days}天`}</Descriptions.Item>
            <Descriptions.Item label="养护周期 / 预警">{`${detailRow.maintain_cycle_days}天 / ${detailRow.maintain_warn_days}天`}</Descriptions.Item>
            <Descriptions.Item label="内包装材料">{detailRow.inner_pack_material || '-'}</Descriptions.Item>
            <Descriptions.Item label="所属经营范围" span={2}>{detailRow.business_scope || '-'}</Descriptions.Item>
            <Descriptions.Item label="适用范围" span={2}>{detailRow.intended_use || '-'}</Descriptions.Item>
            <Descriptions.Item label="批准证明说明" span={2}>{detailRow.approval_doc_note || '-'}</Descriptions.Item>
            <Descriptions.Item label="备注" span={2}>{detailRow.remark || '-'}</Descriptions.Item>
          </Descriptions>
        )}
      </Drawer>

      <Drawer title={`电子证照附件：${attEntity?.name || ''}`} open={!!attEntity} onClose={() => setAttEntity(null)} width={520}>
        {attEntity && <AttachmentPanel entityType="product" entityId={attEntity.id} />}
      </Drawer>

      <Modal
        title="CSV 批量导入器械品种 (GetExeclToGood)" open={impOpen} onCancel={() => setImpOpen(false)} width={760}
        footer={[
          <Button key="tpl" icon={<DownloadOutlined />} onClick={downloadTemplate}>下载标准模板</Button>,
          <Button key="dry" onClick={async () => { const res = await api.post<any>('/api/mdm/products/import-csv', { csv_text: csvText, dry_run: true }); setImpPreview(res); message.info(res.message); }}>预检 (Dry Run)</Button>,
          <Button key="go" type="primary" onClick={async () => { const res = await api.post<any>('/api/mdm/products/import-csv', { csv_text: csvText, dry_run: false }); setImpPreview(res); message.success(res.message); qc.invalidateQueries({ queryKey: ['products'] }); }}>确认正式导入</Button>,
        ]}
      >
        <Input.TextArea rows={6} value={csvText} onChange={(e) => setCsvText(e.target.value)} style={{ fontFamily: 'monospace', marginBottom: 12 }} />
        {impPreview && (
          <Table size="small" pagination={false} rowKey="row" dataSource={impPreview.rows || []} columns={[
            { title: '行号', dataIndex: 'row', width: 65 }, { title: '编码', dataIndex: 'code' }, { title: '名称', dataIndex: 'name' },
            { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'OK' ? 'green' : 'red'}>{v}</Tag> }, { title: '说明', dataIndex: 'message' },
          ]} />
        )}
      </Modal>
    </Card>
    </>
  );
}
