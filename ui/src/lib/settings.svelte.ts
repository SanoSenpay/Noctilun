import { invoke } from '@tauri-apps/api/core';
import { themeStore } from './theme.svelte';

export type ThemeSetting = 'light' | 'dark' | 'glass';

function normalizeThemeSetting(value: unknown): ThemeSetting {
  if (value === 'dark' || value === 'glass' || value === 'light') {
    return value;
  }
  return 'light';
}
export type LanguageSetting = 'ru' | 'en';
export type SidebarPosition = 'left' | 'bottom' | 'right';

export interface AppSettings {
  theme: ThemeSetting;
  language: LanguageSetting;
  close_to_tray: boolean;
  unfocus_delay_sec: number;
  auto_hide_minimized_min: number;
  auto_start: boolean;
  aggressive_memory_saving: boolean;
  sidebar_position: SidebarPosition;
  dockbar_hide_delay: number; // 0 = never, 3, 5, 10
  developer_mode: boolean;
}

export interface SystemInfo {
  ram_usage_mb: number;
  active_plugins_count: number;
  total_plugins_count: number;
  sqlite_wal_enabled: boolean;
  version: string;
}

const DEFAULT_SETTINGS: AppSettings = {
  theme: 'light',
  language: 'ru',
  close_to_tray: true,
  unfocus_delay_sec: 5,
  auto_hide_minimized_min: 0,
  auto_start: false,
  aggressive_memory_saving: true,
  sidebar_position: 'left',
  dockbar_hide_delay: 5,
  developer_mode: false,
};

const MOCK_SYSTEM_INFO: SystemInfo = {
  ram_usage_mb: 34.2,
  active_plugins_count: 2,
  total_plugins_count: 3,
  sqlite_wal_enabled: true,
  version: '0.1.0',
};

class SettingsStore {
  settings = $state<AppSettings>(DEFAULT_SETTINGS);
  systemInfo = $state<SystemInfo>(MOCK_SYSTEM_INFO);
  isSaving = $state(false);

  constructor() {
    this.load();
    this.refreshSystemInfo();
  }

  async load() {
    try {
      const res = await invoke<AppSettings>('get_app_settings');
      if (res) {
        const normalizedTheme = normalizeThemeSetting((res as any).theme);
        this.settings = { ...DEFAULT_SETTINGS, ...res, theme: normalizedTheme };
        themeStore.setTheme(normalizedTheme);
      }
    } catch {
      // Keep defaults
    }
  }

  async save(partial: Partial<AppSettings>) {
    this.settings = { ...this.settings, ...partial };
    this.isSaving = true;
    try {
      await invoke('save_app_settings', { settings: this.settings });
    } catch {
      // Local fallback
    } finally {
      this.isSaving = false;
    }
  }

  async refreshSystemInfo() {
    try {
      const info = await invoke<SystemInfo>('get_system_info');
      if (info) {
        this.systemInfo = info;
      }
    } catch {
      this.systemInfo = MOCK_SYSTEM_INFO;
    }
  }
}

export const settingsStore = new SettingsStore();
