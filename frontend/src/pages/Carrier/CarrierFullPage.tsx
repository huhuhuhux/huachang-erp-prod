import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import {
  Button,
  Card,
  Col,
  Form,
  Input,
  InputNumber,
  Modal,
  Row,
  Select,
  Switch,
  Table,
  Tabs,
  Tag,
} from 'antd';
import { PlusOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import dayjs from 'dayjs';
import { api } from '../../api/client';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { useAuthStore } from '../../stores/authStore';

export function CarrierFullPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [evalOpen, setEvalOpen] = useState(false); const [evalForm] = Form.useForm();
  const [vehOpen, setVehOpen] = useState(false); const [vehForm] = Form.useForm();
  const [boxOpen, setBoxOpen] = useState(false); const [boxForm] = Form.useForm();
  const [locOpen, setLocOpen] = useState(false); const [locForm] = Form.useForm();
  const [rtOpen, setRtOpen] = useState(false); const [rtForm] = Form.useForm();
  const [rcOpen, setRcOpen] = useState(false); const [rcForm] = Form.useForm();
  const [cpOpen, setCpOpen] = useState(false); const [cpForm] = Form.useForm();
  const [clOpen, setClOpen] = useState(false); const [clForm] = Form.useForm();
  const [tpOpen, setTpOpen] = useState(false); const [tpForm] = Form.useForm();

  const { data: carriers = [] } = useQuery({ queryKey: ['carriers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/carriers') });
  const { data: customers = [] } = useQuery({ queryKey: ['customers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/customers') });
  const { data: evals = [] } = useQuery({ queryKey: ['car-evals', accountSet], queryFn: () => api.get<any[]>('/api/carrier/evaluations') });
  const { data: vehicles = [] } = useQuery({ queryKey: ['car-vehicles', accountSet], queryFn: () => api.get<any[]>('/api/carrier/vehicles') });
  const { data: boxes = [] } = useQuery({ queryKey: ['car-boxes', accountSet], queryFn: () => api.get<any[]>('/api/carrier/cold-boxes') });
  const { data: locations = [] } = useQuery({ queryKey: ['car-locs', accountSet], queryFn: () => api.get<any[]>('/api/carrier/locations') });
  const { data: routes = [] } = useQuery({ queryKey: ['car-routes', accountSet], queryFn: () => api.get<any[]>('/api/carrier/routes') });
  const { data: receipts = [] } = useQuery({ queryKey: ['car-receipts', accountSet], queryFn: () => api.get<any[]>('/api/carrier/receipts') });
  const { data: complaints = [] } = useQuery({ queryKey: ['car-comps', accountSet], queryFn: () => api.get<any[]>('/api/carrier/complaints') });
  const { data: claims = [] } = useQuery({ queryKey: ['car-claims', accountSet], queryFn: () => api.get<any[]>('/api/carrier/insurance-claims') });
  const { data: temps = [] } = useQuery({ queryKey: ['car-temps', accountSet], queryFn: () => api.get<any[]>('/api/carrier/transit-temps') });

  const refresh = () => ['car-evals', 'car-vehicles', 'car-boxes', 'car-locs', 'car-routes', 'car-receipts', 'car-comps', 'car-claims', 'car-temps'].forEach((k) => qc.invalidateQueries({ queryKey: [k] }));

  return (
    <Card title="承运管理全栈：评估 (QR-033) / 车辆冷藏箱 / 网络与送货点 / 签收与冷链在途 / 投诉 / 保险理赔">
      <Tabs
        items={[
          {
            key: 'evals',
            label: `承运评估 QR-033 (${evals.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setEvalOpen(true)}>新增评估表</Button>
                <Table rowKey="id" size="small" dataSource={evals} columns={[
                  { title: '评估单号', dataIndex: 'eval_no' }, { title: '承运商', dataIndex: 'carrier_name' },
                  { title: '总分', dataIndex: 'total_score' },
                  { title: '结论', dataIndex: 'conclusion', render: (v) => <Tag color={v === 'QUALIFIED' ? 'green' : v === 'RECTIFY' ? 'orange' : 'red'}>{v}</Tag> },
                  { title: '评估人', dataIndex: 'evaluator_name' }, { title: '日期', dataIndex: 'eval_date' },
                  { title: '操作', render: (_, r) => <DocFlowButton docType="CARRIER_EVALUATION" docId={r.id} docNo={r.eval_no} title="承运商评估" /> },
                ]} />
              </>
            ),
          },
          {
            key: 'assets',
            label: `车辆 (${vehicles.length}) / 冷藏箱 (${boxes.length})`,
            children: (
              <Row gutter={16}>
                <Col xs={24} lg={12}>
                  <Card size="small" title="运输车辆 (CLGL)" extra={<Button size="small" onClick={() => setVehOpen(true)}>新增车辆</Button>}>
                    <Table rowKey="id" size="small" pagination={false} dataSource={vehicles} columns={[
                      { title: '车牌号', dataIndex: 'plate_no' }, { title: '车型', dataIndex: 'vehicle_type' },
                      { title: '冷藏', dataIndex: 'is_refrigerated', render: (v) => v ? <Tag color="blue">冷藏车</Tag> : '常温' },
                      { title: '温区', dataIndex: 'temp_range' }, { title: '年检到期', dataIndex: 'inspection_expiry' },
                    ]} />
                  </Card>
                </Col>
                <Col xs={24} lg={12}>
                  <Card size="small" title="冷藏箱 (LCXH)" extra={<Button size="small" onClick={() => setBoxOpen(true)}>新增冷藏箱</Button>}>
                    <Table rowKey="id" size="small" pagination={false} dataSource={boxes} columns={[
                      { title: '编号', dataIndex: 'box_code' }, { title: '名称', dataIndex: 'box_name' },
                      { title: '容积(L)', dataIndex: 'volume_l' }, { title: '温区', dataIndex: 'temp_range' }, { title: '验证到期', dataIndex: 'validation_expiry' },
                    ]} />
                  </Card>
                </Col>
              </Row>
            ),
          },
          {
            key: 'network',
            label: `运输网络 (${routes.length}) / 送货点 (${locations.length})`,
            children: (
              <Row gutter={16}>
                <Col xs={24} lg={12}>
                  <Card size="small" title="运输路线 (yslxxx)" extra={<Button size="small" onClick={() => setRtOpen(true)}>新增路线</Button>}>
                    <Table rowKey="id" size="small" pagination={false} dataSource={routes} columns={[
                      { title: '路线', dataIndex: 'route_name' }, { title: '起止', render: (_, r) => `${r.origin_city}→${r.dest_city}` },
                      { title: '时效(h)', dataIndex: 'transit_hours' }, { title: '标准运费', dataIndex: 'standard_fee' },
                    ]} />
                  </Card>
                </Col>
                <Col xs={24} lg={12}>
                  <Card size="small" title="送货地点 (SHDDB)" extra={<Button size="small" onClick={() => setLocOpen(true)}>新增地点</Button>}>
                    <Table rowKey="id" size="small" pagination={false} dataSource={locations} columns={[
                      { title: '编码', dataIndex: 'location_code' }, { title: '名称', dataIndex: 'location_name' },
                      { title: '客户', dataIndex: 'customer_name' }, { title: '联系人', dataIndex: 'contact_name' },
                    ]} />
                  </Card>
                </Col>
              </Row>
            ),
          },
          {
            key: 'temps',
            label: `冷链在途温湿度 GSPJL213 (${temps.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setTpOpen(true)}>录入在途温度</Button>
                <Table rowKey="id" size="small" dataSource={temps} columns={[
                  { title: '运单号', dataIndex: 'waybill_no' }, { title: '车辆', dataIndex: 'plate_no' }, { title: '冷藏箱', dataIndex: 'box_code' },
                  { title: '温度(℃)', dataIndex: 'temp_c', render: (v, r) => <Tag color={r.is_alarm ? 'red' : 'green'}>{v} ℃</Tag> },
                  { title: '标准温区', render: (_, r) => `${r.temp_min_c}~${r.temp_max_c}℃` },
                  { title: '预警', dataIndex: 'is_alarm', render: (v) => v ? <Tag color="red">超温告警</Tag> : <Tag color="green">正常</Tag> },
                  { title: '时间', dataIndex: 'recorded_at', render: (v) => dayjs(v).format('MM-DD HH:mm') },
                ]} />
              </>
            ),
          },
          {
            key: 'receipts',
            label: `承运签收 (${receipts.length}) / 投诉 (${complaints.length})`,
            children: (
              <Row gutter={16}>
                <Col xs={24} lg={12}>
                  <Card size="small" title="承运商签收 (CYQS)" extra={<Button size="small" onClick={() => setRcOpen(true)}>登记签收</Button>}>
                    <Table rowKey="id" size="small" pagination={false} dataSource={receipts} columns={[
                      { title: '签收单号', dataIndex: 'receipt_no' }, { title: '运单', dataIndex: 'waybill_no' },
                      { title: '签收人', dataIndex: 'signed_by' }, { title: '运费/保费', render: (_, r) => `￥${r.freight_fee ?? 0} / ￥${r.insurance_fee ?? 0}` },
                      { title: '区域/方式', render: (_, r) => `${r.region_name || '-'} (${r.pricing_type || '-'})` },
                      { title: '温度/包装', render: (_, r) => `${r.temp_ok ? '温度OK' : '温度异常'} / ${r.package_ok ? '完好' : '破损'}` },
                      { title: '操作', render: (_, r) => <DocFlowButton docType="CARRIER_RECEIPT" docId={r.id} docNo={r.receipt_no} title="承运签收单" /> },
                    ]} />
                  </Card>
                </Col>
                <Col xs={24} lg={12}>
                  <Card size="small" title="承运商投诉 (cystsglrg)" extra={<Button size="small" onClick={() => setCpOpen(true)}>登记投诉</Button>}>
                    <Table rowKey="id" size="small" pagination={false} dataSource={complaints} columns={[
                      { title: '投诉单号', dataIndex: 'complaint_no' }, { title: '承运商', dataIndex: 'carrier_name' },
                      { title: '类型', dataIndex: 'complaint_type' }, { title: '状态', dataIndex: 'status' },
                      { title: '操作', render: (_, r) => <DocFlowButton docType="CARRIER_COMPLAINT" docId={r.id} docNo={r.complaint_no} title="承运商投诉" /> },
                    ]} />
                  </Card>
                </Col>
              </Row>
            ),
          },
          {
            key: 'claims',
            label: `保险理赔 BSLP (${claims.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setClOpen(true)}>新建保险理赔</Button>
                <Table rowKey="id" size="small" dataSource={claims} columns={[
                  { title: '索赔函号', dataIndex: 'claim_no' }, { title: '承运商', dataIndex: 'carrier_name' },
                  { title: '运单', dataIndex: 'waybill_no' }, { title: '函号/异常类型', render: (_, r) => `${r.claim_letter_no || '-'} / ${r.abnormal_type || '-'}` },
                  { title: '起止城市', render: (_, r) => `${r.origin_city || '-'}→${r.dest_city || '-'}` },
                  { title: '保额/免赔', render: (_, r) => `￥${r.insured_amt} / ￥${r.deductible_amt ?? 0}` },
                  { title: '索赔/赔付', render: (_, r) => `￥${r.claim_amt} / ￥${r.payout_amt}` },
                  { title: '状态', dataIndex: 'status', render: (v) => <Tag color="blue">{v}</Tag> },
                  { title: '操作', render: (_, r) => <DocFlowButton docType="INSURANCE_CLAIM" docId={r.id} docNo={r.claim_no} title="保险理赔单" /> },
                ]} />
              </>
            ),
          },
        ]}
      />

      <Modal title="QR-033 承运商资质评估" open={evalOpen} onCancel={() => setEvalOpen(false)} onOk={async () => { const v = await evalForm.validateFields(); const res = await api.post<{ message: string }>('/api/carrier/evaluations', v); message.success(res.message); setEvalOpen(false); refresh(); }} destroyOnHidden>
        <Form form={evalForm} layout="vertical" initialValues={{ qual_score: 18, cold_chain_score: 18, timeliness_score: 18, damage_rate_score: 18, service_score: 18 }}>
          <Form.Item name="carrier_id" label="承运商" rules={[{ required: true }]}><Select options={carriers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="qual_score" label="资质(0-20)"><InputNumber min={0} max={20} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={12}><Form.Item name="cold_chain_score" label="冷链(0-20)"><InputNumber min={0} max={20} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="timeliness_score" label="时效(0-20)"><InputNumber min={0} max={20} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="damage_rate_score" label="破损率(0-20)"><InputNumber min={0} max={20} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="service_score" label="服务(0-20)"><InputNumber min={0} max={20} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
        </Form>
      </Modal>
      <Modal title="新增运输车辆" open={vehOpen} onCancel={() => setVehOpen(false)} onOk={async () => { const v = await vehForm.validateFields(); await api.post('/api/carrier/vehicles', v); message.success('已登记'); setVehOpen(false); refresh(); }} destroyOnHidden>
        <Form form={vehForm} layout="vertical" initialValues={{ is_refrigerated: true, temp_range: '2~8℃' }}>
          <Form.Item name="plate_no" label="车牌号" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="carrier_id" label="所属承运商"><Select allowClear options={carriers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
          <Form.Item name="vehicle_type" label="车型"><Input /></Form.Item>
          <Form.Item name="is_refrigerated" label="是否冷藏车" valuePropName="checked"><Switch /></Form.Item>
          <Form.Item name="temp_range" label="温控范围"><Input /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新增冷藏箱" open={boxOpen} onCancel={() => setBoxOpen(false)} onOk={async () => { const v = await boxForm.validateFields(); await api.post('/api/carrier/cold-boxes', v); message.success('已登记'); setBoxOpen(false); refresh(); }} destroyOnHidden>
        <Form form={boxForm} layout="vertical" initialValues={{ volume_l: 50, temp_range: '2~8℃' }}>
          <Form.Item name="box_code" label="编号" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="box_name" label="名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="volume_l" label="容积(L)"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="temp_range" label="温控范围"><Input /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新增运输路线" open={rtOpen} onCancel={() => setRtOpen(false)} onOk={async () => { const v = await rtForm.validateFields(); await api.post('/api/carrier/routes', v); message.success('已登记'); setRtOpen(false); refresh(); }} destroyOnHidden>
        <Form form={rtForm} layout="vertical">
          <Form.Item name="route_code" label="编码" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="route_name" label="名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Row gutter={12}><Col span={12}><Form.Item name="origin_city" label="始发地" rules={[{ required: true }]}><Input /></Form.Item></Col><Col span={12}><Form.Item name="dest_city" label="目的地" rules={[{ required: true }]}><Input /></Form.Item></Col></Row>
          <Form.Item name="standard_fee" label="标准运费"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新增送货地点" open={locOpen} onCancel={() => setLocOpen(false)} onOk={async () => { const v = await locForm.validateFields(); await api.post('/api/carrier/locations', v); message.success('已登记'); setLocOpen(false); refresh(); }} destroyOnHidden>
        <Form form={locForm} layout="vertical">
          <Form.Item name="location_code" label="编码" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="location_name" label="名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="customer_id" label="客户"><Select allowClear options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
          <Form.Item name="contact_name" label="联系人"><Input /></Form.Item>
        </Form>
      </Modal>
      <Modal title="录入冷链在途温湿度 (GSPJL213)" open={tpOpen} onCancel={() => setTpOpen(false)} onOk={async () => { const v = await tpForm.validateFields(); const res = await api.post<{ message: string; is_alarm: boolean }>('/api/carrier/transit-temps', v); if (res.is_alarm) message.warning(res.message); else message.success(res.message); setTpOpen(false); refresh(); }} destroyOnHidden>
        <Form form={tpForm} layout="vertical" initialValues={{ temp_min_c: 2, temp_max_c: 8, temp_c: 5 }}>
          <Form.Item name="waybill_no" label="运单号" rules={[{ required: true }]}><Input /></Form.Item>
          <Row gutter={12}><Col span={12}><Form.Item name="vehicle_id" label="车辆"><Select allowClear options={vehicles.map((x: any) => ({ value: x.id, label: x.plate_no }))} /></Form.Item></Col><Col span={12}><Form.Item name="cold_box_id" label="冷藏箱"><Select allowClear options={boxes.map((x: any) => ({ value: x.id, label: x.box_code }))} /></Form.Item></Col></Row>
          <Row gutter={12}><Col span={8}><Form.Item name="temp_c" label="温度(℃)" rules={[{ required: true }]}><InputNumber style={{ width: '100%' }} /></Form.Item></Col><Col span={8}><Form.Item name="temp_min_c" label="下限"><InputNumber style={{ width: '100%' }} /></Form.Item></Col><Col span={8}><Form.Item name="temp_max_c" label="上限"><InputNumber style={{ width: '100%' }} /></Form.Item></Col></Row>
        </Form>
      </Modal>
      <Modal title="登记承运商签收 (CYQS)" width={700} open={rcOpen} onCancel={() => setRcOpen(false)} onOk={async () => { const v = await rcForm.validateFields(); await api.post('/api/carrier/receipts', v); message.success('已登记'); setRcOpen(false); refresh(); }} destroyOnHidden>
        <Form form={rcForm} layout="vertical" initialValues={{ temp_ok: true, package_ok: true, freight_fee: 0, insurance_fee: 0, volume_m3: 0, weight_kg: 0, pay_method: 'BANK' }}>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="waybill_no" label="运单号"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="signed_by" label="签收人" rules={[{ required: true }]}><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="carrier_id" label="承运商"><Select allowClear options={carriers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item></Col>
            <Col span={8}><Form.Item name="region_name" label="区域"><Input placeholder="如 广东省-深圳市" /></Form.Item></Col>
            <Col span={8}><Form.Item name="pricing_type" label="计费方式"><Select allowClear options={[{ value: '按重量', label: '按重量' }, { value: '按体积', label: '按体积' }, { value: '按件数', label: '按件数' }, { value: '包车', label: '包车' }]} /></Form.Item></Col>
            <Col span={6}><Form.Item name="freight_fee" label="运费(元)"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="insurance_fee" label="保费(元)"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="volume_m3" label="体积(m³)"><InputNumber min={0} step={0.01} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="weight_kg" label="重量(kg)"><InputNumber min={0} step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={8}><Form.Item name="pay_method" label="结算方式"><Select options={[{ value: 'BANK', label: '对公转账' }, { value: 'CASH', label: '现金' }, { value: 'MONTHLY', label: '月结' }]} /></Form.Item></Col>
            <Col span={8}><Form.Item name="temp_ok" label="温度正常" valuePropName="checked"><Switch /></Form.Item></Col>
            <Col span={8}><Form.Item name="package_ok" label="包装完好" valuePropName="checked"><Switch /></Form.Item></Col>
          </Row>
          <Form.Item name="remark" label="备注"><Input /></Form.Item>
        </Form>
      </Modal>
      <Modal title="登记承运商投诉" open={cpOpen} onCancel={() => setCpOpen(false)} onOk={async () => { const v = await cpForm.validateFields(); await api.post('/api/carrier/complaints', v); message.success('已登记'); setCpOpen(false); refresh(); }} destroyOnHidden>
        <Form form={cpForm} layout="vertical">
          <Form.Item name="carrier_id" label="承运商" rules={[{ required: true }]}><Select options={carriers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
          <Form.Item name="complaint_type" label="投诉类型" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.Item name="description" label="描述" rules={[{ required: true }]}><Input.TextArea /></Form.Item>
        </Form>
      </Modal>
      <Modal title="新建保险理赔 (BSLP)" width={780} open={clOpen} onCancel={() => setClOpen(false)} onOk={async () => { const v = await clForm.validateFields(); await api.post('/api/carrier/insurance-claims', v); message.success('已建立'); setClOpen(false); refresh(); }} destroyOnHidden>
        <Form form={clForm} layout="vertical" initialValues={{ insured_amt: 10000, deductible_amt: 0, claim_amt: 1000, payout_amt: 0, loss_qty: 0, loss_weight_kg: 0 }}>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="carrier_id" label="承运商"><Select allowClear options={carriers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item></Col>
            <Col span={8}><Form.Item name="waybill_no" label="运单号"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="claim_letter_no" label="索赔函号"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="insured_person" label="被保险人"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="letter_sent_at" label="发函日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={8}><Form.Item name="confirmed_at" label="确认赔付日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={8}><Form.Item name="origin_city" label="始发城市"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="dest_city" label="目的城市"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="abnormal_type" label="异常类型"><Select allowClear options={[{ value: '破损', label: '破损' }, { value: '丢失', label: '丢失' }, { value: '超温失活', label: '超温失活' }, { value: '湿损', label: '湿损' }]} /></Form.Item></Col>
            <Col span={6}><Form.Item name="insured_amt" label="保额"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="deductible_amt" label="免赔额"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="claim_amt" label="索赔额"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={6}><Form.Item name="payout_amt" label="赔付额"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={12}><Form.Item name="loss_qty" label="货损数量"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={12}><Form.Item name="loss_weight_kg" label="货损重量(kg)"><InputNumber min={0} step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Form.Item name="loss_detail" label="损失明细" rules={[{ required: true }]}><Input.TextArea rows={2} /></Form.Item>
        </Form>
      </Modal>
    </Card>
  );
}
