import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { FlowStepper, KpiStrip, PageHeader } from '../../components/ui';
import {
  Button,
  Card,
  DatePicker,
  Drawer,
  Form,
  Input,
  InputNumber,
  Modal,
  Popconfirm,
  Select,
  Space,
  Switch,
  Table,
  Tabs,
  Tag,
} from 'antd';
import {
  BookOutlined,
  DeleteOutlined,
  EditOutlined,
  PlusOutlined,
  PrinterOutlined,
  SendOutlined,
  ToolOutlined,
} from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import dayjs from 'dayjs';
import { api } from '../../api/client';
import { PrintPreviewModal, fetchRealPrintDoc, type PrintDocData } from '../../components/PrintPreviewModal';
import { useAuthStore } from '../../stores/authStore';

export function GspSystemPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [printDoc, setPrintDoc] = useState<PrintDocData | null>(null);

  // Docs & distributions & change requests
  const [docModal, setDocModal] = useState(false);
  const [editingDoc, setEditingDoc] = useState<any | null>(null);
  const [docForm] = Form.useForm();
  const [distDrawer, setDistDrawer] = useState<any | null>(null);
  const [distForm] = Form.useForm();
  const [chgModal, setChgModal] = useState(false);
  const [chgForm] = Form.useForm();

  // Health
  const [hlModal, setHlModal] = useState(false);
  const [editingHl, setEditingHl] = useState<any | null>(null);
  const [hlForm] = Form.useForm();

  // Trainings
  const [trFilter, setTrFilter] = useState<string>('');
  const [trModal, setTrModal] = useState(false);
  const [editingTr, setEditingTr] = useState<any | null>(null);
  const [trForm] = Form.useForm();

  // Equipment & calibrations & maintenances & scrap
  const [eqModal, setEqModal] = useState(false);
  const [editingEq, setEditingEq] = useState<any | null>(null);
  const [eqForm] = Form.useForm();
  const [eqDrawer, setEqDrawer] = useState<any | null>(null);
  const [calForm] = Form.useForm();
  const [mntForm] = Form.useForm();
  const [scrapTarget, setScrapTarget] = useState<any | null>(null);
  const [scrapForm] = Form.useForm();

  // Internal audits
  const [audFilter, setAudFilter] = useState<string>('');
  const [audModal, setAudModal] = useState(false);
  const [editingAud, setEditingAud] = useState<any | null>(null);
  const [audForm] = Form.useForm();
  const [activeTab, setActiveTab] = useState('docs');

  const { data: docs = [] } = useQuery({ queryKey: ['gsp-docs', accountSet], queryFn: () => api.get<any[]>('/api/gsp/documents') });
  const { data: docChanges = [] } = useQuery({ queryKey: ['gsp-doc-chg', accountSet], queryFn: () => api.get<any[]>('/api/gsp/doc-change-requests') });
  const { data: health = [] } = useQuery({ queryKey: ['gsp-health', accountSet], queryFn: () => api.get<any[]>('/api/gsp/health-records') });
  const { data: trainings = [] } = useQuery({
    queryKey: ['gsp-trainings', accountSet, trFilter],
    queryFn: () => api.get<any[]>(`/api/gsp/trainings${trFilter ? `?record_type=${trFilter}` : ''}`),
  });
  const { data: equipment = [] } = useQuery({ queryKey: ['gsp-eq', accountSet], queryFn: () => api.get<any[]>('/api/gsp/equipment') });
  const { data: audits = [] } = useQuery({
    queryKey: ['gsp-audits', accountSet, audFilter],
    queryFn: () => api.get<any[]>(`/api/gsp/internal-audits${audFilter ? `?audit_stage=${audFilter}` : ''}`),
  });
  const { data: usersResp } = useQuery({ queryKey: ['users', accountSet], queryFn: () => api.get<any>('/api/users?page_size=100', { silentError: true }) });
  const users: any[] = Array.isArray(usersResp) ? usersResp : usersResp?.items || [];

  const { data: distList = [], refetch: refetchDist } = useQuery({
    queryKey: ['gsp-doc-dist', distDrawer?.id],
    queryFn: () => api.get<any[]>(`/api/gsp/documents/${distDrawer.id}/distributions`),
    enabled: Boolean(distDrawer?.id),
  });
  const { data: calList = [], refetch: refetchCal } = useQuery({
    queryKey: ['gsp-eq-cal', eqDrawer?.id],
    queryFn: () => api.get<any[]>(`/api/gsp/equipment/${eqDrawer.id}/calibrations`),
    enabled: Boolean(eqDrawer?.id),
  });
  const { data: mntList = [], refetch: refetchMnt } = useQuery({
    queryKey: ['gsp-eq-mnt', eqDrawer?.id],
    queryFn: () => api.get<any[]>(`/api/gsp/equipment/${eqDrawer.id}/maintenances`),
    enabled: Boolean(eqDrawer?.id),
  });

  const refreshAll = () => {
    ['gsp-docs', 'gsp-doc-chg', 'gsp-health', 'gsp-trainings', 'gsp-eq', 'gsp-audits'].forEach((k) =>
      qc.invalidateQueries({ queryKey: [k] }),
    );
  };

  const handlePrint = async (code: string, docId?: string) => {
    const data = await fetchRealPrintDoc(code, docId);
    if (data) setPrintDoc(data);
  };

  return (
    <>
      <PageHeader
        icon={<BookOutlined />}
        title="GSP 质量体系保障中心"
        subtitle="统筹管理受控文件、员工健康档案、年度培训考核、设施设备校准维保与体系内审 CAPA 闭环"
        tags={[{ label: 'QR-001~032 经营体系保障', color: 'cyan' }, { label: 'QR-041 设备报废', color: 'blue' }]}
        extra={
          <Button type="primary" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-001')}>
            打印受控文件清单 (QR-001)
          </Button>
        }
      />

      <KpiStrip
        style={{ marginBottom: 14 }}
        items={[
          { key: 'docs', label: '受控体系文件', value: docs.length, suffix: '份', hint: `变更申请 ${docChanges.length} 份`, tone: 'primary', onClick: () => setActiveTab('docs') },
          { key: 'health', label: '员工健康档案', value: health.length, suffix: '份', hint: 'QR-024 定期体检', tone: 'teal', onClick: () => setActiveTab('health') },
          { key: 'trainings', label: '培训与考核记录', value: trainings.length, suffix: '次', hint: 'QR-025~027', tone: 'info', onClick: () => setActiveTab('trainings') },
          { key: 'equipment', label: '设施设备台账', value: equipment.length, suffix: '台', hint: 'QR-021~023 校准维保', tone: 'warning', onClick: () => setActiveTab('equipment') },
          { key: 'audits', label: '内审自查与 CAPA', value: audits.length, suffix: '项', hint: 'QR-030~032', tone: 'success', onClick: () => setActiveTab('audits') },
        ]}
      />

      <Card style={{ borderRadius: 12, borderColor: '#e5e9f0' }}>
        <FlowStepper
          activeKey={activeTab}
          onSelect={setActiveTab}
          style={{ marginBottom: 12 }}
          steps={[
            { key: 'docs', stepNo: '01', label: '体系文件控制', subtitle: 'QR-001~005 发放回收', count: docs.length, countTone: 'primary' },
            { key: 'health', stepNo: '02', label: '员工健康档案', subtitle: 'QR-024 体检合规', count: health.length },
            { key: 'trainings', stepNo: '03', label: '培训与考核', subtitle: 'QR-025~027 上岗资质', count: trainings.length },
            { key: 'equipment', stepNo: '04', label: '设施设备校准', subtitle: 'QR-021~023/041', count: equipment.length, countTone: 'warning' },
            { key: 'audits', stepNo: '05', label: '内审自查 CAPA', subtitle: 'QR-030~032 持续改进', count: audits.length, countTone: 'success' },
          ]}
        />
        <Tabs
          activeKey={activeTab}
          onChange={setActiveTab}
          items={[
          {
            key: 'docs',
            label: `体系文件 QR-001~005（${docs.length}）`,
            children: (
              <Space direction="vertical" size={14} style={{ width: '100%' }}>
                <Space wrap>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditingDoc(null); docForm.resetFields(); setDocModal(true); }}>
                    登记体系文件
                  </Button>
                  <Button icon={<PlusOutlined />} onClick={() => { chgForm.resetFields(); setChgModal(true); }}>
                    文件编制/更改/作废申请 (QR-004)
                  </Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-001')}>打印受控文件清单 (QR-001)</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-002')}>外来文件 (QR-002)</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-003')}>发放回收 (QR-003)</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-005')}>作废销毁 (QR-005)</Button>
                </Space>
                <Table
                  rowKey="id"
                  size="small"
                  dataSource={docs}
                  columns={[
                    { title: '文件编号', dataIndex: 'doc_no', render: (v) => <Tag color="blue">{v}</Tag> },
                    { title: '文件名称', dataIndex: 'doc_name' },
                    { title: '分类', dataIndex: 'category' },
                    { title: '版本', dataIndex: 'version' },
                    { title: '归口部门/受控份数', render: (_, r) => `${r.owner_dept || '-'} / ${r.controlled_copies ?? 1}份` },
                    { title: '生效日期', dataIndex: 'effective_date', render: (v) => v || '-' },
                    { title: '类型', dataIndex: 'is_external', render: (v) => (v ? <Tag color="orange">外来法规</Tag> : <Tag color="cyan">内部受控</Tag>) },
                    { title: '发放次数', dataIndex: 'distribution_count' },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'ACTIVE' ? 'green' : 'default'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          <Button size="small" type="link" onClick={() => { setDistDrawer(r); distForm.resetFields(); }}>发放/回收</Button>
                          <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditingDoc(r); docForm.setFieldsValue({ ...r, issue_date: r.issue_date ? dayjs(r.issue_date) : undefined, effective_date: r.effective_date ? dayjs(r.effective_date) : undefined }); setDocModal(true); }}>编辑</Button>
                          <Popconfirm title="确认删除该体系文件？" onConfirm={async () => { await api.del(`/api/gsp/documents/${r.id}`); message.success('已删除'); refreshAll(); }}>
                            <Button size="small" type="link" danger icon={<DeleteOutlined />} />
                          </Popconfirm>
                        </Space>
                      ),
                    },
                  ]}
                />
                <Card size="small" title={`文件编制/更改/作废申请单 QR-004（${docChanges.length}）`}>
                  <Table
                    rowKey="id"
                    size="small"
                    pagination={false}
                    dataSource={docChanges}
                    columns={[
                      { title: '申请单号', dataIndex: 'request_no' },
                      { title: '文件', render: (_, r) => `${r.doc_no} ${r.doc_name}` },
                      { title: '类型', dataIndex: 'change_type', render: (v) => <Tag color="purple">{v}</Tag> },
                      { title: '版本变更', render: (_, r) => `${r.old_version || '-'} → ${r.new_version || '-'}` },
                      { title: '原因', dataIndex: 'reason', ellipsis: true },
                      { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'APPROVED' ? 'green' : v === 'IN_APPROVAL' ? 'processing' : 'default'}>{v}</Tag> },
                      {
                        title: '操作',
                        render: (_, r) => (
                          <Space size={4}>
                            {(r.status === 'DRAFT' || r.status === 'RETURNED') && (
                              <Button size="small" type="link" icon={<SendOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/gsp/doc-change-requests/${r.id}/submit`); message.success(res.message); refreshAll(); }}>提交审批</Button>
                            )}
                            <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => handlePrint('QR-004', r.id)}>打印</Button>
                            <DocFlowButton docType="QMS_DOC_CHANGE" docId={r.id} docNo={r.request_no} title="体系文件变更申请" />
                          </Space>
                        ),
                      },
                    ]}
                  />
                </Card>
              </Space>
            ),
          },
          {
            key: 'health',
            label: `员工健康档案 QR-024（${health.length}）`,
            children: (
              <Space direction="vertical" size={12} style={{ width: '100%' }}>
                <Space>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditingHl(null); hlForm.resetFields(); setHlModal(true); }}>登记体检记录</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-024')}>打印健康档案 (QR-024)</Button>
                </Space>
                <Table
                  rowKey="id"
                  size="small"
                  dataSource={health}
                  columns={[
                    { title: '员工', dataIndex: 'real_name' },
                    { title: '岗位', dataIndex: 'position_name', render: (v) => v || '-' },
                    { title: '健康证号', dataIndex: 'health_cert_no', render: (v) => v || '-' },
                    { title: '体检日期', dataIndex: 'check_date' },
                    { title: '体检机构', dataIndex: 'hospital' },
                    { title: '结论', dataIndex: 'result', render: (v) => <Tag color={v === 'QUALIFIED' ? 'green' : 'red'}>{v === 'QUALIFIED' ? '合格' : '异常'}</Tag> },
                    { title: '下次体检日', dataIndex: 'next_date' },
                    { title: '到期提醒', render: (_, r) => r.days_until_due == null ? '-' : <Tag color={r.days_until_due <= 30 ? 'red' : 'green'}>剩 {r.days_until_due} 天</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditingHl(r); hlForm.setFieldsValue({ ...r, check_date: dayjs(r.check_date), next_date: r.next_date ? dayjs(r.next_date) : undefined, issue_date: r.issue_date ? dayjs(r.issue_date) : undefined }); setHlModal(true); }}>编辑</Button>
                          <Popconfirm title="确认删除？" onConfirm={async () => { await api.del(`/api/gsp/health-records/${r.id}`); message.success('已删除'); refreshAll(); }}>
                            <Button size="small" type="link" danger icon={<DeleteOutlined />} />
                          </Popconfirm>
                        </Space>
                      ),
                    },
                  ]}
                />
              </Space>
            ),
          },
          {
            key: 'trainings',
            label: `培训计划/申请/记录 QR-025~027（${trainings.length}）`,
            children: (
              <Space direction="vertical" size={12} style={{ width: '100%' }}>
                <Space wrap>
                  <Select style={{ width: 150 }} value={trFilter} onChange={setTrFilter} options={[{ value: '', label: '全部类型' }, { value: 'PLAN', label: '年度计划 QR-025' }, { value: 'RECORD', label: '培训记录 QR-026' }, { value: 'REQUEST', label: '培训申请 QR-027' }]} />
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditingTr(null); trForm.resetFields(); setTrModal(true); }}>新增培训</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-025')}>打印计划 (QR-025)</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-026')}>打印记录 (QR-026)</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-027')}>打印申请 (QR-027)</Button>
                </Space>
                <Table
                  rowKey="id"
                  size="small"
                  dataSource={trainings}
                  columns={[
                    { title: '单号', dataIndex: 'plan_no' },
                    { title: '类型', dataIndex: 'record_type', render: (v) => <Tag color={v === 'PLAN' ? 'blue' : v === 'REQUEST' ? 'orange' : 'green'}>{v === 'PLAN' ? '年度计划' : v === 'REQUEST' ? '培训申请' : '实施记录'}</Tag> },
                    { title: '年度', dataIndex: 'plan_year' },
                    { title: '主题', dataIndex: 'title' },
                    { title: '日期', dataIndex: 'train_date' },
                    { title: '讲师', dataIndex: 'trainer' },
                    { title: '学时', dataIndex: 'hours' },
                    { title: '考核/状态', render: (_, r) => r.exam_result || r.status },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditingTr(r); trForm.setFieldsValue({ ...r, train_date: dayjs(r.train_date) }); setTrModal(true); }}>编辑</Button>
                          <Popconfirm title="确认删除？" onConfirm={async () => { await api.del(`/api/gsp/trainings/${r.id}`); message.success('已删除'); refreshAll(); }}>
                            <Button size="small" type="link" danger icon={<DeleteOutlined />} />
                          </Popconfirm>
                        </Space>
                      ),
                    },
                  ]}
                />
              </Space>
            ),
          },
          {
            key: 'equipment',
            label: `设施设备校准维保报废 QR-021~023/041（${equipment.length}）`,
            children: (
              <Space direction="vertical" size={12} style={{ width: '100%' }}>
                <Space wrap>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditingEq(null); eqForm.resetFields(); setEqModal(true); }}>登记设施设备</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-021')}>设备台账 (QR-021)</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-022')}>校准记录 (QR-022)</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-023')}>维保记录 (QR-023)</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-041')}>报废单 (QR-041)</Button>
                </Space>
                <Table
                  rowKey="id"
                  size="small"
                  dataSource={equipment}
                  columns={[
                    { title: '编号', dataIndex: 'eq_no' },
                    { title: '设备名称', dataIndex: 'name' },
                    { title: '类别', dataIndex: 'eq_category', render: (v) => v || '计量器具' },
                    { title: '型号/序列号', render: (_, r) => `${r.model || '-'} / ${r.serial_no || '-'}` },
                    { title: '位置/保管人', render: (_, r) => `${r.location || '-'} / ${r.custodian_name || '-'}` },
                    { title: '原值/周期', render: (_, r) => `￥${r.original_value ?? 0} / ${r.cal_cycle_months ?? 12}月` },
                    { title: '上次校准', dataIndex: 'last_cal_date' },
                    { title: '下次校准', dataIndex: 'next_cal_date' },
                    { title: '校准/维保', render: (_, r) => `${r.calibration_count} / ${r.maintenance_count}` },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'ACTIVE' ? 'green' : v === 'SCRAPPED' ? 'red' : 'orange'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          <Button size="small" type="link" icon={<ToolOutlined />} onClick={() => { setEqDrawer(r); calForm.resetFields(); mntForm.resetFields(); }}>校准/维保</Button>
                          <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditingEq(r); eqForm.setFieldsValue({ ...r, last_cal_date: r.last_cal_date ? dayjs(r.last_cal_date) : undefined, next_cal_date: r.next_cal_date ? dayjs(r.next_cal_date) : undefined, purchase_date: r.purchase_date ? dayjs(r.purchase_date) : undefined, enable_date: r.enable_date ? dayjs(r.enable_date) : undefined }); setEqModal(true); }}>编辑</Button>
                          {r.status !== 'SCRAPPED' && (
                            <Button size="small" type="link" danger onClick={() => { setScrapTarget(r); scrapForm.resetFields(); }}>报废</Button>
                          )}
                        </Space>
                      ),
                    },
                  ]}
                />
              </Space>
            ),
          },
          {
            key: 'audits',
            label: `内审自查与CAPA QR-030~032（${audits.length}）`,
            children: (
              <Space direction="vertical" size={12} style={{ width: '100%' }}>
                <Space wrap>
                  <Select style={{ width: 160 }} value={audFilter} onChange={setAudFilter} options={[{ value: '', label: '全部阶段' }, { value: 'PLANNING', label: '策划 QR-030' }, { value: 'PLAN', label: '计划 QR-032' }, { value: 'RECORD', label: '自查记录 QR-031' }]} />
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { setEditingAud(null); audForm.resetFields(); setAudModal(true); }}>新增自查/内审</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-030')}>打印策划 (QR-030)</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-031')}>打印记录 (QR-031)</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-032')}>打印计划 (QR-032)</Button>
                </Space>
                <Table
                  rowKey="id"
                  size="small"
                  dataSource={audits}
                  columns={[
                    { title: '单号', dataIndex: 'audit_no' },
                    { title: '阶段', dataIndex: 'audit_stage', render: (v) => <Tag color="cyan">{v === 'PLANNING' ? '策划' : v === 'PLAN' ? '计划' : '记录'}</Tag> },
                    { title: '日期', dataIndex: 'audit_date' },
                    { title: '范围', dataIndex: 'scope', ellipsis: true },
                    { title: '发现项', dataIndex: 'findings', ellipsis: true },
                    { title: 'CAPA整改', dataIndex: 'capa_plan', ellipsis: true },
                    { title: '状态', dataIndex: 'capa_status', render: (v) => <Tag color={v === 'CLOSED' ? 'green' : 'orange'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setEditingAud(r); audForm.setFieldsValue({ ...r, audit_date: dayjs(r.audit_date), capa_due_date: r.capa_due_date ? dayjs(r.capa_due_date) : undefined }); setAudModal(true); }}>编辑/闭环</Button>
                          <Popconfirm title="确认删除？" onConfirm={async () => { await api.del(`/api/gsp/internal-audits/${r.id}`); message.success('已删除'); refreshAll(); }}>
                            <Button size="small" type="link" danger icon={<DeleteOutlined />} />
                          </Popconfirm>
                        </Space>
                      ),
                    },
                  ]}
                />
              </Space>
            ),
          },
        ]}
      />

      {/* 体系文件弹窗 */}
      <Modal title={editingDoc ? '编辑体系文件' : '登记体系文件'} width={680} open={docModal} onCancel={() => setDocModal(false)} destroyOnHidden onOk={async () => {
        const v = await docForm.validateFields();
        const payload = {
          ...v,
          issue_date: v.issue_date ? v.issue_date.format('YYYY-MM-DD') : undefined,
          effective_date: v.effective_date ? v.effective_date.format('YYYY-MM-DD') : undefined,
        };
        if (editingDoc) await api.put(`/api/gsp/documents/${editingDoc.id}`, payload);
        else await api.post('/api/gsp/documents', payload);
        message.success('已保存'); setDocModal(false); refreshAll();
      }}>
        <Form form={docForm} layout="vertical" initialValues={{ category: 'SOP', version: 'A/0', status: 'ACTIVE', is_external: false, controlled_copies: 1 }}>
          <Space style={{ width: '100%' }} wrap>
            <Form.Item name="doc_no" label="文件编号" rules={[{ required: true }]}><Input placeholder="例如 QMJY-24" style={{ width: 160 }} /></Form.Item>
            <Form.Item name="doc_name" label="文件名称" rules={[{ required: true }]}><Input style={{ width: 320 }} /></Form.Item>
          </Space>
          <Space style={{ width: '100%' }} wrap>
            <Form.Item name="category" label="分类"><Select style={{ width: 120 }} options={[{ value: 'SOP', label: '程序文件' }, { value: 'LAW', label: '外来法规' }, { value: 'QR', label: '记录表格' }, { value: 'QM', label: '质量手册' }]} /></Form.Item>
            <Form.Item name="version" label="版本"><Input style={{ width: 90 }} /></Form.Item>
            <Form.Item name="status" label="状态"><Select style={{ width: 110 }} options={[{ value: 'ACTIVE', label: '现行有效' }, { value: 'OBSOLETE', label: '已作废' }]} /></Form.Item>
            <Form.Item name="owner_dept" label="归口部门"><Input style={{ width: 120 }} /></Form.Item>
            <Form.Item name="controlled_copies" label="受控份数"><InputNumber min={1} style={{ width: 90 }} /></Form.Item>
          </Space>
          <Space style={{ width: '100%' }} wrap>
            <Form.Item name="drafter_name" label="起草人"><Input style={{ width: 150 }} /></Form.Item>
            <Form.Item name="reviewer_name" label="审核人"><Input style={{ width: 150 }} /></Form.Item>
            <Form.Item name="approver_name" label="批准人"><Input style={{ width: 150 }} /></Form.Item>
          </Space>
          <Space style={{ width: '100%' }} wrap>
            <Form.Item name="issue_date" label="发布/接收日期"><DatePicker /></Form.Item>
            <Form.Item name="effective_date" label="生效日期"><DatePicker /></Form.Item>
            <Form.Item name="is_external" label="外来文件" valuePropName="checked"><Switch /></Form.Item>
          </Space>
          <Form.Item name="remark" label="备注"><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>

      {/* 文件发放回收抽屉 (QR-003) */}
      <Drawer title={`文件发放/回收/销毁记录 QR-003 — ${distDrawer?.doc_no || ''}`} width={680} open={!!distDrawer} onClose={() => setDistDrawer(null)}>
        <Form form={distForm} layout="inline" initialValues={{ action_type: 'ISSUE', qty: 1 }} onFinish={async (v) => {
          await api.post(`/api/gsp/documents/${distDrawer.id}/distributions`, v);
          message.success('记录已保存'); distForm.resetFields(); refetchDist(); refreshAll();
        }} style={{ marginBottom: 16, rowGap: 8 }}>
          <Form.Item name="action_type"><Select style={{ width: 95 }} options={[{ value: 'ISSUE', label: '发放' }, { value: 'RECALL', label: '回收' }, { value: 'DESTROY', label: '销毁' }]} /></Form.Item>
          <Form.Item name="recipient_dept"><Input placeholder="部门" style={{ width: 110 }} /></Form.Item>
          <Form.Item name="recipient_name" rules={[{ required: true }]}><Input placeholder="领用/交回人" style={{ width: 120 }} /></Form.Item>
          <Form.Item name="copy_no"><Input placeholder="份号" style={{ width: 90 }} /></Form.Item>
          <Form.Item name="qty"><InputNumber min={1} style={{ width: 65 }} /></Form.Item>
          <Button type="primary" htmlType="submit">新增记录</Button>
        </Form>
        <Table rowKey="id" size="small" dataSource={distList} columns={[
          { title: '动作', dataIndex: 'action_type', render: (v) => <Tag color={v === 'ISSUE' ? 'green' : 'orange'}>{v}</Tag> },
          { title: '部门', dataIndex: 'recipient_dept' },
          { title: '接收/交回人', dataIndex: 'recipient_name' },
          { title: '份号', dataIndex: 'copy_no' },
          { title: '份数', dataIndex: 'qty' },
          { title: '日期', dataIndex: 'action_date' },
          { title: '经办人', dataIndex: 'operator_name' },
        ]} />
      </Drawer>

      {/* 文件更改申请弹窗 (QR-004) */}
      <Modal title="文件编制/更改/作废申请单 (QR-004)" open={chgModal} onCancel={() => setChgModal(false)} destroyOnHidden onOk={async () => {
        const v = await chgForm.validateFields();
        const res = await api.post<{ message: string }>('/api/gsp/doc-change-requests', v);
        message.success(res.message); setChgModal(false); refreshAll();
      }}>
        <Form form={chgForm} layout="vertical" initialValues={{ change_type: 'REVISE' }}>
          <Form.Item name="document_id" label="关联已有文件（新增可留空）">
            <Select allowClear options={docs.map((d: any) => ({ value: d.id, label: `${d.doc_no} ${d.doc_name}` }))} onChange={(val) => {
              const found = docs.find((x: any) => x.id === val);
              if (found) chgForm.setFieldsValue({ doc_no: found.doc_no, doc_name: found.doc_name, old_version: found.version });
            }} />
          </Form.Item>
          <Form.Item name="change_type" label="变更类型"><Select options={[{ value: 'CREATE', label: '新编发布' }, { value: 'REVISE', label: '升版修订' }, { value: 'OBSOLETE', label: '作废停用' }, { value: 'DESTROY', label: '销毁' }]} /></Form.Item>
          <Form.Item name="doc_no" label="文件编号" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="doc_name" label="文件名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Space><Form.Item name="old_version" label="原版本"><Input /></Form.Item><Form.Item name="new_version" label="目标版本"><Input /></Form.Item></Space>
          <Form.Item name="reason" label="变更原因" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="change_content" label="变更具体内容" rules={[{ required: true }]}><Input.TextArea rows={3} /></Form.Item>
        </Form>
      </Modal>

      {/* 健康档案弹窗 */}
      <Modal title={editingHl ? '编辑健康档案' : '登记员工健康档案 (QR-024)'} width={640} open={hlModal} onCancel={() => setHlModal(false)} destroyOnHidden onOk={async () => {
        const v = await hlForm.validateFields();
        const payload = {
          ...v,
          check_date: v.check_date.format('YYYY-MM-DD'),
          next_date: v.next_date ? v.next_date.format('YYYY-MM-DD') : undefined,
          issue_date: v.issue_date ? v.issue_date.format('YYYY-MM-DD') : undefined,
        };
        if (editingHl) await api.put(`/api/gsp/health-records/${editingHl.id}`, payload);
        else await api.post('/api/gsp/health-records', payload);
        message.success('已保存'); setHlModal(false); refreshAll();
      }}>
        <Form form={hlForm} layout="vertical" initialValues={{ result: 'QUALIFIED', check_items: '常规内科、肝功能、胸透、皮肤病及传染病筛查' }}>
          <Space wrap>
            <Form.Item name="user_id" label="员工" rules={[{ required: true }]}><Select style={{ width: 220 }} options={users.map((u: any) => ({ value: u.id, label: `${u.username} ${u.real_name}` }))} /></Form.Item>
            <Form.Item name="position_name" label="岗位"><Input style={{ width: 160 }} /></Form.Item>
            <Form.Item name="result" label="结论"><Select style={{ width: 120 }} options={[{ value: 'QUALIFIED', label: '合格' }, { value: 'ABNORMAL', label: '异常' }]} /></Form.Item>
          </Space>
          <Space wrap>
            <Form.Item name="check_date" label="体检日期" rules={[{ required: true }]}><DatePicker /></Form.Item>
            <Form.Item name="next_date" label="下次体检日期"><DatePicker /></Form.Item>
            <Form.Item name="issue_date" label="发证日期"><DatePicker /></Form.Item>
          </Space>
          <Space wrap>
            <Form.Item name="hospital" label="体检机构" rules={[{ required: true }]}><Input style={{ width: 260 }} /></Form.Item>
            <Form.Item name="health_cert_no" label="健康证号"><Input style={{ width: 220 }} /></Form.Item>
          </Space>
          <Form.Item name="check_items" label="体检项目"><Input /></Form.Item>
          <Form.Item name="transfer_record" label="调岗/停岗处理记录"><Input.TextArea rows={2} /></Form.Item>
          <Form.Item name="remark" label="备注"><Input /></Form.Item>
        </Form>
      </Modal>

      {/* 培训弹窗 */}
      <Modal title={editingTr ? '编辑培训记录' : '新增培训计划/申请/记录'} open={trModal} onCancel={() => setTrModal(false)} destroyOnHidden onOk={async () => {
        const v = await trForm.validateFields();
        const payload = { ...v, train_date: v.train_date ? v.train_date.format('YYYY-MM-DD') : undefined };
        if (editingTr) await api.put(`/api/gsp/trainings/${editingTr.id}`, payload);
        else await api.post('/api/gsp/trainings', payload);
        message.success('已保存'); setTrModal(false); refreshAll();
      }}>
        <Form form={trForm} layout="vertical" initialValues={{ record_type: 'RECORD', plan_year: 2026, hours: 2 }}>
          <Space>
            <Form.Item name="record_type" label="类型"><Select style={{ width: 140 }} options={[{ value: 'PLAN', label: '年度计划 QR-025' }, { value: 'RECORD', label: '实施记录 QR-026' }, { value: 'REQUEST', label: '培训申请 QR-027' }]} /></Form.Item>
            <Form.Item name="plan_year" label="年度"><InputNumber style={{ width: 90 }} /></Form.Item>
            <Form.Item name="hours" label="学时"><InputNumber min={0.5} step={0.5} style={{ width: 80 }} /></Form.Item>
          </Space>
          <Form.Item name="title" label="培训主题" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="train_date" label="日期"><DatePicker style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="trainer" label="讲师" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="attendees" label="参训人员" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="department_name" label="申请/主办部门"><Input /></Form.Item>
          <Form.Item name="content" label="培训内容概要"><Input.TextArea rows={2} /></Form.Item>
          <Form.Item name="exam_result" label="考核结果"><Input placeholder="例如 全员考核合格" /></Form.Item>
        </Form>
      </Modal>

      {/* 设备弹窗 */}
      <Modal title={editingEq ? '编辑设施设备' : '登记设施设备 (QR-021)'} width={680} open={eqModal} onCancel={() => setEqModal(false)} destroyOnHidden onOk={async () => {
        const v = await eqForm.validateFields();
        const payload = {
          ...v,
          last_cal_date: v.last_cal_date ? v.last_cal_date.format('YYYY-MM-DD') : undefined,
          next_cal_date: v.next_cal_date ? v.next_cal_date.format('YYYY-MM-DD') : undefined,
          purchase_date: v.purchase_date ? v.purchase_date.format('YYYY-MM-DD') : undefined,
          enable_date: v.enable_date ? v.enable_date.format('YYYY-MM-DD') : undefined,
        };
        if (editingEq) await api.put(`/api/gsp/equipment/${editingEq.id}`, payload);
        else await api.post('/api/gsp/equipment', payload);
        message.success('已保存'); setEqModal(false); refreshAll();
      }}>
        <Form form={eqForm} layout="vertical" initialValues={{ status: 'ACTIVE', eq_category: '计量器具', cal_cycle_months: 12, is_mandatory_cal: true, original_value: 0 }}>
          <Space wrap>
            <Form.Item name="eq_no" label="设备编号" rules={[{ required: true }]}><Input style={{ width: 160 }} /></Form.Item>
            <Form.Item name="name" label="设备名称" rules={[{ required: true }]}><Input style={{ width: 240 }} /></Form.Item>
            <Form.Item name="eq_category" label="设备类别"><Select style={{ width: 140 }} options={[{ value: '计量器具', label: '计量器具' }, { value: '温控设施', label: '温控设施' }, { value: '冷链设备', label: '冷链设备' }, { value: '仓储设备', label: '仓储设备' }]} /></Form.Item>
          </Space>
          <Space wrap>
            <Form.Item name="model" label="规格型号"><Input style={{ width: 180 }} /></Form.Item>
            <Form.Item name="serial_no" label="出厂序列号"><Input style={{ width: 180 }} /></Form.Item>
            <Form.Item name="manufacturer" label="生产厂家"><Input style={{ width: 200 }} /></Form.Item>
          </Space>
          <Space wrap>
            <Form.Item name="location" label="存放位置"><Input style={{ width: 180 }} /></Form.Item>
            <Form.Item name="custodian_name" label="保管人"><Input style={{ width: 130 }} /></Form.Item>
            <Form.Item name="original_value" label="设备原值(元)"><InputNumber min={0} style={{ width: 130 }} /></Form.Item>
            <Form.Item name="cal_cycle_months" label="校准周期(月)"><InputNumber min={1} style={{ width: 110 }} /></Form.Item>
          </Space>
          <Space wrap>
            <Form.Item name="purchase_date" label="购置日期"><DatePicker /></Form.Item>
            <Form.Item name="enable_date" label="启用日期"><DatePicker /></Form.Item>
            <Form.Item name="last_cal_date" label="上次校准日"><DatePicker /></Form.Item>
            <Form.Item name="next_cal_date" label="下次校准日"><DatePicker /></Form.Item>
          </Space>
          <Space wrap>
            <Form.Item name="status" label="状态"><Select style={{ width: 130 }} options={[{ value: 'ACTIVE', label: '在用' }, { value: 'MAINTENANCE', label: '维修中' }, { value: 'SCRAPPED', label: '已报废' }]} /></Form.Item>
            <Form.Item name="is_mandatory_cal" label="强检计量器具" valuePropName="checked"><Switch /></Form.Item>
          </Space>
        </Form>
      </Modal>

      {/* 设备校准/维保抽屉 */}
      <Drawer title={`设备校准与维保 — ${eqDrawer?.eq_no || ''} ${eqDrawer?.name || ''}`} width={740} open={!!eqDrawer} onClose={() => setEqDrawer(null)}>
        <Card size="small" title="校准计划与记录 (QR-022，填写实际日期自动回写设备台账)" style={{ marginBottom: 16 }}>
          <Form form={calForm} layout="inline" initialValues={{ result: 'PASS' }} onFinish={async (v) => {
            await api.post(`/api/gsp/equipment/${eqDrawer.id}/calibrations`, {
              ...v,
              plan_date: v.plan_date.format('YYYY-MM-DD'),
              actual_date: v.actual_date ? v.actual_date.format('YYYY-MM-DD') : undefined,
              next_due_date: v.next_due_date ? v.next_due_date.format('YYYY-MM-DD') : undefined,
            });
            message.success('校准记录已保存并同步'); calForm.resetFields(); refetchCal(); refreshAll();
          }} style={{ marginBottom: 12, rowGap: 8 }}>
            <Form.Item name="plan_date" rules={[{ required: true }]}><DatePicker placeholder="计划日期" /></Form.Item>
            <Form.Item name="actual_date"><DatePicker placeholder="实际校准日" /></Form.Item>
            <Form.Item name="next_due_date"><DatePicker placeholder="下次到期日" /></Form.Item>
            <Form.Item name="cal_org"><Input placeholder="校准机构" style={{ width: 150 }} /></Form.Item>
            <Form.Item name="cert_no"><Input placeholder="证书编号" style={{ width: 130 }} /></Form.Item>
            <Form.Item name="result"><Select style={{ width: 95 }} options={[{ value: 'PLANNED', label: '计划' }, { value: 'PASS', label: '合格' }, { value: 'FAIL', label: '不合格' }]} /></Form.Item>
            <Button type="primary" htmlType="submit">保存校准</Button>
          </Form>
          <Table rowKey="id" size="small" pagination={false} dataSource={calList} columns={[
            { title: '计划日', dataIndex: 'plan_date' }, { title: '实际日', dataIndex: 'actual_date' },
            { title: '机构', dataIndex: 'cal_org' }, { title: '证书号', dataIndex: 'cert_no' },
            { title: '结论', dataIndex: 'result', render: (v) => <Tag color={v === 'PASS' ? 'green' : v === 'FAIL' ? 'red' : 'blue'}>{v}</Tag> },
          ]} />
        </Card>
        <Card size="small" title="维护保养记录 (QR-023)">
          <Form form={mntForm} layout="inline" initialValues={{ maintain_type: 'ROUTINE', result: '正常' }} onFinish={async (v) => {
            await api.post(`/api/gsp/equipment/${eqDrawer.id}/maintenances`, v);
            message.success('维保记录已保存'); mntForm.resetFields(); refetchMnt(); refreshAll();
          }} style={{ marginBottom: 12, rowGap: 8 }}>
            <Form.Item name="maintain_type"><Select style={{ width: 100 }} options={[{ value: 'ROUTINE', label: '例行保养' }, { value: 'REPAIR', label: '故障维修' }, { value: 'CLEANING', label: '清洁消毒' }, { value: 'CHECK', label: '点检' }]} /></Form.Item>
            <Form.Item name="content" rules={[{ required: true }]}><Input placeholder="保养/维修内容" style={{ width: 220 }} /></Form.Item>
            <Form.Item name="result"><Input placeholder="结果" style={{ width: 90 }} /></Form.Item>
            <Button type="primary" htmlType="submit">保存维保</Button>
          </Form>
          <Table rowKey="id" size="small" pagination={false} dataSource={mntList} columns={[
            { title: '日期', dataIndex: 'maintain_date' }, { title: '类型', dataIndex: 'maintain_type' },
            { title: '内容', dataIndex: 'content' }, { title: '结果', dataIndex: 'result' }, { title: '操作人', dataIndex: 'operator_name' },
          ]} />
        </Card>
      </Drawer>

      {/* 设备报废弹窗 (QR-041) */}
      <Modal title={`设施设备报废申请 (QR-041) — ${scrapTarget?.name || ''}`} open={!!scrapTarget} onCancel={() => setScrapTarget(null)} destroyOnHidden onOk={async () => {
        const v = await scrapForm.validateFields();
        const res = await api.post<{ message: string }>(`/api/gsp/equipment/${scrapTarget.id}/scrap`, v);
        message.success(res.message); setScrapTarget(null); refreshAll();
      }}>
        <Form form={scrapForm} layout="vertical" initialValues={{ residual_value: 0 }}>
          <Form.Item name="reason" label="报废原因" rules={[{ required: true }]}><Input.TextArea rows={3} /></Form.Item>
          <Form.Item name="residual_value" label="估计残值（元）"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="approver_name" label="批准人"><Input /></Form.Item>
        </Form>
      </Modal>

      {/* 内审自查弹窗 */}
      <Modal title={editingAud ? '编辑内审/CAPA 闭环' : '新增体系自查策划/计划/记录'} open={audModal} onCancel={() => setAudModal(false)} destroyOnHidden onOk={async () => {
        const v = await audForm.validateFields();
        const payload = { ...v, audit_date: v.audit_date ? v.audit_date.format('YYYY-MM-DD') : undefined, capa_due_date: v.capa_due_date ? v.capa_due_date.format('YYYY-MM-DD') : undefined };
        if (editingAud) await api.put(`/api/gsp/internal-audits/${editingAud.id}`, payload);
        else await api.post('/api/gsp/internal-audits', payload);
        message.success('已保存'); setAudModal(false); refreshAll();
      }}>
        <Form form={audForm} layout="vertical" initialValues={{ audit_stage: 'RECORD', audit_year: 2026, capa_status: 'OPEN' }}>
          <Space>
            <Form.Item name="audit_stage" label="阶段"><Select style={{ width: 130 }} options={[{ value: 'PLANNING', label: '策划 QR-030' }, { value: 'PLAN', label: '计划 QR-032' }, { value: 'RECORD', label: '记录 QR-031' }]} /></Form.Item>
            <Form.Item name="audit_year" label="年度"><InputNumber style={{ width: 90 }} /></Form.Item>
            <Form.Item name="capa_status" label="CAPA状态"><Select style={{ width: 100 }} options={[{ value: 'OPEN', label: '整改中' }, { value: 'CLOSED', label: '已闭环' }]} /></Form.Item>
          </Space>
          <Form.Item name="audit_date" label="日期"><DatePicker style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="scope" label="自查范围/主题" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="dept_scope" label="涉及部门"><Input /></Form.Item>
          <Form.Item name="clause_ref" label="对应 GSP 条款"><Input /></Form.Item>
          <Form.Item name="findings" label="发现问题/策划说明" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
          <Form.Item name="capa_plan" label="纠正预防措施 (CAPA)"><Input.TextArea rows={2} /></Form.Item>
          <Form.Item name="verify_result" label="整改验证结果"><Input /></Form.Item>
        </Form>
      </Modal>

      <PrintPreviewModal open={!!printDoc} onClose={() => setPrintDoc(null)} doc={printDoc} />
    </Card>
    </>
  );
}
