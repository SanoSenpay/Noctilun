/**
 * Noctilun Plugin SDK — Domain Types & Interfaces
 * Aligned with the official Noctilun specification (Rust + QuickJS host).
 */

export type EventName =
  | 'message.received'
  | 'message.new'
  | 'order.created'
  | 'order.status_changed'
  | 'chat.opened'
  | 'hotkey.pressed'
  | 'schedule.tick'
  | 'agent.draft_ready'
  | string;

export interface ChatMessage {
  id: string;
  chat_id: string;
  sender: string;
  text: string;
  timestamp: string;
  is_outgoing: boolean;
  is_system?: boolean;
  avatar_url?: string | null;
  badge?: string | null;
}

export interface ChatSummary {
  id: string;
  peer_username: string;
  last_message: string;
  unread: boolean;
  timestamp_str: string;
  peer_avatar_url?: string | null;
}

export interface FunPayOrder {
  id: string;
  title: string;
  buyer: string;
  price_rub: number;
  status: 'pending' | 'paid' | 'completed' | string;
  date: string;
  timestamp: number;
}

export interface KbFact {
  text: string;
  source: string;
  score: number;
}

export interface AiCompletionOptions {
  prompt: string;
  context?: string | KbFact[] | Record<string, any>;
  model?: string;
  temperature?: number;
  max_tokens?: number;
}

export interface ToastOptions {
  type?: 'info' | 'success' | 'warning' | 'error';
  durationMs?: number;
  action?: {
    label: string;
    actionId: string;
  };
}

export interface LicenseToken {
  plugin_id: string;
  buyer_id: string;
  features: string[];
  expires: string;
}

export interface LicenseVerification {
  valid: boolean;
  tier: 'free' | 'pro' | 'enterprise';
  features: string[];
  expires_at?: string;
  error?: string;
}

export type SlotType =
  | 'chat.input.banner'
  | 'chat.input.toolbar'
  | 'chat.message.action'
  | 'chat.sidebar.panel'
  | 'page'
  | 'window.floating'
  | 'window.dialog'
  | 'toast'
  | 'tray.menu'
  | 'settings.section';

export type WindowSize = 'S' | 'M' | 'L';
export type WindowPosition = 'center' | 'cursor' | 'bottom-sheet' | 'side-panel';
