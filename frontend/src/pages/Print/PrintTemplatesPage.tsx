import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import {
  Button,
  Card,
  Col,
  Drawer,
  Empty,
  Form,
  Input,
  Row,
  Select,
  Space,
  Table,
  Tag,
  Typography,
} from 'antd';
import { EditOutlined, PrinterOutlined, SaveOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../../api/client';
import { PrintPreviewModal, type PrintDocData } from '../../components/PrintPreviewModal';
import { useAuthStore } from '../../stores/authStore';

export function PrintTemplatesPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [catFilter, setCatFilter] = useState<string>('');
  const [kw, setKw] = useState('');
  const [activeTpl, setActiveTpl] = useState<any | null>(null);
  const [editForm] = Form.useForm();
  const [selectedDocIds, setSelectedDocIds] = useState<string[]>([]);
  const [previewDocs, setPreviewDocs] = useState<PrintDocData[] | null>(null);

  const { data: templates = [], isLoading } = useQuery({
    queryKey: ['print-templates', accountSet],
    queryFn: () => api.get<any[]>('/api/print/templates'),
  });

  const { data: tplDocs = [], isFetching: loadingDocs } = useQuery({
    queryKey: ['print-tpl-docs', accountSet, activeTpl?.code],
    queryFn: () => api.get<any[]>(`/api/print/templates/${activeTpl.code}/docs`),
    enabled: Boolean(activeTpl?.code),
  });

  const categories = Array.from(new Set(templates.map((t: any) => t.category)));
  const filtered = templates.filter((t: any) => {
    if (catFilter && t.category !== catFilter) return false;
    if (kw.trim() && !`${t.code} ${t.title} ${t.category}`.toLowerCase().includes(kw.trim().toLowerCase())) return false;
    return true;
  });

  const openDrawer = (tpl: any) => {
    setActiveTpl(tpl);
    setSelectedDocIds([]);
    editForm.setFieldsValue({
      title: tpl.title,
      version: tpl.version,
      company_title: tpl.company_title,
      footer_note: tpl.footer_note,
    });
  };

  const saveTemplate = async () => {
    if (!activeTpl) return;
    try {
      const v = await editForm.validateFields();
      const res = await api.put<{ message: string }>(`/api/print/templates/${activeTpl.code}`, v);
      message.success(res.message);
      qc.invalidateQueries({ queryKey: ['print-templates'] });
      setActiveTpl({ ...activeTpl, ...v });
    } catch {
      // api client already displays error toast
    }
  };

  const renderSingle = async (docId?: string) => {
    if (!activeTpl) return;
    try {
      const qs = docId ? `?doc_id=${encodeURIComponent(docId)}` : '';
      const doc = await api.get<PrintDocData>(`/api/print/render/${encodeURIComponent(activeTpl.code)}${qs}`);
      setPreviewDocs([doc]);
    } catch {
      // api client already displays error toast
    }
  };

  const renderBatch = async () => {
    if (!activeTpl) return;
    try {
      const docs = await api.post<PrintDocData[]>('/api/print/batch-render', {
        template_code: activeTpl.code,
        doc_ids: selectedDocIds,
      });
      setPreviewDocs(docs);
    } catch {
      // api client already displays error toast
    }
  };

  return (
    <Space direction="vertical" size={16} style={{ width: '100%' }}>
      <Card
        title={<Space><PrinterOutlined style={{ color: '#0f6e8c' }} /><span>真实数据动态打印模板中心（全量 {templates.length} 份 QR-001~046 标准模板 + BatchPrint 批量打印）</span></Space>}
        loading={isLoading}
        style={{ borderRadius: 12 }}
      >
        <Space wrap style={{ marginBottom: 16 }}>
          <Select
            allowClear
            style={{ width: 150 }}
            placeholder="按业务分类筛选"
            value={catFilter || undefined}
            onChange={(v) => setCatFilter(v || '')}
            options={categories.map((c) => ({ value: c, label: c }))}
          />
          <Input.Search allowClear placeholder="搜索表号或名称（如 QR-006 / 验收）" style={{ width: 260 }} onChange={(e) => setKw(e.target.value)} />
          <Tag color="green">100% 真实数据库渲染</Tag>
          <Tag color="purple">支持在线改抬头/版本 · 零重启</Tag>
          <Tag color="blue">支持多单勾选连续打印</Tag>
        </Space>

        {filtered.length === 0 ? (
          <Empty description="未匹配到模板" />
        ) : (
          <Row gutter={[14, 14]}>
            {filtered.map((tpl: any) => (
              <Col xs={24} sm={12} md={8} lg={6} key={tpl.code}>
                <Card
                  size="small"
                  hoverable
                  style={{ borderRadius: 10 }}
                  actions={[
                    <Button key="open" type="link" size="small" icon={<EditOutlined />} onClick={() => openDrawer(tpl)}>
                      选单打印 / 改模板
                    </Button>,
                  ]}
                >
                  <Space style={{ marginBottom: 6 }}>
                    <Tag color="cyan">{tpl.code}</Tag>
                    <Tag>{tpl.category}</Tag>
                    <Tag color="default">{tpl.version}</Tag>
                  </Space>
                  <div style={{ fontWeight: 600, fontSize: 14 }}>{tpl.title}</div>
                  <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                    数据源：{tpl.source_type}
                  </Typography.Text>
                </Card>
              </Col>
            ))}
          </Row>
        )}
      </Card>

      <Drawer
        title={activeTpl ? `${activeTpl.code} · ${activeTpl.title}` : ''}
        width={760}
        open={!!activeTpl}
        onClose={() => setActiveTpl(null)}
      >
        {activeTpl && (
          <Space direction="vertical" size={16} style={{ width: '100%' }}>
            <Card size="small" title="在线模板配置（持久化保存至数据库，零重启立即生效）">
              <Form form={editForm} layout="vertical">
                <Row gutter={12}>
                  <Col span={14}><Form.Item name="company_title" label="公司抬头" rules={[{ required: true }]}><Input /></Form.Item></Col>
                  <Col span={10}><Form.Item name="version" label="受控版本号" rules={[{ required: true }]}><Input /></Form.Item></Col>
                </Row>
                <Form.Item name="title" label="表单标题" rules={[{ required: true }]}><Input /></Form.Item>
                <Form.Item name="footer_note" label="页脚合规说明"><Input.TextArea rows={2} /></Form.Item>
                <Space>
                  <Button type="primary" icon={<SaveOutlined />} onClick={saveTemplate}>保存模板配置</Button>
                  <Button icon={<PrinterOutlined />} onClick={() => renderSingle()}>直接打印当前实时台账 / 空样</Button>
                </Space>
              </Form>
            </Card>

            <Card
              size="small"
              title={`选择真实数据库单据打印（共 ${tplDocs.length} 条）`}
              extra={
                tplDocs.length > 0 && (
                  <Button type="primary" disabled={selectedDocIds.length === 0} icon={<PrinterOutlined />} onClick={renderBatch}>
                    批量连续打印已选（{selectedDocIds.length}）
                  </Button>
                )
              }
            >
              {tplDocs.length === 0 ? (
                <Empty description="该模板为汇总台账类（或当前账套暂无对应业务单据），可点击上方「直接打印当前实时台账」查看真实数据。" />
              ) : (
                <Table
                  rowKey="id"
                  size="small"
                  loading={loadingDocs}
                  dataSource={tplDocs}
                  rowSelection={{
                    selectedRowKeys: selectedDocIds,
                    onChange: (keys) => setSelectedDocIds(keys.map(String)),
                  }}
                  columns={[
                    { title: '单据编号', dataIndex: 'doc_no', render: (v) => <Tag color="blue">{v}</Tag> },
                    { title: '业务摘要', dataIndex: 'summary' },
                    { title: '日期', dataIndex: 'date', width: 110 },
                    {
                      title: '单张预览',
                      width: 100,
                      render: (_, r) => (
                        <Button size="small" type="link" icon={<PrinterOutlined />} onClick={() => renderSingle(r.id)}>
                          打印
                        </Button>
                      ),
                    },
                  ]}
                />
              )}
            </Card>
          </Space>
        )}
      </Drawer>

      <PrintPreviewModal open={!!previewDocs} onClose={() => setPreviewDocs(null)} docs={previewDocs} />
    </Space>
  );
}
