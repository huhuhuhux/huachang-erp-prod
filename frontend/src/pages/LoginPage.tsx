import { useEffect, useState } from 'react';
import {
  Alert,
  App as AntApp,
  Button,
  Form,
  Input,
  Segmented,
  Select,
  Space,
  Tag,
  Typography,
} from 'antd';
import {
  CheckCircleOutlined,
  ExperimentOutlined,
  LockOutlined,
  SafetyCertificateOutlined,
  UserOutlined,
} from '@ant-design/icons';
import { useNavigate } from 'react-router-dom';
import { api } from '../api/client';
import { useAuthStore } from '../stores/authStore';
import type { AccountSet, LoginResponse, LoginUserOption } from '../types';

const QUICK_ROLES = [
  { username: 'admin', password: 'admin123', label: '超级管理员', desc: 'admin · 全权限', color: 'cyan' },
  { username: '0011', password: '123456', label: '李喆洋 · 企业负责人', desc: '0011 · 终审批准', color: 'geekblue' },
  { username: '0012', password: '123456', label: '黄铖荣 · 质量负责人', desc: '0012 · 质管审批', color: 'blue' },
  { username: '0016', password: '123456', label: '李欢欢 · 采购员', desc: '0016 · 采供下单', color: 'green' },
  { username: '0015', password: '123456', label: '胡佳纬 · 计算机管理员', desc: '0015 · 系统运维', color: 'default' },
  { username: '0019', password: '123456', label: '陈淑娟 · 人事行政', desc: '0019 · 受限演示', color: 'orange' },
];

export function LoginPage() {
  const navigate = useNavigate();
  const { message } = AntApp.useApp();
  const { setAuth, setAccountSetDraft, accountSet: storedAccountSet } = useAuthStore();
  const [form] = Form.useForm();
  const [accountSet, setAccountSet] = useState<AccountSet>(storedAccountSet || 'prod');
  const [users, setUsers] = useState<LoginUserOption[]>([]);
  const [loadingUsers, setLoadingUsers] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [inputMode, setInputMode] = useState<'select' | 'manual'>('select');

  useEffect(() => {
    setAccountSetDraft(accountSet);
    let cancelled = false;
    setLoadingUsers(true);
    api
      .get<LoginUserOption[]>(`/api/auth/login-users?account_set=${accountSet}`, {
        skipAuth: true,
        silentError: true,
      })
      .then((list) => {
        if (!cancelled) {
          setUsers(list);
        }
      })
      .catch(() => {
        if (!cancelled) setUsers([]);
      })
      .finally(() => {
        if (!cancelled) setLoadingUsers(false);
      });
    return () => {
      cancelled = true;
    };
  }, [accountSet, setAccountSetDraft]);

  const handleSubmit = async (values: { username: string; password: string }) => {
    setSubmitting(true);
    try {
      const res = await api.post<LoginResponse>(
        '/api/auth/login',
        {
          username: values.username,
          password: values.password,
          account_set: accountSet,
        },
        { skipAuth: true },
      );
      setAuth(res);
      message.success(`欢迎回来，${res.user.real_name}（${res.account_set_name}）`);
      navigate('/dashboard', { replace: true });
    } catch {
      // handled by api client message bridge
    } finally {
      setSubmitting(false);
    }
  };

  const quickFill = (username: string, password: string) => {
    form.setFieldsValue({ username, password });
  };

  return (
    <div className="hc-login-shell">
      <div className="hc-login-brand">
        <div>
          <Space size={12} align="center">
            <div
              style={{
                width: 44,
                height: 44,
                borderRadius: 12,
                background: 'rgba(255,255,255,0.16)',
                border: '1px solid rgba(255,255,255,0.28)',
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                fontSize: 22,
                fontWeight: 700,
              }}
            >
              华
            </div>
            <div>
              <div style={{ fontSize: 20, fontWeight: 700, letterSpacing: 0.4 }}>
                华畅医疗器械经营 GSP/ERP
              </div>
              <div style={{ fontSize: 12, opacity: 0.78 }}>
                深圳市华畅医疗创新有限公司 · V2.0 合规经营平台
              </div>
            </div>
          </Space>

          <Typography.Title
            level={1}
            style={{ color: '#ffffff', marginTop: 32, fontSize: 34, lineHeight: 1.25 }}
          >
            让每一次收验发存
            <br />
            都经得起 GSP 飞检
          </Typography.Title>
          <Typography.Paragraph
            style={{ color: 'rgba(255,255,255,0.82)', fontSize: 14, maxWidth: 480, marginBottom: 14 }}
          >
            覆盖首营准入、采购收验、冷链仓储、FEFO 销售出库、质量闭环与复式财务总账的全链路医疗级企业平台。
          </Typography.Paragraph>

          <div
            style={{
              marginTop: 18,
              display: 'grid',
              gridTemplateColumns: 'repeat(3, minmax(0, 1fr))',
              gap: 10,
              maxWidth: 480,
            }}
          >
            {[
              { value: '692', label: '金博数据表 100% 映射' },
              { value: '15 套', label: 'GSP 审批流 / 32 节点' },
              { value: '46 份', label: '动态套打合规报表' },
            ].map((stat) => (
              <div
                key={stat.label}
                style={{
                  padding: '12px 14px',
                  borderRadius: 10,
                  background: 'rgba(255,255,255,0.09)',
                  border: '1px solid rgba(255,255,255,0.16)',
                }}
              >
                <div className="hc-num" style={{ fontSize: 20, fontWeight: 700, color: '#5eead4' }}>
                  {stat.value}
                </div>
                <div style={{ fontSize: 11.5, color: 'rgba(255,255,255,0.82)', marginTop: 2 }}>
                  {stat.label}
                </div>
              </div>
            ))}
          </div>
        </div>

        <Space direction="vertical" size={10}>
          {[
            '正式 / 非正式演示双账套独立 PostgreSQL 数据库物理隔离',
            '180 天近效期红黄绿预警与过期批次出库 422 双重硬拦截',
            '全链路 UDI / 批号正反向追溯与单据上下游可视化流程抽屉',
            '白名单 RBAC 权限矩阵 + 字段级不可篡改审计日志',
          ].map((item) => (
            <div
              key={item}
              style={{ display: 'flex', alignItems: 'center', gap: 10, fontSize: 13.5, opacity: 0.92 }}
            >
              <CheckCircleOutlined style={{ color: '#5eead4' }} />
              <span>{item}</span>
            </div>
          ))}
        </Space>
      </div>

      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          padding: '22px 28px',
        }}
      >
        <div style={{ width: '100%', maxWidth: 440 }}>
          <div style={{ marginBottom: 14 }}>
            <Tag color="cyan" style={{ marginBottom: 8, borderRadius: 5, fontWeight: 600 }}>
              V2.0 医疗器械 GSP 全域经营平台
            </Tag>
            <Typography.Title level={2} style={{ margin: 0, color: '#0f172a' }}>
              登录系统
            </Typography.Title>
            <Typography.Text type="secondary">
              请选择目标账套并输入工号 / 登录名进入对应岗位工作台
            </Typography.Text>
          </div>

          <div style={{ marginBottom: 12 }}>
            <div style={{ fontSize: 13, fontWeight: 500, marginBottom: 8, color: '#334155' }}>
              选择登录账套（双库物理隔离）
            </div>
            <Segmented
              block
              size="large"
              value={accountSet}
              onChange={(v) => setAccountSet(v as AccountSet)}
              options={[
                {
                  label: (
                    <Space size={6}>
                      <SafetyCertificateOutlined />
                      <span>正式账套</span>
                    </Space>
                  ),
                  value: 'prod',
                },
                {
                  label: (
                    <Space size={6}>
                      <ExperimentOutlined style={{ color: accountSet === 'demo' ? '#d97706' : undefined }} />
                      <span>非正式演示账套</span>
                    </Space>
                  ),
                  value: 'demo',
                },
              ]}
            />
          </div>

          {accountSet === 'demo' && (
            <Alert
              type="warning"
              showIcon
              style={{ marginBottom: 18, borderRadius: 8 }}
              message="您正准备进入非正式演示账套 (huachang_erp_demo)"
              description="演示账套中的所有测试操作均不会写入正式账套数据库。"
            />
          )}

          <Form
            form={form}
            layout="vertical"
            onFinish={handleSubmit}
            initialValues={{ username: 'admin', password: '' }}
          >
            <Form.Item
              label={
                <div style={{ display: 'flex', justifyContent: 'space-between', width: '100%', minWidth: 360 }}>
                  <span>员工 / 登录账号</span>
                  <a
                    style={{ fontSize: 12 }}
                    onClick={() => setInputMode((m) => (m === 'select' ? 'manual' : 'select'))}
                  >
                    {inputMode === 'select' ? '切换手动输入工号' : '切换下拉选择员工'}
                  </a>
                </div>
              }
              name="username"
              rules={[{ required: true, message: '请选择员工或输入工号/登录名' }]}
            >
              {inputMode === 'select' ? (
                <Select
                  size="large"
                  showSearch
                  loading={loadingUsers}
                  placeholder="选择员工姓名或搜索工号"
                  optionFilterProp="label"
                  options={users.map((u) => ({
                    value: u.username,
                    label: `${u.real_name} (${u.employee_no}) · ${u.department_name || ''} ${u.position_name || ''}`.trim(),
                  }))}
                />
              ) : (
                <Input
                  size="large"
                  prefix={<UserOutlined />}
                  placeholder="输入登录名或工号，例如 admin / 0011"
                />
              )}
            </Form.Item>

            <Form.Item
              label="登录密码"
              name="password"
              rules={[{ required: true, message: '请输入登录密码' }]}
            >
              <Input.Password
                size="large"
                prefix={<LockOutlined />}
                placeholder="请输入密码"
                autoComplete="current-password"
              />
            </Form.Item>

            <Form.Item style={{ marginTop: 16, marginBottom: 10 }}>
              <Button
                type="primary"
                htmlType="submit"
                size="large"
                block
                loading={submitting}
                style={{
                  height: 44,
                  fontWeight: 600,
                  background: accountSet === 'demo' ? '#d97706' : '#0d5c75',
                  borderColor: accountSet === 'demo' ? '#d97706' : '#0d5c75',
                }}
              >
                {accountSet === 'demo' ? '进入非正式演示账套' : '进入正式账套'}
              </Button>
            </Form.Item>
          </Form>

          <div
            style={{
              marginTop: 12,
              padding: '11px 13px',
              borderRadius: 10,
              background: '#f8fafc',
              border: '1px solid #e5e9f0',
              fontSize: 12,
              color: '#475569',
            }}
          >
            <div style={{ fontWeight: 600, marginBottom: 8, color: '#334155' }}>
              华畅核心角色快捷填充（一键体验跨岗位审批流）
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 6 }}>
              {QUICK_ROLES.map((r) => (
                <button
                  key={r.username}
                  type="button"
                  onClick={() => quickFill(r.username, r.password)}
                  style={{
                    textAlign: 'left',
                    padding: '6px 9px',
                    borderRadius: 7,
                    border: '1px solid #e2e8f0',
                    background: '#ffffff',
                    cursor: 'pointer',
                    transition: 'border-color 0.14s, background 0.14s',
                  }}
                >
                  <div style={{ fontSize: 12, fontWeight: 600, color: '#0f172a' }}>{r.label}</div>
                  <div style={{ fontSize: 11, color: '#64748b' }}>{r.desc}</div>
                </button>
              ))}
            </div>
            <div style={{ marginTop: 8, fontSize: 11, color: '#64748b' }}>
              在册员工（0011~0019）统一初始密码：<code>123456</code>；管理员：<code>admin / admin123</code>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
