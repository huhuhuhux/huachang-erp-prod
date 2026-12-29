import { appMessage as message } from '../../utils/messageBridge';
import { useState } from 'react';
import { Button, Card, Space, Table, Tabs, Tag } from 'antd';
import { DownloadOutlined, PrinterOutlined, SolutionOutlined } from '@ant-design/icons';
import { useQuery } from '@tanstack/react-query';
import { api } from '../../api/client';
import { LicenseBadge } from '../../components/LicenseBadge';
import { PrintPreviewModal, fetchRealPrintDoc, type PrintDocData } from '../../components/PrintPreviewModal';
import { useAuthStore } from '../../stores/authStore';

export function QualifiedDirectoryPage() {
  const { accountSet, token } = useAuthStore();
  const [printDoc, setPrintDoc] = useState<PrintDocData | null>(null);
  const handlePrint = async (code: string) => { const d = await fetchRealPrintDoc(code); if (d) setPrintDoc(d); };

  const { data: suppliers = [] } = useQuery({
    queryKey: ['suppliers', accountSet],
    queryFn: () => api.get<any[]>('/api/mdm/suppliers'),
  });
  const { data: customers = [] } = useQuery({
    queryKey: ['customers', accountSet],
    queryFn: () => api.get<any[]>('/api/mdm/customers'),
  });

  const downloadCsv = async (path: string, filename: string) => {
    const res = await fetch(path, {
      headers: { Authorization: `Bearer ${token}`, 'X-Account-Set': accountSet },
    });
    if (!res.ok) {
      message.error('导出失败');
      return;
    }
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    a.click();
    URL.revokeObjectURL(url);
  };

  const qSuppliers = suppliers.filter((s) => s.is_active && s.first_business_status === 'APPROVED');
  const qCustomers = customers.filter((c) => c.is_active && c.first_business_status === 'APPROVED');

  return (
    <Card
      title={<Space><SolutionOutlined style={{ color: '#0f6e8c' }} /><span>合格供方目录 (QR-010) & 合格购方名录 (QR-017)</span></Space>}
      style={{ borderRadius: 12 }}
    >
      <Tabs
        items={[
          {
            key: 'sup',
            label: `合格供方目录 QR-010（${qSuppliers.length}）`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-010')}>打印合格供方目录 (QR-010)</Button>
                  <Button icon={<DownloadOutlined />} onClick={() => downloadCsv('/api/first-business/qualified-suppliers/export', 'QR-010_合格供方目录.csv')}>
                    导出 CSV
                  </Button>
                </Space>
                <Table
                  rowKey="id"
                  dataSource={qSuppliers}
                  columns={[
                    { title: '编码', dataIndex: 'code', width: 100, render: (v) => <Tag>{v}</Tag> },
                    { title: '合格供方名称', dataIndex: 'name', render: (v) => <strong>{v}</strong> },
                    { title: '营业执照效期', dataIndex: 'biz_license_expiry', render: (v, r) => <LicenseBadge expiryDate={v} warnDays={r.license_warn_days} /> },
                    { title: '经营/生产许可效期', dataIndex: 'med_license_expiry', render: (v, r) => <LicenseBadge expiryDate={v} warnDays={r.license_warn_days} /> },
                    { title: '随货同行样式', dataIndex: 'has_delivery_note_sample', width: 110, render: (v) => <Tag color={v ? 'green' : 'default'}>{v ? '已留存' : '未留存'}</Tag> },
                    { title: '质量评级', dataIndex: 'quality_rating', width: 90, render: (v) => <Tag color="blue">{v}</Tag> },
                  ]}
                />
              </>
            ),
          },
          {
            key: 'cust',
            label: `合格购方名录 QR-017（${qCustomers.length}）`,
            children: (
              <>
                <Space style={{ marginBottom: 12 }}>
                  <Button icon={<PrinterOutlined />} onClick={() => handlePrint('QR-017')}>打印合格购方名录 (QR-017)</Button>
                  <Button icon={<DownloadOutlined />} onClick={() => downloadCsv('/api/first-business/qualified-customers/export', 'QR-017_合格购方名录.csv')}>
                    导出 CSV
                  </Button>
                </Space>
                <Table
                  rowKey="id"
                  dataSource={qCustomers}
                  columns={[
                    { title: '编码', dataIndex: 'code', width: 100, render: (v) => <Tag>{v}</Tag> },
                    { title: '合格购方名称', dataIndex: 'name', render: (v) => <strong>{v}</strong> },
                    { title: '客户类型', dataIndex: 'customer_type', width: 120 },
                    { title: '执照/执业许可效期', dataIndex: 'biz_license_expiry', render: (v, r) => <LicenseBadge expiryDate={v} warnDays={r.license_warn_days} /> },
                    { title: '经营许可/备案效期', dataIndex: 'med_license_expiry', render: (v, r) => <LicenseBadge expiryDate={v} warnDays={r.license_warn_days} /> },
                    { title: '账期(天)', dataIndex: 'payment_days', width: 90 },
                  ]}
                />
              </>
            ),
          },
        ]}
      />
      <PrintPreviewModal open={!!printDoc} onClose={() => setPrintDoc(null)} doc={printDoc} />
    </Card>
  );
}
