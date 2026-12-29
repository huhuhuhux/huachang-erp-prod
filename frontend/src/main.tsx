import '@ant-design/v5-patch-for-react-19';
import { StrictMode, useEffect } from 'react';
import { createRoot } from 'react-dom/client';
import { BrowserRouter } from 'react-router-dom';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { App as AntApp, ConfigProvider } from 'antd';
import zhCN from 'antd/locale/zh_CN';
import dayjs from 'dayjs';
import 'dayjs/locale/zh-cn';
import App from './App';
import { useUiStore } from './stores/uiStore';
import { setMessageInstance } from './utils/messageBridge';
import './index.css';

dayjs.locale('zh-cn');

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      retry: 1,
      refetchOnWindowFocus: false,
      staleTime: 15_000,
    },
  },
});

function MessageBridgeMount() {
  const { message } = AntApp.useApp();
  useEffect(() => {
    setMessageInstance(message);
  }, [message]);
  return null;
}

function ThemeRoot() {
  const density = useUiStore((s) => s.density);

  return (
    <ConfigProvider
      locale={zhCN}
      componentSize={density}
      theme={{
        token: {
          colorPrimary: '#0d5c75',
          colorInfo: '#0d5c75',
          colorSuccess: '#059669',
          colorWarning: '#d97706',
          colorError: '#dc2626',
          colorBgLayout: '#f5f7fa',
          colorBorderSecondary: '#e5e9f0',
          borderRadius: 8,
          fontSize: density === 'small' ? 13 : 13.5,
        },
        components: {
          Layout: {
            bodyBg: '#f5f7fa',
          },
          Card: {
            headerHeight: density === 'small' ? 42 : 48,
          },
          Table: {
            headerBg: '#f8fafc',
            headerColor: '#334155',
            rowHoverBg: '#f0f9fc',
            borderColor: '#e5e9f0',
          },
          Button: {
            primaryShadow: '0 2px 6px rgba(13, 92, 117, 0.22)',
          },
        },
      }}
    >
      <AntApp>
        <MessageBridgeMount />
        <QueryClientProvider client={queryClient}>
          <BrowserRouter>
            <App />
          </BrowserRouter>
        </QueryClientProvider>
      </AntApp>
    </ConfigProvider>
  );
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ThemeRoot />
  </StrictMode>,
);
