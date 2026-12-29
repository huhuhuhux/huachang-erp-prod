import type { ReactNode } from 'react';
import { Col, Row } from 'antd';

export type KpiTone = 'primary' | 'teal' | 'success' | 'warning' | 'danger' | 'info' | 'neutral';

const TONE_MAP: Record<KpiTone, { bar: string; bg: string; value: string; activeBorder: string }> = {
  primary: { bar: '#0d5c75', bg: '#edf7fa', value: '#0d5c75', activeBorder: '#0d5c75' },
  teal: { bar: '#0d9488', bg: '#f0fdfa', value: '#0f766e', activeBorder: '#0d9488' },
  success: { bar: '#059669', bg: '#ecfdf5', value: '#047857', activeBorder: '#059669' },
  warning: { bar: '#d97706', bg: '#fffbeb', value: '#b45309', activeBorder: '#d97706' },
  danger: { bar: '#dc2626', bg: '#fef2f2', value: '#b91c1c', activeBorder: '#dc2626' },
  info: { bar: '#0284c7', bg: '#f0f9ff', value: '#0369a1', activeBorder: '#0284c7' },
  neutral: { bar: '#94a3b8', bg: '#f8fafc', value: '#0f172a', activeBorder: '#64748b' },
};

export interface KpiItem {
  key: string;
  label: ReactNode;
  value: ReactNode;
  suffix?: ReactNode;
  hint?: ReactNode;
  icon?: ReactNode;
  tone?: KpiTone;
  active?: boolean;
  onClick?: () => void;
}

export interface KpiStripProps {
  items: KpiItem[];
  colSpan?: { xs?: number; sm?: number; md?: number; lg?: number; xl?: number };
  style?: React.CSSProperties;
}

export function KpiStrip({ items, colSpan, style }: KpiStripProps) {
  const defaultLg = items.length >= 6 ? 4 : items.length === 5 ? 4 : items.length === 4 ? 6 : 8;

  return (
    <Row gutter={[12, 12]} style={style}>
      {items.map((item) => {
        const tone = TONE_MAP[item.tone || 'primary'];
        const clickable = !!item.onClick;
        return (
          <Col
            key={item.key}
            xs={colSpan?.xs ?? 12}
            sm={colSpan?.sm ?? 12}
            md={colSpan?.md ?? 8}
            lg={colSpan?.lg ?? defaultLg}
            xl={colSpan?.xl ?? (items.length === 5 ? undefined : defaultLg)}
            style={items.length === 5 && !colSpan?.lg ? { flex: '1 1 20%', maxWidth: '20%' } : undefined}
          >
            <div
              className="hc-stat-card"
              onClick={item.onClick}
              style={{
                background: item.active ? tone.bg : '#ffffff',
                padding: '13px 16px',
                cursor: clickable ? 'pointer' : 'default',
                position: 'relative',
                overflow: 'hidden',
                height: '100%',
                borderColor: item.active ? tone.activeBorder : undefined,
              }}
            >
              <div
                style={{
                  position: 'absolute',
                  left: 0,
                  top: 0,
                  bottom: 0,
                  width: 3,
                  background: tone.bar,
                }}
              />
              <div
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  marginBottom: 6,
                  gap: 8,
                }}
              >
                <span style={{ fontSize: 12.5, color: '#64748b', fontWeight: 500 }}>
                  {item.label}
                </span>
                {item.icon && (
                  <span style={{ color: tone.bar, fontSize: 15, opacity: 0.9 }}>{item.icon}</span>
                )}
              </div>
              <div
                className="hc-num"
                style={{
                  fontSize: 22,
                  fontWeight: 700,
                  color: tone.value,
                  lineHeight: 1.2,
                  display: 'flex',
                  alignItems: 'baseline',
                  gap: 5,
                }}
              >
                <span>{item.value}</span>
                {item.suffix && (
                  <span style={{ fontSize: 12, fontWeight: 500, color: '#64748b' }}>
                    {item.suffix}
                  </span>
                )}
              </div>
              {item.hint && (
                <div style={{ fontSize: 11.5, color: '#64748b', marginTop: 4 }}>{item.hint}</div>
              )}
            </div>
          </Col>
        );
      })}
    </Row>
  );
}
