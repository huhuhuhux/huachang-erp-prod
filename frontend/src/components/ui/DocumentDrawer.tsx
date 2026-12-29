import type { ReactNode } from 'react';
import { Drawer, Space, Tag } from 'antd';

export interface DocumentDrawerProps {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  subtitle?: ReactNode;
  statusTag?: { label: string; color?: string };
  headerExtra?: ReactNode;
  footerSummary?: ReactNode;
  footerActions?: ReactNode;
  width?: number | string;
  children: ReactNode;
}

export function DocumentDrawer({
  open,
  onClose,
  title,
  subtitle,
  statusTag,
  headerExtra,
  footerSummary,
  footerActions,
  width = 1080,
  children,
}: DocumentDrawerProps) {
  return (
    <Drawer
      open={open}
      onClose={onClose}
      width={width}
      destroyOnHidden
      styles={{
        header: {
          padding: '14px 20px',
          borderBottom: '1px solid #e5e9f0',
          background: '#fafcfd',
        },
        body: {
          padding: '16px 20px 24px',
          background: '#f5f7fa',
        },
        footer: {
          padding: '12px 20px',
          borderTop: '1px solid #e5e9f0',
          background: '#ffffff',
          boxShadow: '0 -4px 12px rgba(15, 23, 42, 0.04)',
        },
      }}
      title={
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
          <Space size={8} wrap>
            <span style={{ fontSize: 16, fontWeight: 700, color: '#0f172a' }}>{title}</span>
            {statusTag && (
              <Tag color={statusTag.color || 'cyan'} style={{ margin: 0 }}>
                {statusTag.label}
              </Tag>
            )}
          </Space>
          {subtitle && (
            <span style={{ fontSize: 12, fontWeight: 400, color: '#64748b' }}>{subtitle}</span>
          )}
        </div>
      }
      extra={headerExtra}
      footer={
        footerSummary || footerActions ? (
          <div
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              gap: 12,
              flexWrap: 'wrap',
            }}
          >
            <div className="hc-num" style={{ flex: 1, minWidth: 200 }}>
              {footerSummary}
            </div>
            <Space size={8}>{footerActions}</Space>
          </div>
        ) : undefined
      }
    >
      {children}
    </Drawer>
  );
}
