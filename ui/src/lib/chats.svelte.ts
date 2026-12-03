import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { uiMode } from './ui-mode.svelte';
import { getAvatarSvg } from './avatars';
import { accountsStore } from './accounts.svelte';
import { toastStore } from './toast.svelte';

function getCachedChats(accId?: string): FunPayChatSummary[] {
  try {
    const id = accId || accountsStore.activeAccount?.id || accountsStore.activeAccountId;
    if (id) {
      const scoped = localStorage.getItem(`noctilun_cached_chats_${id}`);
      if (scoped) {
        const parsed = JSON.parse(scoped);
        if (Array.isArray(parsed) && parsed.length > 0) return parsed;
      }
    }
    const latest = localStorage.getItem('noctilun_cached_chats_latest');
    if (latest) {
      const parsed = JSON.parse(latest);
      if (Array.isArray(parsed) && parsed.length > 0) return parsed;
    }
    return [];
  } catch {
    return [];
  }
}

export interface FunPayChatSummary {
  id: string;
  peer_username: string;
  last_message: string;
  unread: boolean;
  timestamp_str: string;
  peer_avatar_url?: string | null;
}

export interface FunPayMessage {
  id: string;
  _uid?: string;
  chat_id: string;
  sender: string;
  text: string;
  timestamp: string;
  is_outgoing: boolean;
  image_url?: string | null;
  is_system?: boolean;
  is_autoreply?: boolean;
  avatar_url?: string | null;
  badge?: string | null;
}

export interface ChatDetails {
  messages: FunPayMessage[];
  peer_status: string;
  is_online: boolean;
  has_more_history?: boolean;
  oldest_message_id?: number | null;
}

export interface ChatHistoryPage {
  messages: FunPayMessage[];
  has_more: boolean;
  oldest_id?: number | null;
}

export interface SnapshotDelta {
  current_seq: number;
  events: Array<{ seq: number; topic: string; payload: any; timestamp_ms: number }>;
  truncated: boolean;
}

export function isSystemMessage(msg: { is_system?: boolean; sender?: string; text?: string; badge?: string | null }): boolean {
  if (msg.is_system) return true;
  const s = (msg.sender || '').toLowerCase().trim();
  const b = (msg.badge || '').toLowerCase().trim();

  // 1. FunPay official sender name or system/support badge
  if (
    s === 'funpay' ||
    b.includes('оповещение') ||
    b.includes('поддержка') ||
    b.includes('служба поддержки') ||
    b.includes('сотрудник') ||
    b.includes('модератор') ||
    b.includes('арбитраж') ||
    b.includes('система')
  ) {
    return true;
  }

  const clean = (msg.text || '')
    .replace(/\[([^\]]+)\]\([^\)]+\)/g, '$1')
    .replace(/\u00a0/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .toLowerCase();
  const hasOrderNum = clean.includes('#');

  // 2. Strict system event templates (handling markdown links, nbsp, and FunPay variations)
  if (
    hasOrderNum &&
    /(?:оплатил|paid|сплатив).*?заказ.*?#/i.test(clean)
  ) {
    return true;
  }

  if (
    hasOrderNum &&
    (/(?:подтвердил|confirmed|підтвердив).*?(?:выполнение|заказ).*?#/i.test(clean) ||
      clean.includes('отправил деньги продавцу'))
  ) {
    return true;
  }

  if (
    hasOrderNum &&
    /(?:написал|изменил|удалил|ответил на|given|left|updated|deleted).*?(?:отзыв|feedback|відгук).*?заказ.*?#/i.test(clean)
  ) {
    return true;
  }

  if (
    hasOrderNum &&
    /(?:вернул деньги|refunded|повернув гроші|возврат средств).*?#/i.test(clean)
  ) {
    return true;
  }

  if (
    /(?:уважаемые продавцы, не доверяйте|перед выполнением заказа всегда проверяйте)/i.test(clean)
  ) {
    return true;
  }

  if (
    /(?:funpay\.com\/discord\/channel|вы можете перейти в discord)/i.test(clean)
  ) {
    return true;
  }

  if (hasOrderNum && /(?:открыл спор|dispute|арбитраж).*?#/i.test(clean)) {
    return true;
  }

  return false;
}

export function isOutgoingMessage(msg: { is_outgoing?: boolean; sender?: string; is_system?: boolean }): boolean {
  if (isSystemMessage(msg)) return false;
  if (msg.is_outgoing === true) return true;
  const s = (msg.sender || '').replace(/\s+\d{1,4}[./\-:\s].*$/i, '').trim().toLowerCase();
  const active = (accountsStore.activeAccount?.username || '').trim().toLowerCase();
  if (s === 'вы' || s === 'me' || s === 'я') return true;
  // Exact username match only (never substring `includes`, which misattributes buyers like "alex_2" when active is "alex")
  if (active && s === active) return true;
  return false;
}

class ChatsStore {
  chats = $state<FunPayChatSummary[]>(getCachedChats());
  activeChatId = $state<string | null>(null);
  messages = $state<FunPayMessage[]>([]);
  activePeerStatus = $state('');
  activePeerOnline = $state(false);
  isLoadingChats = $state(false);
  isLoadingMessages = $state(false);
  isLoadingOlderMessages = $state(false);
  hasMoreHistory = $state(false);
  oldestMessageId = $state<number | null>(null);
  lastSeq = $state(0);

  private messagesCache = new Map<string, FunPayMessage[]>();
  private selectChatReqId = 0;
  private activePollTimer: any = null;
  private chatListPollTimer: any = null;
  private lastSilentRefreshAt = 0;
  private isSilentRefreshing = false;

  activeChat = $derived(
    this.chats.find((c) => c.id === this.activeChatId) ?? null
  );

  unreadCount = $derived(
    this.chats.filter((c) => c.unread).length
  );

  constructor() {
    this.chats = this.dedupeChats(this.chats);
    if (typeof window !== 'undefined') {
      this.init();
    }
  }

  private dedupeChats(list: FunPayChatSummary[]): FunPayChatSummary[] {
    const seen = new Set<string>();
    const out: FunPayChatSummary[] = [];
    for (const c of list || []) {
      if (!c?.id || seen.has(c.id)) continue;
      seen.add(c.id);
      out.push(c);
    }
    return out;
  }

  private dedupeMessages(list: FunPayMessage[]): FunPayMessage[] {
    const seenIds = new Set<string>();
    const seenUids = new Set<string>();
    const out: FunPayMessage[] = [];
    for (let i = 0; i < (list || []).length; i++) {
      const m = list[i];
      if (!m) continue;
      const key = (m.id || '').replace(/^message-/, '').trim() || `auto_${i}`;
      if (seenIds.has(key)) continue;
      seenIds.add(key);

      let uid = (m._uid || key).trim();
      if (!uid || seenUids.has(uid)) {
        uid = !seenUids.has(key) ? key : `${key}__${i}`;
      }
      seenUids.add(uid);
      out.push({ ...m, id: key, _uid: uid });
    }
    return out;
  }

  async init() {
    // 1. Register event listeners concurrently so startup doesn't stall and early events aren't missed
    const listenersReady = this.listenEvents();

    // 2. Immediately hydrate cached chats so user sees their dialogs on frame 0
    const cached = this.dedupeChats(getCachedChats());
    if (cached && cached.length > 0) {
      this.chats = cached;
      if (!this.activeChatId) {
        this.selectChat(cached[0].id);
      }
    }

    await listenersReady;

    // 3. Fetch latest live chats from FunPay in background
    await this.loadChats();
  }

  stopLivePolling() {
    if (this.activePollTimer) {
      clearInterval(this.activePollTimer);
      this.activePollTimer = null;
    }
    if (this.chatListPollTimer) {
      clearInterval(this.chatListPollTimer);
      this.chatListPollTimer = null;
    }
  }

  async loadChats() {
    try {
      this.isLoadingChats = true;
      const initialAccId = accountsStore.activeAccount?.id;
      const list = await invoke<FunPayChatSummary[]>('get_chats');

      const currentAccId = accountsStore.activeAccount?.id;
      // Only discard if user switched between two DIFFERENT valid accounts while loading
      if (initialAccId && currentAccId && initialAccId !== currentAccId) {
        return;
      }

      const effectiveAccId = currentAccId || initialAccId;

      if (list && list.length > 0) {
        this.chats = this.dedupeChats(list);
        try {
          if (effectiveAccId) {
            localStorage.setItem(`noctilun_cached_chats_${effectiveAccId}`, JSON.stringify(list));
          }
          localStorage.setItem('noctilun_cached_chats_latest', JSON.stringify(list));
        } catch {}
      } else if (list && list.length === 0 && this.chats.length === 0) {
        this.chats = [];
        if (effectiveAccId) {
          localStorage.removeItem(`noctilun_cached_chats_${effectiveAccId}`);
        }
      }

      if (this.chats.length > 0) {
        if (!this.activeChatId || !this.chats.some((c) => c.id === this.activeChatId)) {
          await this.selectChat(this.chats[0].id);
        }
      } else {
        this.activeChatId = null;
        this.messages = [];
      }
    } catch (e) {
      console.warn('Failed to load chats:', e);
    } finally {
      this.isLoadingChats = false;
    }
  }

  async refreshChatListSilently() {
    try {
      const initialAccId = accountsStore.activeAccount?.id;
      const list = await invoke<FunPayChatSummary[]>('get_chats');
      const currentAccId = accountsStore.activeAccount?.id;

      if (initialAccId && currentAccId && initialAccId !== currentAccId) {
        return;
      }

      const effectiveAccId = currentAccId || initialAccId;

      if (list && list.length > 0) {
        this.chats = this.dedupeChats(list);
        try {
          if (effectiveAccId) {
            localStorage.setItem(`noctilun_cached_chats_${effectiveAccId}`, JSON.stringify(list));
          }
          localStorage.setItem('noctilun_cached_chats_latest', JSON.stringify(list));
        } catch {}
      }
    } catch {
      // Background poll failure ignored
    }
  }

  private isSnippetRenderedInTail(snippet: string): boolean {
    const clean = snippet.trim().replace(/(?:\.\.\.|…)$/, '').replace(/\s+/g, ' ').trim().toLowerCase();
    if (!clean) return true;
    const isPhotoSnippet = clean.includes('фото') || clean.includes('изображ');
    const tail = this.messages.slice(-5);
    return tail.some((m) => {
      if (isPhotoSnippet && m.image_url) return true;
      const msgText = (m.text || '').replace(/\s+/g, ' ').trim().toLowerCase();
      return msgText.startsWith(clean);
    });
  }

  async refreshActiveChatMessagesSilently() {
    const chatId = this.activeChatId;
    if (!chatId || this.isSilentRefreshing) return;
    this.isSilentRefreshing = true;

    try {
      const res = await invoke<ChatDetails>('get_chat_history', { chatId });
      if (res && res.messages && this.activeChatId === chatId) {
        for (const m of res.messages) {
          const isSys = isSystemMessage(m);
          const isMine = isOutgoingMessage(m);
          const cleanSender = m.sender ? m.sender.replace(/\s+\d{1,2}[./-]\d{1,2}([./-]\d{2,4})?.*$/i, '').trim() : '';
          this.appendMessage({
            ...m,
            sender: isSys ? 'FunPay' : (cleanSender || m.sender),
            is_system: isSys,
            is_outgoing: isMine,
          });
        }
        const rawStatus = (res.peer_status || '').trim();
        this.activePeerOnline = Boolean(res.is_online);
        this.activePeerStatus = res.is_online ? 'В сети' : (rawStatus || 'Не в сети');
        if (!this.hasMoreHistory && res.has_more_history) {
          this.hasMoreHistory = true;
        }
        if (!this.oldestMessageId && res.oldest_message_id) {
          this.oldestMessageId = res.oldest_message_id;
        }

        const chat = this.chats.find((c) => c.id === chatId);
        if (chat) {
          chat.unread = false;
        }

        // Update cache as well
        this.messagesCache.set(chatId, [...this.messages]);
        try {
          localStorage.setItem(`noctilun_cached_msgs_${chatId}`, JSON.stringify(this.messages.slice(-150)));
        } catch {}
        this.syncActiveChatContext();
      }
    } catch (e) {
      console.warn('Silent active chat refresh failed:', e);
    } finally {
      this.isSilentRefreshing = false;
    }
  }

  private getStoredMessages(chatId: string): FunPayMessage[] {
    try {
      const raw = localStorage.getItem(`noctilun_cached_msgs_${chatId}`);
      if (raw) {
        const parsed = JSON.parse(raw);
        if (Array.isArray(parsed) && parsed.length > 0) return parsed;
      }
    } catch {}
    return [];
  }

  async selectChat(chatId: string) {
    const isSameChat = this.activeChatId === chatId;
    this.activeChatId = chatId;
    const reqId = ++this.selectChatReqId;

    if (this.activePollTimer) {
      clearInterval(this.activePollTimer);
      this.activePollTimer = null;
    }

    const alreadyHydrated = this.messagesCache.has(chatId);

    // Instant zero-frame display: immediately render full cached messages
    if (!isSameChat) {
      this.hasMoreHistory = false;
      this.oldestMessageId = null;

      const cached = this.dedupeMessages(this.messagesCache.get(chatId) || this.getStoredMessages(chatId));
      if (cached && cached.length > 0) {
        this.messages = [...cached];
        this.messagesCache.set(chatId, cached);
        this.isLoadingMessages = false;
        this.hasMoreHistory = true;
      } else {
        this.messages = [];
        this.isLoadingMessages = true;
      }
      this.syncActiveChatContext(!alreadyHydrated);
    }

    try {
      const res = await invoke<ChatDetails>('get_chat_history', { chatId });

      // Stale response check: ignore if user selected another chat while waiting
      if (this.selectChatReqId !== reqId || this.activeChatId !== chatId) {
        return;
      }

      const seenIds = new Set<string>();
      const seenSigs = new Set<string>();
      const unique: FunPayMessage[] = [];
      for (const m of res.messages || []) {
        const cleanId = (m.id || '').replace(/^message-/, '').trim() || `srv_${unique.length}`;
        const hasServerId = this.parseServerMsgId(cleanId) > 0;
        const isSys = isSystemMessage(m);
        const isMine = isOutgoingMessage(m);
        const cleanSender = m.sender ? m.sender.replace(/\s+\d{1,2}[./-]\d{1,2}([./-]\d{2,4})?.*$/i, '').trim() : '';
        const sig = isMine
          ? `outgoing_${(m.text || '').trim()}_${m.image_url || ''}_${(m.timestamp || '').trim()}`
          : `${isSys ? 'sys' : cleanSender}_${(m.text || '').trim()}_${(m.timestamp || '').trim()}_${m.image_url || ''}`;

        if (!seenIds.has(cleanId) && (hasServerId || !seenSigs.has(sig))) {
          seenIds.add(cleanId);
          if (!hasServerId) seenSigs.add(sig);
          unique.push({
            ...m,
            id: cleanId,
            sender: isSys ? 'FunPay' : (cleanSender || m.sender),
            is_system: isSys,
            is_outgoing: isMine,
          });
        }
      }

      const rawStatus = (res.peer_status || '').trim();
      this.activePeerOnline = Boolean(res.is_online);
      this.activePeerStatus = res.is_online ? 'В сети' : (rawStatus || 'Не в сети');
      this.hasMoreHistory = Boolean(res.has_more_history);
      this.oldestMessageId = res.oldest_message_id ?? null;

      // Reconcile server messages with any cached/older/in-flight messages cleanly while preserving unique `_uid` keys
      const prevById = new Map<string, string>();
      const usedUids = new Set<string>();
      for (const m of this.messages) {
        const clean = (m.id || '').replace(/^message-/, '').trim();
        if (clean && m._uid && !usedUids.has(m._uid)) {
          prevById.set(clean, m._uid);
          usedUids.add(m._uid);
        }
      }
      const uniqueWithUid = unique.map((u, idx) => {
        const clean = (u.id || '').replace(/^message-/, '').trim();
        let uid = prevById.get(clean) || u._uid || clean;
        if (!uid || usedUids.has(uid)) {
          uid = clean && !usedUids.has(clean) ? clean : `srv_${clean || idx}_${idx}`;
        }
        usedUids.add(uid);
        return { ...u, _uid: uid };
      });

      if (this.messages.length === 0) {
        this.messages = uniqueWithUid;
      } else {
        // Keep older loaded history (numeric ID < oldest in `unique`) and actively pending `temp_` sends,
        // while letting `unique` replace stale `fp_` / `msg_` placeholders cleanly.
        const serverIds = new Set(uniqueWithUid.map((m) => (m.id || '').replace(/^message-/, '').trim()));
        let minServerId = Number.MAX_SAFE_INTEGER;
        for (const m of uniqueWithUid) {
          const sid = this.parseServerMsgId(m.id);
          if (sid > 0 && sid < minServerId) minServerId = sid;
        }
        const olderOrPending = this.messages.filter((m) => {
          const id = (m.id || '').replace(/^message-/, '').trim();
          if (serverIds.has(id)) return false;
          if (id.startsWith('temp_')) return true;
          const sid = this.parseServerMsgId(id);
          return sid > 0 && sid < minServerId;
        });
        this.messages = [...olderOrPending, ...uniqueWithUid];
      }
      this.sortMessages();
      this.isLoadingMessages = false;
      this.syncActiveChatContext(false);

      // Update full cache
      this.messagesCache.set(chatId, this.messages);
      try {
        localStorage.setItem(`noctilun_cached_msgs_${chatId}`, JSON.stringify(this.messages.slice(-150)));
      } catch {}

      // Mark chat as read locally
      const chat = this.chats.find((c) => c.id === chatId);
      if (chat) {
        chat.unread = false;
      }
    } catch (e) {
      console.warn('Failed to load chat history:', e);
      if (this.selectChatReqId === reqId) {
        if (!this.messagesCache.has(chatId)) {
          this.messages = [];
        }
        this.syncActiveChatContext(false);
      }
    } finally {
      if (this.selectChatReqId === reqId) {
        this.isLoadingMessages = false;
      }
    }
  }

  /**
   * Returns positive numeric FunPay server ID if `id` is a real server message ID,
   * or 0 for local/synthetic IDs (`fp_...`, `temp_...`, `msg_...`).
   */
  private parseServerMsgId(id?: string): number {
    const clean = (id || '').replace(/^message-/, '').trim();
    if (!/^\d+$/.test(clean)) return 0;
    const num = Number(clean);
    return Number.isSafeInteger(num) && num > 0 ? num : 0;
  }

  private parseLocalTs(id?: string): number {
    const m = (id || '').match(/^(?:temp|fp|msg)_(\d+)/);
    return m ? Number(m[1]) : 0;
  }

  /**
   * Strictly keeps all conversation messages sorted in ascending chronological order by ID.
   */
  sortMessages() {
    this.messages = this.dedupeMessages(this.messages);
    this.messages.sort((a, b) => {
      const srvA = this.parseServerMsgId(a.id);
      const srvB = this.parseServerMsgId(b.id);
      if (srvA > 0 && srvB > 0) {
        return srvA - srvB;
      }
      if (srvA > 0 && srvB === 0) return -1;
      if (srvA === 0 && srvB > 0) return 1;
      return this.parseLocalTs(a.id) - this.parseLocalTs(b.id);
    });
  }

  /**
   * Synchronizes active chat context to backend runner poller for zero-latency unified updates.
   */
  syncActiveChatContext(isHydrating = false) {
    const chatId = this.activeChatId;
    if (!chatId) {
      invoke('set_active_chat_context', { chatId: null, lastMessageId: null, isHydrating: false }).catch(() => {});
      return;
    }

    let maxId = 0;
    for (const m of this.messages) {
      const num = this.parseServerMsgId(m.id);
      if (num > maxId) {
        maxId = num;
      }
    }

    invoke('set_active_chat_context', {
      chatId,
      lastMessageId: maxId > 0 ? maxId : null,
      isHydrating,
    }).catch(() => {});
  }

  /**
   * Prepends older historical messages to the conversation, preserving chronological order and avoiding duplicates.
   * Returns the count of newly prepended messages.
   */
  prependMessages(olderMsgs: FunPayMessage[]): number {
    if (!olderMsgs || olderMsgs.length === 0) return 0;

    const seenIds = new Set<string>();
    const seenSigs = new Set<string>();
    for (const m of this.messages) {
      const cleanId = (m.id || '').replace(/^message-/, '').trim();
      if (cleanId) seenIds.add(cleanId);

      const isSys = isSystemMessage(m);
      const isMine = isOutgoingMessage(m);
      const cleanSender = m.sender ? m.sender.replace(/\s+\d{1,2}[./-]\d{1,2}([./-]\d{2,4})?.*$/i, '').trim() : '';
      const sig = isMine
        ? `outgoing_${(m.text || '').trim()}_${m.image_url || ''}_${(m.timestamp || '').trim()}`
        : `${isSys ? 'sys' : cleanSender}_${(m.text || '').trim()}_${(m.timestamp || '').trim()}_${m.image_url || ''}`;
      seenSigs.add(sig);
    }

    const uniqueToPrepend: FunPayMessage[] = [];
    for (const m of olderMsgs) {
      const cleanId = (m.id || '').replace(/^message-/, '').trim();
      const hasServerId = this.parseServerMsgId(cleanId) > 0;
      const isSys = isSystemMessage(m);
      const isMine = isOutgoingMessage(m);
      const cleanSender = m.sender ? m.sender.replace(/\s+\d{1,2}[./-]\d{1,2}([./-]\d{2,4})?.*$/i, '').trim() : '';
      const sig = isMine
        ? `outgoing_${(m.text || '').trim()}_${m.image_url || ''}_${(m.timestamp || '').trim()}`
        : `${isSys ? 'sys' : cleanSender}_${(m.text || '').trim()}_${(m.timestamp || '').trim()}_${m.image_url || ''}`;

      if ((!cleanId || !seenIds.has(cleanId)) && (hasServerId || !seenSigs.has(sig))) {
        if (cleanId) seenIds.add(cleanId);
        if (!hasServerId) seenSigs.add(sig);
        uniqueToPrepend.push({
          ...m,
          id: cleanId || m.id,
          sender: isSys ? 'FunPay' : (cleanSender || m.sender),
          is_system: isSys,
          is_outgoing: isMine,
        });
      }
    }

    if (uniqueToPrepend.length === 0) return 0;

    this.messages = [...uniqueToPrepend, ...this.messages];
    this.sortMessages();

    if (this.activeChatId) {
      this.messagesCache.set(this.activeChatId, [...this.messages]);
      try {
        localStorage.setItem(`noctilun_cached_msgs_${this.activeChatId}`, JSON.stringify(this.messages.slice(-150)));
      } catch {}
    }

    this.syncActiveChatContext();
    return uniqueToPrepend.length;
  }

  /**
   * Fetches the previous chunk of older messages from FunPay /chat/history endpoint.
   */
  async loadOlderMessages(): Promise<number> {
    const chatId = this.activeChatId;
    if (!chatId || this.isLoadingOlderMessages || !this.hasMoreHistory) {
      return 0;
    }

    this.isLoadingOlderMessages = true;
    try {
      let minId = this.oldestMessageId;
      for (const m of this.messages) {
        const num = this.parseServerMsgId(m.id);
        if (num > 0) {
          if (minId === null || minId === undefined || num < minId) {
            minId = num;
          }
        }
      }

      const page = await invoke<ChatHistoryPage>('get_older_chat_messages', {
        chatId,
        lastMessageId: minId ?? null,
      });

      if (this.activeChatId !== chatId) return 0;

      this.hasMoreHistory = page.has_more;
      if (page.oldest_id) {
        this.oldestMessageId = page.oldest_id;
      }

      if (page.messages && page.messages.length > 0) {
        const addedCount = this.prependMessages(page.messages);
        return addedCount;
      } else {
        this.hasMoreHistory = false;
        return 0;
      }
    } catch (e) {
      console.warn('Failed to load older messages:', e);
      return 0;
    } finally {
      this.isLoadingOlderMessages = false;
    }
  }

  /**
   * Safely appends a message to the active conversation, guaranteeing no duplicate keys.
   */
  appendMessage(msg: FunPayMessage) {
    if (!msg || msg.chat_id !== this.activeChatId) return;

    const rawId = (msg.id || '').replace(/^message-/, '').trim();
    if (rawId) msg.id = rawId;

    const msgIsOutgoing = isOutgoingMessage(msg);
    const msgText = (msg.text || '').trim();
    const msgImg = msg.image_url || '';
    const msgCleanSender = (msg.sender || '').replace(/\s+\d{1,4}[./\-:\s].*$/i, '').trim().toLowerCase();

    const rawSrvId = this.parseServerMsgId(rawId);

    // Check duplicate by ID, or by content signature ONLY when at least one side is a local synthetic placeholder
    const existingIndex = this.messages.findIndex((m) => {
      const mId = (m.id || '').replace(/^message-/, '').trim();
      if (mId && rawId && mId === rawId) return true;

      const mSrvId = this.parseServerMsgId(mId);
      if (mSrvId > 0 && rawSrvId > 0) return false;

      const mText = (m.text || '').trim();
      const mImg = m.image_url || '';
      if (mText !== msgText || mImg !== msgImg) return false;

      const mIsOutgoing = isOutgoingMessage(m);
      if (msgIsOutgoing && mIsOutgoing) return true;
      if (m.is_system && msg.is_system) return true;

      const mCleanSender = (m.sender || '').replace(/\s+\d{1,4}[./\-:\s].*$/i, '').trim().toLowerCase();
      if (mCleanSender === msgCleanSender) return true;

      return false;
    });

    if (existingIndex !== -1) {
      const existing = this.messages[existingIndex];
      const isSynthetic = !msg.id || msg.id.startsWith('preview_') || msg.id.startsWith('msg_') || msg.id.startsWith('fp_') || msg.id.startsWith('mock_');
      if (!isSynthetic && existing.id !== msg.id) {
        existing.id = msg.id;
      }
      if (msg.timestamp && msg.timestamp !== 'Только что' && msg.timestamp !== 'Недавно') {
        existing.timestamp = msg.timestamp;
      }
      if (msg.image_url && !existing.image_url) {
        existing.image_url = msg.image_url;
      }
      if (!isSynthetic) {
        existing.is_outgoing = msgIsOutgoing;
        if (msg.sender && msg.sender !== 'Собеседник' && msg.sender !== 'Покупатель') {
          existing.sender = msg.sender;
        }
      } else if (msgIsOutgoing) {
        existing.is_outgoing = true;
      }
      this.sortMessages();
      return;
    }

    if (!msg.id) {
      msg.id = `msg_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;
    }
    if (!msg._uid || this.messages.some((m) => (m._uid || m.id) === msg._uid)) {
      const candidate = msg.id;
      msg._uid = this.messages.some((m) => (m._uid || m.id) === candidate)
        ? `${candidate}_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`
        : candidate;
    }

    msg.is_outgoing = msgIsOutgoing;
    this.messages.push(msg);
    this.sortMessages();

    if (this.activeChatId) {
      this.messagesCache.set(this.activeChatId, [...this.messages]);
    }
  }

  async sendMessage(
    text: string,
    imageBytes?: number[] | Uint8Array | null,
    imageName?: string | null,
    previewUrl?: string
  ) {
    const hasImage = Boolean(imageBytes && imageBytes.length > 0);
    const cleanText = text.trim();
    if (!this.activeChatId || (!cleanText && !hasImage)) return;

    const chatId = this.activeChatId;
    const tempId = `temp_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;
    const myUsername = accountsStore.activeAccount?.username || 'Вы';
    const nowTime = new Date().toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' });

    // 1. Instant optimistic UI feedback (0ms latency!)
    const optimisticMsg: FunPayMessage = {
      id: tempId,
      _uid: tempId,
      chat_id: chatId,
      sender: myUsername,
      text: cleanText || (hasImage ? '[Изображение]' : ''),
      timestamp: nowTime,
      is_outgoing: true,
      image_url: previewUrl || null,
      is_system: false,
      is_autoreply: false,
    };
    this.appendMessage(optimisticMsg);

    // 2. Instantly update sidebar snippet
    const chat = this.chats.find((c) => c.id === chatId);
    if (chat) {
      chat.last_message = optimisticMsg.text;
      chat.timestamp_str = nowTime;
    }

    try {
      const bytesParam = hasImage ? Array.from(imageBytes!) : null;
      const sentMsg = await invoke<FunPayMessage>('send_chat_message', {
        chatId,
        text: cleanText,
        imageBytes: bytesParam,
        imageName: imageName || null,
      });

      // 3. Confirm with real server message
      if (sentMsg && sentMsg.id) {
        sentMsg.is_outgoing = true;
        sentMsg.sender = myUsername;
        if (previewUrl && !sentMsg.image_url) {
          sentMsg.image_url = previewUrl;
        }

        const idx = this.messages.findIndex((m) => m.id === tempId);
        if (idx !== -1) {
          this.messages[idx] = {
            ...this.messages[idx],
            ...sentMsg,
            id: sentMsg.id,
            _uid: this.messages[idx]._uid || tempId,
            is_outgoing: true,
            sender: myUsername,
          };
          this.sortMessages();
        } else {
          this.appendMessage(sentMsg);
        }
      }
      this.syncActiveChatContext();
    } catch (e) {
      console.error('Failed to send message:', e);
      toastStore.error('Ошибка отправки: ' + (e as any)?.toString());
      throw e;
    }
  }

  /**
   * Snapshot catch-up delta for returning from Lite/Hidden mode.
   * Fetches missed events in a single batch without waking WebView on every poll.
   */
  async syncSnapshotDelta() {
    try {
      const delta = await invoke<SnapshotDelta>('get_snapshot', { sinceSeq: this.lastSeq });
      if (delta.current_seq > this.lastSeq) {
        this.lastSeq = delta.current_seq;

        // If there were chat events, refresh chat list
        const hasChatEvents = delta.events.some((ev) => ev.topic.startsWith('chat://'));
        if (hasChatEvents) {
          await this.loadChats();
          if (this.activeChatId) {
            await this.selectChat(this.activeChatId);
          }
        }
      }
    } catch (e) {
      console.warn('Failed to sync snapshot delta:', e);
    }
  }

  private async listenEvents() {
    try {
      // Live sidebar chat updates from backend unified runner
      await listen('chats://updated', async (ev: any) => {
        const rawList = ev.payload as FunPayChatSummary[];
        const list = Array.isArray(rawList) ? this.dedupeChats(rawList) : [];
        if (list.length > 0) {
          const activeId = this.activeChatId;
          const prevActive = activeId ? this.chats.find((c) => c.id === activeId) : null;
          const nextActive = activeId ? list.find((c) => c.id === activeId) : null;

          this.chats = list;
          try {
            const accId = accountsStore.activeAccount?.id;
            if (accId) {
              localStorage.setItem(`noctilun_cached_chats_${accId}`, JSON.stringify(list));
            }
            localStorage.setItem('noctilun_cached_chats_latest', JSON.stringify(list));
          } catch {}

          // Guarantee: if sidebar preview for active chat isn't rendered in the open dialog yet (or header status never resolved), pull latest messages
          if (nextActive && activeId) {
            const prevSnippet = (prevActive?.last_message || '').trim();
            const nextSnippet = (nextActive.last_message || '').trim();
            const snippetMissing = Boolean(nextSnippet) && !this.isSnippetRenderedInTail(nextSnippet);
            const statusMissing = !this.activePeerStatus;

            const shouldPull =
              snippetMissing ||
              statusMissing ||
              (Boolean(nextActive.unread) && nextSnippet !== prevSnippet);

            if (shouldPull && !this.isSilentRefreshing && Date.now() - this.lastSilentRefreshAt > 1200) {
              this.lastSilentRefreshAt = Date.now();
              this.refreshActiveChatMessagesSilently();
            }
          }
        }
      });

      // Live message pushes for open conversation directly from runner
      await listen('chat://message', async (ev: any) => {
        const msg = ev.payload as FunPayMessage;
        if (!msg) return;

        const isSys = isSystemMessage(msg);
        const cleanSender = msg.sender ? msg.sender.replace(/\s+\d{1,2}[./-]\d{1,2}([./-]\d{2,4})?.*$/i, '').trim() : '';
        const myUsername = (accountsStore.activeAccount?.username || '').trim().toLowerCase();
        const isMine = !isSys && (
          msg.is_outgoing ||
          cleanSender.toLowerCase() === 'вы' ||
          cleanSender.toLowerCase() === 'me' ||
          (myUsername.length > 0 && cleanSender.toLowerCase() === myUsername)
        );

        const formattedMsg: FunPayMessage = {
          ...msg,
          sender: isSys ? 'FunPay' : (cleanSender || msg.sender),
          is_system: isSys,
          is_outgoing: isMine,
        };

        if (msg.chat_id === this.activeChatId) {
          this.appendMessage(formattedMsg);
          this.syncActiveChatContext();
          if (!isMine && !isSys) {
            this.activePeerOnline = true;
            this.activePeerStatus = 'В сети';
          }
        }

        const previewText = msg.text || (msg.image_url ? '[Фотография]' : '');

        // Update preview in list or insert new chat immediately
        const chat = this.chats.find((c) => c.id === msg.chat_id);
        if (chat) {
          chat.last_message = previewText;
          if (msg.timestamp) {
            chat.timestamp_str = msg.timestamp;
          }
          if (msg.chat_id !== this.activeChatId && !isMine) {
            chat.unread = true;
          }
        } else {
          // New conversation created by buyer
          this.chats = [
            {
              id: msg.chat_id,
              peer_username: cleanSender || msg.sender,
              last_message: previewText,
              unread: msg.chat_id !== this.activeChatId,
              timestamp_str: msg.timestamp || '',
              peer_avatar_url: null,
            },
            ...this.chats,
          ];
        }
      });

      // Non-blocking peer presence updates resolved from FunPay chat header or live activity
      await listen('chat://peer_status', (ev: any) => {
        const p = ev?.payload as { chat_id?: string; peer_status?: string; is_online?: boolean } | null;
        if (!p || p.chat_id !== this.activeChatId) return;
        const isOnline = Boolean(p.is_online);
        const raw = (p.peer_status || '').trim();
        this.activePeerOnline = isOnline;
        this.activePeerStatus = isOnline ? 'В сети' : (raw || 'Не в сети');
      });

      await listen('account://active_changed', async (ev: any) => {
        const newAccountId = ev?.payload as string;
        this.messages = [];
        this.messagesCache.clear();
        this.activeChatId = null;
        this.chats = getCachedChats(newAccountId);
        await this.loadChats();
      });

      await listen('account://updated', async () => {
        await this.loadChats();
      });

      // When window transitions from Lite back to Active, fetch missed snapshot batch
      window.addEventListener('focus', () => {
        this.syncSnapshotDelta();
      });
    } catch (e) {
      // Not in Tauri environment
    }
  }
}

export const chatsStore = new ChatsStore();
