import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type PermissionRisk = 'low' | 'medium' | 'high';

export interface PluginLogEntry {
  timestamp_ms: number;
  level: string;
  message: string;
}

export interface PluginOverlayState {
  plugin_id: string;
  title: string;
  page?: string | null;
  html?: string | null;
  width: number;
  height: number;
  visible: boolean;
}

export interface PermissionDescriptor {
  code: string;
  risk: PermissionRisk;
  title: string;
  summary: string;
  reason?: string | null;
  optional: boolean;
}

export interface PermissionDiff {
  added_required: PermissionDescriptor[];
  added_optional: PermissionDescriptor[];
  requires_reapproval: boolean;
}

export interface PluginManifestPreview {
  manifest_version: number;
  id: string;
  name: string;
  version: string;
  description: string;
  author: string;
  license: string;
  homepage_url?: string | null;
  api_version: string;
  min_app_version: string;
  entry: string;
  ui?: {
    sidebar?: { label: string; icon?: string | null } | null;
    custom_page?: string | null;
  };
  permissions: {
    required: string[];
    optional: string[];
    network: string[];
  };
  permission_reasons: Record<string, string>;
}

export interface PluginPackageInspection {
  manifest: PluginManifestPreview;
  sha256: string;
  archive_bytes: number;
  uncompressed_bytes: number;
  file_count: number;
  permissions: PermissionDescriptor[];
  upgrade_from_version?: string | null;
  upgrade_diff?: PermissionDiff | null;
  is_signed: boolean;
}

export interface PluginInfo {
  id: string;
  name: string;
  version: string;
  description: string;
  author: string;
  permissions: string[];
  network?: string[];
  permission_descriptors?: PermissionDescriptor[];
  permission_reasons: Record<string, string>;
  has_custom_page?: boolean;
  custom_page_path?: string | null;
  sidebar_label?: string | null;
  sidebar_icon_svg?: string | null;
  sidebar_badge?: string | null;
  sidebar_badge_color?: string | null;
  overlay?: PluginOverlayState | null;
  theme_tokens?: Record<string, string> | null;
  crashed_reason?: string | null;
  is_enabled: boolean;
  is_running: boolean;
}

const MOCK_PLUGINS: PluginInfo[] = [
  {
    id: 'com.noctilun.autoreply',
    name: 'Автовыдача и автоответчик',
    version: '1.0.0',
    description: 'Автоматически отвечает на частые вопросы покупателей и выдает цифровые ключи из локального пула',
    author: 'Noctilun Team',
    permissions: ['chat.read', 'chat.send', 'storage'],
    permission_reasons: {
      'chat.read': 'Чтение входящих сообщений покупателей для мгновенного анализа ключевых слов',
      'chat.send': 'Автоматическая отправка ответов и цифровых ключей в диалог',
      'storage': 'Сохранение пула ключей, истории выдач и параметров автоответчика',
    },
    is_enabled: true,
    is_running: true,
  },
  {
    id: 'com.noctilun.quick-assist',
    name: 'Quick Assist',
    version: '1.2.0',
    description: 'Быстрый чат с агентом над чатами покупателей и автоматическая подготовка черновиков ответов',
    author: 'Noctilun Team',
    permissions: ['chat.read', 'chat.draft', 'kb.read', 'ai.complete'],
    permission_reasons: {
      'chat.read': 'Читает открытый чат, чтобы понять вопрос покупателя',
      'chat.draft': 'Вставляет готовый ответ в поле ввода',
      'kb.read': 'Ищет ответы в вашей базе знаний',
      'ai.complete': 'Просит локальную модель составить ответ',
    },
    is_enabled: true,
    is_running: true,
  },
  {
    id: 'com.noctilun.templates',
    name: 'Reply Templates & Tags',
    version: '1.0.0',
    description: 'Быстрые шаблоны ответов в один клик и цветные теги для покупателей',
    author: 'Noctilun Team',
    permissions: ['chat.draft', 'storage'],
    permission_reasons: {
      'chat.draft': 'Вставка выбранного шаблона в поле ввода',
      'storage': 'Сохранение ваших личных шаблонов ответов и заметок',
    },
    is_enabled: true,
    is_running: true,
  },
  {
    id: 'com.noctilun.notifier',
    name: 'Order Notifier',
    version: '1.1.0',
    description: 'Звуковое оповещение и системные уведомления по событиям новых заказов FunPay',
    author: 'Noctilun Team',
    permissions: ['orders.read', 'notifications'],
    permission_reasons: {
      'orders.read': 'Отслеживание появления новых оплаченных заказов',
      'notifications': 'Воспроизведение системных звуков и всплывающие окна',
    },
    is_enabled: false,
    is_running: false,
  },
];

class PluginsStore {
  plugins = $state<PluginInfo[]>([]);
  isLoading = $state(false);
  error = $state<string | null>(null);

  constructor() {
    this.refresh();
    this.setupListeners();
  }

  private setupListeners() {
    listen('plugin://state_changed', () => {
      this.refresh();
    }).catch(() => {});
  }

  async refresh() {
    this.isLoading = true;
    this.error = null;
    try {
      const result = await invoke<PluginInfo[]>('list_plugins');
      this.plugins = Array.isArray(result) ? result : [];
    } catch {
      this.plugins = MOCK_PLUGINS;
    } finally {
      this.isLoading = false;
    }
  }

  async inspectPackage(bytes: Uint8Array): Promise<PluginPackageInspection> {
    return await invoke<PluginPackageInspection>('inspect_plugin_package', {
      bytes: Array.from(bytes),
    });
  }

  async installPackage(bytes: Uint8Array, grantedPermissions: string[]): Promise<PluginInfo> {
    const installed = await invoke<PluginInfo>('install_plugin_package', {
      bytes: Array.from(bytes),
      grantedPermissions,
    });
    await this.refresh();
    return installed;
  }

  async uninstallPlugin(pluginId: string): Promise<void> {
    await invoke('uninstall_plugin', { pluginId });
    await this.refresh();
  }

  async togglePlugin(id: string) {
    const plugin = this.plugins.find((p) => p.id === id);
    if (!plugin) return;

    const nextState = !plugin.is_enabled;
    plugin.is_enabled = nextState;
    plugin.is_running = nextState;

    try {
      await invoke('toggle_plugin', {
        pluginId: id,
        enabled: nextState,
      });
    } catch (err) {
      plugin.is_enabled = !nextState;
      plugin.is_running = !nextState;
      this.error = String(err);
    }
  }

  async getPluginUi(pluginId: string, uiName: string = 'settings'): Promise<any | null> {
    try {
      const jsonStr = await invoke<string>('get_plugin_ui', {
        pluginId,
        uiName,
      });
      return JSON.parse(jsonStr);
    } catch (err) {
      console.warn(`Failed to load plugin UI for ${pluginId}:`, err);
      return null;
    }
  }

  async getPluginSettings(pluginId: string): Promise<Record<string, any> | null> {
    try {
      const raw = await invoke<string | null>('get_plugin_settings', {
        pluginId,
      });
      if (raw) {
        return JSON.parse(raw);
      }
      return null;
    } catch (err) {
      console.warn(`Failed to load plugin settings for ${pluginId}:`, err);
      return null;
    }
  }

  async savePluginSettings(pluginId: string, settings: Record<string, any>): Promise<boolean> {
    try {
      await invoke('save_plugin_settings', {
        pluginId,
        settingsJson: JSON.stringify(settings),
      });
      return true;
    } catch (err) {
      console.warn(`Failed to save plugin settings for ${pluginId}:`, err);
      return false;
    }
  }

  async dispatchUiEvent(
    pluginId: string,
    event: { type: string; componentId?: string; value?: any; values?: Record<string, any> }
  ): Promise<any | null> {
    try {
      return await invoke<any | null>('dispatch_plugin_ui_event', {
        pluginId,
        eventJson: JSON.stringify(event),
      });
    } catch (err) {
      console.warn(`Failed to dispatch plugin UI event for ${pluginId}:`, err);
      return null;
    }
  }

  async dispatchCustomMessage(pluginId: string, payload: any): Promise<any | null> {
    return await invoke<any | null>('dispatch_plugin_custom_message', {
      pluginId,
      payloadJson: JSON.stringify(payload ?? null),
    });
  }

  async getCustomPageUrl(pluginId: string, relPath: string): Promise<string> {
    return await invoke<string>('get_plugin_custom_page_url', {
      pluginId,
      relPath,
    });
  }

  async closeOverlay(pluginId: string): Promise<void> {
    try {
      await invoke('close_plugin_overlay', { pluginId });
      await this.refresh();
    } catch (err) {
      console.warn(`Failed to close overlay for ${pluginId}:`, err);
    }
  }

  async getPluginLogs(pluginId: string): Promise<PluginLogEntry[]> {
    try {
      return await invoke<PluginLogEntry[]>('get_plugin_logs', { pluginId });
    } catch {
      return [];
    }
  }

  async reloadPlugin(pluginId: string): Promise<PluginInfo> {
    const updated = await invoke<PluginInfo>('reload_plugin', { pluginId });
    await this.refresh();
    return updated;
  }
}

export const pluginsStore = new PluginsStore();
