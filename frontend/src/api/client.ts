import { appMessage } from '../utils/messageBridge';
import { useAuthStore } from '../stores/authStore';

export class ApiClientError extends Error {
  status: number;
  code: string;
  details?: unknown;

  constructor(status: number, code: string, msg: string, details?: unknown) {
    super(msg);
    this.status = status;
    this.code = code;
    this.details = details;
  }
}

interface RequestOptions extends RequestInit {
  silentError?: boolean;
  skipAuth?: boolean;
}

export async function apiRequest<T>(path: string, options: RequestOptions = {}): Promise<T> {
  const { token, accountSet, clearAuth } = useAuthStore.getState();
  const headers = new Headers(options.headers || {});

  if (!headers.has('Content-Type') && options.body && !(options.body instanceof FormData)) {
    headers.set('Content-Type', 'application/json');
  }
  if (!options.skipAuth && token) {
    headers.set('Authorization', `Bearer ${token}`);
  }
  headers.set('X-Account-Set', accountSet);

  let res: Response;
  try {
    res = await fetch(path, {
      ...options,
      headers,
    });
  } catch {
    const errMsg = '网络连接失败，请确认后端服务已启动（http://127.0.0.1:8080）';
    if (!options.silentError) {
      appMessage.error(errMsg);
    }
    throw new ApiClientError(0, 'NETWORK_ERROR', errMsg);
  }

  let data: any = null;
  const text = await res.text();
  if (text) {
    try {
      data = JSON.parse(text);
    } catch {
      data = null;
    }
  }

  if (!res.ok) {
    const msg = data?.message || `请求失败（HTTP ${res.status}）`;
    const code = data?.code || 'REQUEST_FAILED';

    if (res.status === 401 && !options.skipAuth) {
      clearAuth();
      if (!window.location.pathname.startsWith('/login')) {
        window.location.href = '/login';
      }
    }
    if (!options.silentError) {
      appMessage.error(msg);
    }
    throw new ApiClientError(res.status, code, msg, data?.details);
  }

  return data as T;
}

export const api = {
  get: <T>(path: string, opts?: RequestOptions) => apiRequest<T>(path, { ...opts, method: 'GET' }),
  post: <T>(path: string, body?: unknown, opts?: RequestOptions) =>
    apiRequest<T>(path, {
      ...opts,
      method: 'POST',
      body: body !== undefined ? JSON.stringify(body) : undefined,
    }),
  put: <T>(path: string, body?: unknown, opts?: RequestOptions) =>
    apiRequest<T>(path, {
      ...opts,
      method: 'PUT',
      body: body !== undefined ? JSON.stringify(body) : undefined,
    }),
  del: <T>(path: string, opts?: RequestOptions) => apiRequest<T>(path, { ...opts, method: 'DELETE' }),
};
