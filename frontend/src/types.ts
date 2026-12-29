export type AccountSet = 'prod' | 'demo';

export interface RoleBrief {
  id: string;
  code: string;
  name: string;
}

export interface UserProfile {
  id: string;
  employee_no: string;
  username: string;
  real_name: string;
  company_name: string;
  department_id: string | null;
  department_name: string | null;
  position_id: string | null;
  position_name: string | null;
  hire_date: string | null;
  phone: string | null;
  email: string | null;
  is_reviewer: boolean;
  is_active: boolean;
  last_login_at: string | null;
  remark?: string | null;
  roles: RoleBrief[];
}

export interface LoginUserOption {
  username: string;
  employee_no: string;
  real_name: string;
  department_name: string | null;
  position_name: string | null;
}

export interface LoginResponse {
  token: string;
  expires_at: number;
  account_set: AccountSet;
  account_set_name: string;
  user: UserProfile;
  permissions: string[];
}

export interface DepartmentItem {
  id: string;
  code: string;
  name: string;
  parent_id: string | null;
  sort_order: number;
  manager_user_id: string | null;
  manager_name: string | null;
  is_active: boolean;
  description: string | null;
  user_count: number;
  created_at: string;
  updated_at: string;
}

export interface PositionItem {
  id: string;
  code: string;
  name: string;
  department_id: string | null;
  department_name: string | null;
  managed_department_ids: string[];
  description: string | null;
  is_active: boolean;
  user_count: number;
  created_at: string;
  updated_at: string;
}

export interface UserRow extends UserProfile {
  created_at: string;
  updated_at: string;
}

export interface RoleItem {
  id: string;
  code: string;
  name: string;
  description: string | null;
  data_scope: 'ALL' | 'DEPT' | 'SELF';
  is_system: boolean;
  is_active: boolean;
  user_count: number;
  permission_codes: string[];
  created_at: string;
  updated_at: string;
}

export interface PermissionRow {
  id: string;
  code: string;
  name: string;
  module: string;
  module_name: string;
  perm_type: 'menu' | 'action' | 'field';
  sort_order: number;
}

export interface PermissionModuleGroup {
  module: string;
  module_name: string;
  permissions: PermissionRow[];
}

export interface SystemSettingItem {
  id: string;
  key: string;
  value: unknown;
  value_type: 'string' | 'number' | 'boolean' | 'json';
  category: string;
  label: string;
  description: string | null;
  updated_by: string | null;
  updated_at: string;
}

export interface AuditLogItem {
  id: string;
  user_id: string | null;
  username: string;
  real_name: string | null;
  action: string;
  resource: string;
  resource_id: string | null;
  before_json: Record<string, unknown> | null;
  after_json: Record<string, unknown> | null;
  ip: string | null;
  user_agent: string | null;
  created_at: string;
}

export interface DashboardSummary {
  account_set: AccountSet;
  account_set_name: string;
  stats: {
    dept_count: number;
    user_count: number;
    reviewer_count: number;
    role_count: number;
    perm_count: number;
    audit_count: number;
    product_count?: number;
    supplier_count?: number;
    customer_count?: number;
    pending_approvals: number;
    near_expiry_batches: number;
    expired_locked_batches: number;
    license_warnings: number;
    license_blockers?: number;
  };
  policy: Record<string, unknown>;
  recent_audits: Array<{
    id: string;
    username: string;
    real_name: string | null;
    action: string;
    resource: string;
    created_at: string;
  }>;
  roadmap: Array<{
    sprint: string;
    name: string;
    status: 'active' | 'planned' | 'done';
  }>;
}
