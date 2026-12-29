import { Fragment, type ReactNode } from 'react';
import { Badge } from 'antd';
import { ArrowRightOutlined } from '@ant-design/icons';

export interface FlowStepItem {
  key: string;
  label: string;
  subtitle?: string;
  count?: number;
  countTone?: 'default' | 'primary' | 'success' | 'warning' | 'danger';
  icon?: ReactNode;
  stepNo?: string;
}

export interface FlowStepperProps {
  steps: FlowStepItem[];
  activeKey?: string;
  onSelect?: (key: string) => void;
  style?: React.CSSProperties;
}

const BADGE_COLORS: Record<NonNullable<FlowStepItem['countTone']>, string> = {
  default: '#64748b',
  primary: '#0d5c75',
  success: '#059669',
  warning: '#d97706',
  danger: '#dc2626',
};

export function FlowStepper({ steps, activeKey, onSelect, style }: FlowStepperProps) {
  const wrapMany = steps.length >= 7;
  return (
    <div className={`hc-flow-strip ${wrapMany ? 'wrap-many' : ''}`} style={style}>
      {steps.map((step, idx) => {
        const isActive = step.key === activeKey;
        const badgeColor = BADGE_COLORS[step.countTone || (isActive ? 'primary' : 'default')];
        return (
          <Fragment key={step.key}>
            <div
              className={`hc-flow-node ${isActive ? 'active' : ''}`}
              onClick={() => onSelect?.(step.key)}
              role="button"
              tabIndex={0}
              onKeyDown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault();
                  onSelect?.(step.key);
                }
              }}
            >
              <div
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  gap: 6,
                }}
              >
                <span
                  style={{
                    display: 'inline-flex',
                    alignItems: 'center',
                    gap: 5,
                    fontSize: 11,
                    fontWeight: 600,
                    color: isActive ? '#0d5c75' : '#64748b',
                  }}
                >
                  {step.stepNo && <span>{step.stepNo}</span>}
                  {step.icon && <span style={{ fontSize: 13 }}>{step.icon}</span>}
                </span>
                {typeof step.count === 'number' && (
                  <Badge
                    count={step.count}
                    overflowCount={999}
                    showZero
                    style={{
                      backgroundColor: step.count > 0 ? badgeColor : '#cbd5e1',
                      fontVariantNumeric: 'tabular-nums',
                      fontSize: 11,
                      boxShadow: 'none',
                    }}
                  />
                )}
              </div>
              <div
                style={{
                  fontWeight: 600,
                  fontSize: 13,
                  color: isActive ? '#083a4a' : '#0f172a',
                  lineHeight: 1.3,
                }}
              >
                {step.label}
              </div>
              {step.subtitle && (
                <div style={{ fontSize: 11, color: '#64748b', lineHeight: 1.25 }}>
                  {step.subtitle}
                </div>
              )}
            </div>
            {idx < steps.length - 1 && (
              <div className="hc-flow-arrow">
                <ArrowRightOutlined />
              </div>
            )}
          </Fragment>
        );
      })}
    </div>
  );
}
