import { useState } from 'react';
import { Button, Card, DatePicker, Input, Select, Space, Table, Tag, Typography } from 'antd';
import { AuditOutlined, ReloadOutlined, SearchOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import dayjs, { type Dayjs } from 'dayjs';
import { api } from '../../api/client';
import { PermissionGate } from '../../components/PermissionGate';
import { useAuthStore } from '../../stores/authStore';
import type { AuditLogItem } from '../../types';

const ACTION_COLORS: Record<string, string> = {
  INIT: 'purple',
  LOGIN: 'cyan',
  LOGIN_FAILED: 'red',
  LOGOUT: 'default',
  CREATE: 'green',
  UPDATE: 'blue',
  DELETE: 'red',
  STATUS_CHANGE: 'orange',
  RESET_PASSWORD: 'volcano',
  ASSIGN_ROLES: 'geekblue',
  ASSIGN_PERMISSIONS: 'geekblue',
};

export function AuditLogsPage() {
  const qc = useQueryClient();
  const { accountSet } = useAuthStore();

  const [username, setUsername] = useState('');
  const [action, setAction] = useState<string | undefined>();
  const [resource, setResource] = useState<string | undefined>();
  const [keyword, setKeyword] = useState('');
  const [dateRange, setDateRange] = useState<[Dayjs | null, Dayjs | null] | null>(null);
  const [page, setPage] = useState(1);
  const pageSize = 20;

  const qs = new URLSearchParams();
  qs.set('page', String(page));
  qs.set('page_size', String(pageSize));
  if (username.trim()) qs.set('username', username.trim());
  if (action) qs.set('action', action);
  if (resource) qs.set('resource', resource);
  if (keyword.trim()) qs.set('keyword', keyword.trim());
  if (dateRange?.[0]) qs.set('start_time', dateRange[0].startOf('day').toISOString());
  if (dateRange?.[1]) qs.set('end_time', dateRange[1].endOf('day').toISOString());

  const { data, isLoading } = useQuery({
    queryKey: ['audit-logs', accountSet, page, username, action, resource, keyword, dateRange],
    queryFn: () => api.get<{ items: AuditLogItem[]; total: number }>(`/api/audit-logs?${qs.toString()}`),
  });

  return (
    <PermissionGate permission="system:audit:view" showDenied>
      <Card
        title={
          <Space>
            <AuditOutlined style={{ color: '#0f6e8c' }} />
            <span>不可篡改审计日志（共 {data?.total ?? 0} 条）</span>
            <Tag color="purple">只读留痕 · 禁止删除篡改</Tag>
          </Space>
        }
        extra={
          <Button icon={<ReloadOutlined />} onClick={() => qc.invalidateQueries({ queryKey: ['audit-logs'] })}>
            刷新
          </Button>
        }
        style={{ borderRadius: 12 }}
      >
        <div style={{ marginBottom: 14, display: 'flex', gap: 10, flexWrap: 'wrap' }}>
          <Input
            allowClear
            style={{ width: 150 }}
            placeholder="操作账号（如 admin）"
            value={username}
            onChange={(e) => {
              setUsername(e.target.value);
              setPage(1);
            }}
          />
          <Select
            allowClear
            style={{ width: 155 }}
            placeholder="操作动作"
            value={action}
            onChange={(v) => {
              setAction(v);
              setPage(1);
            }}
            options={Object.keys(ACTION_COLORS).map((a) => ({ value: a, label: a }))}
          />
          <Select
            allowClear
            style={{ width: 135 }}
            placeholder="资源对象"
            value={resource}
            onChange={(v) => {
              setResource(v);
              setPage(1);
            }}
            options={[
              { value: 'auth', label: 'auth (认证)' },
              { value: 'department', label: 'department (部门)' },
              { value: 'position', label: 'position (岗位)' },
              { value: 'user', label: 'user (员工)' },
              { value: 'role', label: 'role (角色)' },
              { value: 'setting', label: 'setting (参数)' },
              { value: 'system', label: 'system (初始化)' },
            ]}
          />
          <DatePicker.RangePicker
            value={dateRange as any}
            onChange={(vals) => {
              setDateRange(vals);
              setPage(1);
            }}
          />
          <Input
            allowClear
            prefix={<SearchOutlined />}
            style={{ width: 210 }}
            placeholder="搜索变更内容关键词..."
            value={keyword}
            onChange={(e) => {
              setKeyword(e.target.value);
              setPage(1);
            }}
          />
        </div>

        <Table<AuditLogItem>
          rowKey="id"
          loading={isLoading}
          dataSource={data?.items || []}
          scroll={{ x: 980 }}
          pagination={{
            current: page,
            pageSize,
            total: data?.total ?? 0,
            onChange: setPage,
            showTotal: (t) => `共 ${t} 条不可篡改记录`,
          }}
          expandable={{
            expandedRowRender: (record) => (
              <div style={{ padding: '4px 8px' }}>
                <div style={{ marginBottom: 8, fontSize: 12, color: '#64748b' }}>
                  记录 ID：{record.id} · 资源 ID：{record.resource_id || '-'} · User-Agent：{record.user_agent || '-'}
                </div>
                <div className="hc-json-diff">
                  <div>
                    <div style={{ fontSize: 12, fontWeight: 600, color: '#991b1b', marginBottom: 4 }}>
                      变更前（before_json）
                    </div>
                    <pre className="hc-json-before">
                      {record.before_json ? JSON.stringify(record.before_json, null, 2) : '（无 / 新增或登录操作）'}
                    </pre>
                  </div>
                  <div>
                    <div style={{ fontSize: 12, fontWeight: 600, color: '#065f46', marginBottom: 4 }}>
                      变更后（after_json）
                    </div>
                    <pre className="hc-json-after">
                      {record.after_json ? JSON.stringify(record.after_json, null, 2) : '（无 / 删除操作）'}
                    </pre>
                  </div>
                </div>
              </div>
            ),
          }}
          columns={[
            {
              title: '时间',
              dataIndex: 'created_at',
              width: 175,
              render: (v) => dayjs(v).format('YYYY-MM-DD HH:mm:ss'),
            },
            {
              title: '操作人',
              width: 150,
              render: (_, r) => (
                <div>
                  <strong>{r.real_name || r.username}</strong>
                  <div>
                    <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                      {r.username}
                    </Typography.Text>
                  </div>
                </div>
              ),
            },
            {
              title: '动作',
              dataIndex: 'action',
              width: 155,
              render: (v) => <Tag color={ACTION_COLORS[v] || 'default'}>{v}</Tag>,
            },
            {
              title: '资源',
              dataIndex: 'resource',
              width: 120,
              render: (v) => <Tag>{v}</Tag>,
            },
            {
              title: '资源 ID',
              dataIndex: 'resource_id',
              width: 180,
              ellipsis: true,
              render: (v) => v || '-',
            },
            {
              title: 'IP 地址',
              dataIndex: 'ip',
              width: 120,
              render: (v) => v || '-',
            },
          ]}
        />
      </Card>
    </PermissionGate>
  );
}
