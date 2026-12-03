/**
 * Noctilun Desktop Plugin Host API Interface (@noctilun/sdk)
 */

export interface ChatMessage {
  id: string;
  chatId: string;
  sender: string;
  text: string;
  timestamp: string;
  isOutgoing: boolean;
}

export interface NoctilunHostApi {
  /**
   * Listen to core events like 'message.received', 'order.created', 'hotkey.pressed'.
   */
  on(event: 'message.received' | 'message.new', handler: (message: ChatMessage) => void): void;
  on(event: 'order.created' | 'order.status_changed', handler: (order: any) => void): void;
  on(event: 'hotkey.pressed', handler: (info: { hotkey: string }) => void): void;
  on(event: string, handler: (...args: any[]) => void): void;

  /**
   * Chat operations
   */
  chat: {
    getCurrent(): Promise<{ chatId: string; peer: string } | null>;
    getMessages(opts?: { limit?: number }): Promise<ChatMessage[]>;
    setDraft(text: string): Promise<void>;
    send(chatId: string, text: string): Promise<void>;
  };

  /**
   * Knowledge base operations
   */
  kb: {
    search(query: string): Promise<Array<{ text: string; source: string; score: number }>>;
    add(question: string, answer: string): Promise<void>;
  };

  /**
   * AI inference
   */
  ai: {
    complete(opts: { prompt: string; context?: any }): Promise<string>;
  };

  /**
   * UI Extension slots
   */
  ui: {
    open(slot: string, templatePath?: string): Promise<any>;
    mount(slot: string, componentTree: any): Promise<void>;
    toast(message: string, level?: 'info' | 'success' | 'warning' | 'error'): Promise<void>;
    close(slot: string): Promise<void>;
  };

  /**
   * Isolated Key-Value storage
   */
  storage: {
    get(key: string): Promise<string | null>;
    set(key: string, value: string): Promise<void>;
    delete?(key: string): Promise<void>;
  };

  /**
   * Native toast notifications
   */
  notify(title: string, body: string): Promise<void>;
}

declare global {
  const noc: NoctilunHostApi;
  const foxen: NoctilunHostApi; // Compatibility alias
}

export const noc: NoctilunHostApi = (typeof globalThis !== 'undefined' ? (globalThis as any).noc : null) as any;
