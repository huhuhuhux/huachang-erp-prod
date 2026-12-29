import { useState } from 'react';
import {
  Alert,
  Button,
  Descriptions,
  Divider,
  Drawer,
  Empty,
  Space,
  Spin,
  Steps,
  Tag,
  Timeline,
  Tooltip,
  Typography,
} from 'antd';
import { NodeIndexOutlined } from '@ant-design/icons';
import { useQuery } from '@tanstack/react-query';
import dayjs from 'dayjs';
import { api } from '../api/client';
import { useAuthStore } from '../stores/authStore';

export interface DocFlowTarget {
  docType: string;
  docId?: string;
  docNo?: string;
  title?: string;
}

const WF_STATUS_MAP: Record<string, { text: string; color: string }> = {
  DRAFT: { text: '草稿', color: 'default' },
  IN_APPROVAL: { text: '审批中', color: 'processing' },
  APPROVED: { text: '已批准', color: 'green' },
  REJECTED: { text: '已驳回', color: 'red' },
  RETURNED: { text: '已退回', color: 'orange' },
  VOID: { text: '已作废', color: 'default' },
  PENDING: { text: '待审批', color: 'processing' },
  SKIPPED: { text: '跳过', color: 'default' },
  CANCELLED: { text: '已取消', color: 'default' },
};

function toStepStatus(s: string): 'finish' | 'process' | 'error' | 'wait' {
  if (s === 'DONE' || s === 'APPROVED') return 'finish';
  if (s === 'IN_PROGRESS' || s === 'PENDING' || s === 'IN_APPROVAL') return 'process';
  if (s === 'REJECTED' || s === 'FAIL' || s === 'RETURNED') return 'error';
  return 'wait';
}

export function DocFlowDrawer({
  target,
  onClose,
}: {
  target: DocFlowTarget | null;
  onClose: () => void;
}) {
  const { accountSet } = useAuthStore();
  const qs = new URLSearchParams();
  if (target?.docType) qs.set('doc_type', target.docType);
  if (target?.docId) qs.set('doc_id', target.docId);
  if (target?.docNo) qs.set('doc_no', target.docNo);

  const { data, isLoading } = useQuery({
    queryKey: ['doc-flow', accountSet, target?.docType, target?.docId, target?.docNo],
    queryFn: () => api.get<any>(`/api/workflow/doc-flow?${qs.toString()}`),
    enabled: Boolean(target),
  });

  const approval = data?.approval;
  const inst = approval?.instance;
  const tasks: any[] = approval?.tasks || [];
  const cfgNodes: any[] = approval?.configured_nodes || [];
  const chain: any[] = data?.chain || [];
  const logs: any[] = data?.audit_logs || [];

  return (
    <Drawer
      title={
        <Space>
          <NodeIndexOutlined style={{ color: '#0f6e8c' }} />
          <span>
            单据全流程 — {target?.title || data?.doc_name || target?.docType}
            {target?.docNo ? ` (${target.docNo})` : ''}
          </span>
        </Space>
      }
      width={680}
      open={Boolean(target)}
      onClose={onClose}
      destroyOnHidden
    >
      {isLoading ? (
        <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 10, padding: 60, color: '#64748b', fontSize: 13 }}>
          <Spin />
          <span>正在读取审批与业务流转链路...</span>
        </div>
      ) : !data ? (
        <Empty description="暂无流程数据" />
      ) : (
        <Space direction="vertical" size={16} style={{ width: '100%' }}>
          {/* 1. 业务上下游流转链路 */}
          {chain.length > 0 && (
            <>
              <Divider orientation="left" style={{ margin: '4px 0' }}>
                业务上下游流转链路
              </Divider>
              <Steps
                direction="vertical"
                size="small"
                items={chain.map((node: any) => ({
                  title: (
                    <Space>
                      <span>{node.stage_name}</span>
                      {node.is_current && <Tag color="blue">当前单据</Tag>}
                      {node.doc_no && <Tag>{node.doc_no}</Tag>}
                    </Space>
                  ),
                  status: toStepStatus(node.status),
                  description: (
                    <div style={{ fontSize: 12, color: '#475569' }}>
                      <div>状态：<b>{node.status_label}</b></div>
                      {(node.biz_date || node.operator_name) && (
                        <div>
                          {node.biz_date ? `日期：${node.biz_date}` : ''}
                          {node.biz_date && node.operator_name ? ' · ' : ''}
                          {node.operator_name ? `经办人：${node.operator_name}` : ''}
                        </div>
                      )}
                      {node.note && <div style={{ color: '#64748b' }}>{node.note}</div>}
                    </div>
                  ),
                }))}
              />
            </>
          )}

          {/* 2. 审批流程节点与执行记录 */}
          <Divider orientation="left" style={{ margin: '4px 0' }}>
            审批流节点与意见
          </Divider>
          {inst ? (
            <>
              <Descriptions size="small" column={2} bordered>
                <Descriptions.Item label="审批单号">{inst.doc_no}</Descriptions.Item>
                <Descriptions.Item label="审批状态">
                  <Tag color={WF_STATUS_MAP[inst.status]?.color || 'default'}>
                    {WF_STATUS_MAP[inst.status]?.text || inst.status}
                  </Tag>
                </Descriptions.Item>
                <Descriptions.Item label="发起人">{inst.applicant_name}</Descriptions.Item>
                <Descriptions.Item label="当前步骤">第 {inst.current_step} 步</Descriptions.Item>
                <Descriptions.Item label="发起时间">
                  {dayjs(inst.created_at).format('YYYY-MM-DD HH:mm')}
                </Descriptions.Item>
                <Descriptions.Item label="完成时间">
                  {inst.finished_at ? dayjs(inst.finished_at).format('YYYY-MM-DD HH:mm') : '进行中'}
                </Descriptions.Item>
              </Descriptions>
              <Steps
                size="small"
                direction="vertical"
                items={tasks.map((t: any) => ({
                  title: (
                    <Space>
                      <span>第 {t.step_order} 步：{t.node_name}</span>
                      <Tag color={WF_STATUS_MAP[t.status]?.color || 'default'}>
                        {WF_STATUS_MAP[t.status]?.text || t.status}
                      </Tag>
                    </Space>
                  ),
                  status: toStepStatus(t.status),
                  description: (
                    <div style={{ fontSize: 12, color: '#475569' }}>
                      <div>审批人：{t.assignee_name || '-'}</div>
                      {t.comment && <div>意见：{t.comment}</div>}
                      {t.acted_at && <div>时间：{dayjs(t.acted_at).format('YYYY-MM-DD HH:mm:ss')}</div>}
                    </div>
                  ),
                }))}
              />
            </>
          ) : cfgNodes.length > 0 ? (
            <>
              <Alert
                type="info"
                showIcon
                message="该单据尚未发起审批实例，提交后将按以下预设审批流流转："
              />
              <Steps
                size="small"
                direction="vertical"
                items={cfgNodes.map((n: any) => ({
                  title: `第 ${n.step_order} 步：${n.node_name}`,
                  status: 'wait',
                  description: `审批人：${n.approver_label}（有效人数 ${n.active_user_count}）`,
                }))}
              />
            </>
          ) : (
            <Alert
              type="success"
              showIcon
              message={
                approval?.is_enabled
                  ? '该单据类型当前未配置审批节点，开启「空审批流免审直通」后提交即直接生效。'
                  : '该单据为直接登记/过账单据，无需额外审批流转。'
              }
            />
          )}

          {/* 3. 操作审计轨迹 */}
          <Divider orientation="left" style={{ margin: '4px 0' }}>
            操作审计轨迹（最近 {logs.length} 条）
          </Divider>
          {logs.length > 0 ? (
            <Timeline
              items={logs.map((l: any) => ({
                color: 'blue',
                children: (
                  <div style={{ fontSize: 12 }}>
                    <Space>
                      <Tag>{l.action}</Tag>
                      <Typography.Text strong>{l.real_name || '系统'}</Typography.Text>
                      <Typography.Text type="secondary">
                        {dayjs(l.created_at).format('YYYY-MM-DD HH:mm:ss')}
                      </Typography.Text>
                    </Space>
                  </div>
                ),
              }))}
            />
          ) : (
            <Empty image={Empty.PRESENTED_IMAGE_SIMPLE} description="暂无关联审计日志" />
          )}
        </Space>
      )}
    </Drawer>
  );
}

/** 通用一键「流程」按钮：内嵌独立 Drawer 状态，只需一行代码即可接入任意单据表格操作列！ */
export function DocFlowButton({
  docType,
  docId,
  docNo,
  title,
  label = '流程',
}: {
  docType: string;
  docId?: string;
  docNo?: string;
  title?: string;
  label?: string;
}) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Tooltip title="查看审批进度与上下游业务流程">
        <Button
          type="link"
          size="small"
          icon={<NodeIndexOutlined />}
          onClick={() => setOpen(true)}
        >
          {label}
        </Button>
      </Tooltip>
      {open && (
        <DocFlowDrawer
          target={{ docType, docId, docNo, title }}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  );
}
