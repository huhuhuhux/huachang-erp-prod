import { Suspense, lazy } from 'react';
import { Spin } from 'antd';
import { Navigate, Route, Routes } from 'react-router-dom';
import { AppLayout } from './layouts/AppLayout';
import { LoginPage } from './pages/LoginPage';
import { DashboardPage } from './pages/DashboardPage';
import { useAuthStore } from './stores/authStore';

// Non-first-screen pages are lazily loaded to minimize initial bundle size
const DepartmentsPage = lazy(() =>
  import('./pages/System/DepartmentsPage').then((m) => ({ default: m.DepartmentsPage })),
);
const UsersPage = lazy(() =>
  import('./pages/System/UsersPage').then((m) => ({ default: m.UsersPage })),
);
const RolesPage = lazy(() =>
  import('./pages/System/RolesPage').then((m) => ({ default: m.RolesPage })),
);
const SettingsPage = lazy(() =>
  import('./pages/System/SettingsPage').then((m) => ({ default: m.SettingsPage })),
);
const AuditLogsPage = lazy(() =>
  import('./pages/System/AuditLogsPage').then((m) => ({ default: m.AuditLogsPage })),
);
const WorkflowTasksPage = lazy(() =>
  import('./pages/Workflow/WorkflowTasksPage').then((m) => ({ default: m.WorkflowTasksPage })),
);
const WorkflowConfigPage = lazy(() =>
  import('./pages/Workflow/WorkflowConfigPage').then((m) => ({ default: m.WorkflowConfigPage })),
);
const FirstBusinessPage = lazy(() =>
  import('./pages/FirstBusiness/FirstBusinessPage').then((m) => ({ default: m.FirstBusinessPage })),
);
const SupplierEvaluationsPage = lazy(() =>
  import('./pages/FirstBusiness/SupplierEvaluationsPage').then((m) => ({
    default: m.SupplierEvaluationsPage,
  })),
);
const QualifiedDirectoryPage = lazy(() =>
  import('./pages/FirstBusiness/QualifiedDirectoryPage').then((m) => ({
    default: m.QualifiedDirectoryPage,
  })),
);
const CompanyLicensesPage = lazy(() =>
  import('./pages/Mdm/CompanyLicensesPage').then((m) => ({ default: m.CompanyLicensesPage })),
);
const ProductsPage = lazy(() =>
  import('./pages/Mdm/ProductsPage').then((m) => ({ default: m.ProductsPage })),
);
const ManufacturersPage = lazy(() =>
  import('./pages/Mdm/MdmOtherPages').then((m) => ({ default: m.ManufacturersPage })),
);
const SuppliersPage = lazy(() =>
  import('./pages/Mdm/MdmOtherPages').then((m) => ({ default: m.SuppliersPage })),
);
const CustomersPage = lazy(() =>
  import('./pages/Mdm/MdmOtherPages').then((m) => ({ default: m.CustomersPage })),
);
const CarriersPage = lazy(() =>
  import('./pages/Mdm/MdmOtherPages').then((m) => ({ default: m.CarriersPage })),
);
const WarehousesPage = lazy(() =>
  import('./pages/Mdm/MdmOtherPages').then((m) => ({ default: m.WarehousesPage })),
);
const DictsPage = lazy(() =>
  import('./pages/Mdm/MdmOtherPages').then((m) => ({ default: m.DictsPage })),
);
const PurchasePage = lazy(() =>
  import('./pages/Purchase/PurchasePage').then((m) => ({ default: m.PurchasePage })),
);
const PurchasePlanningPage = lazy(() =>
  import('./pages/Purchase/PurchasePlanningPage').then((m) => ({ default: m.PurchasePlanningPage })),
);
const SupplierExtPage = lazy(() =>
  import('./pages/Purchase/SupplierExtPage').then((m) => ({ default: m.SupplierExtPage })),
);
const UdiBarcodePage = lazy(() =>
  import('./pages/Warehouse/UdiBarcodePage').then((m) => ({ default: m.UdiBarcodePage })),
);
const WarehousePickingPage = lazy(() =>
  import('./pages/Warehouse/WarehousePickingPage').then((m) => ({ default: m.WarehousePickingPage })),
);
const WarehouseAdvancedPage = lazy(() =>
  import('./pages/Warehouse/WarehouseAdvancedPage').then((m) => ({ default: m.WarehouseAdvancedPage })),
);
const BorrowingPage = lazy(() =>
  import('./pages/Warehouse/BorrowingPage').then((m) => ({ default: m.BorrowingPage })),
);
const MdmCompliancePage = lazy(() =>
  import('./pages/Mdm/MdmCompliancePage').then((m) => ({ default: m.MdmCompliancePage })),
);
const InventoryExpiryPage = lazy(() =>
  import('./pages/Warehouse/InventoryExpiryPage').then((m) => ({ default: m.InventoryExpiryPage })),
);
const TempMaintainPage = lazy(() =>
  import('./pages/Warehouse/TempMaintainPage').then((m) => ({ default: m.TempMaintainPage })),
);
const SalesPage = lazy(() =>
  import('./pages/Sales/SalesPage').then((m) => ({ default: m.SalesPage })),
);
const SalesExtPage = lazy(() =>
  import('./pages/Sales/SalesExtPage').then((m) => ({ default: m.SalesExtPage })),
);
const PosMemberPage = lazy(() =>
  import('./pages/Sales/PosMemberPage').then((m) => ({ default: m.PosMemberPage })),
);
const CarrierFullPage = lazy(() =>
  import('./pages/Carrier/CarrierFullPage').then((m) => ({ default: m.CarrierFullPage })),
);
const QualityExtPage = lazy(() =>
  import('./pages/Quality/QualityExtPage').then((m) => ({ default: m.QualityExtPage })),
);
const ReportsCenterPage = lazy(() =>
  import('./pages/Reports/ReportsCenterPage').then((m) => ({ default: m.ReportsCenterPage })),
);
const ShippingAftersalesPage = lazy(() =>
  import('./pages/Sales/ShippingAftersalesPage').then((m) => ({
    default: m.ShippingAftersalesPage,
  })),
);
const QualityPage = lazy(() =>
  import('./pages/Quality/QualityPage').then((m) => ({ default: m.QualityPage })),
);
const GspSystemPage = lazy(() =>
  import('./pages/GspSystem/GspSystemPage').then((m) => ({ default: m.GspSystemPage })),
);
const GspFullArchivePage = lazy(() =>
  import('./pages/GspSystem/GspFullArchivePage').then((m) => ({ default: m.GspFullArchivePage })),
);
const ExtraBizPage = lazy(() =>
  import('./pages/Sales/ExtraBizPage').then((m) => ({ default: m.ExtraBizPage })),
);
const OpsAndFdaPage = lazy(() =>
  import('./pages/System/OpsAndFdaPage').then((m) => ({ default: m.OpsAndFdaPage })),
);
const JinboMappingPage = lazy(() =>
  import('./pages/System/JinboMappingPage').then((m) => ({ default: m.JinboMappingPage })),
);
const FinancePage = lazy(() =>
  import('./pages/Finance/FinancePage').then((m) => ({ default: m.FinancePage })),
);
const AccountingPage = lazy(() =>
  import('./pages/Finance/AccountingPage').then((m) => ({ default: m.AccountingPage })),
);
const CashierAssetsPayrollPage = lazy(() =>
  import('./pages/Finance/CashierAssetsPayrollPage').then((m) => ({ default: m.CashierAssetsPayrollPage })),
);
const ProductionPage = lazy(() =>
  import('./pages/Production/ProductionPage').then((m) => ({ default: m.ProductionPage })),
);
const ChainStorePage = lazy(() =>
  import('./pages/Chain/ChainStorePage').then((m) => ({ default: m.ChainStorePage })),
);
const ConsignmentPage = lazy(() =>
  import('./pages/Chain/ConsignmentPage').then((m) => ({ default: m.ConsignmentPage })),
);
const HrAttendancePage = lazy(() =>
  import('./pages/Hr/HrAttendancePage').then((m) => ({ default: m.HrAttendancePage })),
);
const CrmPage = lazy(() =>
  import('./pages/Sales/CrmPage').then((m) => ({ default: m.CrmPage })),
);
const PromoPosConfigPage = lazy(() =>
  import('./pages/Sales/PromoPosConfigPage').then((m) => ({ default: m.PromoPosConfigPage })),
);
const TraceabilityPage = lazy(() =>
  import('./pages/Reports/TraceabilityPage').then((m) => ({ default: m.TraceabilityPage })),
);
const PrintTemplatesPage = lazy(() =>
  import('./pages/Print/PrintTemplatesPage').then((m) => ({ default: m.PrintTemplatesPage })),
);
const AuxControlsPage = lazy(() =>
  import('./pages/AuxControls/AuxControlsPage').then((m) => ({ default: m.AuxControlsPage })),
);

function PageFallback() {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'center', alignItems: 'center', gap: 12, minHeight: 320, color: '#64748b', fontSize: 13 }}>
      <Spin size="large" />
      <span>页面加载中...</span>
    </div>
  );
}

function LazyRoute({ element }: { element: React.ReactNode }) {
  return <Suspense fallback={<PageFallback />}>{element}</Suspense>;
}

function RequireAuth({ children }: { children: React.ReactNode }) {
  const token = useAuthStore((s) => s.token);
  if (!token) {
    return <Navigate to="/login" replace />;
  }
  return <>{children}</>;
}

export function App() {
  return (
    <Routes>
      <Route path="/login" element={<LoginPage />} />

      <Route
        path="/"
        element={
          <RequireAuth>
            <AppLayout />
          </RequireAuth>
        }
      >
        <Route index element={<Navigate to="/dashboard" replace />} />
        <Route path="dashboard" element={<DashboardPage />} />

        {/* Sprint 2: 统一审批中心 */}
        <Route path="workflow/tasks" element={<LazyRoute element={<WorkflowTasksPage />} />} />
        <Route path="workflow/config" element={<LazyRoute element={<WorkflowConfigPage />} />} />

        {/* Sprint 2: 首营与准入闭环 */}
        <Route path="first-business/applications" element={<LazyRoute element={<FirstBusinessPage />} />} />
        <Route path="first-business/evaluations" element={<LazyRoute element={<SupplierEvaluationsPage />} />} />
        <Route path="first-business/qualified" element={<LazyRoute element={<QualifiedDirectoryPage />} />} />

        {/* Sprint 2: 基础主数据与资质 */}
        <Route path="mdm/company-licenses" element={<LazyRoute element={<CompanyLicensesPage />} />} />
        <Route path="mdm/products" element={<LazyRoute element={<ProductsPage />} />} />
        <Route path="mdm/manufacturers" element={<LazyRoute element={<ManufacturersPage />} />} />
        <Route path="mdm/suppliers" element={<LazyRoute element={<SuppliersPage />} />} />
        <Route path="mdm/customers" element={<LazyRoute element={<CustomersPage />} />} />
        <Route path="mdm/carriers" element={<LazyRoute element={<CarriersPage />} />} />
        <Route path="mdm/warehouses" element={<LazyRoute element={<WarehousesPage />} />} />
        <Route path="mdm/dicts" element={<LazyRoute element={<DictsPage />} />} />

        {/* Sprint 1: 组织权限与系统 */}
        <Route path="system/departments" element={<LazyRoute element={<DepartmentsPage />} />} />
        <Route path="system/users" element={<LazyRoute element={<UsersPage />} />} />
        <Route path="system/roles" element={<LazyRoute element={<RolesPage />} />} />
        <Route path="system/settings" element={<LazyRoute element={<SettingsPage />} />} />
        <Route path="system/audit-logs" element={<LazyRoute element={<AuditLogsPage />} />} />

        {/* Sprint 3: 采购入库、仓储效期与温湿度养护 */}
        <Route path="purchase/orders" element={<LazyRoute element={<PurchasePage />} />} />
        <Route path="purchase/planning" element={<LazyRoute element={<PurchasePlanningPage />} />} />
        <Route path="purchase/supplier-ext" element={<LazyRoute element={<SupplierExtPage />} />} />
        <Route path="warehouse/udi" element={<LazyRoute element={<UdiBarcodePage />} />} />
        <Route path="warehouse/picking" element={<LazyRoute element={<WarehousePickingPage />} />} />
        <Route path="warehouse/advanced" element={<LazyRoute element={<WarehouseAdvancedPage />} />} />
        <Route path="warehouse/borrowing" element={<LazyRoute element={<BorrowingPage />} />} />
        <Route path="mdm/compliance-matrix" element={<LazyRoute element={<MdmCompliancePage />} />} />
        <Route path="warehouse/inventory" element={<LazyRoute element={<InventoryExpiryPage />} />} />
        <Route path="warehouse/temp-maintain" element={<LazyRoute element={<TempMaintainPage />} />} />

        {/* Sprint 4: 销售出库(FEFO+过期硬拦截)、复核、随货同行打印、运输与售后 */}
        <Route path="sales/outbounds" element={<LazyRoute element={<SalesPage />} />} />
        <Route path="sales/advanced" element={<LazyRoute element={<SalesExtPage />} />} />
        <Route path="sales/pos" element={<LazyRoute element={<PosMemberPage />} />} />
        <Route path="carrier/full" element={<LazyRoute element={<CarrierFullPage />} />} />
        <Route path="quality/advanced" element={<LazyRoute element={<QualityExtPage />} />} />
        <Route path="reports/center" element={<LazyRoute element={<ReportsCenterPage />} />} />
        <Route path="sales/shipping-aftersales" element={<LazyRoute element={<ShippingAftersalesPage />} />} />

        {/* Sprint 5: 全业务收官（退换货/不合格/召回、体系保障、财务往来、UDI 追溯、12 张动态打印模板） */}
        <Route path="quality/events" element={<LazyRoute element={<QualityPage />} />} />
        <Route path="gsp/system" element={<LazyRoute element={<GspSystemPage />} />} />
        <Route path="gsp/full-archives" element={<LazyRoute element={<GspFullArchivePage />} />} />
        <Route path="sales/extra-biz" element={<LazyRoute element={<ExtraBizPage />} />} />
        <Route path="system/ops-fda" element={<LazyRoute element={<OpsAndFdaPage />} />} />
        <Route path="system/jinbo-mapping" element={<LazyRoute element={<JinboMappingPage />} />} />
        <Route path="finance/ledger" element={<LazyRoute element={<FinancePage />} />} />
        <Route path="finance/accounting" element={<LazyRoute element={<AccountingPage />} />} />
        <Route path="finance/cashier-assets" element={<LazyRoute element={<CashierAssetsPayrollPage />} />} />
        <Route path="production/bom-mrp" element={<LazyRoute element={<ProductionPage />} />} />
        <Route path="chain/stores" element={<LazyRoute element={<ChainStorePage />} />} />
        <Route path="chain/consignment" element={<LazyRoute element={<ConsignmentPage />} />} />
        <Route path="hr/management" element={<LazyRoute element={<HrAttendancePage />} />} />
        <Route path="sales/crm" element={<LazyRoute element={<CrmPage />} />} />
        <Route path="sales/promo-pos-config" element={<LazyRoute element={<PromoPosConfigPage />} />} />
        <Route path="reports/traceability" element={<LazyRoute element={<TraceabilityPage />} />} />
        <Route path="print/templates" element={<LazyRoute element={<PrintTemplatesPage />} />} />
        <Route path="aux/controls" element={<LazyRoute element={<AuxControlsPage />} />} />

        <Route path="*" element={<Navigate to="/dashboard" replace />} />
      </Route>
    </Routes>
  );
}
export default App;
