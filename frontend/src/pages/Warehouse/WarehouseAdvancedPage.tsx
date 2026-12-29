import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import {
  Alert,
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
  Table,
  Tabs,
  Tag,
} from 'antd';
import { MinusCircleOutlined, PlayCircleOutlined, PlusOutlined, SearchOutlined, SendOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import dayjs from 'dayjs';
import { api } from '../../api/client';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { useAuthStore } from '../../stores/authStore';

export function WarehouseAdvancedPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [trOpen, setTrOpen] = useState(false);
  const [trForm] = Form.useForm();
  const [adjOpen, setAdjOpen] = useState(false);
  const [adjForm] = Form.useForm();
  const [asmOpen, setAsmOpen] = useState(false);
  const [asmForm] = Form.useForm();
  const asmType = Form.useWatch('doc_type', asmForm) || 'ASSEMBLE';
  const [scOpen, setScOpen] = useState(false);
  const [scForm] = Form.useForm();
  const [missedData, setMissedData] = useState<any | null>(null);
  const [disOpen, setDisOpen] = useState(false);
  const [disForm] = Form.useForm();
  const [modOpen, setModOpen] = useState(false);
  const [modForm] = Form.useForm();

  const { data: applies = [] } = useQuery({ queryKey: ['tr-applies', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/transfer-applies') });
  const { data: costAdjs = [] } = useQuery({ queryKey: ['cost-adjs', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/cost-adjustments') });
  const { data: assemblies = [] } = useQuery({ queryKey: ['assemblies', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/assemblies') });
  const { data: spotChecks = [] } = useQuery({ queryKey: ['spot-checks', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/spot-checks') });
  const { data: disables = [] } = useQuery({ queryKey: ['batch-disables', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batch-disables') });
  const { data: modifies = [] } = useQuery({ queryKey: ['batch-modifies', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batch-modifies') });

  const { data: batches = [] } = useQuery({ queryKey: ['batches', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/batches') });
  const { data: products = [] } = useQuery({ queryKey: ['products', accountSet], queryFn: () => api.get<any[]>('/api/mdm/products') });
  const { data: warehouses = [] } = useQuery({ queryKey: ['warehouses', accountSet], queryFn: () => api.get<any[]>('/api/mdm/warehouses') });
  const { data: bins = [] } = useQuery({ queryKey: ['wh-bins', accountSet], queryFn: () => api.get<any[]>('/api/warehouse/bins') });

  const zoneOptions = warehouses.flatMap((w: any) =>
    (w.zones || []).map((z: any) => ({ value: `${w.id}|${z.id}`, label: `${w.name} / ${z.name}` })),
  );

  const refresh = () => {
    ['tr-applies', 'cost-adjs', 'assemblies', 'spot-checks', 'batch-disables', 'batch-modifies', 'batches', 'ledger', 'wh-bin-inv'].forEach((k) =>
      qc.invalidateQueries({ queryKey: [k] }),
    );
  };

  const viewMissed = async (refId: string) => {
    const res = await api.get<any>(`/api/warehouse/stocktakes/${refId}/missed`);
    setMissedData(res);
  };

  return (
    <Card title="高级仓储作业：调拨申请 / 调价 / 组装拆散 / 点仓漏盘 / 批号停用修改">
      <Tabs
        items={[
          {
            key: 'transfer',
            label: `调拨申请 DBSQ (${applies.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setTrOpen(true)}>新建调拨申请</Button>
                <Table
                  rowKey="id" size="small" dataSource={applies}
                  columns={[
                    { title: '申请单号', dataIndex: 'apply_no' },
                    { title: '目标仓/区', render: (_, r) => `${r.to_warehouse_name} / ${r.to_zone_name}` },
                    { title: '目标货位', dataIndex: 'to_bin_code', render: (v) => v || '-' },
                    { title: '原因', dataIndex: 'reason' },
                    { title: '申请人', dataIndex: 'applicant_name' },
                    { title: '状态', dataIndex: 'status', render: (v) => <Tag color={v === 'EXECUTED' ? 'green' : v === 'APPROVED' ? 'blue' : v === 'IN_APPROVAL' ? 'orange' : 'default'}>{v}</Tag> },
                    {
                      title: '操作',
                      render: (_, r) => (
                        <Space>
                          {['DRAFT', 'RETURNED'].includes(r.status) && (
                            <Button size="small" icon={<SendOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/warehouse/transfer-applies/${r.id}/submit`); message.success(res.message); refresh(); }}>提交审批</Button>
                          )}
                          {r.status === 'APPROVED' && (
                            <Button size="small" type="primary" icon={<PlayCircleOutlined />} onClick={async () => { const res = await api.post<{ message: string }>(`/api/warehouse/transfer-applies/${r.id}/execute`); message.success(res.message); refresh(); }}>执行原子调拨</Button>
                          )}
                          <DocFlowButton docType="TRANSFER_APPLY" docId={r.id} docNo={r.apply_no} title="调拨申请单" />
                        </Space>
                      ),
                    },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'cost-adj',
            label: `库存调价 KCTJ (${costAdjs.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setAdjOpen(true)}>新建库存调价单</Button>
                <Table
                  rowKey="id" size="small" dataSource={costAdjs}
                  columns={[
                    { title: '调价单号', dataIndex: 'adj_no' },
                    { title: '日期', dataIndex: 'adj_date' },
                    { title: '总差额', dataIndex: 'total_diff', render: (v) => <Tag color={Number(v) >= 0 ? 'green' : 'red'}>{v}</Tag> },
                    { title: '原因', dataIndex: 'reason' },
                    { title: '经办人', dataIndex: 'operator_name' },
                    { title: '明细', render: (_, r) => (r.items || []).map((i: any) => `${i.batch_no}: ${i.old_cost}→${i.new_cost}`).join('；') },
                    { title: '操作', render: (_, r) => <DocFlowButton docType="COST_ADJ" docId={r.id} docNo={r.adj_no} title="库存调价单" /> },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'assembly',
            label: `组装与拆散 KCZZ/KCCS (${assemblies.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setAsmOpen(true)}>新建组装 / 拆散单</Button>
                <Table
                  rowKey="id" size="small" dataSource={assemblies}
                  columns={[
                    { title: '单号', dataIndex: 'doc_no' },
                    { title: '类型', dataIndex: 'doc_type', render: (v) => <Tag color={v === 'ASSEMBLE' ? 'blue' : 'purple'}>{v === 'ASSEMBLE' ? '组装 KCZZ' : '拆散 KCCS'}</Tag> },
                    { title: '成品', dataIndex: 'parent_product_name' },
                    { title: '成品批号', dataIndex: 'parent_batch_no' },
                    { title: '数量', dataIndex: 'parent_qty' },
                    { title: '单位成本', dataIndex: 'parent_unit_cost' },
                    { title: '时间', dataIndex: 'created_at', render: (v) => dayjs(v).format('YYYY-MM-DD HH:mm') },
                    { title: '操作', render: (_, r) => <DocFlowButton docType="ASSEMBLY" docId={r.id} docNo={r.doc_no} title="组装拆散单" /> },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'spot-check',
            label: `点仓单与漏盘统计 (${spotChecks.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setScOpen(true)}>新建点仓单 (TKPD/TSPD)</Button>
                <Table
                  rowKey="id" size="small" dataSource={spotChecks}
                  columns={[
                    { title: '点仓单号', dataIndex: 'sheet_no' },
                    { title: '类型', dataIndex: 'sheet_type', render: (v) => <Tag>{v === 'PRODUCT' ? '按商品 TSPD' : '全仓 TKPD'}</Tag> },
                    { title: '仓库', dataIndex: 'warehouse_name' },
                    { title: '盘点人', dataIndex: 'checker_name' },
                    { title: '日期', dataIndex: 'check_date' },
                    { title: '已盘批次数', render: (_, r) => (r.items || []).length },
                    {
                      title: '漏盘统计 (LpTj)',
                      render: (_, r) => (
                        <Space size={4}>
                          <Button size="small" icon={<SearchOutlined />} onClick={() => viewMissed(r.id)}>检出漏盘批次</Button>
                          <DocFlowButton docType="SPOT_CHECK" docId={r.id} docNo={r.sheet_no} title="点仓单" />
                        </Space>
                      ),
                    },
                  ]}
                />
                {missedData && (
                  <Card size="small" style={{ marginTop: 14 }} title={`漏盘统计结果 — ${missedData.ref_no}`}>
                    <Alert
                      type={missedData.missed_count > 0 ? 'warning' : 'success'} showIcon style={{ marginBottom: 10 }}
                      message={`仓库共 ${missedData.total_active_batches} 个在库有库存批次，本次漏盘 ${missedData.missed_count} 个批次`}
                    />
                    <Table
                      rowKey="batch_id" size="small" pagination={false} dataSource={missedData.items || []}
                      columns={[
                        { title: '器械编码', dataIndex: 'product_code' },
                        { title: '器械名称', dataIndex: 'product_name' },
                        { title: '库区', dataIndex: 'zone_name' },
                        { title: '货位', dataIndex: 'bin_code', render: (v) => v || '-' },
                        { title: '批号', dataIndex: 'batch_no' },
                        { title: '有效期', dataIndex: 'expiry_date' },
                        { title: '在库量', dataIndex: 'qty_on_hand' },
                      ]}
                    />
                  </Card>
                )}
              </>
            ),
          },
          {
            key: 'disable',
            label: `批号停用/启用 PHTY (${disables.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setDisOpen(true)}>新建批号停用/启用单</Button>
                <Table
                  rowKey="id" size="small" dataSource={disables}
                  columns={[
                    { title: '单号', dataIndex: 'order_no' },
                    { title: '批号', dataIndex: 'batch_no' },
                    { title: '动作', dataIndex: 'action_type', render: (v) => <Tag color={v === 'DISABLE' ? 'red' : 'green'}>{v === 'DISABLE' ? '停用锁定' : '恢复启用'}</Tag> },
                    { title: '原因', dataIndex: 'reason' },
                    { title: '经办人', dataIndex: 'operator_name' },
                    { title: '时间', dataIndex: 'created_at', render: (v) => dayjs(v).format('YYYY-MM-DD HH:mm') },
                    { title: '操作', render: (_, r) => <DocFlowButton docType="BATCH_DISABLE" docId={r.id} docNo={r.order_no} title="批号停用/启用单" /> },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'modify',
            label: `批号修改单 PHXG (${modifies.length})`,
            children: (
              <>
                <Button type="primary" icon={<PlusOutlined />} style={{ marginBottom: 12 }} onClick={() => setModOpen(true)}>修正批号/效期/货位</Button>
                <Table
                  rowKey="id" size="small" dataSource={modifies}
                  columns={[
                    { title: '单号', dataIndex: 'order_no' },
                    { title: '修改前', dataIndex: 'before_json', render: (v) => JSON.stringify(v) },
                    { title: '修改后', dataIndex: 'after_json', render: (v) => JSON.stringify(v) },
                    { title: '原因', dataIndex: 'reason' },
                    { title: '操作人', dataIndex: 'operator_name' },
                    { title: '时间', dataIndex: 'created_at', render: (v) => dayjs(v).format('YYYY-MM-DD HH:mm') },
                    { title: '操作', render: (_, r) => <DocFlowButton docType="BATCH_MODIFY" docId={r.id} docNo={r.order_no} title="批号修改单" /> },
                  ]}
                />
              </>
            ),
          },
        ]}
      />

      {/* 调拨申请 Modal */}
      <Modal title="新建调拨申请 (DBSQ)" open={trOpen} onCancel={() => setTrOpen(false)} onOk={async () => {
        const v = await trForm.validateFields();
        const [to_warehouse_id, to_zone_id] = String(v.target).split('|');
        const res = await api.post<{ message: string }>('/api/warehouse/transfer-applies', {
          to_warehouse_id, to_zone_id, to_bin_code: v.to_bin_code, reason: v.reason, items: v.items,
        });
        message.success(res.message); setTrOpen(false); trForm.resetFields(); refresh();
      }} width={640} destroyOnHidden>
        <Form form={trForm} layout="vertical" initialValues={{ items: [{ qty: 1 }] }}>
          <Row gutter={12}>
            <Col span={14}><Form.Item name="target" label="目标仓库/库区" rules={[{ required: true }]}><Select options={zoneOptions} /></Form.Item></Col>
            <Col span={10}><Form.Item name="to_bin_code" label="目标货位"><Select allowClear options={bins.map((b: any) => ({ value: b.bin_code, label: `${b.bin_code} (${b.bin_name})` }))} /></Form.Item></Col>
          </Row>
          <Form.Item name="reason" label="调拨原因" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'batch_id']} rules={[{ required: true }]}><Select placeholder="源批次" style={{ width: 340 }} options={batches.filter((b: any) => Number(b.qty_on_hand) > 0).map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | 余${b.qty_available}` }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'qty']} rules={[{ required: true }]}><InputNumber placeholder="数量" min={1} style={{ width: 100 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ qty: 1 })} icon={<PlusOutlined />}>添加调拨批次</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      {/* 调价 Modal */}
      <Modal title="库存调价单 (KCTJ)" open={adjOpen} onCancel={() => setAdjOpen(false)} onOk={async () => {
        const v = await adjForm.validateFields();
        const res = await api.post<{ message: string }>('/api/warehouse/cost-adjustments', v);
        message.success(res.message); setAdjOpen(false); adjForm.resetFields(); refresh();
      }} width={620} destroyOnHidden>
        <Form form={adjForm} layout="vertical" initialValues={{ items: [{ new_cost: 0 }] }}>
          <Form.Item name="reason" label="调价原因" rules={[{ required: true }]}><Input /></Form.Item>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'batch_id']} rules={[{ required: true }]}><Select placeholder="批次" style={{ width: 320 }} options={batches.map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | 现价${b.unit_cost}` }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'new_cost']} rules={[{ required: true }]}><InputNumber placeholder="新单价" min={0} style={{ width: 130 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ new_cost: 0 })} icon={<PlusOutlined />}>添加明细</Button>
              </>
            )}
          </Form.List>
        </Form>
      </Modal>

      {/* 组装/拆散 Modal */}
      <Modal title="库存组装 (KCZZ) / 拆散 (KCCS)" open={asmOpen} onCancel={() => setAsmOpen(false)} onOk={async () => {
        const v = await asmForm.validateFields();
        const res = await api.post<{ message: string }>('/api/warehouse/assemblies', v);
        message.success(res.message); setAsmOpen(false); asmForm.resetFields(); refresh();
      }} width={720} destroyOnHidden>
        <Form form={asmForm} layout="vertical" initialValues={{ doc_type: 'ASSEMBLE', parent_qty: 1, parent_expiry: '2028-12-31', children: [{ qty: 1 }] }}>
          <Row gutter={12}>
            <Col span={8}><Form.Item name="doc_type" label="作业类型"><Select options={[{ value: 'ASSEMBLE', label: '组装 KCZZ' }, { value: 'DISASSEMBLE', label: '拆散 KCCS' }]} /></Form.Item></Col>
            <Col span={16}><Form.Item name="parent_product_id" label="成品器械" rules={[{ required: true }]}><Select options={products.map((p: any) => ({ value: p.id, label: `${p.name} (${p.code})` }))} /></Form.Item></Col>
          </Row>
          {asmType === 'DISASSEMBLE' && (
            <Form.Item name="parent_batch_id" label="待拆散成品批次" rules={[{ required: true }]}><Select options={batches.filter((b: any) => Number(b.qty_on_hand) > 0).map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | 余${b.qty_available}` }))} /></Form.Item>
          )}
          <Row gutter={12}>
            <Col span={8}><Form.Item name="parent_batch_no" label="成品批号" rules={[{ required: true }]}><Input /></Form.Item></Col>
            <Col span={8}><Form.Item name="parent_expiry" label="成品效期" rules={[{ required: true }]}><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={8}><Form.Item name="parent_qty" label="成品数量" rules={[{ required: true }]}><InputNumber min={1} style={{ width: '100%' }} /></Form.Item></Col>
          </Row>
          <Divider orientation="left">{asmType === 'ASSEMBLE' ? '耗用子件批次' : '拆出子件明细'}</Divider>
          <Form.List name="children">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    {asmType === 'ASSEMBLE' && (
                      <Form.Item {...rest} name={[name, 'child_batch_id']} rules={[{ required: true }]}><Select placeholder="子件批次" style={{ width: 220 }} options={batches.filter((b: any) => Number(b.qty_on_hand) > 0).map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} (${b.qty_available})` }))} /></Form.Item>
                    )}
                    <Form.Item {...rest} name={[name, 'product_id']} rules={[{ required: true }]}><Select placeholder="子件器械" style={{ width: 170 }} options={products.map((p: any) => ({ value: p.id, label: p.name }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'qty']} rules={[{ required: true }]}><InputNumber placeholder="数量" min={1} style={{ width: 90 }} /></Form.Item>
                    {asmType === 'DISASSEMBLE' && (
                      <Form.Item {...rest} name={[name, 'unit_cost']}><InputNumber placeholder="成本" min={0} style={{ width: 90 }} /></Form.Item>
                    )}
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ qty: 1 })} icon={<PlusOutlined />}>添加子件</Button>
              </>
            )}
          </Form.List>
          <Form.Item name="remark" label="备注" style={{ marginTop: 8 }}><Input /></Form.Item>
        </Form>
      </Modal>

      {/* 点仓单 Modal */}
      <Modal title="新建点仓单 (TKPD / TSPD)" open={scOpen} onCancel={() => setScOpen(false)} onOk={async () => {
        const v = await scForm.validateFields();
        const res = await api.post<{ message: string }>('/api/warehouse/spot-checks', v);
        message.success(res.message); setScOpen(false); scForm.resetFields(); refresh();
      }} width={640} destroyOnHidden>
        <Form form={scForm} layout="vertical" initialValues={{ sheet_type: 'WAREHOUSE', items: [{ counted_qty: 0 }] }}>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="sheet_type" label="点仓类型"><Select options={[{ value: 'WAREHOUSE', label: '全仓点仓 TKPD' }, { value: 'PRODUCT', label: '按商品点仓 TSPD' }]} /></Form.Item></Col>
            <Col span={12}><Form.Item name="warehouse_id" label="仓库" rules={[{ required: true }]}><Select options={warehouses.map((w: any) => ({ value: w.id, label: w.name }))} /></Form.Item></Col>
          </Row>
          <Form.List name="items">
            {(fields, { add, remove }) => (
              <>
                {fields.map(({ key, name, ...rest }) => (
                  <Space key={key} align="baseline" style={{ display: 'flex', marginBottom: 8 }}>
                    <Form.Item {...rest} name={[name, 'batch_id']} rules={[{ required: true }]}><Select placeholder="已盘批次" style={{ width: 320 }} options={batches.filter((b: any) => Number(b.qty_on_hand) > 0).map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | 账${b.qty_on_hand}` }))} /></Form.Item>
                    <Form.Item {...rest} name={[name, 'counted_qty']} rules={[{ required: true }]}><InputNumber placeholder="实盘数" min={0} style={{ width: 120 }} /></Form.Item>
                    <MinusCircleOutlined onClick={() => remove(name)} />
                  </Space>
                ))}
                <Button type="dashed" onClick={() => add({ counted_qty: 0 })} icon={<PlusOutlined />}>添加实盘批次</Button>
              </>
            )}
          </Form.List>
          <Form.Item name="remark" label="备注" style={{ marginTop: 8 }}><Input /></Form.Item>
        </Form>
      </Modal>

      {/* 批号停用 Modal */}
      <Modal title="近效期批号停用/启用 (PHTY)" open={disOpen} onCancel={() => setDisOpen(false)} onOk={async () => {
        const v = await disForm.validateFields();
        const res = await api.post<{ message: string }>('/api/warehouse/batch-disables', v);
        message.success(res.message); setDisOpen(false); disForm.resetFields(); refresh();
      }} destroyOnHidden>
        <Form form={disForm} layout="vertical" initialValues={{ action_type: 'DISABLE' }}>
          <Form.Item name="batch_id" label="目标批次" rules={[{ required: true }]}><Select options={batches.map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | ${b.status}` }))} /></Form.Item>
          <Form.Item name="action_type" label="动作"><Select options={[{ value: 'DISABLE', label: '停用锁定 (LOCKED)' }, { value: 'ENABLE', label: '恢复启用 (NORMAL)' }]} /></Form.Item>
          <Form.Item name="reason" label="原因" rules={[{ required: true }]}><Input /></Form.Item>
        </Form>
      </Modal>

      {/* 批号修改 Modal */}
      <Modal title="器械批号修改单 (PHXG)" open={modOpen} onCancel={() => setModOpen(false)} onOk={async () => {
        const v = await modForm.validateFields();
        const res = await api.post<{ message: string }>('/api/warehouse/batch-modifies', v);
        message.success(res.message); setModOpen(false); modForm.resetFields(); refresh();
      }} destroyOnHidden>
        <Form form={modForm} layout="vertical">
          <Form.Item name="batch_id" label="目标批次" rules={[{ required: true }]}><Select options={batches.map((b: any) => ({ value: b.id, label: `${b.product_name} | ${b.batch_no} | 效期${b.expiry_date}` }))} /></Form.Item>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="batch_no" label="新批号（留空不改）"><Input /></Form.Item></Col>
            <Col span={12}><Form.Item name="bin_code" label="新货位（留空不改）"><Input /></Form.Item></Col>
          </Row>
          <Row gutter={12}>
            <Col span={12}><Form.Item name="production_date" label="新生产日期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
            <Col span={12}><Form.Item name="expiry_date" label="新有效期"><Input placeholder="YYYY-MM-DD" /></Form.Item></Col>
          </Row>
          <Form.Item name="sterilization_batch" label="新灭菌批号"><Input /></Form.Item>
          <Form.Item name="reason" label="修正原因" rules={[{ required: true }]}><Input /></Form.Item>
        </Form>
      </Modal>
    </Card>
  );
}
