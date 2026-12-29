import { useState, type ReactNode } from 'react';
import { Tag } from 'antd';
import { DownOutlined, RightOutlined } from '@ant-design/icons';

export interface SectionCardProps {
  title: ReactNode;
  subtitle?: ReactNode;
  badge?: string;
  extra?: ReactNode;
  collapsible?: boolean;
  defaultOpen?: boolean;
  children: ReactNode;
  style?: React.CSSProperties;
}

export function SectionCard({
  title,
  subtitle,
  badge,
  extra,
  collapsible = false,
  defaultOpen = true,
  children,
  style,
}: SectionCardProps) {
  const [open, setOpen] = useState(defaultOpen);

  return (
    <div
      style={{
        background: '#ffffff',
        border: '1px solid #e5e9f0',
        borderRadius: 10,
        marginBottom: 12,
        overflow: 'hidden',
        ...style,
      }}
    >
      <div
        onClick={collapsible ? () => setOpen((o) => !o) : undefined}
        style={{
          padding: '10px 16px',
          background: '#f8fafc',
          borderBottom: open ? '1px solid #e5e9f0' : 'none',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          cursor: collapsible ? 'pointer' : 'default',
          userSelect: collapsible ? 'none' : undefined,
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          {collapsible && (
            <span style={{ fontSize: 11, color: '#64748b' }}>
              {open ? <DownOutlined /> : <RightOutlined />}
            </span>
          )}
          <span
            style={{
              width: 3,
              height: 14,
              borderRadius: 2,
              background: '#0d5c75',
              display: 'inline-block',
            }}
          />
          <span style={{ fontWeight: 600, fontSize: 13.5, color: '#0f172a' }}>{title}</span>
          {badge && (
            <Tag style={{ margin: 0, fontSize: 11 }} color="default">
              {badge}
            </Tag>
          )}
          {subtitle && (
            <span style={{ fontSize: 12, color: '#64748b', marginLeft: 4 }}>{subtitle}</span>
          )}
        </div>
        {extra && (
          <div onClick={(e) => e.stopPropagation()} style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
            {extra}
          </div>
        )}
      </div>
      <div style={{ padding: '14px 16px', display: open ? 'block' : 'none' }}>{children}</div>
    </div>
  );
}
