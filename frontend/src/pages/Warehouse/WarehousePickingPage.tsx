import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import {
  Button,
  Card,
  Col,
  Divider,
  Form,
  Input,
  InputNumber,
  Modal,
  Popconfirm,
  Row,
  Select,
  Space,
  Statistic,
  Switch,
  Table,
  Tabs,
  Tag,
} from 'antd';
import {
  CheckCircleOutlined,
  DeleteOutlined,
  EditOutlined,
  MinusCircleOutlined,
  PlusOutlined,
  ThunderboltOutlined,
} from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { FlowStepper, KpiStrip, PageHeader } from '../../components/ui';
import dayjs from 'dayjs';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function WarehousePickingPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [binOpen, setBinOpen] = useState(false);
  const [activeTab, setActiveTab] = useState('bins');
  const [editBin, setEditBin] = useState<any | null>(null);
  const [binForm] = Form.useForm();

  const [pickOpen, setPickOpen] = useState(false);
  const [pickForm] = Form.useForm();
  const [reviewTarget, setReviewTarget] = useState<any | null>(null);
  const [reviewRows, setReviewRows] = useState<any[]>([]);
  const [resolveTarget, setResolveTarget] = useState<any | null>(null);
  const [resolveNote, setResolveNote] = useState('');

  const [packOpen, setPackOpen] = useState(false);
  const [packForm] = Form.useForm();
  const [dispOpen, setDispOpen] = useState(false);
  const [dispForm] = Form.useForm();
  const [settleOpen, setSettleOpen] = useState(false);
  const [settleForm] = Form.useForm();

  const [unallowOpen, setUnallowOpen] = useState(false);
  const [unallowForm] = Form.useForm();
  const [checkinOpen, setCheckinOpen] = useState(false);
  const [checkinForm] = Form.useForm();
  const [cfgForm] = Form.useForm();

  const { data: bins = [] } = useQuery({ queryKey: ['wh-bins', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/bins') });
  const { data: binInv = [] } = useQuery({ queryKey: ['wh-bin-inv', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/bin-inventory') });
  const { data: picks = [] } = useQuery({ queryKey: ['pick-orders', accountSet], queryFn: () => api.get<any[]>('/api/picking/orders') });
  const { data: excs = [] } = useQuery({ queryKey: ['pick-excs', accountSet], queryFn: () => api.get<any[]>('/api/picking/exceptions') });
  const { data: packings = [] } = useQuery({ queryKey: ['ship-packings', accountSet], queryFn: () => api.get<any[]>('/api/shipping/packings') });
  const { data: dispatches = [] } = useQuery({ queryKey: ['ship-dispatches', accountSet], queryFn: () => api.get<any[]>('/api/shipping/dispatches') });
  const { data: settlements = [] } = useQuery({ queryKey: ['ship-settlements', accountSet], queryFn: () => api.get<any[]>('/api/shipping/settlements') });
  const { data: config } = useQuery({ queryKey: ['pick-config', accountSet], queryFn: () => api.get<any>('/api/picking/config') });
  const { data: unallowed = [] } = useQuery({ queryKey: ['pick-unallowed', accountSet], queryFn: () => api.get<any[]>('/api/picking/unallowed-times') });
  const { data: checkins = [] } = useQuery({ queryKey: ['pick-checkins', accountSet], queryFn: () => api.get<any[]>('/api/picking/checkins') });
  const { data: stats } = useQuery({ queryKey: ['pick-stats', accountSet], queryFn: () => api.get<any>('/api/picking/stats') });

  const { data: warehouses = [] } = useQuery({ queryKey: ['warehouses', accountSet], queryFn: () => api.get<any[]>('/api/mdm/warehouses') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: customers = [] } = useQuery({ queryKey: ['customers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/customers') });
  const { data: batches = [] } = useQuery({ queryKey: ['batches', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batches') });
  const { data: salesOrders = [] } = useQuery({ queryKey: ['so-list', accountSet], queryFn: () => api.get<any[]>('/api/sales/orders') });

  const zoneOptions = warehouses.flatMap((w: any) =>
    (w.zones || []).map((z: any) => ({ value: `${w.id}|${z.id}`, label: `${w.name} / ${z.name}` })),
  );

  const refresh = () => {
    ['wh-bins', 'wh-bin-inv', 'pick-orders', 'pick-excs', 'ship-packings', 'ship-dispatches', 'ship-settlements', 'pick-config', 'pick-unallowed', 'pick-checkins', 'pick-stats', 'batches', 'fin-payments', 'fin-ledger'].forEach((k) =>
      qc.invalidateQueries({ queryKey: [k] }),
    );
  };

  const openBinModal = (row?: any) => {
    setEditBin(row || null);
    if (row) {
      binForm.setFieldsValue({ ...row, wh_zone: `${row.warehouse_id}|${row.zone_id}` });
    } else {
      binForm.resetFields();
    }
    setBinOpen(true);
  };

  const saveBin = async () => {
    const v = await binForm.validateFields();
    const [warehouse_id, zone_id] = String(v.wh_zone).split('|');
    const payload = { ...v, warehouse_id, zone_id };
    if (editBin) {
      const res = await api.put<{ message: string }>(`/api/warehouse/bins/${editBin.id}`, payload);
      message.success(res.message);
    } else {
      const res = await api.post<{ message: string }>('/api/warehouse/bins', payload);
      message.success(res.message);
    }
    setBinOpen(false);
    refresh();
  };

  const createPick = async () => {
    const v = await pickForm.validateFields();
    const res = await api.post<{ message: string }>('/api/picking/orders', v);
    message.success(res.message);
    setPickOpen(false);
    pickForm.resetFields();
    refresh();
  };

  const openReview = (row: any) => {
    setReviewTarget(row);
    setReviewRows((row.items || []).map((it: any) => ({ ...it, reviewed_qty: Number(it.picked_qty || it.plan_qty), action_note: '' })));
  };

  const submitReview = async () => {
    const res = await api.post<{ message: string }>(`/api/picking/orders/${reviewTarget.id}/review`, {
      items: reviewRows.map((r) => ({ item_id: r.id, reviewed_qty: Number(r.reviewed_qty), action_note: r.action_note || undefined })),
    });
    message.success(res.message);
    setReviewTarget(null);
    refresh();
  };

  const resolveExc = async () => {
    const res = await api.post<{ message: string }>(`/api/picking/exceptions/${resolveTarget.id}/resolve`, { resolution: resolveNote });
    message.success(res.message);
    setResolveTarget(null);
    setResolveNote('');
    refresh();
  };

  const createPacking = async () => {
    const v = await packForm.validateFields();
    const res = await api.post<{ message: string }>('/api/shipping/packings', v);
    message.success(res.message);
    setPackOpen(false);
    packForm.resetFields();
    refresh();
  };

  const createDispatch = async () => {
    const v = await dispForm.validateFields();
    const res = await api.post<{ message: string }>('/api/shipping/dispatches', v);
    message.success(res.message);
    setDispOpen(false);
    dispForm.resetFields();
    refresh();
  };

  const createSettlement = async () => {
    const v = await settleForm.validateFields();
    const res = await api.post<{ message: string }>('/api/shipping/settlements', v);
    message.success(res.message);
    setSettleOpen(false);
    settleForm.resetFields();
    refresh();
  };

  const statusTag = (st: string) => {
    const map: Record<string, string> = {
      PENDING: 'default', PICKING: 'blue', PICKED: 'cyan', REVIEWED: 'green', EXCEPTION: 'red', PACKED: 'purple',
      OPEN: 'red', RESOLVED: 'green', DISPATCHED: 'blue', DELIVERED: 'cyan', SETTLED: 'green', POSTED: 'green',
    };
    return <Tag color={map[st] || 'default'}>{st}</Tag>;
  };

  const openExcsCount = excs.filter((e: any) => e.status === 'OPEN').length;

  return (
    <>
      <PageHeader
        icon={<ThunderboltOutlined />}
        title="精细仓储履约中心：货位 / 拣货 / 装箱 / 送货 / 结算"
        subtitle="打通货位分配 → 优先拣货 → 复核异常闭环 → 装箱 → 排车送货 → 出货结算全链路"
        tags={[{ label: 'YYYYY / JHCK / FHYC / CHZX / CHSH / CHJS', color: 'cyan' }]}
        extra={
          <Button type="primary" icon={<PlusOutlined />} onClick={() => { setActiveTab('picking'); setPickOpen(true); }}>
            新建 / 下推拣货单
          </Button>
        }
      />

      <KpiStrip
        style={{ marginBottom: 14 }}
        items={[
          { key: 'bins', label: '启用货位数', value: bins.filter((b: any) => b.is_active).length, suffix: '个', tone: 'primary', onClick: () => setActiveTab('bins') },
          { key: 'picks', label: '拣货单总数', value: picks.length, suffix: '张', hint: '支持优先置顶与 FEFO', tone: 'info', onClick: () => setActiveTab('picking') },
          { key: 'excs', label: '未闭环复核异常', value: openExcsCount, suffix: '张', hint: `累计异常 ${excs.length} 张`, tone: openExcsCount > 0 ? 'danger' : 'success', onClick: () => setActiveTab('exceptions') },
          { key: 'pack', label: '出货装箱单', value: packings.length, suffix: '张', tone: 'teal', onClick: () => setActiveTab('packing') },
          { key: 'settle', label: '送货 / 结算单', value: `${dispatches.length} / ${settlements.length}`, tone: 'success', onClick: () => setActiveTab('settlement') },
        ]}
      />

      <Card style={{ borderRadius: 12, borderColor: '#e5e9f0' }}>
        <FlowStepper
          activeKey={activeTab}
          onSelect={setActiveTab}
          style={{ marginBottom: 12 }}
          steps={[
            { key: 'bins', stepNo: '01', label: '货位分配', subtitle: 'YYYYY 货位库存', count: bins.length, countTone: 'primary' },
            { key: 'picking', stepNo: '02', label: '优先拣货', subtitle: 'JHCK 下推拣货', count: picks.length, countTone: 'primary' },
            { key: 'exceptions', stepNo: '03', label: '复核异常', subtitle: 'FHYC 差异闭环', count: excs.length, countTone: openExcsCount > 0 ? 'danger' : 'default' },
            { key: 'packing', stepNo: '04', label: '出货装箱', subtitle: 'CHZX 整箱/散件', count: packings.length },
            { key: 'dispatch', stepNo: '05', label: '排车送货', subtitle: 'CHSH 发运跟踪', count: dispatches.length },
            { key: 'settlement', stepNo: '06', label: '出货结算', subtitle: 'CHJS 自动生收款', count: settlements.length, countTone: 'success' },
          ]}
        />
        <Tabs
          activeKey={activeTab}
          onChange={setActiveTab}
          items={[
          {
            key: 'bins',
            label: `货位与货位库存 (${bins.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => openBinModal()}>新增货位 (YYYYY)</Button>
                </Space>
                <Table
                  rowKey="id" size="small" dataSource={bins} pagination={false} style={{ marginBottom: 16 }}
                  columns={[
                    { title: '货位编码', dataIndex: 'bin_code' },
                    { title: '货位名称', dataIndex: 'bin_name' },
                    { title: '仓库 / 库区', render: (_, r) => `${r.warehouse_name} / ${r.zone_name}` },
                    { title: '巷道/货架/层', render: (_, r) => `${r.aisle || '-'}-${r.shelf || '-'}-${r.level_no || '-'}` },
                    { title: '容量', dataIndex: 'max_capacity' },
                    { title: '状态', dataIndex: 'is_active', render: (v) => <Tag color={v ? 'green' : 'default'}>{v ? '启用' : '停用'}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space>
                          <Button type="link" size="small" icon={<EditOutlined />} onClick={() => openBinModal(r)}>编辑</Button>
                          <Popconfirm title="确认删除此货位？" onConfirm={async () => { const res = await api.del<{ message: string }>(`/api/warehouse/bins/${r.id}`); message.success(res.message); refresh(); }}>
                            <Button type="link" danger size="small" icon={<DeleteOutlined />}>删除</Button>
                          </Popconfirm>
                        </Space>
                      ),
                    },
                  ]}
                />
                <Divider orientation="left">货位库存报表 (RptBrowse:20)</Divider>
                <Table
                  rowKey="batch_id" size="small" dataSource={binInv}
                  columns={[
                    { title: '货位编码', dataIndex: 'bin_code', render: (v) => <Tag color="blue">{v}</Tag> },
                    { title: '仓库 / 库区', render: (_, r) => `${r.warehouse_name} / ${r.zone_name}` },
                    { title: '器械名称', dataIndex: 'product_name' },
                    { title: '批号', dataIndex: 'batch_no' },
                    { title: '有效期', dataIndex: 'expiry_date' },
                    { title: '在库量', dataIndex: 'qty_on_hand' },
                    { title: '可用量', dataIndex: 'qty_available' },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'NORMAL' ? 'green' : 'red'}>{v}</Tag> },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'picking',
            label: `拣货单 JHCK (${picks.length})`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button type="primary" icon={<PlusOutlined />} onClick={() => setPickOpen(true)}>新建 / 下推拣货单</Button>
                </Space>
                <Table
                  rowKey="id" size="small" dataSource={picks} scroll={{ x: 1050 }}
                  columns={[
                    { title: '拣货单号', dataIndex: 'pick_no' },
                    { title: '优先级', dataIndex: 'priority', render: (v) => v > 0 ? <Tag color="volcano">优先 {v}</Tag> : <Tag>普通</Tag> },
                    { title: '客户', dataIndex: 'customer_name', render: (v) => v || '-' },
                    { title: '拣货员', dataIndex: 'picker_name' },
                    { title: '复核员', dataIndex: 'reviewer_name', render: (v) => v || '-' },
                    { title: '明细行数', render: (_, r) => (r.items || []).length },
                    { title: '状态', dataIndex: 'status', render: statusTag },
                    {
                      title: '操作', width: 280,
                      render: (_, r) => (
                        <Space wrap>
                          {r.status === 'PENDING' && (
                            <Button size="small" icon={<ThunderboltOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/picking/orders/${r.id}/prioritize`); message.success(res.message); refresh(); }}>优先置顶</Button>
                          )}
                          {['PENDING', 'PICKING', 'EXCEPTION'].includes(r.status) && (
                            <Button size="small" type="primary" onClick={async () => { const res = await api.post<{ message: string }>(`/api/picking/orders/${r.id}/finish`); message.success(res.message); refresh(); }}>拣货完成</Button>
                          )}
                          {['PICKED', 'PENDING', 'EXCEPTION'].includes(r.status) && (
                            <Button size="small" icon={<CheckCircleOutlined />} onClick={() => openReview(r)}>拣货复核</Button>
                          )}
                          <DocFlowButton docType="PICKING_ORDER" docId={r.id} docNo={r.pick_no} title="拣货单" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'exceptions',
            label: `复核异常 FHYC (${excs.length})`,
            children: (
              <Table
                rowKey="id" size="small" dataSource={excs}
                columns={[
                  { title: '异常单号', dataIndex: 'exc_no' },
                  { title: '关联拣货单', dataIndex: 'pick_no' },
                  { title: '类型', dataIndex: 'exc_type', render: (v) => <Tag color="red">{v}</Tag> },
                  { title: '状态', dataIndex: 'status', render: statusTag },
                  { title: '差异明细', render: (_, r) => (r.items || []).map((i: any) => `${i.product_name || i.batch_no}: 应${i.expected_qty}/实${i.actual_qty}/差${i.diff_qty}`).join('；') },
                  { title: '处理意见', dataIndex: 'resolution', render: (v) => v || '-' },
                  {
                    title: '操作',
                    render: (_, r) => (
                      <Space size={4}>
                        {r.status === 'OPEN' ? (
                          <Button size="small" type="primary" onClick={() => { setResolveTarget(r); setResolveNote('已完成补拣复核，差异消除'); }}>闭环处理</Button>
                        ) : <Tag color="green">已处理</Tag>}
                        <DocFlowButton docType="PICK_EXCEPTION" docId={r.id} docNo={r.exc_no} title="复核异常单" />
                      </Space>
                    ),
                  },
                ]}
              />
            ),
          },
          {
            key: 'packing',
            label: `出货装箱 CHZX (${packings.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setPackOpen(true)}>新建装箱单</Button>
                <Table
                  rowKey="id" size="small" dataSource={packings}
                  columns={[
                    { title: '装箱单号', dataIndex: 'pack_no' },
                    { title: '客户', dataIndex: 'customer_name' },
                    { title: '整箱数', dataIndex: 'box_count' },
                    { title: '散件数', dataIndex: 'loose_count' },
                    { title: '装箱人', dataIndex: 'packer_name' },
                    { title: '日期', dataIndex: 'pack_date' },
                    { title: '状态', dataIndex: 'status', render: statusTag },
                    { title: '操作', render: (_, r) => <DocFlowButton docType="PACKING_ORDER" docId={r.id} docNo={r.pack_no} title="装箱单" /> },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'dispatch',
            label: `出货送货 CHSH (${dispatches.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setDispOpen(true)}>排车发运</Button>
                <Table
                  rowKey="id" size="small" dataSource={dispatches}
                  columns={[
                    { title: '送货单号', dataIndex: 'dispatch_no' },
                    { title: '路线', dataIndex: 'route_name' },
                    { title: '车牌', dataIndex: 'vehicle_no' },
                    { title: '司机', dataIndex: 'driver_name' },
                    { title: '总箱数', dataIndex: 'total_boxes' },
                    { title: '发运日', dataIndex: 'dispatch_date' },
                    { title: '状态', dataIndex: 'status', render: statusTag },
                    { title: '操作', render: (_, r) => <DocFlowButton docType="DISPATCH_ORDER" docId={r.id} docNo={r.dispatch_no} title="送货单" /> },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'settlement',
            label: `出货结算 CHJS (${settlements.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setSettleOpen(true)}>出货结算过账 (自动生收款)</Button>
                <Table
                  rowKey="id" size="small" dataSource={settlements}
                  columns={[
                    { title: '结算单号', dataIndex: 'settle_no' },
                    { title: '结算日期', dataIndex: 'settle_date' },
                    { title: '应收总额', dataIndex: 'total_amount' },
                    { title: '已核销金额', dataIndex: 'collected_amount' },
                    { title: '经办人', dataIndex: 'operator_name' },
                    { title: '状态', dataIndex: 'status', render: statusTag },
                    { title: '操作', render: (_, r) => <DocFlowButton docType="SHIP_SETTLEMENT" docId={r.id} docNo={r.settle_no} title="出货结算单" /> },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'settings',
            label: '拣货参数 / 禁拣 / 签到 / 统计',
            children: (
              <Row gutter={[16, 16]}>
                <Col span={24}>
                  <Row gutter={12}>
                    <Col span={4}><Card size="small"><Statistic title="启用货位数" value={stats?.active_bins ?? 0} /></Card></Col>
                    <Col span={4}><Card size="small"><Statistic title="待拣货单" value={stats?.picking_pending ?? 0} /></Card></Col>
                    <Col span={4}><Card size="small"><Statistic title="已复核/装箱" value={stats?.picking_reviewed ?? 0} /></Card></Col>
                    <Col span={4}><Card size="small"><Statistic title="未闭环异常" value={stats?.exceptions_open ?? 0} valueStyle={{ color: '#cf1322' }} /></Card></Col>
                    <Col span={4}><Card size="small"><Statistic title="累计装箱数" value={stats?.packed_boxes ?? 0} /></Card></Col>
                    <Col span={4}><Card size="small"><Statistic title="今日签到人数" value={stats?.today_checkins ?? 0} /></Card></Col>
                  </Row>
                </Col>
                <Col xs={24} lg={10}>
                  <Card size="small" title="拣货参数设置 (JHsysSet)">
                    <Form
                      form={cfgForm} layout="vertical"
                      key={config?.updated_at || 'cfg'}
                      initialValues={config || { enforce_fefo_bin: true, max_wave_orders: 10, allow_over_review: false }}
                      onFinish={async (v) => { const res = await api.put<{ message: string }>('/api/picking/config', v); message.success(res.message); refresh(); }}
                    >
                      <Form.Item name="enforce_fefo_bin" label="强制按 FEFO 推荐货位" valuePropName="checked"><Switch /></Form.Item>
                      <Form.Item name="max_wave_orders" label="单波次最大单数"><InputNumber min={1} max={100} style={{ width: '100%' }} /></Form.Item>
                      <Form.Item name="allow_over_review" label="允许超量复核" valuePropName="checked"><Switch /></Form.Item>
                      <Button type="primary" htmlType="submit">保存参数</Button>
                    </Form>
                  </Card>
                </Col>
                <Col xs={24} lg={14}>
                  <Card size="small" title="禁止拣货时段 (JHUnallowedTime)" extra={<Button size="small" icon={<PlusOutlined />} onClick={() => setUnallowOpen(true)}>新增规则</Button>}>
                    <Table
                      rowKey="id" size="small" pagination={false} dataSource={unallowed}
                      columns={[
                        { title: '规则名称', dataIndex: 'rule_name' },
                        { title: '时段', render: (_, r) => `${r.start_time} ~ ${r.end_time}` },
                        { title: '生效星期', dataIndex: 'weekdays' },
                        { title: '原因', dataIndex: 'reason' },
                        {
                          title: '操作',
                          render: (_, r) => <Button type="link" danger size="small" onClick={async () => { await api.del(`/api/picking/unallowed-times/${r.id}`); refresh(); }}>删除</Button>,
                        },
                      ]}
                    />
                  </Card>
                  <Card size="small" style={{ marginTop: 12 }} title="仓库员工签到 (JHDayWorkSet)" extra={<Button size="small" icon={<PlusOutlined />} onClick={() => setCheckinOpen(true)}>员工签到</Button>}>
                    <Table
                      rowKey="id" size="small" pagination={{ pageSize: 5 }} dataSource={checkins}
                      columns={[
                        { title: '员工', dataIndex: 'worker_name' },
                        { title: '日期', dataIndex: 'checkin_date' },
                        { title: '班次', dataIndex: 'shift_type' },
                        { title: '签到时间', dataIndex: 'clock_in_at', render: (v) => dayjs(v).format('HH:mm:ss') },
                        { title: '备注', dataIndex: 'remark' },
                      ]}
                    />
                  </Card>
                </Col>
              </Row>
            ),
          },
        ]}
      />

      {/* 货位 Modal */}
      <Modal title={editBin ? '编辑货位' : '新增货位'} open={binOpen} onCancel={() => setBinOpen(false)} onOk={saveBin} destroyOnHidden>
        <Form form={binForm} layout="vertical" initialValues={{ max_capacity: 500, is_active: true }}>
          <Form.Item name="wh_zone" label="所属仓库/库区" rules={[{ required: true }]}><Select options={zoneOptions} /></Form.Item>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="bin_code" label="货位编码" rules={[{ required: true }]}><Input placeholder="如 A-02-01" /></Form.Item></Col>
            <Col span={12}><Form.Item name="bin_name" label="货位名称" rules={[{ required: true }]}><Input /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="aisle" label="巷道"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="shelf" label="货架"><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="level_no" label="层号"><Input /></Form.Item></Col>
          </Row>
          <Form.Item name="max_capacity" label="最大容量"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item>
          <Form.Item name="is_active" label="启用" valuePropName="checked"><Switch /></Form.Item>
        </Form>
      </Modal>

      {/* 新建拣货单 Modal */}
      <Modal title="新建 / 下推拣货单 (JHCK)" open={pickOpen} onCancel={() => setPickOpen(false)} onOk={createPick} width={720} destroyOnHidden>
        <Form form={pickForm} layout="vertical" initialValues={{ priority: 0 }}>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="sales_order_id" label="来源销售订单（可选，自动按FEFO推荐）"><Select allowClear options={salesOrders.map((s: any) => ({ value: s.id, label: `${s.so_no} - ${s.customer_name}` }))} /></Form.Item></Col>
            <Col span={12}><Form.Item name="customer_id" label="客户（可选）"><Select allowClear options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="picker_name" label="指派拣货员"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="priority" label="优先级（>0 置顶）"><InputNumber style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Divider orientation="left">手工明细（未选来源订单时填写）</Divider>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'product_id']} rules={[{ required: true }]}><Select placeholder="器械" style={{ width: 180 }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'batch_no']} rules={[{ required: true }]}><Input placeholder="批号" style={{ width: 120 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'bin_code']}><Input placeholder="货位" style={{ width: 90 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'plan_qty']} rules={[{ required: true }]}><InputNumber placeholder="数量" min={1} style={{ width: 90 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ plan_qty: 1 })} icon={<PlusOutlined />}>添加明细</Button>
              </>
            )}
          </Form.List>
          <Form.Item name="remark" label="备注" style={{ marginTop: 12 }}><Input /></Form.Item>
        </Form>
      </Modal>

      {/* 拣货复核 Modal */}
      <Modal title={`拣货复核 (JHFuHe) — ${reviewTarget?.pick_no || ''}`} open={!!reviewTarget} onCancel={() => setReviewTarget(null)} onOk={submitReview} width={700} destroyOnHidden>
        <p style={{ color: '#888' }}>如实填复核实数与计划数不一致，系统将自动生成复核异常单 (FHYC)。</p>
        <Table
          rowKey="id" size="small" pagination={false} dataSource={reviewRows}
          columns={[
            { title: '器械', dataIndex: 'product_name' },
            { title: '批号', dataIndex: 'batch_no' },
            { title: '计划数', dataIndex: 'plan_qty' },
            {
              title: '复核实数',
              render: (_, r, idx) => <InputNumber min={0} value={r.reviewed_qty} onChange={(v) => { const n = [...reviewRows]; n[idx].reviewed_qty = v ?? 0; setReviewRows(n); }} />,
            },
            {
              title: '差异备注',
              render: (_, r, idx) => <Input value={r.action_note} onChange={(e) => { const n = [...reviewRows]; n[idx].action_note = e.target.value; setReviewRows(n); }} />,
            },
          ]}
        />
      </Modal>

      <Modal title={`闭环处理复核异常 — ${resolveTarget?.exc_no || ''}`} open={!!resolveTarget} onCancel={() => setResolveTarget(null)} onOk={resolveExc} destroyOnHidden>
        <Input.TextArea rows={3} value={resolveNote} onChange={(e) => setResolveNote(e.target.value)} placeholder="填写处理措施（补拣/冲销/锁批）" />
      </Modal>

      {/* 装箱 Modal */}
      <Modal title="新建出货装箱单 (CHZX)" open={packOpen} onCancel={() => setPackOpen(false)} onOk={createPacking} width={720} destroyOnHidden>
        <Form form={packForm} layout="vertical" initialValues={{ box_count: 1, loose_count: 0, items: [{ box_no: 'BOX-01', qty: 1 }] }}>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="customer_id" label="客户" rules={[{ required: true }]}><Select options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item></Col>
            <Col span={12}><Form.Item name="pick_id" label="关联拣货单（可选）"><Select allowClear options={picks.map((p: any) => ({ value: p.id, label: `${p.pick_no} (${p.status})` }))} /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="box_count" label="整箱数"><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={12}><Form.Item name="loose_count" label="散件数"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'box_no']} rules={[{ required: true }]}><Input placeholder="箱号" style={{ width: 100 }} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'product_id']} rules={[{ required: true }]}><Select placeholder="器械" style={{ width: 190 }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'batch_no']} rules={[{ required: true }]}><Select placeholder="批号" style={{ width: 150 }} showSearch options={batches.map((b: any) => ({ value: b.batch_no, label: b.batch_no }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'qty']} rules={[{ required: true }]}><InputNumber placeholder="数量" min={1} style={{ width: 90 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ box_no: `BOX-0${fields.length + 1}`, qty: 1 })} icon={<PlusOutlined />}>添加箱明细</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      {/* 送货 Modal */}
      <Modal title="排车发运 (CHSH)" open={dispOpen} onCancel={() => setDispOpen(false)} onOk={createDispatch} width={680} destroyOnHidden>
        <Form form={dispForm} layout="vertical" initialValues={{ items: [{ receivable_amount: 0 }] }}>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="route_name" label="路线"><Input placeholder="如 城区医院线" /></Form.Item></Col>
            <Col span={8}><Form.Item name="vehicle_no" label="车牌号"><Input placeholder="如 鄂A88888" /></Form.Item></Col>
            <Col span={8}><Form.Item name="driver_name" label="司机"><Input /></Form.Item></Col>
          </Row>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'pack_id']}><Select allowClear placeholder="装箱单" style={{ width: 160 }} options={packings.map((p: any) => ({ value: p.id, label: p.pack_no }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'customer_id']} rules={[{ required: true }]}><Select placeholder="客户" style={{ width: 200 }} options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'receivable_amount']} rules={[{ required: true }]}><InputNumber placeholder="应收金额" min={0} style={{ width: 130 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ receivable_amount: 0 })} icon={<PlusOutlined />}>添加送货明细</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      {/* 结算 Modal */}
      <Modal title="出货结算过账 (CHJS)" open={settleOpen} onCancel={() => setSettleOpen(false)} onOk={createSettlement} width={660} destroyOnHidden>
        <Form form={settleForm} layout="vertical" initialValues={{ pay_method: 'BANK', items: [{ amount: 100 }] }}>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="dispatch_id" label="关联送货单（可选）"><Select allowClear options={dispatches.map((d: any) => ({ value: d.id, label: `${d.dispatch_no} (${d.status})` }))} /></Form.Item></Col>
            <Col span={12}><Form.Item name="pay_method" label="收款方式"><Select options={[{ value: 'BANK', label: '银行转账' }, { value: 'CASH', label: '现金' }]} /></Form.Item></Col>
          </Row>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'customer_id']} rules={[{ required: true }]}><Select placeholder="客户" style={{ width: 260 }} options={customers.map((c: any) => ({ value: c.id, label: c.name }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'amount']} rules={[{ required: true }]}><InputNumber placeholder="结算金额" min={0.01} style={{ width: 160 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ amount: 0 })} icon={<PlusOutlined />}>添加核销明细</Button>
              </>
            )}
          </Form.List>
          <Form.Item name="remark" label="备注" style={{ marginTop: 8 }}><Input /></Form.Item>
        </Form>
      </Modal>

      <Modal title="新增禁止拣货时段" open={unallowOpen} onCancel={() => setUnallowOpen(false)} onOk={async () => { const v = await unallowForm.validateFields(); await api.post('/api/picking/unallowed-times', v); message.success('已添加'); setUnallowOpen(false); unallowForm.resetFields(); refresh(); }} destroyOnHidden>
        <Form form={unallowForm} layout="vertical" initialValues={{ start_time: '12:00', end_time: '13:00', weekdays: '1,2,3,4,5' }}>
          <Form.Item name="rule_name" label="规则名称" rules={[{ required: true }]}><Input /></Form.Item>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="start_time" label="开始时间" rules={[{ required: true }]}><Input placeholder="12:00" /></Form.Item></Col>
            <Col span={12}><Form.Item name="end_time" label="结束时间" rules={[{ required: true }]}><Input placeholder="13:00" /></Form.Item></Col>
          </Row>
          <Form.Item name="weekdays" label="生效星期（1-7逗号分隔）"><Input /></Form.Item>
          <Form.Item name="reason" label="原因"><Input /></Form.Item>
        </Form>
      </Modal>

      <Modal title="仓库员工签到" open={checkinOpen} onCancel={() => setCheckinOpen(false)} onOk={async () => { const v = await checkinForm.validateFields(); const res = await api.post<{ message: string }>('/api/picking/checkins', v); message.success(res.message); setCheckinOpen(false); checkinForm.resetFields(); refresh(); }} destroyOnHidden>
        <Form form={checkinForm} layout="vertical" initialValues={{ shift_type: 'DAY' }}>
          <Form.Item name="worker_name" label="员工姓名（留空为当前用户）"><Input /></Form.Item>
          <Form.Item name="shift_type" label="班次"><Select options={[{ value: 'DAY', label: '白班' }, { value: 'NIGHT', label: '夜班' }, { value: 'OVERTIME', label: '加班' }]} /></Form.Item>
          <Form.Item name="remark" label="备注"><Input /></Form.Item>
        </Form>
      </Modal>
    </Card>
    </>
  );
}
