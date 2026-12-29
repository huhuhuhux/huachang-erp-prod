import { useState } from 'react';
import { Button, Card, Col, Input, Row, Select, Space, Statistic, Table, Tag } from 'antd';
import { DatabaseOutlined, DownloadOutlined, SearchOutlined } from '@ant-design/icons';
import { useQuery } from '@tanstack/react-query';
import { useNavigate } from 'react-router-dom';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function JinboMappingPage() {
  const navigate = useNavigate();
  const { accountSet, token } = useAuthStore();
  const [keyword, setKeyword] = useState('');
  const [domain, setDomain] = useState<string>('');
  const [status, setStatus] = useState<string>('');

  const qs = new URLSearchParams();
  if (keyword) qs.set('keyword', keyword);
  if (domain) qs.set('domain_group', domain);
  if (status) qs.set('status', status);

  const { data } = useQuery({
    queryKey: ['jinbo-map', accountSet, keyword, domain, status],
    queryFn: () => api.get<any>(`/api/system-ops/jinbo-mappings?${qs.toString()}`),
  });

  const sum = data?.summary || { total: 0, mapped: 0, modernized: 0, legacy_excluded: 0 };
  const rows: any[] = data?.rows || [];

  const exportCsv = async () => {
    const res = await fetch(`/api/system-ops/jinbo-mappings?format=csv&${qs.toString()}`, {
      headers: { Authorization: `Bearer ${token}`, 'X-Account-Set': accountSet },
    });
    const blob = await res.blob();
    const u = URL.createObjectURL(blob);
    const a = document.createElement('a'); a.href = u; a.download = 'jinbo_692_table_mappings.csv'; a.click(); URL.revokeObjectURL(u);
  };

  return (
    <Card
      title={<Space><DatabaseOutlined style={{ color: '#0f6e8c' }} /><span>金博 6.6 全量 692 表 → 华畅自研 ERP 100% 精确映射对照学习中心</span></Space>}
      extra={<Button icon={<DownloadOutlined />} onClick={exportCsv}>导出对照表 CSV</Button>}
      style={{ borderRadius: 12 }}
    >
      <Row gutter={12} style={{ marginBottom: 16 }}>
        <Col xs={12} md={6}><Card size="small"><Statistic title="金博 6.6 原始表总数" value={sum.total} suffix="张" /></Card></Col>
        <Col xs={12} md={6}><Card size="small"><Statistic title="精确 1:1 业务映射 (MAPPED)" value={sum.mapped} valueStyle={{ color: '#3f8600' }} /></Card></Col>
        <Col xs={12} md={6}><Card size="small"><Statistic title="现代化架构重构 (MODERNIZED)" value={sum.modernized} valueStyle={{ color: '#0f6e8c' }} /></Card></Col>
        <Col xs={12} md={6}><Card size="small"><Statistic title="历史备份/临时表排除" value={sum.legacy_excluded} valueStyle={{ color: '#64748b' }} /></Card></Col>
      </Row>

      <Space style={{ marginBottom: 12 }} wrap>
        <Input prefix={<SearchOutlined />} placeholder="搜索金博表名或 PG 表名..." style={{ width: 260 }} value={keyword} onChange={(e) => setKeyword(e.target.value)} allowClear />
        <Select allowClear placeholder="按业务领域筛选" style={{ width: 180 }} value={domain || undefined} onChange={(v) => setDomain(v || '')} options={[
          'GSP质量档案', 'GSP质量体系', '采购与入库', '销售与出库', '仓储与UDI追溯', '多门店连锁配送',
          '委托/受托代销', '人力资源考勤', 'CRM客户关系', '促销/储值卡/POS配置', 'POS零售会员',
          '承运与冷链物流', '财务总账会计', '财务总账/工资', '营业外与资金总账', '生产与外协',
          '质量事件与合规', '省药监上报接口', '站内消息公告', '打印模板引擎', '基础主数据与证照',
          '商业扩展与标签', '系统治理与单据', '系统权限与治理', '综合报表与现代重构', '旧备份/临时表',
        ].map((g) => ({ value: g, label: g }))} />
        <Select allowClear placeholder="映射状态" style={{ width: 150 }} value={status || undefined} onChange={(v) => setStatus(v || '')} options={[
          { value: 'MAPPED', label: 'MAPPED 精确映射' },
          { value: 'MODERNIZED', label: 'MODERNIZED 重构' },
          { value: 'LEGACY_EXCLUDED', label: 'LEGACY_EXCLUDED' },
        ]} />
      </Space>

      <Table
        rowKey="jinbo_table"
        size="small"
        dataSource={rows}
        pagination={{ pageSize: 20, showSizeChanger: true, showTotal: (t) => `共 ${t} 张表` }}
        columns={[
          { title: '金博表名', dataIndex: 'jinbo_table', width: 200, render: (v) => <b>{v}</b> },
          { title: '原列数/行数', width: 100, render: (_: any, r: any) => `${r.jinbo_cols} / ${r.jinbo_rows}` },
          { title: '业务领域', dataIndex: 'domain_group', width: 140, render: (v) => <Tag color="blue">{v}</Tag> },
          { title: '本系统 PostgreSQL 表', dataIndex: 'pg_tables', ellipsis: true },
          { title: 'API 前缀', dataIndex: 'api_prefix', width: 170, render: (v) => <code>{v}</code> },
          {
            title: '直达功能页', dataIndex: 'frontend_route', width: 160,
            render: (v) => v ? <Button size="small" type="link" onClick={() => navigate(v)}>{v}</Button> : '-',
          },
          {
            title: '状态', dataIndex: 'status', width: 130,
            render: (v) => <Tag color={v === 'MAPPED' ? 'green' : v === 'MODERNIZED' ? 'cyan' : 'default'}>{v}</Tag>,
          },
          { title: '对照说明', dataIndex: 'notes', ellipsis: true },
        ]}
      />
    </Card>
  );
}
