import { appMessage as message } from '../utils/messageBridge';
import { useState } from 'react';
import { Button, List, Popconfirm, Select, Space, Tag, Typography, Upload } from 'antd';
import { DeleteOutlined, DownloadOutlined, PaperClipOutlined, UploadOutlined } from '@ant-design/icons';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import dayjs from 'dayjs';
import { api } from '../api/client';
import { useAuthStore } from '../stores/authStore';

interface AttachmentRow {
  id: string;
  entity_type: string;
  entity_id: string;
  attach_type_code: string;
  original_name: string;
  mime_type: string | null;
  file_size: number;
  uploaded_by_name: string | null;
  created_at: string;
}

const ATTACH_TYPES = [
  { value: 'BIZ_LICENSE', label: '01 营业执照' },
  { value: 'MED_OP_LICENSE', label: '02 经营许可证' },
  { value: 'MED_FILING', label: '03 第二类经营备案' },
  { value: 'MFG_LICENSE', label: '04 生产许可证' },
  { value: 'REG_CERT', label: '05 产品注册证' },
  { value: 'QUALITY_AGREE', label: '06 质量保证协议' },
  { value: 'LEGAL_AUTH', label: '07 法人授权委托书' },
  { value: 'REP_ID_CARD', label: '08 业务员身份证' },
  { value: 'DELIVERY_SAMPLE', label: '09 随货同行单样式' },
  { value: 'SEAL_SAMPLE', label: '10 印章印模样式' },
  { value: 'LABEL_MANUAL', label: '11 说明书与标签' },
  { value: 'OTHER', label: '12 其他合规证明' },
];

interface AttachmentPanelProps {
  entityType: string;
  entityId: string;
  readonly?: boolean;
}

export function AttachmentPanel({ entityType, entityId, readonly = false }: AttachmentPanelProps) {
  const qc = useQueryClient();
  const { token, accountSet } = useAuthStore();
  const [attachType, setAttachType] = useState('REG_CERT');
  const [uploading, setUploading] = useState(false);

  const { data: items = [], isLoading } = useQuery({
    queryKey: ['attachments', accountSet, entityType, entityId],
    queryFn: () =>
      api.get<AttachmentRow[]>(
        `/api/attachments?entity_type=${encodeURIComponent(entityType)}&entity_id=${encodeURIComponent(entityId)}`,
      ),
    enabled: !!entityId,
  });

  const handleDownload = async (att: AttachmentRow) => {
    const res = await fetch(`/api/attachments/${att.id}/download`, {
      headers: {
        Authorization: `Bearer ${token}`,
        'X-Account-Set': accountSet,
      },
    });
    if (!res.ok) {
      message.error('下载附件失败');
      return;
    }
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = att.original_name;
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleDelete = async (id: string) => {
    await api.del(`/api/attachments/${id}`);
    message.success('附件已删除');
    qc.invalidateQueries({ queryKey: ['attachments', accountSet, entityType, entityId] });
  };

  return (
    <div>
      {!readonly && (
        <Space style={{ marginBottom: 12 }} wrap>
          <Select
            style={{ width: 200 }}
            value={attachType}
            onChange={setAttachType}
            options={ATTACH_TYPES}
          />
          <Upload
            showUploadList={false}
            customRequest={async (options) => {
              const fd = new FormData();
              fd.append('entity_type', entityType);
              fd.append('entity_id', entityId);
              fd.append('attach_type_code', attachType);
              fd.append('file', options.file as File);
              setUploading(true);
              try {
                const res = await fetch('/api/attachments', {
                  method: 'POST',
                  headers: {
                    Authorization: `Bearer ${token}`,
                    'X-Account-Set': accountSet,
                  },
                  body: fd,
                });
                const body = await res.json();
                if (!res.ok) throw new Error(body?.message || '上传失败');
                message.success('附件上传成功');
                qc.invalidateQueries({ queryKey: ['attachments', accountSet, entityType, entityId] });
                options.onSuccess?.(body);
              } catch (e: any) {
                message.error(e?.message || '上传失败');
                options.onError?.(e);
              } finally {
                setUploading(false);
              }
            }}
          >
            <Button icon={<UploadOutlined />} loading={uploading} type="primary" ghost>
              上传电子附件
            </Button>
          </Upload>
        </Space>
      )}

      <List
        size="small"
        loading={isLoading}
        bordered
        dataSource={items}
        locale={{ emptyText: '暂未上传电子附件' }}
        renderItem={(att) => (
          <List.Item
            actions={[
              <Button key="dl" type="link" size="small" icon={<DownloadOutlined />} onClick={() => handleDownload(att)}>
                下载
              </Button>,
              !readonly ? (
                <Popconfirm key="del" title="确定删除此附件？" onConfirm={() => handleDelete(att.id)}>
                  <Button type="link" size="small" danger icon={<DeleteOutlined />} />
                </Popconfirm>
              ) : null,
            ]}
          >
            <List.Item.Meta
              avatar={<PaperClipOutlined style={{ fontSize: 16, color: '#0f6e8c' }} />}
              title={
                <Space size={6}>
                  <span>{att.original_name}</span>
                  <Tag color="cyan" style={{ margin: 0 }}>
                    {ATTACH_TYPES.find((t) => t.value === att.attach_type_code)?.label || att.attach_type_code}
                  </Tag>
                </Space>
              }
              description={
                <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                  {(att.file_size / 1024).toFixed(1)} KB · 上传人：{att.uploaded_by_name || '-'} ·{' '}
                  {dayjs(att.created_at).format('YYYY-MM-DD HH:mm')}
                </Typography.Text>
              }
            />
          </List.Item>
        )}
      />
    </div>
  );
}
