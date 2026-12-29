import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import {
  Button,
  Card,
  Col,
  Divider,
  Drawer,
  Form,
  Input,
  InputNumber,
  Modal,
  Row,
  Select,
  Space,
  Switch,
  Table,
  Tabs,
  Tag,
} from 'antd';
import { BookOutlined, CheckCircleOutlined, PaperClipOutlined, PlusOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { AttachmentPanel } from '../../components/AttachmentPanel';
import { useAuthStore } from '../../stores/authStore';

export function GspFullArchivePage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [modalKey, setModalKey] = useState<string | null>(null);
  const [editItem, setEditItem] = useState<any | null>(null);
  const [attDrawer, setAttDrawer] = useState<any | null>(null);
  const [form] = Form.useForm();

  const openModal = (key: string, init: any = {}, item: any = null) => {
    setEditItem(item);
    setModalKey(key);
    form.resetFields();
    form.setFieldsValue(item ? { ...item } : init);
  };

  const q = (k: string, url: string) =>
    useQuery({ queryKey: [k, accountSet], queryFn: () => api.get<any[]>(url) });

  const { data: empFiles = [] } = q('ga-emp', '/api/gsp-archives/emp-files');
  const { data: signins = [] } = q('ga-sig', '/api/gsp-archives/training-signins');
  const { data: devAccs = [] } = q('ga-dacc', '/api/gsp-archives/device-acceptances');
  const { data: gauges = [] } = q('ga-gaug', '/api/gsp-archives/gauges');
  const { data: whFacs = [] } = q('ga-whf', '/api/gsp-archives/wh-facilities');
  const { data: borrows = [] } = q('ga-brw', '/api/gsp-archives/doc-borrows');
  const { data: folders = [] } = q('ga-fld', '/api/gsp-archives/folders');
  const { data: files = [] } = q('ga-fil', '/api/gsp-archives/files');
  const { data: batchReps = [] } = q('ga-brep', '/api/gsp-archives/batch-reports');
  const { data: handovers = [] } = q('ga-hnd', '/api/gsp-archives/handovers');
  const { data: sats = [] } = q('ga-sat', '/api/gsp-archives/satisfactions');
  const { data: fbs = [] } = q('ga-fb', '/api/gsp-archives/feedbacks');
  const { data: capas = [] } = q('ga-capa', '/api/gsp-archives/capa');
  const { data: policies = [] } = q('ga-pol', '/api/gsp-archives/policy-checks');
  const { data: qaArchs = [] } = q('ga-qaa', '/api/gsp-archives/qa-archives');
  const { data: notices = [] } = q('ga-ntc', '/api/gsp-archives/deal-notices');
  const { data: infoTrans = [] } = q('ga-itf', '/api/gsp-archives/info-trans');
  const { data: specials = [] } = q('ga-spc', '/api/gsp-archives/special-records');

  const { data: products = [] } = q('products', '/api/mdm/products');
  const { data: customers = [] } = q('customers', '/api/mdm/customers');
  const { data: warehouses = [] } = q('warehouses', '/api/mdm/warehouses');

  const refresh = () =>
    ['ga-emp', 'ga-sig', 'ga-dacc', 'ga-gaug', 'ga-whf', 'ga-brw', 'ga-fld', 'ga-fil', 'ga-brep', 'ga-hnd', 'ga-sat', 'ga-fb', 'ga-capa', 'ga-pol', 'ga-qaa', 'ga-ntc', 'ga-itf', 'ga-spc']
      .forEach((k) => qc.invalidateQueries({ queryKey: [k] }));

  const handleSave = async () => {
    const v = await form.validateFields();
    if (modalKey === 'emp') await api.post('/api/gsp-archives/emp-files', { ...v, user_id: editItem?.user_id || v.user_id });
    else if (modalKey === 'sig') await api.post('/api/gsp-archives/training-signins', v);
    else if (modalKey === 'dacc') await api.post('/api/gsp-archives/device-acceptances', v);
    else if (modalKey === 'gauge') await api.post('/api/gsp-archives/gauges', v);
    else if (modalKey === 'whf') await api.post('/api/gsp-archives/wh-facilities', v);
    else if (modalKey === 'borrow') await api.post('/api/gsp-archives/doc-borrows', v);
    else if (modalKey === 'folder') await api.post('/api/gsp-archives/folders', v);
    else if (modalKey === 'file') await api.post('/api/gsp-archives/files', v);
    else if (modalKey === 'brep') await api.post('/api/gsp-archives/batch-reports', v);
    else if (modalKey === 'handover') await api.post('/api/gsp-archives/handovers', v);
    else if (modalKey === 'sat') await api.post('/api/gsp-archives/satisfactions', v);
    else if (modalKey === 'fb') await api.post('/api/gsp-archives/feedbacks', v);
    else if (modalKey === 'capa') {
      if (editItem) await api.put(`/api/gsp-archives/capa/${editItem.id}`, v);
      else await api.post('/api/gsp-archives/capa', v);
    } else if (modalKey === 'policy') await api.post('/api/gsp-archives/policy-checks', v);
    else if (modalKey === 'qaa') await api.post('/api/gsp-archives/qa-archives', v);
    else if (modalKey === 'notice') await api.post('/api/gsp-archives/deal-notices', v);
    else if (modalKey === 'itf') await api.post('/api/gsp-archives/info-trans', v);
    else if (modalKey === 'special') await api.post('/api/gsp-archives/special-records', v);
    message.success('已保存');
    setModalKey(null);
    refresh();
  };

  return (
    <Card title={<Space><BookOutlined style={{ color: '#0f6e8c' }} /><span>GSP 全部 76 质量表归档中心 / 企业文档柜 / 批号检验报告 (GOODJYBG)</span></Space>} style={{ borderRadius: 12 }}>
      <Tabs
        items={[
          {
            key: 'hr-train',
            label: `人员档案与培训签到 (${empFiles.length}/${signins.length})`,
            children: (
              <>
                <Table rowKey="user_id" size="small" dataSource={empFiles} style={{ marginBottom: 16 }} columns={[
                  { title: '工号', dataIndex: 'employee_no' }, { title: '姓名', dataIndex: 'real_name' },
                  { title: '部门', dataIndex: 'dept_name' }, { title: '学历/专业', render: (_: any, r: any) => `${r.education || '-'} / ${r.major || '-'}` },
                  { title: '上岗证号', dataIndex: 'post_cert_no' }, { title: '培训/健康', render: (_: any, r: any) => `${r.training_status || '-'} / ${r.health_conclusion || '-'}` },
                  { title: '操作', render: (_: any, r: any) => <Button size="small" type="link" onClick={() => openModal('emp', {}, r)}>维护档案</Button> },
                ]} />
                <Divider orientation="left">培训签到与考核记录 (GSP_TRAINING / GSP_TRAINWORK)</Divider>
                <Button type="primary" size="small" icon={<PlusOutlined />} style={{ marginBottom: 8 }} onClick={() => openModal('sig', { exam_result: 'PASS', exam_score: 95 })}>新增签到</Button>
                <Table rowKey="id" size="small" dataSource={signins} columns={[
                  { title: '计划号', dataIndex: 'plan_no' }, { title: '员工', dataIndex: 'employee_name' },
                  { title: '签到时间', dataIndex: 'signin_time' }, { title: '成绩', dataIndex: 'exam_score' },
                  { title: '结论', dataIndex: 'exam_result', render: (v) => <Tag color="green">{v}</Tag> },
                ]} />
              </>
            ),
          },
          {
            key: 'dev-gauge',
            label: `设备验收/计量器具/设施 (${devAccs.length}/${gauges.length}/${whFacs.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" size="small" icon={<PlusOutlined />} onClick={() => openModal('dacc', { conclusion: 'QUALIFIED' })}>设备验收单</Button>
                  <Button size="small" icon={<PlusOutlined />} onClick={() => openModal('gauge', { is_mandatory: true, cal_cycle_months: 12, conclusion: 'PASS' })}>计量器具</Button>
                  <Button size="small" icon={<PlusOutlined />} onClick={() => openModal('whf', { qty: 1, run_status: 'NORMAL' })}>仓库设施配置</Button>
                </Space>
                <Table rowKey="id" size="small" dataSource={devAccs} style={{ marginBottom: 12 }} columns={[
                  { title: '验收单号', dataIndex: 'accept_no' }, { title: '设备', dataIndex: 'device_name' },
                  { title: '型号/厂家', render: (_: any, r: any) => `${r.model || '-'} / ${r.manufacturer || '-'}` },
                  { title: '结论', dataIndex: 'conclusion', render: (v) => <Tag color="green">{v}</Tag> }, { title: '验收人', dataIndex: 'acceptor_name' },
                ]} />
                <Divider orientation="left">强检/非强检计量器具 (GSP_GAUGEFILE / GSP_JLQJGL)</Divider>
                <Table rowKey="id" size="small" dataSource={gauges} style={{ marginBottom: 12 }} columns={[
                  { title: '编号', dataIndex: 'gauge_no' }, { title: '名称', dataIndex: 'gauge_name' },
                  { title: '强检', dataIndex: 'is_mandatory', render: (v) => v ? <Tag color="red">强检</Tag> : '非强检' },
                  { title: '量程/精度', render: (_: any, r: any) => `${r.measure_range || '-'} / ${r.accuracy_grade || '-'}` },
                  { title: '下次检定', dataIndex: 'next_cal_date' }, { title: '结论', dataIndex: 'conclusion' },
                ]} />
                <Divider orientation="left">仓库设备设施配置 (GSP_CKSBSS)</Divider>
                <Table rowKey="id" size="small" dataSource={whFacs} columns={[
                  { title: '仓库', dataIndex: 'warehouse_name' }, { title: '设施名', dataIndex: 'facility_name' },
                  { title: '型号/数量', render: (_: any, r: any) => `${r.model || '-'} × ${r.qty}` },
                  { title: '位置', dataIndex: 'location' }, { title: '运行状态', dataIndex: 'run_status' },
                ]} />
              </>
            ),
          },
          {
            key: 'docs-cab',
            label: `文件借阅与企业文档柜 (${borrows.length}/${files.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" size="small" icon={<PlusOutlined />} onClick={() => openModal('borrow')}>文件借阅</Button>
                  <Button size="small" icon={<PlusOutlined />} onClick={() => openModal('folder')}>新建目录</Button>
                  <Button size="small" icon={<PlusOutlined />} onClick={() => openModal('file', { security_level: 'INTERNAL', version: 'V1.0' })}>归档文档</Button>
                </Space>
                <Table rowKey="id" size="small" dataSource={borrows} style={{ marginBottom: 12 }} columns={[
                  { title: '借阅单号', dataIndex: 'borrow_no' }, { title: '文件', render: (_: any, r: any) => `${r.doc_no} ${r.doc_name}` },
                  { title: '借阅人/部门', render: (_: any, r: any) => `${r.borrower_name} (${r.borrow_dept || '-'})` },
                  { title: '借出/归还', render: (_: any, r: any) => `${r.borrow_date} / ${r.return_date || '-'}` },
                  { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'RETURNED' ? 'green' : 'orange'}>{v}</Tag> },
                  {
                    title: '操作',
                    render: (_: any, r: any) => r.status === 'BORROWED' ? (
                      <Button size="small" type="link" icon={<CheckCircleOutlined />} onClick={async () => {
                        await api.post(`/api/gsp-archives/doc-borrows/${r.id}/return`); message.success('已归还'); refresh();
                      }}>确认归还</Button>
                    ) : '-',
                  },
                ]} />
                <Divider orientation="left">企业树形文件柜 (DOCFOLDER / DOCFILE)</Divider>
                <Table rowKey="id" size="small" dataSource={files} columns={[
                  { title: '所属目录', dataIndex: 'folder_name' }, { title: '文档标题', dataIndex: 'file_title' },
                  { title: '密级', dataIndex: 'security_level', render: (v) => <Tag>{v}</Tag> },
                  { title: '版本', dataIndex: 'version' }, { title: '上传人', dataIndex: 'uploader_name' }, { title: '标签', dataIndex: 'tags' },
                ]} />
              </>
            ),
          },
          {
            key: 'batch-rep',
            label: `批号出厂检验报告 GOODJYBG (${batchReps.length})`,
            children: (
              <>
                <Button type="primary" size="small" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => openModal('brep', { conclusion: 'QUALIFIED' })}>登记批号检验报告</Button>
                <Table rowKey="id" size="small" dataSource={batchReps} columns={[
                  { title: '报告编号', dataIndex: 'report_no' }, { title: '器械', dataIndex: 'product_name' },
                  { title: '批号', dataIndex: 'batch_no' }, { title: '检验机构', dataIndex: 'inspect_org' },
                  { title: '检验日期', dataIndex: 'inspect_date' }, { title: '结论', dataIndex: 'conclusion', render: (v) => <Tag color="green">{v}</Tag> },
                  { title: '扫描件', render: (_: any, r: any) => <Button size="small" type="link" icon={<PaperClipOutlined />} onClick={() => setAttDrawer(r)}>附件/扫描件</Button> },
                ]} />
              </>
            ),
          },
          {
            key: 'capa-qa',
            label: `CAPA/质量档案/处理通知/凭证交接 (${capas.length}/${qaArchs.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" size="small" icon={<PlusOutlined />} onClick={() => openModal('capa', { status: 'OPEN', source_type: '内审自查' })}>新建 CAPA</Button>
                  <Button size="small" icon={<PlusOutlined />} onClick={() => openModal('qaa')}>器械质量档案</Button>
                  <Button size="small" icon={<PlusOutlined />} onClick={() => openModal('notice', { qty: 1 })}>质量处理通知</Button>
                  <Button size="small" icon={<PlusOutlined />} onClick={() => openModal('handover', { voucher_count: 1 })}>凭证交接</Button>
                </Space>
                <Table rowKey="id" size="small" dataSource={capas} style={{ marginBottom: 12 }} columns={[
                  { title: '单号', dataIndex: 'capa_no' }, { title: '来源', dataIndex: 'source_type' },
                  { title: '不符合项', dataIndex: 'nonconformity', ellipsis: true }, { title: '责任人', dataIndex: 'owner_name' },
                  { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'CLOSED' ? 'green' : 'orange'}>{v}</Tag> },
                  { title: '操作', render: (_: any, r: any) => <Space size={2}><Button size="small" type="link" onClick={() => openModal('capa', {}, r)}>整改/闭环</Button><DocFlowButton docType="CAPA_ORDER" docId={r.id} docNo={r.capa_no} title="CAPA处理单" /></Space> },
                ]} />
                <Divider orientation="left">器械质量档案 / 质量处理通知 / 凭证交接</Divider>
                <Row gutter={12}>
                  <Col span={8}><Table rowKey="id" size="small" pagination={false} dataSource={qaArchs} columns={[{ title: '档案号', dataIndex: 'archive_no' }, { title: '器械', dataIndex: 'product_name' }, { title: '注册证', dataIndex: 'reg_cert_no' }]} /></Col>
                  <Col span={8}><Table rowKey="id" size="small" pagination={false} dataSource={notices} columns={[{ title: '通知号', dataIndex: 'notice_no' }, { title: '批号', dataIndex: 'batch_no' }, { title: '状态', dataIndex: 'status' }]} /></Col>
                  <Col span={8}><Table rowKey="id" size="small" pagination={false} dataSource={handovers} columns={[{ title: '交接号', dataIndex: 'handover_no' }, { title: '类型', dataIndex: 'voucher_type' }, { title: '份数', dataIndex: 'voucher_count' }]} /></Col>
                </Row>
              </>
            ),
          },
          {
            key: 'sat-spec',
            label: `满意度/反馈/方针/信息传递/专项 (${sats.length}/${specials.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }} wrap>
                  <Button type="primary" size="small" icon={<PlusOutlined />} onClick={() => openModal('sat', { quality_score: 95, delivery_score: 95, service_score: 95 })}>满意度调查</Button>
                  <Button size="small" icon={<PlusOutlined />} onClick={() => openModal('fb', { feedback_type: 'QUALITY' })}>质量服务反馈</Button>
                  <Button size="small" icon={<PlusOutlined />} onClick={() => openModal('policy', { check_type: 'POLICY_CHECK', check_year: 2026, result: 'PASS' })}>方针制度考核</Button>
                  <Button size="small" icon={<PlusOutlined />} onClick={() => openModal('itf')}>信息传递单</Button>
                  <Button size="small" icon={<PlusOutlined />} onClick={() => openModal('special', { record_type: 'CLARITY', conclusion: '合格' })}>专项台账</Button>
                </Space>
                <Table rowKey="id" size="small" dataSource={sats} style={{ marginBottom: 12 }} columns={[
                  { title: '单号', dataIndex: 'survey_no' }, { title: '客户', dataIndex: 'customer_name' },
                  { title: '质/交/服', render: (_: any, r: any) => `${r.quality_score}/${r.delivery_score}/${r.service_score}` },
                  { title: '综合分', dataIndex: 'total_score', render: (v) => <b>{v}</b> }, { title: '建议', dataIndex: 'suggestion' },
                ]} />
                <Row gutter={12}>
                  <Col span={12}><Table rowKey="id" size="small" pagination={false} dataSource={fbs} columns={[{ title: '反馈号', dataIndex: 'feedback_no' }, { title: '客户', dataIndex: 'customer_name' }, { title: '类型', dataIndex: 'feedback_type' }, { title: '内容', dataIndex: 'content', ellipsis: true }]} /></Col>
                  <Col span={12}><Table rowKey="id" size="small" pagination={false} dataSource={policies} columns={[{ title: '单号', dataIndex: 'check_no' }, { title: '目标项', dataIndex: 'target_item' }, { title: '实际值', dataIndex: 'actual_value' }, { title: '结论', dataIndex: 'result' }]} /></Col>
                </Row>
                <Divider orientation="left">信息传递单 & 专项澄清度/分装/标本记录</Divider>
                <Row gutter={12}>
                  <Col span={12}><Table rowKey="id" size="small" pagination={false} dataSource={infoTrans} columns={[{ title: '单号', dataIndex: 'trans_no' }, { title: '部门', render: (_: any, r: any) => `${r.from_dept}→${r.to_dept}` }, { title: '主题', dataIndex: 'subject' }]} /></Col>
                  <Col span={12}><Table rowKey="id" size="small" pagination={false} dataSource={specials} columns={[{ title: '单号', dataIndex: 'record_no' }, { title: '类型', dataIndex: 'record_type' }, { title: '品名', dataIndex: 'item_name' }, { title: '结论', dataIndex: 'conclusion' }]} /></Col>
                </Row>
              </>
            ),
          },
        ]}
      />

      <Modal title="新增 / 维护 GSP 归档记录" width={640} open={!!modalKey} onCancel={() => setModalKey(null)} onOk={handleSave} destroyOnHidden>
        <Form form={form} layout="vertical">
          {modalKey === 'emp' && <>
            <Form.Item name="education" label="学历"><Input /></Form.Item>
            <Form.Item name="major" label="专业"><Input /></Form.Item>
            <Form.Item name="post_cert_no" label="上岗证号"><Input /></Form.Item>
            <Form.Item name="training_status" label="培训状态"><Select options={[{ value: 'QUALIFIED', label: '合格' }, { value: 'PENDING', label: '待训' }]} /></Form.Item>
            <Form.Item name="health_conclusion" label="健康结论"><Select options={[{ value: 'QUALIFIED', label: '合格' }, { value: 'ABNORMAL', label: '异常' }]} /></Form.Item>
          </>}
          {modalKey === 'sig' && <>
            <Form.Item name="plan_no" label="培训计划号" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="employee_name" label="参训人" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="signin_time" label="签到时间"><Input placeholder="09:00" /></Form.Item>
            <Form.Item name="exam_score" label="成绩"><InputNumber min={0} max={100} style={{ width: '100%' }} /></Form.Item>
          </>}
          {modalKey === 'dacc' && <>
            <Form.Item name="device_name" label="设备名称" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="model" label="型号"><Input /></Form.Item>
            <Form.Item name="manufacturer" label="厂家"><Input /></Form.Item>
            <Form.Item name="install_result" label="安装调试结果"><Input /></Form.Item>
            <Form.Item name="conclusion" label="验收结论"><Select options={[{ value: 'QUALIFIED', label: '合格' }, { value: 'UNQUALIFIED', label: '不合格' }]} /></Form.Item>
          </>}
          {modalKey === 'gauge' && <>
            <Form.Item name="gauge_no" label="器具编号" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="gauge_name" label="器具名称" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="is_mandatory" label="强检器具" valuePropName="checked"><Switch /></Form.Item>
            <Form.Item name="measure_range" label="量程"><Input /></Form.Item>
            <Form.Item name="accuracy_grade" label="精度等级"><Input /></Form.Item>
            <Form.Item name="next_cal_date" label="下次检定日"><Input placeholder="YYYY-MM-DD" /></Form.Item>
          </>}
          {modalKey === 'whf' && <>
            <Form.Item name="warehouse_id" label="所属仓库"><Select allowClear options={warehouses.map((w: any) => ({ value: w.id, label: w.name }))} /></Form.Item>
            <Form.Item name="facility_name" label="设施名称" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="model" label="规格型号"><Input /></Form.Item>
            <Form.Item name="qty" label="数量"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item>
            <Form.Item name="location" label="位置"><Input /></Form.Item>
          </>}
          {modalKey === 'borrow' && <>
            <Form.Item name="doc_no" label="文件编号" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="doc_name" label="文件名称" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="borrower_name" label="借阅人" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="borrow_dept" label="部门"><Input /></Form.Item>
            <Form.Item name="due_date" label="应还日期"><Input placeholder="YYYY-MM-DD" /></Form.Item>
          </>}
          {modalKey === 'folder' && <>
            <Form.Item name="folder_code" label="目录编码" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="folder_name" label="目录名称" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="parent_id" label="上级目录"><Select allowClear options={folders.map((f: any) => ({ value: f.id, label: f.folder_name }))} /></Form.Item>
          </>}
          {modalKey === 'file' && <>
            <Form.Item name="folder_id" label="所属目录" rules={[{ required: true }]}><Select options={folders.map((f: any) => ({ value: f.id, label: f.folder_name }))} /></Form.Item>
            <Form.Item name="file_title" label="文档标题" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="security_level" label="密级"><Select options={[{ value: 'PUBLIC', label: '公开' }, { value: 'INTERNAL', label: '内部' }, { value: 'SECRET', label: '机密' }]} /></Form.Item>
            <Form.Item name="version" label="版本"><Input /></Form.Item>
            <Form.Item name="tags" label="标签"><Input /></Form.Item>
          </>}
          {modalKey === 'brep' && <>
            <Form.Item name="product_id" label="器械" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
            <Form.Item name="batch_no" label="批号" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="inspect_org" label="检验机构" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="conclusion" label="结论"><Select options={[{ value: 'QUALIFIED', label: '合格' }, { value: 'UNQUALIFIED', label: '不合格' }]} /></Form.Item>
            <Form.Item name="summary" label="摘要"><Input.TextArea rows={2} /></Form.Item>
          </>}
          {modalKey === 'handover' && <>
            <Form.Item name="voucher_type" label="凭证类型" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="voucher_count" label="份数" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item>
            <Form.Item name="from_user" label="移交人" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="to_user" label="接收人" rules={[{ required: true }]}><Input /></Form.Item>
          </>}
          {modalKey === 'sat' && <>
            <Form.Item name="customer_name" label="客户名称" rules={[{ required: true }]}><Select showSearch mode="tags" maxCount={1} onChange={(val) => form.setFieldValue('customer_name', Array.isArray(val) ? val[0] : val)} options={customers.map((c: any) => ({ value: c.name, label: c.name }))} /></Form.Item>
            <Row gutter={12}>
              <Col span={8}><Form.Item name="quality_score" label="质量分"><InputNumber min={0} max={100} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={8}><Form.Item name="delivery_score" label="交付分"><InputNumber min={0} max={100} style={{ width: '100%' }} /></Form.Item></Col>
              <Col span={8}><Form.Item name="service_score" label="服务分"><InputNumber min={0} max={100} style={{ width: '100%' }} /></Form.Item></Col>
            </Row>
            <Form.Item name="suggestion" label="改进建议"><Input.TextArea rows={2} /></Form.Item>
          </>}
          {modalKey === 'fb' && <>
            <Form.Item name="customer_name" label="客户" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="product_name" label="关联器械"><Input /></Form.Item>
            <Form.Item name="feedback_type" label="类型"><Select options={[{ value: 'QUALITY', label: '质量' }, { value: 'SERVICE', label: '服务' }]} /></Form.Item>
            <Form.Item name="content" label="内容" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
          </>}
          {modalKey === 'capa' && <>
            <Form.Item name="nonconformity" label="不符合项" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
            <Form.Item name="root_cause" label="原因分析"><Input /></Form.Item>
            <Form.Item name="correct_action" label="纠正措施"><Input /></Form.Item>
            <Form.Item name="prevent_action" label="预防措施"><Input /></Form.Item>
            <Form.Item name="owner_name" label="责任人" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="verify_result" label="验证结果"><Input /></Form.Item>
            <Form.Item name="status" label="状态"><Select options={[{ value: 'OPEN', label: '整改中' }, { value: 'VERIFYING', label: '待验证' }, { value: 'CLOSED', label: '已闭环' }]} /></Form.Item>
          </>}
          {modalKey === 'policy' && <>
            <Form.Item name="check_type" label="类型"><Select options={[{ value: 'POLICY_CHECK', label: '方针目标检查' }, { value: 'SYSTEM_ASSESS', label: '制度考核' }]} /></Form.Item>
            <Form.Item name="target_item" label="检查项" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="target_value" label="目标值"><Input /></Form.Item>
            <Form.Item name="actual_value" label="实际值"><Input /></Form.Item>
            <Form.Item name="result" label="结论"><Input /></Form.Item>
          </>}
          {modalKey === 'qaa' && <>
            <Form.Item name="product_id" label="器械" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
            <Form.Item name="reg_cert_no" label="注册证号"><Input /></Form.Item>
            <Form.Item name="manufacturer" label="厂家"><Input /></Form.Item>
            <Form.Item name="quality_standard" label="质量标准"><Input /></Form.Item>
            <Form.Item name="storage_cond" label="储存条件"><Input /></Form.Item>
          </>}
          {modalKey === 'notice' && <>
            <Form.Item name="product_name" label="品名" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="batch_no" label="批号" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="qty" label="数量"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item>
            <Form.Item name="issue_desc" label="问题描述" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="deal_measure" label="处理措施" rules={[{ required: true }]}><Input /></Form.Item>
          </>}
          {modalKey === 'itf' && <>
            <Form.Item name="from_dept" label="发出部门" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="to_dept" label="接收部门" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="subject" label="主题" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="content" label="内容" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
          </>}
          {modalKey === 'special' && <>
            <Form.Item name="record_type" label="类型"><Select options={[{ value: 'CLARITY', label: '澄清度检查' }, { value: 'DIVIDE', label: '分装记录' }, { value: 'SPECIMEN', label: '标本台账' }]} /></Form.Item>
            <Form.Item name="item_name" label="名称" rules={[{ required: true }]}><Input /></Form.Item>
            <Form.Item name="batch_no" label="批号"><Input /></Form.Item>
            <Form.Item name="qty" label="数量"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item>
            <Form.Item name="conclusion" label="结论"><Input /></Form.Item>
          </>}
        </Form>
      </Modal>

      <Drawer title={`检验报告扫描件 — ${attDrawer?.report_no || ''}`} width={600} open={!!attDrawer} onClose={() => setAttDrawer(null)}>
        {attDrawer && <AttachmentPanel entityType="batch_inspection_report" entityId={attDrawer.id} />}
      </Drawer>
    </Card>
  );
}
