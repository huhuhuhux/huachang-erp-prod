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
  Row,
  Select,
  Space,
  Switch,
  Table,
  Tabs,
  Tag,
} from 'antd';
import { DownloadOutlined, MinusCircleOutlined, PlusOutlined, RollbackOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { useAuthStore } from '../../stores/authStore';

export function BorrowingPage() {
  const qc = useQueryClient();
  const { accountSet, token } = useAuthStore();

  const [orderOpen, setOrderOpen] = useState<'CUSTOMER_OUT' | 'COMPANY_IN' | null>(null);
  const [orderForm] = Form.useForm();
  const [retTarget, setRetTarget] = useState<any | null>(null);
  const [retRows, setRetRows] = useState<any[]>([]);
  const [reportType, setReportType] = useState('CUSTOMER_OUT');

  const { data: outOrders = [] } = useQuery({ queryKey: ['borrow-out', accountSet], queryFn: () => api.get<any[]>('/api/borrowing/orders?direction=CUSTOMER_OUT') });
  const { data: inOrders = [] } = useQuery({ queryKey: ['borrow-in', accountSet], queryFn: () => api.get<any[]>('/api/borrowing/orders?direction=COMPANY_IN') });
  const { data: outReturns = [] } = useQuery({ queryKey: ['borrow-ret-out', accountSet], queryFn: () => api.get<any[]>('/api/borrowing/returns?direction=CUSTOMER_RETURN') });
  const { data: inReturns = [] } = useQuery({ queryKey: ['borrow-ret-in', accountSet], queryFn: () => api.get<any[]>('/api/borrowing/returns?direction=COMPANY_RETURN') });
  const { data: report } = useQuery({ queryKey: ['borrow-report', accountSet, reportType], queryFn: () => api.get<any>(`/api/borrowing/reports?report_type=${reportType}`) });

  const { data: customers = [] } = useQuery({ queryKey: ['customers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/customers') });
  const { data: suppliers = [] } = useQuery({ queryKey: ['suppliers', accountSet], queryFn: () => api.get<any[]>('/api/mdm/suppliers') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: warehouses = [] } = useQuery({ queryKey: ['warehouses', accountSet], queryFn: () => api.get<any[]>('/api/mdm/warehouses') });
  const { data: batches = [] } = useQuery({ queryKey: ['batches', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batches') });

  const refresh = () => {
    ['borrow-out', 'borrow-in', 'borrow-ret-out', 'borrow-ret-in', 'borrow-report', 'batches', 'ledger'].forEach((k) =>
      qc.invalidateQueries({ queryKey: [k] }),
    );
  };

  const openOrder = (dir: 'CUSTOMER_OUT' | 'COMPANY_IN') => {
    setOrderOpen(dir);
    orderForm.resetFields();
    orderForm.setFieldsValue({ direction: dir, items: [{ qty: 1, expiry_date: '2028-12-31', unit_cost: 0 }] });
  };

  const submitOrder = async () => {
    const v = await orderForm.validateFields();
    const res = await api.post<{ message: string; warnings?: string[] }>('/api/borrowing/orders', { ...v, direction: orderOpen });
    message.success(res.message);
    if (res.warnings?.length) message.warning(res.warnings.join('；'));
    setOrderOpen(null);
    refresh();
  };

  const openReturn = (row: any) => {
    setRetTarget(row);
    setRetRows((row.items || []).filter((i: any) => Number(i.unreturned_qty) > 0).map((i: any) => ({ ...i, return_qty: Number(i.unreturned_qty) })));
  };

  const submitReturn = async () => {
    const items = retRows.filter((r) => Number(r.return_qty) > 0).map((r) => ({ borrow_item_id: r.id, qty: Number(r.return_qty) }));
    const res = await api.post<{ message: string }>('/api/borrowing/returns', { borrow_id: retTarget.id, items });
    message.success(res.message);
    setRetTarget(null);
    refresh();
  };

  const exportCsv = async () => {
    const res = await fetch(`/api/borrowing/reports?report_type=${reportType}&format=csv`, {
      headers: { Authorization: `Bearer ${token}`, 'X-Account-Set': accountSet },
    });
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `borrowing_${reportType}.csv`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const statusTag = (st: string) => {
    const color = st === 'CLOSED' ? 'green' : st === 'PARTIAL_RETURNED' ? 'orange' : 'blue';
    return <Tag color={color}>{st}</Tag>;
  };

  return (
    <Card title="借货管理全栈：客户借出 (KHJC) / 归还 (KHGH) / 公司借入 (GSJR) / 归还 (GSGH) & 4 张报表">
      <Tabs
        items={[
          {
            key: 'khjc',
            label: `客户借出 KHJC (${outOrders.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => openOrder('CUSTOMER_OUT')}>新建客户借出单 (含过期硬拦截)</Button>
                <Table
                  rowKey="id" size="small" dataSource={outOrders}
                  columns={[
                    { title: '借出单号', dataIndex: 'borrow_no' },
                    { title: '客户', dataIndex: 'partner_name' },
                    { title: '借出日', dataIndex: 'borrow_date' },
                    { title: '应归还日', dataIndex: 'due_return_date', render: (v) => v || '-' },
                    { title: '逾期预警', dataIndex: 'overdue_days', render: (v) => v > 0 ? <Tag color="red">逾期 {v} 天</Tag> : <Tag color="green">正常</Tag> },
                    { title: '状态', dataIndex: 'status', render: statusTag },
                    { title: '明细(未还)', render: (_, r) => (r.items || []).map((i: any) => `${i.batch_no}(${i.unreturned_qty}/${i.qty})`).join('；') },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          {r.status !== 'CLOSED' ? (
                            <Button size="small" type="primary" icon={<RollbackOutlined />} onClick={() => openReturn(r)}>登记归还 (KHGH)</Button>
                          ) : <Tag color="green">已结清</Tag>}
                          <DocFlowButton docType="BORROW_OUT" docId={r.id} docNo={r.borrow_no} title="客户借出单" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'khgh',
            label: `借出归还 KHGH (${outReturns.length})`,
            children: (
              <Table
                rowKey="id" size="small" dataSource={outReturns}
                columns={[
                  { title: '归还单号', dataIndex: 'return_no' },
                  { title: '关联借出单', dataIndex: 'borrow_no' },
                  { title: '客户', dataIndex: 'partner_name' },
                  { title: '归还日期', dataIndex: 'return_date' },
                  { title: '经办人', dataIndex: 'operator_name' },
                  { title: '归还明细', render: (_, r) => (r.items || []).map((i: any) => `${i.batch_no} x ${i.qty}`).join('；') },
                  { title: '操作', render: (_, r) => <DocFlowButton docType="BORROW_RETURN" docId={r.id} docNo={r.return_no} title="借出归还单" /> },
                ]}
              />
            ),
          },
          {
            key: 'gsjr',
            label: `公司借入 GSJR (${inOrders.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => openOrder('COMPANY_IN')}>新建公司借入单</Button>
                <Table
                  rowKey="id" size="small" dataSource={inOrders}
                  columns={[
                    { title: '借入单号', dataIndex: 'borrow_no' },
                    { title: '供应商', dataIndex: 'partner_name' },
                    { title: '借入日', dataIndex: 'borrow_date' },
                    { title: '应归还日', dataIndex: 'due_return_date', render: (v) => v || '-' },
                    { title: '冷链温度', render: (_, r) => r.is_cold_chain ? `${r.arrival_temp_c ?? '-'} ℃` : '-' },
                    { title: '逾期预警', dataIndex: 'overdue_days', render: (v) => v > 0 ? <Tag color="red">逾期 {v} 天</Tag> : <Tag color="green">正常</Tag> },
                    { title: '状态', dataIndex: 'status', render: statusTag },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space size={4}>
                          {r.status !== 'CLOSED' ? (
                            <Button size="small" type="primary" icon={<RollbackOutlined />} onClick={() => openReturn(r)}>归还供方 (GSGH)</Button>
                          ) : <Tag color="green">已结清</Tag>}
                          <DocFlowButton docType="BORROW_IN" docId={r.id} docNo={r.borrow_no} title="公司借入单" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'gsgh',
            label: `借入归还 GSGH (${inReturns.length})`,
            children: (
              <Table
                rowKey="id" size="small" dataSource={inReturns}
                columns={[
                  { title: '归还单号', dataIndex: 'return_no' },
                  { title: '关联借入单', dataIndex: 'borrow_no' },
                  { title: '供应商', dataIndex: 'partner_name' },
                  { title: '归还日期', dataIndex: 'return_date' },
                  { title: '经办人', dataIndex: 'operator_name' },
                  { title: '归还明细', render: (_, r) => (r.items || []).map((i: any) => `${i.batch_no} x ${i.qty}`).join('；') },
                  { title: '操作', render: (_, r) => <DocFlowButton docType="BORROW_RETURN" docId={r.id} docNo={r.return_no} title="借入归还单" /> },
                ]}
              />
            ),
          },
          {
            key: 'reports',
            label: '4 张借货实时报表',
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Select
                    value={reportType} onChange={setReportType} style={{ width: 220 }}
                    options={[
                      { value: 'CUSTOMER_OUT', label: '客户借出报表 (KHJC)' },
                      { value: 'CUSTOMER_RETURN', label: '客户归还报表 (KHGH)' },
                      { value: 'COMPANY_IN', label: '公司借入报表 (GSJR)' },
                      { value: 'COMPANY_RETURN', label: '公司归还报表 (GSGH)' },
                    ]}
                  />
                  <Button icon={<DownloadOutlined />} onClick={exportCsv}>导出 CSV</Button>
                </Space>
                <Table
                  rowKey={(_, idx) => String(idx)} size="small" dataSource={report?.rows || []}
                  columns={
                    ['CUSTOMER_OUT', 'COMPANY_IN'].includes(reportType)
                      ? [
                          { title: '单号', dataIndex: 'doc_no' },
                          { title: '往来单位', dataIndex: 'partner_name' },
                          { title: '借货日', dataIndex: 'biz_date' },
                          { title: '应归还日', dataIndex: 'due_return_date' },
                          { title: '器械', dataIndex: 'product_name' },
                          { title: '批号', dataIndex: 'batch_no' },
                          { title: '借货量', dataIndex: 'qty' },
                          { title: '已还', dataIndex: 'returned_qty' },
                          { title: '未还', dataIndex: 'unreturned_qty' },
                          { title: '逾期天数', dataIndex: 'overdue_days', render: (v) => v > 0 ? <Tag color="red">逾期 {v} 天</Tag> : <Tag color="green">正常</Tag> },
                        ]
                      : [
                          { title: '归还单号', dataIndex: 'doc_no' },
                          { title: '关联借货单', dataIndex: 'ref_borrow_no' },
                          { title: '往来单位', dataIndex: 'partner_name' },
                          { title: '归还日', dataIndex: 'biz_date' },
                          { title: '器械', dataIndex: 'product_name' },
                          { title: '批号', dataIndex: 'batch_no' },
                          { title: '归还数量', dataIndex: 'qty' },
                        ]
                  }
                />
              </>
            ),
          },
        ]}
      />

      {/* 新建借出/借入 Modal */}
      <Modal
        title={orderOpen === 'CUSTOMER_OUT' ? '新建客户借出单 (KHJC 全字段)' : '新建公司借入单 (GSJR 全字段+冷链10项)'}
        open={!!orderOpen} onCancel={() => setOrderOpen(null)} onOk={submitOrder} width={880} destroyOnHidden
      >
        <Form form={orderForm} layout="vertical">
          <Row gutter={12}>
            <Col span={9}>
              <Form.Item name="partner_id" label={orderOpen === 'CUSTOMER_OUT' ? '客户' : '供应商'} rules={[{ required: true }]}>
                <Select options={(orderOpen === 'CUSTOMER_OUT' ? customers : suppliers).map((p: any) => ({ value: p.id, label: p.name }))} />
              </Form.Item>
            </Col>
            <Col span={5}><Form.Item name="warehouse_id" label="仓库"><Select allowClear options={warehouses.map((w: any) => ({ value: w.id, label: w.name }))} /></Form.Item></Col>
            <Col span={4}><Form.Item name="dept_name" label="申请部门"><Input /></Form.Item></Col>
            <Col span={3}><Form.Item name="deposit_amount" label="押金"><InputNumber min={0} style={{ width: '100%' }} /></Form.Item></Col>
            <Col span={3}><Form.Item name="due_return_date" label="应归还日"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
          </Row>
          {orderOpen === 'COMPANY_IN' && (
            <div style={{ background: '#f8fafc', padding: '10px 12px 2px', borderRadius: 8, marginBottom: 8 }}>
              <Row gutter={10}>
                <Col span={4}><Form.Item name="is_cold_chain" label="冷链器械" valuePropName="checked"><Switch /></Form.Item></Col>
                <Col span={5}><Form.Item name="shipper_name" label="发货单位"><Input /></Form.Item></Col>
                <Col span={5}><Form.Item name="ship_origin" label="发货地点"><Input /></Form.Item></Col>
                <Col span={5}><Form.Item name="carrier_name" label="承运单位"><Input /></Form.Item></Col>
                <Col span={5}><Form.Item name="transport_mode" label="运输方式"><Input /></Form.Item></Col>
              </Row>
              <Row gutter={10}>
                <Col span={5}><Form.Item name="temp_control_mode" label="温控方式"><Input /></Form.Item></Col>
                <Col span={5}><Form.Item name="temp_control_status" label="温控状态"><Input /></Form.Item></Col>
                <Col span={4}><Form.Item name="arrival_temp_c" label="到货温度℃"><InputNumber step={0.1} style={{ width: '100%' }} /></Form.Item></Col>
                <Col span={4}><Form.Item name="transit_temp_ok" label="在途合规" valuePropName="checked"><Switch /></Form.Item></Col>
                <Col span={6}><Form.Item name="transit_temp_note" label="在途温度说明"><Input /></Form.Item></Col>
              </Row>
            </div>
          )}
          <Divider orientation="left">明细</Divider>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    {orderOpen === 'CUSTOMER_OUT' ? (
                      <Form.Item {...rest} name={[name, 'batch_id']} rules={[{ required: true }]}>
                        <Select placeholder="选择库存批次" style={{ width: 340 }} options={batches.filter((b: any) => Number(b.qty_on_hand) > 0).map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | 效期${b.expiry_date} | 余${b.qty_available}` }))} />
                      </Form.Item>
                    ) : (
                      <>
                        <Form.Item {...rest} name={[name, 'product_id']} rules={[{ required: true }]}><Select placeholder="器械" style={{ width: 170 }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
                        <Form.Item {...rest} name={[name, 'batch_no']} rules={[{ required: true }]}><Input placeholder="批号" style={{ width: 120 }} /></Form.Item>
                        <Form.Item {...rest} name={[name, 'expiry_date']} rules={[{ required: true }]}><Input placeholder="YYYY-MM-DD" style={{ width: 115 }} /></Form.Item>
                        <Form.Item {...rest} name={[name, 'unit_cost']}><InputNumber placeholder="成本" min={0} style={{ width: 85 }} /></Form.Item>
                      </>
                    )}
                    <Form.Item {...rest} name={[name, 'qty']} rules={[{ required: true }]}><InputNumber placeholder="数量" min={1} style={{ width: 85 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ qty: 1, expiry_date: '2028-12-31', unit_cost: 0 })} icon={<PlusOutlined />}>添加明细</Button>
              </>
            )}
          </Form.List>
          <Form.Item name="remark" label="备注" style={{ marginTop: 8 }}><Input /></Form.Item>
        </Form>
      </Modal>

      {/* 归还 Modal */}
      <Modal
        title={`登记归还 — ${retTarget?.borrow_no || ''}`}
        open={!!retTarget} onCancel={() => setRetTarget(null)} onOk={submitReturn} width={660} destroyOnHidden
      >
        <Table
          rowKey="id" size="small" pagination={false} dataSource={retRows}
          columns={[
            { title: '器械', dataIndex: 'product_name' },
            { title: '批号', dataIndex: 'batch_no' },
            { title: '原数量', dataIndex: 'qty' },
            { title: '待归还', dataIndex: 'unreturned_qty' },
            {
              title: '本次归还',
              render: (_, r, idx) => <InputNumber min={0} max={Number(r.unreturned_qty)} value={r.return_qty} onChange={(v) => { const n = [...retRows]; n[idx].return_qty = v ?? 0; setRetRows(n); }} />,
            },
          ]}
        />
      </Modal>
    </Card>
  );
}
