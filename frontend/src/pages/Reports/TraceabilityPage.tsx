import { useState } from 'react';
import { Card, Empty, Input, Space, Table, Tag, Timeline, Typography } from 'antd';
import { BranchesOutlined } from '@ant-design/icons';
import { api } from '../../api/client';
import { useAuthStore } from '../../stores/authStore';

export function TraceabilityPage() {
  const { accountSet } = useAuthStore();
  const [data, setData] = useState<any | null>(null);
  const [loading, setLoading] = useState(false);

  const search = async (q: string) => {
    if (!q.trim()) return;
    setLoading(true);
    try {
      const res = await api.get<any>(`/api/traceability/query?q=${encodeURIComponent(q.trim())}`);
      setData(res);
    } finally {
      setLoading(false);
    }
  };

  return (
    <Card title={<Space><BranchesOutlined style={{ color: '#0f6e8c' }} /><span>UDI / 批号全链路正反向追溯中心</span></Space>} style={{ borderRadius: 12 }}>
      <Space direction="vertical" size={16} style={{ width: '100%' }}>
        <Input.Search
          size="large"
          enterButton="开始追溯"
          loading={loading}
          placeholder="输入批号、UDI 码或器械编码..."
          onSearch={search}
        />
        {accountSet === 'demo' && (
          <Space wrap>
            <Typography.Text type="secondary">演示账套快捷批号：</Typography.Text>
            {['DEMO-ZC-01', 'DEMO-JXQ-01', 'DEMO-GQ-01'].map((tag) => (
              <Tag key={tag} color="cyan" style={{ cursor: 'pointer' }} onClick={() => search(tag)}>
                {tag}
              </Tag>
            ))}
          </Space>
        )}

        {!data ? (
          <Empty description="请输入批号或 UDI 码查询完整来源与去向时间轴" />
        ) : (
          <>
            <Card size="small" title={`匹配在库批次（${data.matched_batches?.length || 0}）`}>
              <Table
                rowKey="batch_id"
                size="small"
                pagination={false}
                dataSource={data.matched_batches || []}
                columns={[
                  { title: '批号', dataIndex: 'batch_no', render: (v) => <Tag color="blue">{v}</Tag> },
                  { title: '器械', dataIndex: 'product_name' },
                  { title: 'UDI 码', dataIndex: 'udi_code', ellipsis: true },
                  { title: '效期', dataIndex: 'expiry_date' },
                  { title: '现存', dataIndex: 'qty_on_hand' },
                  { title: '状态', dataIndex: 'status' },
                ]}
              />
            </Card>
            <Card size="small" title={`全链路事件时间轴（${data.timeline?.length || 0} 个节点）`}>
              <Timeline
                items={(data.timeline || []).map((n: any) => ({
                  color: n.stage === 'RECALL' || n.stage === 'DISPOSAL' || n.stage === 'HOLD' ? 'red' : n.stage === 'SALES_OUTBOUND' ? 'green' : 'blue',
                  children: (
                    <div>
                      <Space size={8}>
                        <strong>{n.stage_label}</strong>
                        <Tag>{n.doc_no}</Tag>
                        <Typography.Text type="secondary" style={{ fontSize: 12 }}>{n.date}</Typography.Text>
                      </Space>
                      <div style={{ fontSize: 13, color: '#475569', marginTop: 2 }}>{n.summary}</div>
                    </div>
                  ),
                }))}
              />
            </Card>
          </>
        )}
      </Space>
    </Card>
  );
}
