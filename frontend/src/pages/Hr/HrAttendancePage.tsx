import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import {
  Button,
  Card,
  Col,
  Drawer,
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
import { DeleteOutlined, EditOutlined, PlusOutlined, TeamOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

const CAT_OPTIONS = [
  { value: 'FAMILY', label: '家庭成员 (WORK_FAMILY)' },
  { value: 'EDUCATION', label: '教育经历 (WORK_STUDYSTORY)' },
  { value: 'WORK_HISTORY', label: '工作经历 (WORK_WORKSTORY)' },
  { value: 'TRAIN', label: '外部培训 (WORK_TRAIN)' },
  { value: 'ASSESS', label: '绩效考核 (WORK_ASSESS)' },
  { value: 'REWARD_PUNISH', label: '奖惩记录 (WORK_JFJL)' },
  { value: 'CHANGE', label: '人事变动 (WORK_RSCHANGE)' },
];

export function HrAttendancePage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [month, setMonth] = useState('2026-12');

  const [profTarget, setProfTarget] = useState<any | null>(null);
  const [profForm] = Form.useForm();
  const [recDrawer, setRecDrawer] = useState<any | null>(null);
  const [recForm] = Form.useForm();
  const [attModal, setAttModal] = useState(false);
  const [attForm] = Form.useForm();

  const { data: profiles = [] } = useQuery({ queryKey: ['hr-prof', accountSet], queryFn: () => api.get<any[]>('/api/hr/profiles') });
  const { data: attLogs = [] } = useQuery({ queryKey: ['hr-att', accountSet, month], queryFn: () => api.get<any[]>(`/api/hr/attendance?month=${month}`) });
  const { data: attSum } = useQuery({ queryKey: ['hr-att-sum', accountSet, month], queryFn: () => api.get<any>(`/api/hr/attendance/summary?month=${month}`) });
  const { data: records = [], refetch: refetchRec } = useQuery({
    queryKey: ['hr-recs', accountSet, recDrawer?.user_id],
    queryFn: () => api.get<any[]>(`/api/hr/records?user_id=${recDrawer.user_id}`),
    enabled: Boolean(recDrawer?.user_id),
  });

  const refresh = () => ['hr-prof', 'hr-att', 'hr-att-sum', 'hr-recs'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));

  return (
    <Card title={<Space><TeamOutlined style={{ color: '#0f6e8c' }} /><span>人力资源完整档案与考勤（WORK_* 9 表 + TimeCard）</span></Space>} style={{ borderRadius: 12 }}>
      <Tabs
        items={[
          {
            key: 'profiles',
            label: `员工完整人事档案 (${profiles.length})`,
            children: (
              <Table
                rowKey="user_id" size="small" dataSource={profiles}
                columns={[
                  { title: '工号', dataIndex: 'employee_no', width: 80 },
                  { title: '姓名', dataIndex: 'real_name' },
                  { title: '部门/岗位', render: (_: any, r: any) => `${r.dept_name || '-'} / ${r.position_name || '-'}` },
                  { title: '学历/专业', render: (_: any, r: any) => `${r.education || '-'} / ${r.major || '-'}` },
                  { title: '职称/资格证', render: (_: any, r: any) => `${r.job_title || '-'} ${r.license_cert_no ? `(${r.license_cert_no})` : ''}` },
                  { title: '合同到期', dataIndex: 'contract_end', render: (v) => v || '-' },
                  { title: '在职状态', dataIndex: 'employment_status', render: (v) => <Tag color={v === 'ACTIVE' ? 'green' : 'orange'}>{v || 'ACTIVE'}</Tag> },
                  {
                    title: '操作', width: 200,
                    render: (_: any, r: any) => (
                      <Space size={4}>
                        <Button size="small" type="link" icon={<EditOutlined />} onClick={() => { setProfTarget(r); profForm.setFieldsValue(r); }}>编辑档案</Button>
                        <Button size="small" type="link" onClick={() => { setRecDrawer(r); recForm.resetFields(); }}>7类履历</Button>
                      </Space>
                    ),
                  },
                ]}
              />
            ),
          },
          {
            key: 'attendance',
            label: `考勤打卡与月度汇总 (${attLogs.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Input value={month} onChange={(e) => setMonth(e.target.value)} style={{ width: 120 }} placeholder="YYYY-MM" />
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => { attForm.resetFields(); setAttModal(true); }}>登记打卡/请假/加班</Button>
                </Space>
                <Card size="small" title={`${month} 月度考勤统计汇总`} style={{ marginBottom: 16 }}>
                  <Table
                    rowKey="user_id" size="small" pagination={false} dataSource={attSum?.rows || []}
                    columns={[
                      { title: '工号', dataIndex: 'employee_no' },
                      { title: '员工', dataIndex: 'real_name' },
                      { title: '记录天数', dataIndex: 'days_recorded' },
                      { title: '正常天数', dataIndex: 'normal_days' },
                      { title: '迟到天数', dataIndex: 'late_days' },
                      { title: '迟到分钟', dataIndex: 'total_late_mins' },
                      { title: '请假天数', dataIndex: 'leave_days' },
                      { title: '请假小时', dataIndex: 'total_leave_hours' },
                      { title: '加班小时', dataIndex: 'total_overtime_hours' },
                    ]}
                  />
                </Card>
                <Table
                  rowKey="id" size="small" dataSource={attLogs}
                  columns={[
                    { title: '日期', dataIndex: 'work_date' },
                    { title: '员工', dataIndex: 'real_name' },
                    { title: '班次', dataIndex: 'shift_name' },
                    { title: '上下班', render: (_: any, r: any) => `${r.clock_in || '-'} ~ ${r.clock_out || '-'}` },
                    { title: '迟到/早退(分)', render: (_: any, r: any) => `${r.late_minutes} / ${r.early_leave_mins}` },
                    { title: '请假', render: (_: any, r: any) => r.leave_type ? `${r.leave_type} ${r.leave_hours}h` : '-' },
                    { title: '加班(h)', dataIndex: 'overtime_hours' },
                    { title: '状态', dataIndex: 'attendance_status', render: (v) => <Tag color={v === 'NORMAL' ? 'green' : v === 'OVERTIME' ? 'blue' : 'orange'}>{v}</Tag> },
                  ]}
                />
              </>
            ),
          },
        ]}
      />

      <Modal title={`编辑员工完整档案 — ${profTarget?.real_name || ''}`} width={820} open={!!profTarget} onCancel={() => setProfTarget(null)} destroyOnHidden onOk={async () => {
        const v = await profForm.validateFields();
        await api.post('/api/hr/profiles', { ...v, user_id: profTarget.user_id });
        message.success('员工档案已保存'); setProfTarget(null); refresh();
      }}>
        <Form form={profForm} layout="vertical" initialValues={{ employment_status: 'ACTIVE', contract_type: '劳动合同' }}>
          <Row gutter={12}>
            <Col span={6}><Form.Item name="native_place" label="籍贯"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="ethnicity" label="民族"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="marital_status" label="婚姻状况"><Select allowClear options={[{ value: '未婚', label: '未婚' }, { value: '已婚', label: '已婚' }]} /></Form.Item></Col>
            <Col span={6}><Form.Item name="political_status" label="政治面貌"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="education" label="学历"><Select allowClear options={[{ value: '大专', label: '大专' }, { value: '本科', label: '本科' }, { value: '硕士', label: '硕士' }, { value: '博士', label: '博士' }]} /></Form.Item></Col>
            <Col span={9}><Form.Item name="major" label="专业"><Input /></Form.Item></Col>
            <Col span={9}><Form.Item name="school" label="毕业院校"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="job_title" label="职称"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="license_cert_no" label="执业资格证号"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="employment_status" label="在职状态"><Select options={[{ value: 'ACTIVE', label: '在职' }, { value: 'PROBATION', label: '试用期' }, { value: 'LEAVE', label: '休假' }, { value: 'RESIGNED', label: '离职' }]} /></Form.Item></Col>
            <Col span={6}><Form.Item name="contract_type" label="合同类型"><Input /></Form.Item></Col>
            <Col span={6}><Form.Item name="contract_start" label="合同开始"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={6}><Form.Item name="contract_end" label="合同到期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={6}><Form.Item name="probation_end_date" label="试用期满"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={8}><Form.Item name="social_security_no" label="社保编号"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="housing_fund_no" label="公积金号"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="emergency_contact" label="紧急联系人"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="emergency_phone" label="紧急联系电话"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="bank_name" label="开户行"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="bank_card_no" label="工资卡号"><Input /></Form.Item></Col>
          </Row>
          <Form.Item name="remark" label="备注"><Input /></Form.Item>
        </Form>
      </Modal>

      <Drawer title={`7 类履历档案 — ${recDrawer?.real_name || ''}`} width={760} open={!!recDrawer} onClose={() => setRecDrawer(null)}>
        <Form form={recForm} layout="vertical" initialValues={{ record_category: 'ASSESS' }} onFinish={async (v) => {
          await api.post('/api/hr/records', { ...v, user_id: recDrawer.user_id });
          message.success('已新增履历'); recForm.resetFields(); refetchRec();
        }} style={{ marginBottom: 16 }}>
          <Row gutter={12}>
            <Col span={10}><Form.Item name="record_category" label="类别" rules={[{ required: true }]}><Select options={CAT_OPTIONS} /></Form.Item></Col>
            <Col span={14}><Form.Item name="title" label="标题/名称" rules={[{ required: true }]}><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="org_or_relation" label="单位/院校/关系"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="role_or_result" label="职务/结论"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="score_or_amount" label="分值/金额"><InputNumber style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="start_date" label="开始日"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={8}><Form.Item name="end_date" label="结束日"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={8} style={{ display: 'flex', alignItems: 'flex-end', paddingBottom: 24 }}><Button type="primary" htmlType="submit" block>添加记录</Button></Col>
          </Row>
        </Form>
        <Table rowKey="id" size="small" dataSource={records} columns={[
          { title: '类别', dataIndex: 'record_category', render: (v) => <Tag color="blue">{v}</Tag> },
          { title: '标题', dataIndex: 'title' },
          { title: '单位/关系', dataIndex: 'org_or_relation' },
          { title: '结果', dataIndex: 'role_or_result' },
          { title: '分值/金额', dataIndex: 'score_or_amount' },
          {
            title: '操作',
            render: (_: any, r: any) => (
              <Popconfirm title="确认删除?" onConfirm={async () => { await api.del(`/api/hr/records/${r.id}`); refetchRec(); }}>
                <Button size="small" type="link" danger icon={<DeleteOutlined />} />
              </Popconfirm>
            ),
          },
        ]} />
      </Drawer>

      <Modal title="登记考勤打卡 / 请假 / 加班" width={640} open={attModal} onCancel={() => setAttModal(false)} destroyOnHidden onOk={async () => {
        const v = await attForm.validateFields();
        await api.post('/api/hr/attendance', v);
        message.success('考勤记录已保存'); setAttModal(false); refresh();
      }}>
        <Form form={attForm} layout="vertical" initialValues={{ work_date: `${month}-15`, clock_in: '09:00', clock_out: '18:00', late_minutes: 0, early_leave_mins: 0, leave_hours: 0, overtime_hours: 0, attendance_status: 'NORMAL' }}>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="user_id" label="员工" rules={[{ required: true }]}><Select options={profiles.map((p: any) => ({ value: p.user_id, label: `${p.employee_no} ${p.real_name}` }))} /></Form.Item></Col>
            <Col span={12}><Form.Item name="work_date" label="日期" rules={[{ required: true }]}><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={8}><Form.Item name="clock_in" label="上班打卡"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="clock_out" label="下班打卡"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="attendance_status" label="状态"><Select options={[{ value: 'NORMAL', label: '正常' }, { value: 'LATE', label: '迟到' }, { value: 'EARLY', label: '早退' }, { value: 'LEAVE', label: '请假' }, { value: 'OVERTIME', label: '加班' }, { value: 'TRIP', label: '出差' }, { value: 'ABSENT', label: '旷工' }]} /></Form.Item></Col>
            <Col span={6}><Form.Item name="late_minutes" label="迟到(分)"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="leave_type" label="请假类型"><Select allowClear options={[{ value: '年假', label: '年假' }, { value: '病假', label: '病假' }, { value: '事假', label: '事假' }]} /></Form.Item></Col>
            <Col span={6}><Form.Item name="leave_hours" label="请假(h)"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="overtime_hours" label="加班(h)"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>
    </Card>
  );
}
