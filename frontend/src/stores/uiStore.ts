import { create } from 'zustand';
import { persist } from 'zustand/middleware';

export type UiDensity = 'middle' | 'small';

export interface WorkspaceTab {
  path: string;
  label: string;
  closable?: boolean;
}

interface UiState {
  density: UiDensity;
  subSiderCollapsed: boolean;
  openTabs: WorkspaceTab[];
  pinnedPaths: string[];
  recentPaths: string[];

  setDensity: (density: UiDensity) => void;
  toggleDensity: () => void;
  setSubSiderCollapsed: (collapsed: boolean) => void;
  toggleSubSiderCollapsed: () => void;
  visitTab: (path: string, label: string) => void;
  closeTab: (path: string) => string | null;
  closeOtherTabs: (keepPath: string) => void;
  togglePin: (path: string) => void;
  resetTabs: () => void;
}

const HOME_TAB: WorkspaceTab = {
  path: '/dashboard',
  label: '智能工作台',
  closable: false,
};

export const useUiStore = create<UiState>()(
  persist(
    (set, get) => ({
      density: 'middle',
      subSiderCollapsed: false,
      openTabs: [HOME_TAB],
      pinnedPaths: ['/purchase/orders', '/sales/outbounds', '/warehouse/inventory'],
      recentPaths: ['/dashboard'],

      setDensity: (density) => set({ density }),
      toggleDensity: () => set((s) => ({ density: s.density === 'middle' ? 'small' : 'middle' })),
      setSubSiderCollapsed: (subSiderCollapsed) => set({ subSiderCollapsed }),
      toggleSubSiderCollapsed: () => set((s) => ({ subSiderCollapsed: !s.subSiderCollapsed })),

      visitTab: (path, label) => {
        if (!path || path === '/login') return;
        set((s) => {
          const exists = s.openTabs.some((t) => t.path === path);
          const nextTabs = exists
            ? s.openTabs.map((t) => (t.path === path ? { ...t, label } : t))
            : [...s.openTabs, { path, label, closable: path !== '/dashboard' }].slice(-16);
          const nextRecent = [path, ...s.recentPaths.filter((p) => p !== path)].slice(0, 8);
          return { openTabs: nextTabs, recentPaths: nextRecent };
        });
      },

      closeTab: (path) => {
        const tabs = get().openTabs;
        const idx = tabs.findIndex((t) => t.path === path);
        if (idx === -1 || tabs[idx].closable === false) return null;
        const nextTabs = tabs.filter((t) => t.path !== path);
        const fallback = nextTabs[Math.min(idx, nextTabs.length - 1)]?.path || '/dashboard';
        set({ openTabs: nextTabs.length > 0 ? nextTabs : [HOME_TAB] });
        return fallback;
      },

      closeOtherTabs: (keepPath) => {
        set((s) => {
          const kept = s.openTabs.filter((t) => t.path === '/dashboard' || t.path === keepPath);
          return { openTabs: kept.length > 0 ? kept : [HOME_TAB] };
        });
      },

      togglePin: (path) => {
        set((s) => ({
          pinnedPaths: s.pinnedPaths.includes(path)
            ? s.pinnedPaths.filter((p) => p !== path)
            : [...s.pinnedPaths, path].slice(-8),
        }));
      },

      resetTabs: () => set({ openTabs: [HOME_TAB] }),
    }),
    {
      name: 'hc-erp-ui-v2',
      partialize: (s) => ({
        density: s.density,
        subSiderCollapsed: s.subSiderCollapsed,
        openTabs: s.openTabs,
        pinnedPaths: s.pinnedPaths,
        recentPaths: s.recentPaths,
      }),
    },
  ),
);
