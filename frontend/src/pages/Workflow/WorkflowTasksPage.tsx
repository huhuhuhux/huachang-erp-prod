import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import {
  Button,
  Card,
  Descriptions,
  Drawer,
  Input,
  Popconfirm,
  Space,
  Table,
  Tabs,
  Tag,
  Timeline,
  Typography,
} from 'antd';
import {
  AuditOutlined,
  CheckOutlined,
  CloseOutlined,
  EyeOutlined,
  ReloadOutlined,
  RollbackOutlined,
} from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import dayjs from 'dayjs';
import { api } from '../../api/client';
import { DocFlowButton } from '../../components/DocFlowDrawer';
import { useAuthStore } from '../../stores/authStore';

interface MyTaskItem {
  task_id: string | null;
  instance_id: string;
  doc_type: string;
  doc_id: string;
  doc_no: string;
  title: string;
  applicant_name: string;
  instance_status: string;
  auto_passed: boolean;
  current_step: number;
  total_steps: number;
  node_name: string | null;
  task_status: string | null;
  comment: string | null;
  created_at: string;
  acted_at: string | null;
}

interface InstanceDetail {
  id: string;
  doc_type: string;
  doc_no: string;
  title: string;
  applicant_name: string;
  status: string;
  current_step: number;
  total_steps: number;
  auto_passed: boolean;
  submitted_at: string | null;
  finished_at: string | null;
  tasks: Array<{
    id: string;
    step_order: number;
    node_name: string;
    assignee_name: string | null;
    status: string;
    comment: string | null;
    acted_at: string | null;
  }>;
}

const STATUS_MAP: Record<string, { label: string; color: string }> = {
  DRAFT: { label: '草稿', color: 'default' },
  IN_APPROVAL: { label: '审批中', color: 'processing' },
  APPROVED: { label: '已批准', color: 'green' },
  REJECTED: { label: '已拒绝', color: 'red' },
  RETURNED: { label: '已驳回', color: 'orange' },
  VOID: { label: '已作废', color: 'default' },
  PENDING: { label: '待处理', color: 'gold' },
  SKIPPED: { label: '他人已办', color: 'default' },
  CANCELLED: { label: '已取消', color: 'default' },
};

export function WorkflowTasksPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();
  const [tab, setTab] = useState<'pending' | 'done' | 'initiated'>('pending');
  const [activeId, setActiveId] = useState<string | null>(null);
  const [comment, setComment] = useState('');
  const [acting, setActing] = useState(false);

  const { data: rows = [], isLoading } = useQuery({
    queryKey: ['wf-tasks', accountSet, tab],
    queryFn: () => api.get<MyTaskItem[]>(`/api/workflow/tasks/mine?tab=${tab}`),
  });

  const { data: detail } = useQuery({
    queryKey: ['wf-instance', accountSet, activeId],
    queryFn: () => api.get<InstanceDetail>(`/api/workflow/instances/${activeId}`),
    enabled: !!activeId,
  });

  const doAction = async (instanceId: string, action: 'approve' | 'return' | 'reject' | 'withdraw') => {
    setActing(true);
    try {
      const res = await api.post<{ message: string }>(`/api/workflow/instances/${instanceId}/action`, {
        action,
        comment: comment.trim() || undefined,
      });
      message.success(res.message);
      setComment('');
      setActiveId(null);
      qc.invalidateQueries({ queryKey: ['wf-tasks'] });
      qc.invalidateQueries({ queryKey: ['alerts-summary'] });
      qc.invalidateQueries({ queryKey: ['fb-apps'] });
      qc.invalidateQueries({ queryKey: ['dashboard-summary'] });
    } finally {
      setActing(false);
    }
  };

  return (
    <Card
      title={
        <Space>
          <AuditOutlined style={{ color: '#0f6e8c' }} />
          <span>统一审批与待办中心</span>
        </Space>
      }
      extra={
        <Button icon={<ReloadOutlined />} onClick={() => qc.invalidateQueries({ queryKey: ['wf-tasks'] })}>
          刷新
        </Button>
      }
      style={{ borderRadius: 12 }}
    >
      <Tabs
        activeKey={tab}
        onChange={(k) => setTab(k as any)}
        items={[
          { key: 'pending', label: '待我审批' },
          { key: 'done', label: '我已审批' },
          { key: 'initiated', label: '我发起的' },
        ]}
      />

      <Table<MyTaskItem>
        rowKey={(r) => r.task_id || r.instance_id}
        loading={isLoading}
        dataSource={rows}
        pagination={{ pageSize: 20 }}
        columns={[
          { title: '单据编号', dataIndex: 'doc_no', width: 170, render: (v) => <Tag>{v}</Tag> },
          { title: '审批标题', dataIndex: 'title', render: (v) => <strong>{v}</strong> },
          { title: '申请人', dataIndex: 'applicant_name', width: 100 },
          {
            title: '当前节点 / 进度',
            width: 170,
            render: (_, r) =>
              r.auto_passed ? (
                <Tag color="cyan">免审直通</Tag>
              ) : (
                <span>
                  {r.node_name || '-'} ({r.current_step}/{r.total_steps})
                </span>
              ),
          },
          {
            title: '单据状态',
            dataIndex: 'instance_status',
            width: 100,
            render: (v) => <Tag color={STATUS_MAP[v]?.color}>{STATUS_MAP[v]?.label || v}</Tag>,
          },
          {
            title: '时间',
            width: 165,
            render: (_, r) => dayjs(r.acted_at || r.created_at).format('YYYY-MM-DD HH:mm'),
          },
          {
            title: '操作',
            width: 155,
            fixed: 'right',
            render: (_, r) => (
              <Space size={4}>
                <Button
                  type="link"
                  size="small"
                  icon={<EyeOutlined />}
                  onClick={() => {
                    setComment('');
                    setActiveId(r.instance_id);
                  }}
                >
                  {tab === 'pending' ? '审批' : '详情'}
                </Button>
                <DocFlowButton docType={r.doc_type} docId={r.doc_id} docNo={r.doc_no} title={r.title} />
              </Space>
            ),
          },
        ]}
      />

      <Drawer
        title={detail ? `审批详情：${detail.doc_no}` : '审批详情'}
        open={!!activeId}
        onClose={() => setActiveId(null)}
        width={520}
      >
        {detail && (
          <Space direction="vertical" size={16} style={{ width: '100%' }}>
            <Descriptions bordered column={1} size="small">
              <Descriptions.Item label="标题">{detail.title}</Descriptions.Item>
              <Descriptions.Item label="单据类型">{detail.doc_type}</Descriptions.Item>
              <Descriptions.Item label="申请人">{detail.applicant_name}</Descriptions.Item>
              <Descriptions.Item label="当前状态">
                <Space>
                  <Tag color={STATUS_MAP[detail.status]?.color}>
                    {STATUS_MAP[detail.status]?.label || detail.status}
                  </Tag>
                  {detail.auto_passed && <Tag color="cyan">空流程自动免审直通</Tag>}
                </Space>
              </Descriptions.Item>
              <Descriptions.Item label="提交时间">
                {detail.submitted_at ? dayjs(detail.submitted_at).format('YYYY-MM-DD HH:mm:ss') : '-'}
              </Descriptions.Item>
            </Descriptions>

            <Card size="small" title="审批流转时间轴">
              {detail.auto_passed ? (
                <Typography.Text type="secondary">
                  该单据提交时未配置审批节点，且系统已开启「空审批流免审直通」，已自动批准生效。
                </Typography.Text>
              ) : (
                <Timeline
                  items={detail.tasks.map((t) => ({
                    color:
                      t.status === 'APPROVED'
                        ? 'green'
                        : t.status === 'REJECTED'
                          ? 'red'
                          : t.status === 'PENDING'
                            ? 'blue'
                            : 'gray',
                    children: (
                      <div>
                        <Space size={6}>
                          <strong>
                            第 {t.step_order} 步 · {t.node_name}
                          </strong>
                          <Tag color={STATUS_MAP[t.status]?.color}>
                            {STATUS_MAP[t.status]?.label || t.status}
                          </Tag>
                        </Space>
                        <div style={{ fontSize: 12, color: '#64748b' }}>
                          处理人：{t.assignee_name || '-'}
                          {t.acted_at ? ` · ${dayjs(t.acted_at).format('YYYY-MM-DD HH:mm')}` : ''}
                        </div>
                        {t.comment && (
                          <div style={{ fontSize: 12.5, color: '#334155', marginTop: 2 }}>
                            意见：{t.comment}
                          </div>
                        )}
                      </div>
                    ),
                  }))}
                />
              )}
            </Card>

            {detail.status === 'IN_APPROVAL' && (tab === 'pending' || tab === 'initiated') && (
              <Card size="small" title={tab === 'pending' ? '执行审批操作' : '发起人操作'}>
                <Input.TextArea
                  rows={3}
                  placeholder="请输入审批意见或驳回原因（可选）"
                  value={comment}
                  onChange={(e) => setComment(e.target.value)}
                  style={{ marginBottom: 12 }}
                />
                <Space wrap>
                  {tab === 'pending' && (
                    <>
                      <Button
                        type="primary"
                        icon={<CheckOutlined />}
                        loading={acting}
                        onClick={() => doAction(detail.id, 'approve')}
                      >
                        同意通过
                      </Button>
                      <Button
                        icon={<RollbackOutlined />}
                        loading={acting}
                        onClick={() => doAction(detail.id, 'return')}
                      >
                        驳回修改
                      </Button>
                      <Popconfirm title="确定拒绝该申请单？" onConfirm={() => doAction(detail.id, 'reject')}>
                        <Button danger icon={<CloseOutlined />} loading={acting}>
                          拒绝
                        </Button>
                      </Popconfirm>
                    </>
                  )}
                  {tab === 'initiated' && (
                    <Popconfirm title="确定撤回此审批单恢复为草稿？" onConfirm={() => doAction(detail.id, 'withdraw')}>
                      <Button icon={<RollbackOutlined />} loading={acting}>
                        撤回申请
                      </Button>
                    </Popconfirm>
                  )}
                </Space>
              </Card>
            )}
          </Space>
        )}
      </Drawer>
    </Card>
  );
}
