-- 华畅医疗器械经营 GSP/ERP 自研系统 — Sprint 1 核心底座表结构
-- 双账套通过两个独立 PostgreSQL 数据库 (huachang_erp_prod / huachang_erp_demo) 彻底隔离

CREATE TABLE IF NOT EXISTS departments (
    id              UUID PRIMARY KEY,
    code            VARCHAR(50) NOT NULL UNIQUE,
    name            VARCHAR(100) NOT NULL,
    parent_id       UUID NULL REFERENCES departments(id) ON DELETE RESTRICT,
    sort_order      INT NOT NULL DEFAULT 0,
    manager_user_id UUID NULL,
    is_active       BOOLEAN NOT NULL DEFAULT TRUE,
    description     TEXT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_departments_parent ON departments(parent_id);

CREATE TABLE IF NOT EXISTS positions (
    id                     UUID PRIMARY KEY,
    code                   VARCHAR(50) NOT NULL UNIQUE,
    name                   VARCHAR(100) NOT NULL,
    department_id          UUID NULL REFERENCES departments(id) ON DELETE SET NULL,
    managed_department_ids UUID[] NOT NULL DEFAULT '{}',
    description            TEXT NULL,
    is_active              BOOLEAN NOT NULL DEFAULT TRUE,
    created_at             TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_positions_dept ON positions(department_id);

-- 统一人员与账号表（消灭旧系统 INFO_WORK / S_S_OPER / S_S_POPER / S_S_USERINFO 四表分裂）
CREATE TABLE IF NOT EXISTS users (
    id              UUID PRIMARY KEY,
    employee_no     VARCHAR(30) NOT NULL UNIQUE,
    username        VARCHAR(50) NOT NULL UNIQUE,
    real_name       VARCHAR(50) NOT NULL,
    password_hash   TEXT NOT NULL,
    department_id   UUID NULL REFERENCES departments(id) ON DELETE SET NULL,
    position_id     UUID NULL REFERENCES positions(id) ON DELETE SET NULL,
    company_name    VARCHAR(200) NOT NULL DEFAULT '深圳市华畅医疗创新有限公司',
    hire_date       DATE NULL,
    phone           VARCHAR(30) NULL,
    email           VARCHAR(100) NULL,
    is_reviewer     BOOLEAN NOT NULL DEFAULT FALSE,
    is_active       BOOLEAN NOT NULL DEFAULT TRUE,
    last_login_at   TIMESTAMPTZ NULL,
    remark          TEXT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_users_dept ON users(department_id);
CREATE INDEX IF NOT EXISTS idx_users_position ON users(position_id);
CREATE INDEX IF NOT EXISTS idx_users_active ON users(is_active);

-- 角色表（白名单 RBAC）
CREATE TABLE IF NOT EXISTS roles (
    id          UUID PRIMARY KEY,
    code        VARCHAR(50) NOT NULL UNIQUE,
    name        VARCHAR(100) NOT NULL,
    description TEXT NULL,
    data_scope  VARCHAR(30) NOT NULL DEFAULT 'ALL' CHECK (data_scope IN ('ALL', 'DEPT', 'SELF')),
    is_system   BOOLEAN NOT NULL DEFAULT FALSE,
    is_active   BOOLEAN NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 权限点表（菜单 / 操作 / 字段脱敏）
CREATE TABLE IF NOT EXISTS permissions (
    id          UUID PRIMARY KEY,
    code        VARCHAR(100) NOT NULL UNIQUE,
    name        VARCHAR(100) NOT NULL,
    module      VARCHAR(50) NOT NULL,
    module_name VARCHAR(100) NOT NULL,
    perm_type   VARCHAR(20) NOT NULL DEFAULT 'action' CHECK (perm_type IN ('menu', 'action', 'field')),
    parent_code VARCHAR(100) NULL,
    sort_order  INT NOT NULL DEFAULT 0,
    description TEXT NULL
);

CREATE INDEX IF NOT EXISTS idx_permissions_module ON permissions(module, sort_order);

CREATE TABLE IF NOT EXISTS role_permissions (
    role_id       UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id UUID NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);

CREATE TABLE IF NOT EXISTS user_roles (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, role_id)
);

-- 系统参数中心（单一真相源）
CREATE TABLE IF NOT EXISTS system_settings (
    id          UUID PRIMARY KEY,
    key         VARCHAR(100) NOT NULL UNIQUE,
    value       JSONB NOT NULL,
    value_type  VARCHAR(20) NOT NULL CHECK (value_type IN ('string', 'number', 'boolean', 'json')),
    category    VARCHAR(50) NOT NULL,
    label       VARCHAR(100) NOT NULL,
    description TEXT NULL,
    updated_by  UUID NULL REFERENCES users(id) ON DELETE SET NULL,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_settings_category ON system_settings(category);

-- 不可篡改审计日志表（禁止 UPDATE / DELETE 业务接口）
CREATE TABLE IF NOT EXISTS audit_logs (
    id          UUID PRIMARY KEY,
    user_id     UUID NULL,
    username    VARCHAR(50) NOT NULL,
    real_name   VARCHAR(50) NULL,
    action      VARCHAR(50) NOT NULL,
    resource    VARCHAR(50) NOT NULL,
    resource_id VARCHAR(100) NULL,
    before_json JSONB NULL,
    after_json  JSONB NULL,
    ip          VARCHAR(64) NULL,
    user_agent  TEXT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_audit_logs_created ON audit_logs(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_audit_logs_user ON audit_logs(username);
CREATE INDEX IF NOT EXISTS idx_audit_logs_resource ON audit_logs(resource, action);
