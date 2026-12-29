import { create } from 'zustand';
import { persist } from 'zustand/middleware';
import type { AccountSet, LoginResponse, UserProfile } from '../types';

interface AuthState {
  token: string | null;
  accountSet: AccountSet;
  accountSetName: string;
  user: UserProfile | null;
  permissions: string[];
  setAuth: (data: LoginResponse) => void;
  setAccountSetDraft: (accountSet: AccountSet) => void;
  updateSession: (user: UserProfile, permissions: string[]) => void;
  clearAuth: () => void;
  hasPermission: (code: string) => boolean;
  hasAnyPermission: (codes: string[]) => boolean;
}

export const useAuthStore = create<AuthState>()(
  persist(
    (set, get) => ({
      token: null,
      accountSet: 'prod',
      accountSetName: '正式账套',
      user: null,
      permissions: [],

      setAuth: (data) =>
        set({
          token: data.token,
          accountSet: data.account_set,
          accountSetName: data.account_set_name,
          user: data.user,
          permissions: data.permissions,
        }),

      setAccountSetDraft: (accountSet) =>
        set({
          accountSet,
          accountSetName: accountSet === 'demo' ? '非正式演示账套' : '正式账套',
        }),

      updateSession: (user, permissions) => set({ user, permissions }),

      clearAuth: () =>
        set({
          token: null,
          user: null,
          permissions: [],
        }),

      hasPermission: (code) => get().permissions.includes(code),

      hasAnyPermission: (codes) => {
        const perms = get().permissions;
        return codes.some((c) => perms.includes(c));
      },
    }),
    {
      name: 'huachang-erp-auth-v1',
    },
  ),
);
