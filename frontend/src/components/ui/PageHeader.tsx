import type { ReactNode } from 'react';
import { Space, Tag, Typography } from 'antd';

export interface PageHeaderProps {
  title: ReactNode;
  subtitle?: ReactNode;
  icon?: ReactNode;
  tags?: Array<{ label: string; color?: string }>;
  extra?: ReactNode;
  footer?: ReactNode;
  style?: React.CSSProperties;
}

export function PageHeader({
  title,
  subtitle,
  icon,
  tags,
  extra,
  footer,
  style,
}: PageHeaderProps) {
  return (
    <div
      className="hc-surface-card"
      style={{
        padding: '14px 20px',
        marginBottom: 14,
        ...style,
      }}
    >
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 16,
          flexWrap: 'wrap',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: 12, minWidth: 0 }}>
          {icon && (
            <div
              style={{
                width: 38,
                height: 38,
                borderRadius: 10,
                background: 'linear-gradient(135deg, #edf7fa 0%, #e0f2f7 100%)',
                border: '1px solid #c5e3ed',
                color: '#0d5c75',
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                fontSize: 18,
                flexShrink: 0,
              }}
            >
              {icon}
            </div>
          )}
          <div style={{ minWidth: 0 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
              <Typography.Title
                level={4}
                style={{ margin: 0, fontSize: 17, color: '#0f172a', lineHeight: 1.3 }}
              >
                {title}
              </Typography.Title>
              {tags?.map((t) => (
                <Tag
                  key={t.label}
                  color={t.color || 'cyan'}
                  style={{ margin: 0, fontSize: 11.5, borderRadius: 5 }}
                >
                  {t.label}
                </Tag>
              ))}
            </div>
            {subtitle && (
              <div style={{ fontSize: 12.5, color: '#64748b', marginTop: 2, lineHeight: 1.4 }}>
                {subtitle}
              </div>
            )}
          </div>
        </div>
        {extra && (
          <Space wrap size={8}>
            {extra}
          </Space>
        )}
      </div>
      {footer && (
        <div style={{ marginTop: 12, paddingTop: 12, borderTop: '1px solid #f1f5f9' }}>
          {footer}
        </div>
      )}
    </div>
  );
}
