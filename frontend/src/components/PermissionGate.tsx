import type { ReactNode } from 'react';
import { Result, Button } from 'antd';
import { useNavigate } from 'react-router-dom';
import { useAuthStore } from '../stores/authStore';

interface PermissionGateProps {
  permission?: string;
  anyPermissions?: string[];
  fallback?: ReactNode;
  showDenied?: boolean;
  children: ReactNode;
}

export function PermissionGate({
  permission,
  anyPermissions,
  fallback = null,
  showDenied = false,
  children,
}: PermissionGateProps) {
  const navigate = useNavigate();
  const hasPermission = useAuthStore((s) => s.hasPermission);
  const hasAnyPermission = useAuthStore((s) => s.hasAnyPermission);

  let allowed = true;
  if (permission) {
    allowed = hasPermission(permission);
  } else if (anyPermissions && anyPermissions.length > 0) {
    allowed = hasAnyPermission(anyPermissions);
  }

  if (allowed) {
    return <>{children}</>;
  }

  if (showDenied) {
    return (
      <Result
        status="403"
        title="无权访问此页面"
        subTitle={`白名单 RBAC 拦截：当前账号缺少所需权限 ${
          permission ? `[${permission}]` : `[${(anyPermissions || []).join(' / ')}]`
        }，请联系管理员授权。`}
        extra={
          <Button type="primary" onClick={() => navigate('/dashboard')}>
            返回工作台
          </Button>
        }
      />
    );
  }

  return <>{fallback}</>;
}
