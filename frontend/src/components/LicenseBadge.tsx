import { Tag } from 'antd';
import dayjs from 'dayjs';

interface LicenseBadgeProps {
  expiryDate?: string | null;
  warnDays?: number;
}

export function LicenseBadge({ expiryDate, warnDays = 90 }: LicenseBadgeProps) {
  if (!expiryDate) {
    return <Tag color="default">长期有效</Tag>;
  }
  const days = dayjs(expiryDate).startOf('day').diff(dayjs().startOf('day'), 'day');
  if (days < 0) {
    return (
      <Tag color="red">
        {expiryDate}（已过期 {-days} 天）
      </Tag>
    );
  }
  if (days <= warnDays) {
    return (
      <Tag color="orange">
        {expiryDate}（剩 {days} 天）
      </Tag>
    );
  }
  return <Tag color="green">{expiryDate}</Tag>;
}
