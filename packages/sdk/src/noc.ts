/**
 * Noctilun Plugin SDK — Unified Host API Interface
 * Section 10 of the Noctilun specification.
 */

import type {
  ChatMessage,
  ChatSummary,
  FunPayOrder,
  KbFact,
  AiCompletionOptions,
  ToastOptions,
  LicenseVerification,
  SlotType,
} from './types.js';
import type { UiBlock, UiWindowDescriptor } from './ui.js';

export interface UiWindowHandle {
  id: string;
  on(event: 'submit' | 'change' | 'click' | 'close', handler: (data: any) => void): void;
  update(patch: Partial<UiBlock> | Record<string, any>): Promise<void>;
  close(): Promise<void>;
}

export interface NoctilunClient {
  /**
   * Listen to core system events (message.received, order.created, hotkey.pressed, etc.)
   */
  on(event: string, handler: (payload: any) => void | Promise<void>): void;

  /**
   * Emit custom plugin event
   */
  emit(event: string, payload?: any): void;

  /**
   * Chat operations
   */
  chat: {
    getCurrent(): Promise<{ chatId: string; peer: string } | null>;
    getMessages(opts?: { limit?: number; before?: string }): Promise<ChatMessage[]>;
    setDraft(text: string): Promise<void>;
    send(chatId: string, text: string): Promise<void>;
  };

  /**
   * Knowledge Base operations
   */
  kb: {
    search(query: string, limit?: number): Promise<KbFact[]>;
    add(question: string, answer: string, category?: string): Promise<void>;
  };

  /**
   * AI Inference operations
   */
  ai: {
    complete(opts: AiCompletionOptions): Promise<string>;
  };

  /**
   * UI & Windows operations
   */
  ui: {
    open(slot: SlotType, descriptorOrPath: UiWindowDescriptor | string): Promise<UiWindowHandle>;
    mount(slot: SlotType, root: UiBlock): Promise<string>;
    close(windowId: string): Promise<void>;
    toast(message: string, opts?: ToastOptions): Promise<void>;
  };

  /**
   * Secure isolated plugin storage (key-value in SQLite)
   */
  storage: {
    get<T = any>(key: string): Promise<T | null>;
    set<T = any>(key: string, value: T): Promise<void>;
    delete(key: string): Promise<void>;
    keys(): Promise<string[]>;
  };

  /**
   * Plugin configuration and settings
   */
  settings: {
    get<T = any>(key: string, defaultValue?: T): Promise<T>;
    getAll<T = Record<string, any>>(): Promise<T>;
    set(key: string, value: any): Promise<void>;
    onChange(handler: (newSettings: Record<string, any>) => void): void;
  };

  /**
   * Domain-whitelisted HTTP networking
   */
  net: {
    fetch(url: string, init?: RequestInit): Promise<Response>;
  };

  /**
   * Offline cryptographic license verification
   */
  license: {
    verify(token?: string): Promise<LicenseVerification>;
  };

  /**
   * Plugin structured telemetry and logging
   */
  log: {
    info(message: string, context?: any): void;
    warn(message: string, context?: any): void;
    error(message: string, context?: any): void;
  };
}

/**
 * Access the global Noctilun runtime instance injected by QuickJS host.
 */
declare const globalThis: any;

function getHostBridge(): any {
  if (typeof globalThis !== 'undefined' && globalThis.noc) {
    return globalThis.noc;
  }
  if (typeof globalThis !== 'undefined' && globalThis.foxen) {
    return globalThis.foxen;
  }
  // Safe local mock fallback for development / testing
  return {
    log: (msg: string) => console.log(`[noc:dev] ${msg}`),
    on: () => {},
    emit: () => {},
  };
}

const bridge = getHostBridge();

export const noc: NoctilunClient = {
  on(event, handler) {
    if (bridge.on) {
      bridge.on(event, handler);
    }
  },

  emit(event, payload) {
    if (bridge.emit) {
      bridge.emit(event, payload);
    }
  },

  chat: {
    async getCurrent() {
      if (bridge.chat?.getCurrent) return bridge.chat.getCurrent();
      return null;
    },
    async getMessages(opts) {
      if (bridge.chat?.getMessages) return bridge.chat.getMessages(opts);
      return [];
    },
    async setDraft(text) {
      if (bridge.chat?.setDraft) return bridge.chat.setDraft(text);
      if (bridge.setDraft) return bridge.setDraft(text);
    },
    async send(chatId, text) {
      if (bridge.chat?.send) return bridge.chat.send(chatId, text);
      if (bridge.sendChatMessage) return bridge.sendChatMessage(chatId, text);
    },
  },

  kb: {
    async search(query, limit = 5) {
      if (bridge.kb?.search) return bridge.kb.search(query, limit);
      return [];
    },
    async add(question, answer, category) {
      if (bridge.kb?.add) return bridge.kb.add(question, answer, category);
    },
  },

  ai: {
    async complete(opts) {
      if (bridge.ai?.complete) return bridge.ai.complete(opts);
      return 'Сгенерированный черновик ответа';
    },
  },

  ui: {
    async open(slot, descriptorOrPath) {
      if (bridge.ui?.open) {
        return bridge.ui.open(slot, descriptorOrPath);
      }
      return {
        id: `win_${Date.now()}`,
        on: () => {},
        update: async () => {},
        close: async () => {},
      };
    },
    async mount(slot, root) {
      if (bridge.ui?.mount) return bridge.ui.mount(slot, root);
      return `mount_${Date.now()}`;
    },
    async close(windowId) {
      if (bridge.ui?.close) return bridge.ui.close(windowId);
    },
    async toast(message, opts) {
      if (bridge.ui?.toast) return bridge.ui.toast(message, opts);
      if (bridge.showNotification) return bridge.showNotification('Noctilun', message);
    },
  },

  storage: {
    async get(key) {
      if (bridge.storage?.get) return bridge.storage.get(key);
      return null;
    },
    async set(key, value) {
      if (bridge.storage?.set) return bridge.storage.set(key, value);
    },
    async delete(key) {
      if (bridge.storage?.delete) return bridge.storage.delete(key);
    },
    async keys() {
      if (bridge.storage?.keys) return bridge.storage.keys();
      return [];
    },
  },

  settings: {
    async get(key, defaultValue) {
      if (bridge.settings?.get) {
        const val = await bridge.settings.get(key);
        return val ?? defaultValue;
      }
      return defaultValue;
    },
    async getAll() {
      if (bridge.settings?.getAll) return bridge.settings.getAll();
      return {};
    },
    async set(key, value) {
      if (bridge.settings?.set) return bridge.settings.set(key, value);
    },
    onChange(handler) {
      if (bridge.settings?.onChange) bridge.settings.onChange(handler);
    },
  },

  net: {
    async fetch(url, init) {
      if (bridge.net?.fetch) return bridge.net.fetch(url, init);
      return fetch(url, init);
    },
  },

  license: {
    async verify(token) {
      if (bridge.license?.verify) return bridge.license.verify(token);
      return { valid: true, tier: 'free', features: ['basic'] };
    },
  },

  log: {
    info(message, context) {
      if (bridge.log) bridge.log(context ? `${message} ${JSON.stringify(context)}` : message);
    },
    warn(message, context) {
      if (bridge.warn) bridge.warn(context ? `${message} ${JSON.stringify(context)}` : message);
      else if (bridge.log) bridge.log(`[WARN] ${message}`);
    },
    error(message, context) {
      if (bridge.error) bridge.error(context ? `${message} ${JSON.stringify(context)}` : message);
      else if (bridge.log) bridge.log(`[ERROR] ${message}`);
    },
  },
};
