<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { chatsStore, isOutgoingMessage, type FunPayMessage, type FunPayChatSummary } from '../lib/chats.svelte';
  import { accountsStore } from '../lib/accounts.svelte';
  import { aiBridge, AI_ASSISTANT_SYSTEM_PROMPT } from '../lib/ai-bridge';
  import { getAvatarSvg } from '../lib/avatars';
  import { toastStore } from '../lib/toast.svelte';
  import { renderMarkdown } from '../lib/markdown';
  import { foxenEffects } from '../lib/foxenEffects.svelte';
  import { statsStore } from '../lib/stats.svelte';
  import Avatar from '../components/Avatar.svelte';
  import FoxenNickname from '../components/FoxenNickname.svelte';
  import {
    Search,
    SlidersHorizontal,
    MoreHorizontal,
    Paperclip,
    Sticker,
    Send,
    Bot,
    Check,
    CheckCheck,
    X,
    ShieldCheck,
    ChevronRight,
    ChevronUp,
    ChevronDown,
    Link,
    KeyRound,
    MessageSquare,
    Loader2,
    Eye,
    EyeOff,
    Pencil,
    History,
    Clock,
    Pin,
    PinOff,
    Tag,
    StickyNote,
    ShoppingBag,
    RefreshCw,
    ExternalLink,
    Copy,
    User,
    RotateCcw,
    PanelRight,
  } from '@lucide/svelte';
  import { tick } from 'svelte';
  import ImagePreviewModal from '../components/ImagePreviewModal.svelte';
  import ImageEditorModal from '../components/ImageEditorModal.svelte';
  import UserProfileModal from '../components/UserProfileModal.svelte';
  import PeerInfoSidebar from '../components/PeerInfoSidebar.svelte';

  let isPeerProfileModalOpen = $state(false);
  let profileModalChat = $state<FunPayChatSummary | null>(null);

  // Foxen-inspired out-of-the-box chat tools (in-chat search, pinning, labels, peer notes, buyer orders, hiding, context menu, privacy blur)
  const LS_PINNED_CHATS = 'noctilun_pinned_chats_v1';
  const LS_CHAT_LABELS = 'noctilun_chat_labels_v1';
  const LS_CHAT_NOTES = 'noctilun_chat_notes_v1';
  const LS_HIDDEN_CHATS = 'noctilun_hidden_chats_v1';
  const LS_CHAT_LIST_SETTINGS = 'noctilun_chat_list_settings_v1';
  const LS_CHAT_TAG_CATALOG = 'noctilun_chat_tag_catalog_v1';

  interface ChatListSettings {
    blurInactiveChats: boolean;
    showHiddenChats: boolean;
    compactChatList: boolean;
  }

  interface ChatTagDef {
    id: string;
    name: string;
    color: string;
  }

  const DEFAULT_CHAT_LIST_SETTINGS: ChatListSettings = {
    blurInactiveChats: false,
    showHiddenChats: false,
    compactChatList: false,
  };

  const DEFAULT_CHAT_LABELS: ChatTagDef[] = [
    { id: 'regular', name: 'Постоянный', color: '#22c55e' },
    { id: 'vip', name: 'VIP', color: '#a855f7' },
    { id: 'warn', name: 'Осторожно', color: '#f59e0b' },
    { id: 'scam', name: 'Мошенник', color: '#ef4444' },
  ];

  function readJsonStorage<T>(key: string, fallback: T): T {
    if (typeof window === 'undefined' || !window.localStorage) return fallback;
    try {
      const raw = localStorage.getItem(key);
      if (!raw) return fallback;
      const parsed = JSON.parse(raw);
      return parsed ?? fallback;
    } catch {
      return fallback;
    }
  }

  function writeJsonStorage(key: string, value: unknown) {
    if (typeof window === 'undefined' || !window.localStorage) return;
    try {
      localStorage.setItem(key, JSON.stringify(value));
    } catch {}
  }

  let pinnedChats = $state<Record<string, number>>(readJsonStorage(LS_PINNED_CHATS, {}));
  let chatLabels = $state<Record<string, { id?: string; name: string; color: string }>>(
    readJsonStorage(LS_CHAT_LABELS, {})
  );
  let chatTagCatalog = $state<ChatTagDef[]>(
    readJsonStorage<ChatTagDef[]>(LS_CHAT_TAG_CATALOG, DEFAULT_CHAT_LABELS)
  );
  let peerNotes = $state<Record<string, string>>(readJsonStorage(LS_CHAT_NOTES, {}));
  let hiddenChatIds = $state<string[]>(readJsonStorage(LS_HIDDEN_CHATS, []));
  let chatListFilter = $state<'all' | 'unread' | 'pinned'>('all');
  let chatListSettings = $state<ChatListSettings>({
    ...DEFAULT_CHAT_LIST_SETTINGS,
    ...readJsonStorage<Partial<ChatListSettings>>(LS_CHAT_LIST_SETTINGS, {}),
  });

  let isChatListSettingsOpen = $state(false);
  let chatListSettingsBtnEl = $state<HTMLButtonElement | null>(null);
  let settingsPopoverEl = $state<HTMLElement | null>(null);

  let contextMenuChat = $state<FunPayChatSummary | null>(null);
  let contextAnchorEl = $state<HTMLElement | null>(null);
  let contextMenuEl = $state<HTMLElement | null>(null);
  let contextMenuGroupEl = $state<HTMLElement | null>(null);
  let contextTriggerWasKeyboard = false;
  let contextTriggerPrevFocus: HTMLElement | null = null;

  let isInChatSearchOpen = $state(false);
  let inChatSearchQuery = $state('');
  let inChatMatchIndex = $state(0);
  let inChatSearchInputEl = $state<HTMLInputElement | null>(null);

  const LS_PEER_SIDEBAR_OPEN = 'noctilun_peer_sidebar_open_v1';
  let isPeerSidebarOpen = $state<boolean>(readJsonStorage(LS_PEER_SIDEBAR_OPEN, true));

  let isHeaderMenuOpen = $state(false);
  let headerMenuBtnEl = $state<HTMLButtonElement | null>(null);
  let headerMenuEl = $state<HTMLElement | null>(null);
  let isPeerNoteOpen = $state(false);
  let peerNoteDraft = $state('');
  let isBuyerOrdersOpen = $state(false);

  const supportsNativeFocusGroup =
    typeof HTMLElement !== 'undefined' && 'focusGroup' in HTMLElement.prototype;

  function togglePeerSidebar() {
    isPeerSidebarOpen = !isPeerSidebarOpen;
    writeJsonStorage(LS_PEER_SIDEBAR_OPEN, isPeerSidebarOpen);
  }

  function saveChatListSettings() {
    writeJsonStorage(LS_CHAT_LIST_SETTINGS, chatListSettings);
  }

  function toggleChatListSetting(key: keyof ChatListSettings) {
    chatListSettings = { ...chatListSettings, [key]: !chatListSettings[key] };
    saveChatListSettings();
  }

  const hasActiveListSettings = $derived(
    chatListFilter !== 'all' ||
      chatListSettings.blurInactiveChats ||
      chatListSettings.showHiddenChats ||
      chatListSettings.compactChatList
  );

  function closeAllChatPopovers() {
    isHeaderMenuOpen = false;
    try {
      if (headerMenuEl?.matches(':popover-open')) {
        headerMenuEl.hidePopover();
      }
    } catch {}
    try {
      if (contextMenuEl?.matches(':popover-open')) {
        contextMenuEl.hidePopover();
      }
    } catch {}
  }

  function handleHeaderMenuToggle(e: Event) {
    const toggleEv = e as ToggleEvent;
    isHeaderMenuOpen = toggleEv.newState === 'open';
    if (isHeaderMenuOpen && headerMenuEl && headerMenuBtnEl && !CSS.supports('position-area', 'block-end')) {
      const rect = headerMenuBtnEl.getBoundingClientRect();
      clampFixedPopoverPosition(headerMenuEl, rect.right - 252, rect.bottom + 8);
    }
  }

  function getPeerStorageKey(chat?: FunPayChatSummary | null): string {
    if (!chat) return '';
    return cleanNickname(chat.peer_username).toLowerCase() || chat.id;
  }

  function getLabelForChat(chat?: FunPayChatSummary | null): { id?: string; name: string; color: string } | null {
    if (!chat) return null;
    const peerKey = getPeerStorageKey(chat);
    return chatLabels[chat.id] || (peerKey ? chatLabels[peerKey] : null) || null;
  }

  function setLabelForChat(
    chat: FunPayChatSummary | null | undefined,
    label: { id?: string; name: string; color: string } | null
  ) {
    if (!chat) return;
    const peerKey = getPeerStorageKey(chat);
    const next = { ...chatLabels };
    if (label) {
      next[chat.id] = label;
      if (peerKey) next[peerKey] = label;
      toastStore.success(`Метка «${label.name}» установлена`, 'Метка чата');
    } else {
      delete next[chat.id];
      if (peerKey) delete next[peerKey];
      toastStore.info('Метка снята', 'Метка чата');
    }
    chatLabels = next;
    writeJsonStorage(LS_CHAT_LABELS, next);
  }

  function updateTagCatalog(
    nextCatalog: ChatTagDef[],
    renamedFrom?: { oldName: string; nextTag: ChatTagDef },
    deletedName?: string
  ) {
    chatTagCatalog = nextCatalog;
    writeJsonStorage(LS_CHAT_TAG_CATALOG, nextCatalog);

    if (!renamedFrom && !deletedName) return;
    const nextLabels = { ...chatLabels };
    let changed = false;
    for (const [key, val] of Object.entries(nextLabels)) {
      if (renamedFrom && (val.id === renamedFrom.nextTag.id || val.name === renamedFrom.oldName)) {
        nextLabels[key] = {
          id: renamedFrom.nextTag.id,
          name: renamedFrom.nextTag.name,
          color: renamedFrom.nextTag.color,
        };
        changed = true;
      } else if (deletedName && val.name === deletedName) {
        delete nextLabels[key];
        changed = true;
      }
    }
    if (changed) {
      chatLabels = nextLabels;
      writeJsonStorage(LS_CHAT_LABELS, nextLabels);
    }
  }

  function openExternalLink(url: string) {
    if (!url) return;
    invoke('open_external_url', { url }).catch(() => window.open(url, '_blank'));
  }

  function togglePinChat(chat: FunPayChatSummary | null | undefined) {
    if (!chat) return;
    const next = { ...pinnedChats };
    if (next[chat.id]) {
      delete next[chat.id];
      toastStore.info('Диалог откреплён', 'Чаты');
    } else {
      next[chat.id] = Date.now();
      toastStore.success('Диалог закреплён вверху списка', 'Чаты');
    }
    pinnedChats = next;
    writeJsonStorage(LS_PINNED_CHATS, next);
    closeAllChatPopovers();
  }

  function toggleHideChat(chat: FunPayChatSummary | null | undefined) {
    if (!chat) return;
    const currentlyHidden = hiddenChatIds.includes(chat.id);
    if (currentlyHidden) {
      hiddenChatIds = hiddenChatIds.filter((id) => id !== chat.id);
      writeJsonStorage(LS_HIDDEN_CHATS, hiddenChatIds);
      toastStore.success('Диалог возвращён в список', 'Чаты');
    } else {
      hiddenChatIds = [...hiddenChatIds, chat.id];
      writeJsonStorage(LS_HIDDEN_CHATS, hiddenChatIds);
      if (chatsStore.activeChatId === chat.id && !chatListSettings.showHiddenChats) {
        const nextVisible = chatsStore.chats.find((c) => !hiddenChatIds.includes(c.id));
        if (nextVisible) {
          chatsStore.selectChat(nextVisible.id);
        } else {
          chatsStore.activeChatId = null;
        }
      }
      toastStore.info('Диалог скрыт из списка (можно вернуть в настройках или внизу списка)', 'Чаты');
    }
    closeAllChatPopovers();
  }

  function restoreHiddenChats() {
    hiddenChatIds = [];
    writeJsonStorage(LS_HIDDEN_CHATS, []);
    toastStore.success('Скрытые диалоги восстановлены', 'Чаты');
  }

  function markChatReadLocally(chat: FunPayChatSummary | null | undefined) {
    if (!chat) return;
    chat.unread = false;
    closeAllChatPopovers();
  }

  async function copyPeerUsername(chat: FunPayChatSummary | null | undefined) {
    if (!chat) return;
    const nick = cleanNickname(chat.peer_username) || chat.peer_username;
    closeAllChatPopovers();
    try {
      await navigator.clipboard.writeText(nick);
      toastStore.success(`Никнейм «${nick}» скопирован`, 'Чаты');
    } catch {}
  }

  function openProfileForChat(chat: FunPayChatSummary | null | undefined) {
    if (!chat) return;
    closeAllChatPopovers();
    profileModalChat = chat;
    isPeerProfileModalOpen = true;
  }

  function openChatOnFunPay(chat: FunPayChatSummary | null | undefined) {
    closeAllChatPopovers();
    if (!chat?.id) return;
    const url = `https://funpay.com/chat/?node=${encodeURIComponent(chat.id)}`;
    invoke('open_external_url', { url }).catch(() => window.open(url, '_blank'));
  }

  async function openNoteForChat(chat: FunPayChatSummary | null | undefined) {
    if (!chat) return;
    closeAllChatPopovers();
    if (chatsStore.activeChatId !== chat.id) {
      await chatsStore.selectChat(chat.id);
    }
    const key = getPeerStorageKey(chat);
    peerNoteDraft = key ? (peerNotes[key] || '') : '';
    isPeerNoteOpen = true;
  }

  async function openOrdersForChat(chat: FunPayChatSummary | null | undefined) {
    if (!chat) return;
    closeAllChatPopovers();
    if (chatsStore.activeChatId !== chat.id) {
      await chatsStore.selectChat(chat.id);
    }
    isBuyerOrdersOpen = true;
  }

  function clampFixedPopoverPosition(el: HTMLElement | null, x: number, y: number) {
    if (!el) return;
    el.style.left = `${Math.max(8, x)}px`;
    el.style.top = `${Math.max(8, y)}px`;
    requestAnimationFrame(() => {
      if (!el.matches(':popover-open')) return;
      const rect = el.getBoundingClientRect();
      const vw = window.innerWidth;
      const vh = window.innerHeight;
      const clampedX = Math.max(8, Math.min(x, vw - rect.width - 8));
      const clampedY = Math.max(8, Math.min(y, vh - rect.height - 8));
      el.style.left = `${clampedX}px`;
      el.style.top = `${clampedY}px`;
    });
  }

  async function openChatContextMenu(e: MouseEvent, chat: FunPayChatSummary) {
    e.preventDefault();
    e.stopPropagation();

    const triggerEl = e.currentTarget as HTMLElement | null;
    const isKeyboardOrigin = e.clientX === 0 && e.clientY === 0;
    let x = e.clientX;
    let y = e.clientY;
    if (isKeyboardOrigin && triggerEl) {
      const rect = triggerEl.getBoundingClientRect();
      x = rect.left + Math.min(rect.width * 0.5, 120);
      y = rect.top + rect.height * 0.65;
    }

    contextTriggerWasKeyboard = isKeyboardOrigin;
    contextTriggerPrevFocus = document.activeElement instanceof HTMLElement ? document.activeElement : triggerEl;
    contextMenuChat = chat;
    await tick();

    if (contextAnchorEl) {
      contextAnchorEl.style.left = `${x}px`;
      contextAnchorEl.style.top = `${y}px`;
    }

    if (contextMenuEl && typeof contextMenuEl.showPopover === 'function') {
      try {
        if (!CSS.supports('position-area', 'block-end')) {
          clampFixedPopoverPosition(contextMenuEl, x, y);
        }
        (contextMenuEl as any).showPopover({ source: contextAnchorEl || triggerEl || undefined });
      } catch {
        try {
          contextMenuEl.showPopover();
          clampFixedPopoverPosition(contextMenuEl, x, y);
        } catch {}
      }
    }
  }

  function handleContextMenuToggle(e: Event) {
    const toggleEv = e as ToggleEvent;
    if (toggleEv.newState === 'open') {
      if (contextTriggerWasKeyboard) {
        requestAnimationFrame(() => {
          const firstItem = contextMenuGroupEl?.querySelector<HTMLButtonElement>('button:not(:disabled)');
          firstItem?.focus({ preventScroll: true });
        });
      }
    } else {
      const shouldRestore = contextTriggerWasKeyboard;
      const restoreTarget = contextTriggerPrevFocus;
      contextMenuChat = null;
      contextTriggerWasKeyboard = false;
      contextTriggerPrevFocus = null;
      if (shouldRestore && restoreTarget?.isConnected) {
        restoreTarget.focus({ preventScroll: true });
      }
    }
  }

  function handleContextMenuKeydown(e: KeyboardEvent) {
    if (supportsNativeFocusGroup) return;
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key)) return;
    const group = contextMenuGroupEl;
    if (!group) return;
    const items = Array.from(group.querySelectorAll<HTMLButtonElement>('button.chat-menu-item')).filter(
      (btn) => !btn.disabled
    );
    if (items.length === 0) return;
    const currentIdx = items.indexOf(document.activeElement as HTMLButtonElement);
    let nextIdx = 0;
    if (e.key === 'Home') nextIdx = 0;
    else if (e.key === 'End') nextIdx = items.length - 1;
    else if (currentIdx === -1) nextIdx = e.key === 'ArrowUp' ? items.length - 1 : 0;
    else nextIdx = (currentIdx + (e.key === 'ArrowUp' ? -1 : 1) + items.length) % items.length;
    e.preventDefault();
    items[nextIdx].focus({ preventScroll: true });
  }

  function handleSettingsPopoverToggle(e: Event) {
    const toggleEv = e as ToggleEvent;
    isChatListSettingsOpen = toggleEv.newState === 'open';
    if (isChatListSettingsOpen && settingsPopoverEl && chatListSettingsBtnEl && !CSS.supports('position-area', 'block-end')) {
      const rect = chatListSettingsBtnEl.getBoundingClientRect();
      clampFixedPopoverPosition(settingsPopoverEl, rect.right - 264, rect.bottom + 8);
    }
  }

  const activePeerCleanName = $derived(cleanNickname(chatsStore.activeChat?.peer_username));
  const activePeerLabel = $derived(getLabelForChat(chatsStore.activeChat));
  const activePeerNote = $derived.by(() => {
    const key = getPeerStorageKey(chatsStore.activeChat);
    return key ? (peerNotes[key] || '') : '';
  });
  const modalTargetChat = $derived(profileModalChat ?? chatsStore.activeChat);

  const activeBuyerOrders = $derived.by(() => {
    const target = activePeerCleanName.toLowerCase();
    if (!target) return [];
    return statsStore.orders.filter(
      (o) => cleanNickname(o.buyer_name).toLowerCase() === target || o.buyer_name.trim().toLowerCase() === target
    );
  });

  function savePeerNoteForChat(chat: FunPayChatSummary | null | undefined, text: string) {
    const key = getPeerStorageKey(chat);
    if (!key) return;
    const trimmed = text.trim();
    const next = { ...peerNotes };
    if (trimmed) {
      next[key] = trimmed;
      toastStore.success('Заметка о покупателе сохранена', 'Заметки');
    } else {
      delete next[key];
      toastStore.info('Заметка удалена', 'Заметки');
    }
    peerNotes = next;
    writeJsonStorage(LS_CHAT_NOTES, next);
  }

  function savePeerNote() {
    savePeerNoteForChat(chatsStore.activeChat, peerNoteDraft);
    isPeerNoteOpen = false;
  }

  function normalizeSearchStr(s: string): string {
    return (s || '').toLowerCase().replace(/\u0451/g, '\u0435');
  }

  function getMsgRowKey(msg: FunPayMessage, idx: number): string {
    return msg._uid || msg.id || `msg_${idx}`;
  }

  const inChatMatchKeys = $derived.by(() => {
    const q = normalizeSearchStr(inChatSearchQuery.trim());
    if (!isInChatSearchOpen || !q) return [] as string[];
    const matches: string[] = [];
    const list = chatsStore.messages;
    for (let i = 0; i < list.length; i++) {
      const m = list[i];
      const hay = normalizeSearchStr(`${m.text || ''} ${m.badge || ''}`);
      if (hay.includes(q)) {
        matches.push(getMsgRowKey(m, i));
      }
    }
    return matches;
  });

  const inChatMatchSet = $derived(new Set(inChatMatchKeys));
  const currentSearchMatchKey = $derived(
    inChatMatchKeys.length > 0
      ? inChatMatchKeys[Math.min(inChatMatchIndex, inChatMatchKeys.length - 1)]
      : null
  );

  function scrollToSearchMatch(key: string | null) {
    if (!key || !messagesContainer) return;
    const nodes = messagesContainer.querySelectorAll<HTMLElement>('[data-msg-key]');
    for (const el of nodes) {
      if (el.dataset.msgKey === key) {
        el.scrollIntoView({ behavior: 'smooth', block: 'center' });
        break;
      }
    }
  }

  function toggleInChatSearch() {
    if (isInChatSearchOpen) {
      closeInChatSearch();
      return;
    }
    closeAllChatPopovers();
    isInChatSearchOpen = true;
    inChatMatchIndex = 0;
    tick().then(() => {
      inChatSearchInputEl?.focus();
    });
  }

  function closeInChatSearch() {
    isInChatSearchOpen = false;
    inChatSearchQuery = '';
    inChatMatchIndex = 0;
  }

  function stepInChatSearch(dir: 1 | -1) {
    if (inChatMatchKeys.length === 0) return;
    inChatMatchIndex = (inChatMatchIndex + dir + inChatMatchKeys.length) % inChatMatchKeys.length;
    const key = inChatMatchKeys[inChatMatchIndex];
    scrollToSearchMatch(key);
  }

  async function refreshActiveConversation() {
    const id = chatsStore.activeChatId;
    closeAllChatPopovers();
    if (!id) return;
    await chatsStore.selectChat(id);
    toastStore.success('Переписка обновлена', 'Чаты');
  }

  async function copyChatTranscript() {
    const chat = chatsStore.activeChat;
    closeAllChatPopovers();
    if (!chat) return;
    const lines = chatsStore.messages.map((m) => {
      const author = isSystem(m) ? 'FunPay' : isOutgoing(m) ? (accountsStore.activeAccount?.username || 'Вы') : getPeerSenderName(m);
      const time = m.timestamp ? ` (${m.timestamp})` : '';
      return `[${author}${time}]: ${m.text || (m.image_url ? '[Изображение]' : '')}`;
    });
    await navigator.clipboard.writeText(lines.join('\n'));
    toastStore.success(`Скопировано сообщений: ${lines.length}`, 'Экспорт чата');
  }

  function openOrderOnFunPay(orderId: string) {
    const clean = orderId.replace('#', '').trim();
    const url = `https://funpay.com/orders/${clean}/`;
    invoke('open_external_url', { url }).catch(() => window.open(url, '_blank'));
  }

  const MONTHS_RU = [
    'января', 'февраля', 'марта', 'апреля', 'мая', 'июня',
    'июля', 'августа', 'сентября', 'октября', 'ноября', 'декабря'
  ];

  export function cleanNickname(raw?: string | null): string {
    if (!raw) return '';
    const trimmed = raw.trim();
    return trimmed
      .replace(/\s+\d{1,4}[./\-:\s].*$/i, '')
      .replace(/\s+\d{1,2}\s+(янв|фев|мар|апр|май|мая|июн|июл|авг|сен|окт|ноя|дек).*$/i, '')
      .replace(/\s+\d{1,2}:\d{2}(:\d{2})?.*$/i, '')
      .replace(/[,.;]$/, '')
      .trim();
  }

  export function formatMessageTime(raw?: string | null): string {
    if (!raw) return '';
    const trimmed = raw.trim();
    const lower = trimmed.toLowerCase();
    if (!trimmed || lower === 'только что' || lower.includes('только что') || lower === 'недавно' || lower.includes('недавно')) {
      return '';
    }

    // Extract HH:MM from strings like "12:00", "12:00:35", "Сегодня, 12:00", "14.11.26 18:34", "28 октября, 16:24:52"
    const match = trimmed.match(/\b([01]?\d|2[0-3]):([0-5]\d)(?::[0-5]\d)?\b/);
    if (match) {
      const hours = match[1].padStart(2, '0');
      const minutes = match[2];
      return `${hours}:${minutes}`;
    }

    return '';
  }

  export function extractDate(raw?: string | null): string {
    if (!raw) return '';
    const trimmed = raw.trim();
    const lower = trimmed.toLowerCase();
    if (!trimmed || lower === 'недавно' || lower.includes('недавно') || lower === 'только что' || lower.includes('только что')) {
      return '';
    }

    if (lower.startsWith('вчера')) return 'Вчера';
    if (lower.startsWith('сегодня')) return 'Сегодня';

    // If it has comma like "28 октября, 16:24:52" or "Сегодня, 12:00"
    if (trimmed.includes(',')) {
      const part = trimmed.split(',')[0].trim();
      const partLower = part.toLowerCase();
      if (partLower === 'сегодня') return 'Сегодня';
      if (partLower === 'вчера') return 'Вчера';
      if (partLower === 'недавно' || partLower === 'только что') return '';
      if (part) return part;
    }

    // Pure time string like "12:00" or "12:00:35" means today
    if (/^([01]?\d|2[0-3]):[0-5]\d(:[0-5]\d)?$/.test(trimmed)) {
      return 'Сегодня';
    }

    // Check for date formats like "14.11.26" or "14.11.2026" or "14.11.26 18:34"
    const dmyMatch = trimmed.match(/^(\d{1,2})\.(\d{1,2})\.(\d{2,4})/);
    if (dmyMatch) {
      const d = parseInt(dmyMatch[1], 10);
      const m = parseInt(dmyMatch[2], 10) - 1;
      let y = parseInt(dmyMatch[3], 10);
      if (y < 100) y += 2000;

      const now = new Date();
      const todayYear = now.getFullYear();
      const todayMonth = now.getMonth();
      const todayDate = now.getDate();

      const msgDay = new Date(y, m, d);
      const todayDay = new Date(todayYear, todayMonth, todayDate);
      const diffDays = Math.round((todayDay.getTime() - msgDay.getTime()) / (1000 * 3600 * 24));

      if (diffDays === 0) return 'Сегодня';
      if (diffDays === 1) return 'Вчера';

      const monthName = MONTHS_RU[m] || `${m + 1}`;
      if (y === todayYear) {
        return `${d} ${monthName}`;
      }
      return `${d} ${monthName} ${y}`;
    }

    // Russian month format like "14 ноября 2026" or "14 ноября"
    for (const month of MONTHS_RU) {
      if (lower.includes(month)) {
        const datePart = trimmed.replace(/\s*,?\s*([01]?\d|2[0-3]):[0-5]\d(:[0-5]\d)?.*$/, '').trim();
        return datePart;
      }
    }

    return '';
  }

  import { isSystemMessage } from '../lib/chats.svelte';

  function isSystem(msg: FunPayMessage): boolean {
    return isSystemMessage(msg);
  }

  function isOutgoing(msg: FunPayMessage): boolean {
    return isOutgoingMessage(msg);
  }

  function getPeerSenderName(msg: FunPayMessage): string {
    const raw = msg.sender?.trim();
    if (raw && raw !== 'Собеседник' && raw !== 'Покупатель' && raw !== 'FunPay') {
      return cleanNickname(raw);
    }
    return cleanNickname(chatsStore.activeChat?.peer_username || 'Собеседник');
  }

  function getSenderAvatar(msg: FunPayMessage): string {
    if (msg.avatar_url) return msg.avatar_url;
    if (isOutgoing(msg)) {
      return accountsStore.activeAccount?.avatar_url || getAvatarSvg('SanoSenpai');
    }
    const cleanPeer = getPeerSenderName(msg);
    return chatsStore.activeChat?.peer_avatar_url || getAvatarSvg(cleanPeer);
  }

  function isSameMsgGroup(a: FunPayMessage | undefined, b: FunPayMessage | undefined): boolean {
    if (!a || !b) return false;
    if (isSystem(a) || isSystem(b)) return false;
    const outA = isOutgoing(a);
    const outB = isOutgoing(b);
    if (outA !== outB) return false;
    if (extractDate(a.timestamp) !== extractDate(b.timestamp)) return false;
    if (!outA && getPeerSenderName(a) !== getPeerSenderName(b)) return false;
    return true;
  }

  let animatedChatId = '';
  const animatedMsgKeys = new Set<string>();

  function iosAppear(
    node: HTMLElement,
    params: { key: string; dir: 'in' | 'out' | 'center'; delayMs: number; shouldAnimate: boolean }
  ) {
    const activeChat = chatsStore.activeChatId || '';
    if (activeChat !== animatedChatId) {
      animatedChatId = activeChat;
      animatedMsgKeys.clear();
    }

    if (params.shouldAnimate && !animatedMsgKeys.has(params.key)) {
      animatedMsgKeys.add(params.key);
      const dx = params.dir === 'out' ? 10 : params.dir === 'in' ? -10 : 0;
      const dy = params.dir === 'center' ? 10 : 14;
      const startScale = params.dir === 'center' ? 0.96 : 0.92;
      try {
        node.animate(
          [
            {
              opacity: 0,
              transform: `translate3d(${dx}px, ${dy}px, 0) scale(${startScale})`,
              filter: 'blur(8px)',
            },
            {
              opacity: 0.94,
              filter: 'blur(1.5px)',
              offset: 0.45,
            },
            {
              opacity: 1,
              transform: 'translate3d(0, 0, 0) scale(1)',
              filter: 'blur(0px)',
            },
          ],
          {
            duration: 460,
            delay: params.delayMs,
            easing: 'cubic-bezier(0.16, 1, 0.3, 1)',
            fill: 'backwards',
          }
        );
      } catch {}
    } else {
      animatedMsgKeys.add(params.key);
    }

    return {};
  }

  let searchQuery = $state('');
  let inputText = $state('');
  let messagesContainer = $state<HTMLElement | null>(null);
  let chatInputRef = $state<HTMLTextAreaElement | null>(null);
  let fileInputRef = $state<HTMLInputElement | null>(null);

  interface AttachedImage {
    name: string;
    dataUrl: string;
    bytes: Uint8Array;
    sizeFormatted: string;
  }

  let attachedImage = $state<AttachedImage | null>(null);
  let isPreviewModalOpen = $state(false);
  let isEditorModalOpen = $state(false);
  let previewModalUrl = $state('');
  let previewModalName = $state('');

  function openPreview(url: string, name: string) {
    previewModalUrl = url;
    previewModalName = name;
    isPreviewModalOpen = true;
  }

  function openEditor() {
    if (!attachedImage) return;
    isEditorModalOpen = true;
  }

  function formatFileSize(bytes: number): string {
    if (bytes < 1024) return `${bytes} Б`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} КБ`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} МБ`;
  }

  // Noctilun AI Draft Banner
  let isAiGeneratingDraft = $state(false);
  let aiDraft = $state<{ text: string; source: string; confidence: number } | null>(null);

  async function askAiForChatReply(incomingQuestion: string): Promise<{ text: string; source: string; ok: boolean }> {
    const recentHistory = chatsStore.messages
      .filter((m) => !isSystem(m) && (m.text || '').trim().length > 0)
      .slice(-6)
      .map((m) => ({
        role: (isOutgoing(m) ? 'assistant' : 'user') as 'user' | 'assistant',
        content: m.text.trim().slice(0, 400),
      }));

    const safePrompt =
      `Покупатель на FunPay в чате пишет: «${incomingQuestion.slice(0, 500)}».\n` +
      'Составь короткий вежливый ответ от лица продавца (1–2 предложения). ' +
      'Не обещай возврат/отмену без владельца, не запрашивай пароли/2FA/Telegram и не выдумывай статус заказа.';

    const cfg = aiBridge.getConfig();
    const res = await aiBridge.queryAgent({
      prompt: safePrompt,
      provider: cfg.provider || 'lm-studio',
      endpoint: cfg.endpoint,
      model: cfg.model,
      dialect: cfg.dialect,
      temperature: Math.min(cfg.temperature ?? 0.2, 0.3),
      systemPrompt: cfg.systemPrompt || AI_ASSISTANT_SYSTEM_PROMPT,
      history: recentHistory,
      enableMcpTools: false,
      timeoutMs: 35000,
    });

    if (res.isFallback || res.error) {
      return { text: '', source: res.error || 'ИИ-сервер недоступен', ok: false };
    }
    return {
      text: res.text.trim(),
      source: `${res.modelUsed || 'ИИ'} · ${res.durationMs} мс`,
      ok: Boolean(res.text && res.text.trim()),
    };
  }

  async function generateAiDraft() {
    if (isAiGeneratingDraft || !chatsStore.activeChat) return;
    isAiGeneratingDraft = true;

    try {
      const lastIncoming = [...chatsStore.messages]
        .reverse()
        .find((m) => !isOutgoing(m) && !isSystem(m) && (m.text || '').trim().length > 0);

      const question = lastIncoming ? lastIncoming.text : 'Здравствуйте, когда будет выдан товар?';
      const aiRes = await askAiForChatReply(question);

      if (aiRes.ok) {
        aiDraft = {
          text: aiRes.text,
          source: `ИИ (${aiRes.source})`,
          confidence: 95,
        };
        toastStore.success('Черновик сформирован ИИ', 'ИИ-ассистент');
        return;
      }

      // Offline fallback template if local AI server is not started yet
      let draftedReply = 'Здравствуйте! Спасибо за обращение, проверяю детали заказа.';
      const qLower = question.toLowerCase();
      if (qLower.includes('ключ') || qLower.includes('код') || qLower.includes('товар')) {
        draftedReply = 'Здравствуйте! Проверяю ваш заказ и подготовлю данные для выдачи.';
      } else if (qLower.includes('возврат') || qLower.includes('спор') || qLower.includes('отмен')) {
        draftedReply = 'Понимаю ситуацию. Проверю детали заказа и уточню решение.';
      }

      aiDraft = {
        text: draftedReply,
        source: 'Локальный шаблон (ИИ оффлайн)',
        confidence: 70,
      };
      toastStore.info('ИИ-сервер не запущен — предложен базовый шаблон', 'Черновик');
    } catch (e: any) {
      toastStore.error(e?.message || 'Ошибка генерации', 'ИИ-ассистент');
    } finally {
      isAiGeneratingDraft = false;
    }
  }

  function applyAiDraft() {
    if (!aiDraft) return;
    inputText = aiDraft.text;
    aiDraft = null;
    if (chatInputRef) {
      chatInputRef.focus();
      autoResizeTextarea(chatInputRef);
    }
    toastStore.info('Текст черновика вставлен в поле ввода. Проверьте и отправьте.', 'Черновик применен');
  }

  function dismissAiDraft() {
    aiDraft = null;
  }

  const filteredChats = $derived.by(() => {
    const q = searchQuery.toLowerCase().trim();
    const list = chatsStore.chats.filter((c) => {
      if (!chatListSettings.showHiddenChats && hiddenChatIds.includes(c.id)) return false;
      if (chatListFilter === 'unread' && !c.unread) return false;
      if (chatListFilter === 'pinned' && !pinnedChats[c.id]) return false;
      if (!q) return true;
      return (
        c.peer_username.toLowerCase().includes(q) ||
        c.last_message.toLowerCase().includes(q)
      );
    });
    return [...list].sort((a, b) => {
      const pa = pinnedChats[a.id] || 0;
      const pb = pinnedChats[b.id] || 0;
      if (pa !== pb) return pb - pa;
      return 0;
    });
  });

  function autoResizeTextarea(el: HTMLTextAreaElement | null) {
    if (!el) return;
    el.style.height = 'auto';
    const newHeight = Math.min(el.scrollHeight, 140);
    el.style.height = `${newHeight}px`;
  }

  function handleInputChange(e: Event) {
    autoResizeTextarea(e.currentTarget as HTMLTextAreaElement);
  }

  function handleAttachClick() {
    fileInputRef?.click();
  }

  function processSelectedFile(file: File) {
    if (!file.type.startsWith('image/')) {
      toastStore.error('Поддерживаются только изображения (PNG, JPG, WebP)', 'Вложение');
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        const dataUrl = reader.result;
        const base64 = dataUrl.split(',')[1];
        const binary = atob(base64);
        const bytes = new Uint8Array(binary.length);
        for (let i = 0; i < binary.length; i++) {
          bytes[i] = binary.charCodeAt(i);
        }
        attachedImage = {
          name: file.name,
          dataUrl,
          bytes,
          sizeFormatted: formatFileSize(file.size),
        };
        toastStore.info(`Прикреплен скриншот: ${file.name}`, 'Вложение');
      }
    };
    reader.readAsDataURL(file);
  }

  function handleFileSelect(e: Event) {
    const input = e.target as HTMLInputElement;
    if (!input.files || input.files.length === 0) return;
    const file = input.files[0];
    processSelectedFile(file);
    input.value = '';
  }

  function handlePaste(e: ClipboardEvent) {
    if (!e.clipboardData) return;
    const items = e.clipboardData.items;
    for (let i = 0; i < items.length; i++) {
      if (items[i].type.startsWith('image/')) {
        const file = items[i].getAsFile();
        if (file) {
          e.preventDefault();
          processSelectedFile(file);
          return;
        }
      }
    }
  }

  function removeAttachedImage() {
    attachedImage = null;
  }

  function handleEditorSave(result: { dataUrl: string; bytes: Uint8Array; name: string }) {
    attachedImage = {
      name: result.name,
      dataUrl: result.dataUrl,
      bytes: result.bytes,
      sizeFormatted: formatFileSize(result.bytes.length),
    };
    toastStore.success('Изменения сохранены', 'Редактор фото');
  }

  function handleStickerClick() {
    inputText = (inputText ? inputText + ' ' : '') + '⚡ (Стикер FunPay)';
    if (chatInputRef) {
      chatInputRef.focus();
      autoResizeTextarea(chatInputRef);
    }
    toastStore.info('Стикер добавлен в сообщение', 'Стикеры');
  }

  async function handleSend() {
    if (!inputText.trim() && !attachedImage) return;
    const text = inputText;
    const img = attachedImage;
    inputText = '';
    attachedImage = null;

    if (chatInputRef) {
      chatInputRef.style.height = 'auto';
    }

    pendingScrollToBottom = true;
    const sendPromise = chatsStore.sendMessage(text, img?.bytes, img?.name, img?.dataUrl);
    await tick();
    scrollToBottom();

    try {
      await sendPromise;
      await tick();
      scrollToBottom();
    } catch (e: any) {
      if (!inputText.trim()) inputText = text;
      if (!attachedImage && img) attachedImage = img;
      toastStore.error(e?.message || 'Не удалось отправить сообщение', 'Ошибка сети');
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      handleSend();
    }
  }

  let isPrependingOlder = false;
  let prevChatIdForScroll = '';
  let prevMsgCountForScroll = 0;
  let prevWasLoadingMsgs = false;
  let pendingScrollToBottom = false;

  function isNearBottom(threshold = 220): boolean {
    if (!messagesContainer) return true;
    const dist = messagesContainer.scrollHeight - messagesContainer.scrollTop - messagesContainer.clientHeight;
    return dist < threshold;
  }

  function scrollToBottom() {
    if (messagesContainer) {
      messagesContainer.scrollTop = messagesContainer.scrollHeight;
    }
  }

  async function loadMoreHistory() {
    if (!messagesContainer || chatsStore.isLoadingOlderMessages || !chatsStore.hasMoreHistory) return;
    const prevScrollHeight = messagesContainer.scrollHeight;
    const prevScrollTop = messagesContainer.scrollTop;

    isPrependingOlder = true;
    const count = await chatsStore.loadOlderMessages();
    if (count > 0) {
      await tick();
      if (messagesContainer) {
        const newScrollHeight = messagesContainer.scrollHeight;
        messagesContainer.scrollTop = prevScrollTop + (newScrollHeight - prevScrollHeight);
      }
    }
    isPrependingOlder = false;
  }

  function handleMessagesScroll() {
    if (!messagesContainer || isPrependingOlder) return;
    if (messagesContainer.scrollTop < 80 && chatsStore.hasMoreHistory && !chatsStore.isLoadingOlderMessages) {
      loadMoreHistory();
    }
  }

  // Capture scroll intent BEFORE Svelte mutates the DOM
  $effect.pre(() => {
    const currentId = chatsStore.activeChatId || '';
    const msgCount = chatsStore.messages.length;
    const isLoading = chatsStore.isLoadingMessages;

    if (currentId !== prevChatIdForScroll) {
      pendingScrollToBottom = true;
    } else if (msgCount > 0 && (prevMsgCountForScroll === 0 || (prevWasLoadingMsgs && !isLoading))) {
      pendingScrollToBottom = true;
    } else if (!isPrependingOlder && !chatsStore.isLoadingOlderMessages && msgCount > prevMsgCountForScroll) {
      if (isNearBottom(240)) {
        pendingScrollToBottom = true;
      }
    }

    prevChatIdForScroll = currentId;
    prevMsgCountForScroll = msgCount;
    prevWasLoadingMsgs = isLoading;
  });

  // Apply scroll AFTER Svelte commits the DOM
  $effect(() => {
    const _id = chatsStore.activeChatId;
    const _len = chatsStore.messages.length;
    const _loading = chatsStore.isLoadingMessages;

    if (pendingScrollToBottom && !isPrependingOlder && !chatsStore.isLoadingOlderMessages && _len > 0) {
      pendingScrollToBottom = false;
      scrollToBottom();
      requestAnimationFrame(() => scrollToBottom());
    }
  });

  // Reset search/popovers and sync active peer Foxen custom nickname when switching chats
  $effect(() => {
    const active = chatsStore.activeChat;
    closeAllChatPopovers();
    isBuyerOrdersOpen = false;
    isPeerNoteOpen = false;
    inChatMatchIndex = 0;
    if (active?.peer_username) {
      const peerName = cleanNickname(active.peer_username);
      if (peerName) {
        void foxenEffects.syncUserFromRemote(null, peerName, false);
      }
    }
  });

  // Jump to last (most recent) match when search query changes
  $effect(() => {
    const matches = inChatMatchKeys;
    if (matches.length > 0) {
      inChatMatchIndex = matches.length - 1;
      tick().then(() => scrollToSearchMatch(matches[matches.length - 1]));
    } else {
      inChatMatchIndex = 0;
    }
  });

  $effect(() => {
    function handleGlobalKeyDown(e: KeyboardEvent) {
      if ((e.ctrlKey && e.shiftKey && e.code === 'Space') || (e.altKey && e.key.toLowerCase() === 'a')) {
        e.preventDefault();
        generateAiDraft();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f' && chatsStore.activeChat) {
        e.preventDefault();
        isInChatSearchOpen = true;
        tick().then(() => inChatSearchInputEl?.focus());
      } else if (e.key === 'Escape') {
        if (isInChatSearchOpen) closeInChatSearch();
        else if (isBuyerOrdersOpen) isBuyerOrdersOpen = false;
        else if (isPeerNoteOpen) isPeerNoteOpen = false;
      }
    }
    window.addEventListener('keydown', handleGlobalKeyDown);
    return () => window.removeEventListener('keydown', handleGlobalKeyDown);
  });
</script>

<div class="chats-workspace">
  <!-- Left Column: Search & Messages List -->
  <aside class="chats-list-panel" data-tauri-drag-region>
    <!-- Top Search Header -->
    <div class="list-header" data-tauri-drag-region>
      <div class="search-pill-box">
        <Search size={14} class="search-ico" />
        <input
          type="text"
          bind:value={searchQuery}
          placeholder="Поиск сообщений..."
          class="search-input"
        />
      </div>

      <div class="section-title-row">
        <h2 class="section-title">
          Сообщения
          {#if chatListFilter !== 'all'}
            <span class="chat-filter-pill">
              {chatListFilter === 'unread' ? 'Непрочитанные' : 'Закреплённые'}
            </span>
          {/if}
          {#if chatListSettings.blurInactiveChats}
            <span class="chat-filter-pill is-privacy" title="Неактивные чаты заблюрены до наведения">
              Блюр
            </span>
          {/if}
        </h2>

        <div class="list-settings-anchor">
          <button
            type="button"
            bind:this={chatListSettingsBtnEl}
            class="filter-action-btn"
            class:is-active={isChatListSettingsOpen || hasActiveListSettings}
            {...({ popovertarget: 'chat-list-settings-popover' } as Record<string, any>)}
            aria-expanded={isChatListSettingsOpen}
            title="Настройки списка чатов"
            aria-label="Настройки списка чатов"
          >
            <SlidersHorizontal size={15} />
          </button>

          <div
            id="chat-list-settings-popover"
            bind:this={settingsPopoverEl}
            class="chat-settings-popover"
            {...({ popover: 'auto' } as Record<string, any>)}
            ontoggle={handleSettingsPopoverToggle}
            aria-label="Настройки списка чатов"
          >
            <div class="chat-settings-head">
              <span>Настройки списка чатов</span>
            </div>

            <button
              type="button"
              class="chat-setting-toggle-row"
              role="switch"
              aria-checked={chatListSettings.blurInactiveChats}
              onclick={() => toggleChatListSetting('blurInactiveChats')}
            >
              <div class="cst-info">
                <span class="cst-title">
                  <EyeOff size={13} />
                  <span>Заблюрить чаты</span>
                </span>
                <span class="cst-sub">Все кроме активного, снимается при наведении</span>
              </div>
              <span class="cst-switch" class:is-on={chatListSettings.blurInactiveChats} aria-hidden="true">
                <span class="cst-thumb"></span>
              </span>
            </button>

            <button
              type="button"
              class="chat-setting-toggle-row"
              role="switch"
              aria-checked={chatListSettings.compactChatList}
              onclick={() => toggleChatListSetting('compactChatList')}
            >
              <div class="cst-info">
                <span class="cst-title">
                  <MessageSquare size={13} />
                  <span>Компактный список</span>
                </span>
                <span class="cst-sub">Больше диалогов на экране</span>
              </div>
              <span class="cst-switch" class:is-on={chatListSettings.compactChatList} aria-hidden="true">
                <span class="cst-thumb"></span>
              </span>
            </button>

            <button
              type="button"
              class="chat-setting-toggle-row"
              role="switch"
              aria-checked={chatListSettings.showHiddenChats}
              onclick={() => toggleChatListSetting('showHiddenChats')}
            >
              <div class="cst-info">
                <span class="cst-title">
                  <Eye size={13} />
                  <span>Показывать скрытые ({hiddenChatIds.length})</span>
                </span>
                <span class="cst-sub">Временно отобразить скрытые диалоги</span>
              </div>
              <span class="cst-switch" class:is-on={chatListSettings.showHiddenChats} aria-hidden="true">
                <span class="cst-thumb"></span>
              </span>
            </button>

            <hr class="chat-menu-divider" />

            <div class="chat-menu-section-label">
              <span>Фильтр диалогов</span>
            </div>
            <div class="chat-settings-filter-pills">
              <button
                type="button"
                class="chat-filter-seg-btn"
                class:is-selected={chatListFilter === 'all'}
                aria-pressed={chatListFilter === 'all'}
                onclick={() => (chatListFilter = 'all')}
              >
                Все
              </button>
              <button
                type="button"
                class="chat-filter-seg-btn"
                class:is-selected={chatListFilter === 'unread'}
                aria-pressed={chatListFilter === 'unread'}
                onclick={() => (chatListFilter = 'unread')}
              >
                Непрочит.
              </button>
              <button
                type="button"
                class="chat-filter-seg-btn"
                class:is-selected={chatListFilter === 'pinned'}
                aria-pressed={chatListFilter === 'pinned'}
                onclick={() => (chatListFilter = 'pinned')}
              >
                Закрепл.
              </button>
            </div>

            {#if hiddenChatIds.length > 0}
              <hr class="chat-menu-divider" />
              <button type="button" class="chat-menu-item" onclick={restoreHiddenChats}>
                <RotateCcw size={14} />
                <span>Восстановить скрытые ({hiddenChatIds.length})</span>
              </button>
            {/if}
          </div>
        </div>
      </div>
    </div>

    <!-- Scrollable Chat Items -->
    <div
      class="chats-scroll-list"
      class:is-blur-chats={chatListSettings.blurInactiveChats}
      class:is-compact={chatListSettings.compactChatList}
    >
      {#if chatsStore.isLoadingChats && filteredChats.length === 0}
        {#each [0, 1, 2, 3, 4, 5, 6] as i}
          <div class="chat-card-item is-skeleton-card" style="--sk-delay: {i * 0.08}s" aria-hidden="true">
            <div class="card-avatar-box">
              <div class="sk-shimmer sk-avatar-40"></div>
            </div>
            <div class="card-text-col">
              <div class="card-top-line">
                <div class="sk-shimmer sk-line" style="width: {92 + (i % 3) * 28}px; height: 13px;"></div>
              </div>
              <div class="card-bottom-line">
                <div class="sk-shimmer sk-line sk-line-muted" style="width: {135 + ((i * 37) % 60)}px; height: 11px;"></div>
              </div>
            </div>
          </div>
        {/each}
      {:else if filteredChats.length === 0}
        <div class="empty-chats-placeholder">
          {#if !accountsStore.activeAccount}
            <div class="placeholder-icon"><KeyRound size={24} /></div>
            <span class="placeholder-title">Авторизуйтесь в FunPay</span>
            <span class="placeholder-desc">Укажите golden_key в профиле для загрузки ваших диалогов</span>
          {:else}
            <div class="placeholder-icon"><MessageSquare size={24} /></div>
            <span class="placeholder-title">Нет сообщений</span>
            <span class="placeholder-desc">Диалоги с покупателями отобразятся здесь</span>
          {/if}
        </div>
      {:else}
        {#each filteredChats as chat, idx (chat.id ? `${chat.id}::${idx}` : idx)}
          {@const chatLabel = getLabelForChat(chat)}
          {@const isChatPinned = Boolean(pinnedChats[chat.id])}
          {@const isChatHidden = hiddenChatIds.includes(chat.id)}
          <button
            type="button"
            class="chat-card-item"
            class:is-active={chatsStore.activeChatId === chat.id}
            class:is-context-open={contextMenuChat?.id === chat.id}
            class:is-hidden-preview={isChatHidden}
            onclick={() => chatsStore.selectChat(chat.id)}
            oncontextmenu={(e) => openChatContextMenu(e, chat)}
          >
            <div class="card-avatar-box">
              <Avatar
                name={chat.peer_username}
                src={chat.peer_avatar_url || undefined}
                size={chatListSettings.compactChatList ? 34 : 40}
              />
              {#if chat.unread}
                <span class="chat-unread-dot"></span>
              {/if}
            </div>

            <div class="card-text-col">
              <div class="card-top-line">
                <span class="card-peer-name">
                  {#if chatLabel}
                    <span
                      class="chat-label-dot"
                      style:background-color={chatLabel.color}
                      title={chatLabel.name}
                    ></span>
                  {/if}
                  <FoxenNickname name={cleanNickname(chat.peer_username)} />
                </span>
                <span class="card-meta-badges">
                  {#if isChatHidden}
                    <span class="chat-hidden-pill" title="Скрытый диалог">Скрыт</span>
                  {/if}
                  {#if isChatPinned}
                    <span class="chat-pin-badge" title="Закреплённый диалог">
                      <Pin size={11} />
                    </span>
                  {/if}
                </span>
              </div>
              <div class="card-bottom-line">
                <span class="card-snippet-text">{chat.last_message || 'Нет сообщений'}</span>
              </div>
            </div>
          </button>
        {/each}
        {#if hiddenChatIds.length > 0 && !chatListSettings.showHiddenChats}
          <button type="button" class="restore-hidden-chats-btn" onclick={restoreHiddenChats}>
            <RotateCcw size={12} />
            <span>Показать скрытые диалоги ({hiddenChatIds.length})</span>
          </button>
        {/if}
      {/if}
    </div>
  </aside>

  <!-- Right Column: Active Conversation Area -->
  <main class="chat-conversation-area">
    {#if !chatsStore.activeChat}
      <div class="empty-conversation-state">
        {#if !accountsStore.activeAccount}
          <KeyRound size={32} strokeWidth={1.5} />
          <span class="empty-title">Требуется golden_key</span>
          <span class="empty-sub">Привяжите ваш аккаунт FunPay в разделе «Профиль» для доступа к переписке</span>
        {:else}
          <MessageSquare size={32} strokeWidth={1.5} />
          <span class="empty-title">Выберите диалог</span>
          <span class="empty-sub">Выберите переписку из списка слева для просмотра сообщений</span>
        {/if}
      </div>
    {:else}
      <!-- Conversation Header -->
      <header class="conversation-header" data-tauri-drag-region>
        <div class="peer-profile-row">
          <button
            type="button"
            class="peer-profile-trigger"
            onclick={() => openProfileForChat(chatsStore.activeChat)}
            title="Открыть профиль пользователя на FunPay"
          >
            <div class="peer-avatar-circle">
              <Avatar
                name={cleanNickname(chatsStore.activeChat.peer_username)}
                src={chatsStore.activeChat.peer_avatar_url || getAvatarSvg(cleanNickname(chatsStore.activeChat.peer_username))}
                size={36}
              />
            </div>

            <div class="peer-details-col">
              <div class="peer-name-verified-row">
                <span class="active-peer-title">
                  <FoxenNickname name={cleanNickname(chatsStore.activeChat.peer_username)} />
                </span>
                {#if pinnedChats[chatsStore.activeChat.id]}
                  <span class="header-pin-ico" title="Диалог закреплён">
                    <Pin size={12} />
                  </span>
                {/if}
                {#if chatsStore.isLoadingMessages}
                  <span class="chat-sync-spinner" title="Загрузка сообщений...">
                    <Loader2 size={12} class="spin-icon" />
                  </span>
                {/if}
              </div>
              {#if chatsStore.activePeerStatus}
                <span class="active-status-text" class:is-online={chatsStore.activePeerOnline}>
                  <span class="status-indicator-dot" class:is-online={chatsStore.activePeerOnline}></span>
                  {chatsStore.activePeerStatus}
                  {#if activePeerNote}
                    <span class="header-note-preview" title={activePeerNote}>· {activePeerNote}</span>
                  {/if}
                </span>
              {/if}
            </div>
          </button>
        </div>

        <div class="header-action-buttons">
          <button
            type="button"
            class="header-round-btn"
            class:is-active={isInChatSearchOpen}
            onclick={toggleInChatSearch}
            title="Поиск в диалоге (Ctrl+F)"
            aria-label="Поиск в диалоге"
            aria-pressed={isInChatSearchOpen}
          >
            <Search size={16} />
          </button>

          <button
            type="button"
            class="header-round-btn"
            class:is-active={isPeerSidebarOpen}
            onclick={togglePeerSidebar}
            title={isPeerSidebarOpen ? 'Скрыть панель информации' : 'Информация о собеседнике'}
            aria-label="Информация о собеседнике"
            aria-pressed={isPeerSidebarOpen}
          >
            <PanelRight size={16} />
          </button>

          <div class="chat-menu-anchor">
            <button
              type="button"
              bind:this={headerMenuBtnEl}
              class="header-round-btn"
              class:is-active={isHeaderMenuOpen}
              {...({ popovertarget: 'chat-header-actions-menu' } as Record<string, any>)}
              title="Дополнительные действия"
              aria-label="Дополнительные действия"
              aria-expanded={isHeaderMenuOpen}
            >
              <MoreHorizontal size={16} />
            </button>

            <div
              id="chat-header-actions-menu"
              bind:this={headerMenuEl}
              class="chat-actions-menu chat-header-popover"
              {...({ popover: 'auto' } as Record<string, any>)}
              ontoggle={handleHeaderMenuToggle}
              aria-label="Действия с диалогом"
            >
              <button
                type="button"
                class="chat-menu-item"
                onclick={() => openProfileForChat(chatsStore.activeChat)}
              >
                <User size={14} />
                <span>Профиль собеседника</span>
              </button>

              <button
                type="button"
                class="chat-menu-item"
                onclick={() => openChatOnFunPay(chatsStore.activeChat)}
              >
                <ExternalLink size={14} />
                <span>Открыть чат на FunPay</span>
              </button>

              <button
                type="button"
                class="chat-menu-item"
                onclick={refreshActiveConversation}
              >
                <RefreshCw size={14} />
                <span>Обновить переписку</span>
              </button>

              <hr class="chat-menu-divider" />

              <button
                type="button"
                class="chat-menu-item"
                onclick={() => togglePinChat(chatsStore.activeChat)}
              >
                {#if pinnedChats[chatsStore.activeChat.id]}
                  <PinOff size={14} />
                  <span>Открепить диалог</span>
                {:else}
                  <Pin size={14} />
                  <span>Закрепить диалог</span>
                {/if}
              </button>

              <button
                type="button"
                class="chat-menu-item"
                onclick={() => openNoteForChat(chatsStore.activeChat)}
              >
                <StickyNote size={14} />
                <span>{activePeerNote ? 'Изменить заметку' : 'Добавить заметку'}</span>
              </button>

              <button
                type="button"
                class="chat-menu-item"
                onclick={() => {
                  closeAllChatPopovers();
                  isBuyerOrdersOpen = !isBuyerOrdersOpen;
                }}
              >
                <ShoppingBag size={14} />
                <span>Заказы покупателя ({activeBuyerOrders.length})</span>
              </button>

              <hr class="chat-menu-divider" />

              <div class="chat-menu-section-label">
                <Tag size={12} />
                <span>Метка собеседника</span>
              </div>
              <div class="chat-menu-labels-row">
                {#each chatTagCatalog as lbl (lbl.id)}
                  {@const isSel = activePeerLabel?.name === lbl.name}
                  <button
                    type="button"
                    class="chat-label-chip"
                    class:is-selected={isSel}
                    onclick={() => setLabelForChat(chatsStore.activeChat, isSel ? null : { id: lbl.id, name: lbl.name, color: lbl.color })}
                  >
                    <span class="chat-label-dot" style:background-color={lbl.color}></span>
                    <span>{lbl.name}</span>
                  </button>
                {/each}
              </div>

              <hr class="chat-menu-divider" />

              <button
                type="button"
                class="chat-menu-item"
                onclick={copyChatTranscript}
              >
                <Copy size={14} />
                <span>Скопировать переписку</span>
              </button>

              <button
                type="button"
                class="chat-menu-item is-danger"
                onclick={() => toggleHideChat(chatsStore.activeChat)}
              >
                <EyeOff size={14} />
                <span>Скрыть из списка</span>
              </button>
            </div>
          </div>
        </div>
      </header>

      <!-- In-Chat Search Bar (Foxen chat_search.js style) -->
      {#if isInChatSearchOpen}
        <div class="inchat-search-bar" role="search" aria-label="Поиск по сообщениям">
          <Search size={14} class="inchat-search-ico" />
          <input
            bind:this={inChatSearchInputEl}
            type="search"
            class="inchat-search-input"
            bind:value={inChatSearchQuery}
            placeholder="Поиск по сообщениям в этом чате..."
            aria-label="Поиск по сообщениям в этом чате"
            onkeydown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                stepInChatSearch(e.shiftKey ? -1 : 1);
              } else if (e.key === 'Escape') {
                e.preventDefault();
                closeInChatSearch();
              }
            }}
          />
          <span class="inchat-search-count" aria-live="polite">
            {#if inChatSearchQuery.trim()}
              {inChatMatchKeys.length > 0 ? `${inChatMatchIndex + 1} / ${inChatMatchKeys.length}` : '0 / 0'}
            {/if}
          </span>
          <button
            type="button"
            class="inchat-nav-btn"
            onclick={() => stepInChatSearch(-1)}
            disabled={inChatMatchKeys.length === 0}
            title="Предыдущее совпадение (Shift+Enter)"
            aria-label="Предыдущее совпадение"
          >
            <ChevronUp size={15} />
          </button>
          <button
            type="button"
            class="inchat-nav-btn"
            onclick={() => stepInChatSearch(1)}
            disabled={inChatMatchKeys.length === 0}
            title="Следующее совпадение (Enter)"
            aria-label="Следующее совпадение"
          >
            <ChevronDown size={15} />
          </button>
          <button
            type="button"
            class="inchat-nav-btn"
            onclick={closeInChatSearch}
            title="Закрыть поиск (Esc)"
            aria-label="Закрыть поиск"
          >
            <X size={15} />
          </button>
        </div>
      {/if}

      <!-- Inline Peer Note Editor -->
      {#if isPeerNoteOpen}
        <div class="chat-utility-strip">
          <StickyNote size={14} class="utility-ico" />
          <input
            type="text"
            class="utility-note-input"
            bind:value={peerNoteDraft}
            placeholder={`Заметка о ${activePeerCleanName || 'покупателе'}...`}
            onkeydown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                savePeerNote();
              } else if (e.key === 'Escape') {
                isPeerNoteOpen = false;
              }
            }}
          />
          <button type="button" class="utility-save-btn" onclick={savePeerNote}>Сохранить</button>
          <button type="button" class="inchat-nav-btn" onclick={() => (isPeerNoteOpen = false)} aria-label="Отмена">
            <X size={14} />
          </button>
        </div>
      {/if}

      <!-- Inline Buyer Order History Panel (Foxen buyer_history.js style) -->
      {#if isBuyerOrdersOpen}
        <div class="buyer-orders-strip">
          <div class="buyer-orders-head">
            <div class="buyer-orders-title">
              <ShoppingBag size={14} />
              <span>Заказы покупателя <strong>{activePeerCleanName}</strong></span>
              <span class="buyer-orders-count">{activeBuyerOrders.length}</span>
            </div>
            <div class="buyer-orders-actions">
              <button
                type="button"
                class="utility-save-btn"
                onclick={() => statsStore.syncOrders(true)}
                disabled={statsStore.isSyncing}
              >
                {statsStore.isSyncing ? 'Синхронизация...' : 'Обновить'}
              </button>
              <button type="button" class="inchat-nav-btn" onclick={() => (isBuyerOrdersOpen = false)} aria-label="Закрыть заказы">
                <X size={14} />
              </button>
            </div>
          </div>

          {#if activeBuyerOrders.length === 0}
            <div class="buyer-orders-empty">
              Локальных заказов с этим пользователем пока не найдено. Нажмите «Обновить», чтобы загрузить с FunPay.
            </div>
          {:else}
            <div class="buyer-orders-list">
              {#each activeBuyerOrders.slice(0, 12) as ord (ord.order_id)}
                <button
                  type="button"
                  class="buyer-order-row"
                  onclick={() => openOrderOnFunPay(ord.order_id)}
                  title="Открыть заказ на FunPay"
                >
                  <span class="bo-id">#{ord.order_id}</span>
                  <span class="bo-desc">{ord.description}</span>
                  <span class="bo-amount">{ord.amount_rub.toLocaleString('ru-RU')} {ord.currency || '₽'}</span>
                  <span class="bo-status">{ord.status}</span>
                </button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}

      <!-- Message Stream: Outgoing on Right, Incoming on Left -->
      <div class="messages-stream-box" bind:this={messagesContainer} onscroll={handleMessagesScroll}>
        {#if chatsStore.isLoadingMessages && chatsStore.messages.length === 0}
          <div class="messages-flow-wrap messages-skeleton-flow" aria-busy="true" aria-label="Загрузка переписки">
            <div class="message-item-row is-incoming is-skeleton-row" style="--sk-delay: 0s">
              <div class="msg-sender-avatar"><div class="sk-shimmer sk-avatar-30"></div></div>
              <div class="msg-bubble-col is-incoming">
                <span class="msg-sender-header"><span class="sk-shimmer sk-line sk-name-pill" style="width: 96px;"></span></span>
                <div class="text-bubble-box is-incoming is-skeleton-bubble">
                  <div class="sk-shimmer sk-line" style="width: 190px;"></div>
                  <div class="sk-shimmer sk-line" style="width: 120px;"></div>
                  <div class="bubble-meta-row"><span class="sk-shimmer sk-line sk-time-pill"></span></div>
                </div>
              </div>
            </div>

            <div class="message-item-row is-outgoing is-skeleton-row" style="--sk-delay: 0.1s">
              <div class="msg-bubble-col is-outgoing">
                <span class="msg-sender-header is-outgoing"><span class="sk-shimmer sk-line sk-name-pill" style="width: 82px;"></span></span>
                <div class="text-bubble-box is-outgoing is-skeleton-bubble">
                  <div class="sk-shimmer sk-line sk-line-accent" style="width: 210px;"></div>
                  <div class="sk-shimmer sk-line sk-line-accent" style="width: 140px;"></div>
                  <div class="bubble-meta-row"><span class="sk-shimmer sk-line sk-time-pill sk-line-accent"></span></div>
                </div>
              </div>
            </div>

            <div class="message-item-row is-incoming is-skeleton-row" style="--sk-delay: 0.2s">
              <div class="msg-sender-avatar"><div class="sk-shimmer sk-avatar-30"></div></div>
              <div class="msg-bubble-col is-incoming">
                <span class="msg-sender-header"><span class="sk-shimmer sk-line sk-name-pill" style="width: 108px;"></span></span>
                <div class="text-bubble-box is-incoming is-skeleton-bubble">
                  <div class="sk-shimmer sk-line" style="width: 250px;"></div>
                  <div class="sk-shimmer sk-line" style="width: 280px;"></div>
                  <div class="sk-shimmer sk-line" style="width: 165px;"></div>
                  <div class="bubble-meta-row"><span class="sk-shimmer sk-line sk-time-pill"></span></div>
                </div>
              </div>
            </div>

            <div class="message-item-row is-outgoing is-skeleton-row" style="--sk-delay: 0.3s">
              <div class="msg-bubble-col is-outgoing">
                <span class="msg-sender-header is-outgoing"><span class="sk-shimmer sk-line sk-name-pill" style="width: 82px;"></span></span>
                <div class="text-bubble-box is-outgoing is-skeleton-bubble">
                  <div class="sk-shimmer sk-line sk-line-accent" style="width: 160px;"></div>
                  <div class="bubble-meta-row"><span class="sk-shimmer sk-line sk-time-pill sk-line-accent"></span></div>
                </div>
              </div>
            </div>

            <div class="message-item-row is-incoming is-skeleton-row" style="--sk-delay: 0.4s">
              <div class="msg-sender-avatar"><div class="sk-shimmer sk-avatar-30"></div></div>
              <div class="msg-bubble-col is-incoming">
                <span class="msg-sender-header"><span class="sk-shimmer sk-line sk-name-pill" style="width: 92px;"></span></span>
                <div class="text-bubble-box is-incoming is-skeleton-bubble">
                  <div class="sk-shimmer sk-line" style="width: 145px;"></div>
                  <div class="bubble-meta-row"><span class="sk-shimmer sk-line sk-time-pill"></span></div>
                </div>
              </div>
            </div>
          </div>
        {:else}
          <div class="messages-flow-wrap">
            <!-- Top History Status / Trigger -->
            {#if chatsStore.hasMoreHistory}
              <div class="older-history-trigger-row">
                {#if chatsStore.isLoadingOlderMessages}
                  <div class="older-history-loader">
                    <Loader2 size={14} class="spin-ico" />
                    <span>Загрузка предыдущих сообщений...</span>
                  </div>
                {:else}
                  <button type="button" class="load-more-history-btn" onclick={loadMoreHistory}>
                    <History size={13} />
                    <span>Загрузить предыдущие сообщения</span>
                  </button>
                {/if}
              </div>
            {:else if chatsStore.messages.length > 0}
              <div class="history-start-badge">
                <Clock size={12} />
                <span>Начало переписки</span>
              </div>
            {/if}

            <!-- Messages Flow with Dynamic Date Separators & Minimalist iOS Grouping -->
            {#each chatsStore.messages as msg, idx (msg._uid || msg.id || `msg_${idx}`)}
          {@const rowKey = msg._uid || msg.id || `msg_${idx}`}
          {@const prevMsg = idx > 0 ? chatsStore.messages[idx - 1] : undefined}
          {@const nextMsg = idx < chatsStore.messages.length - 1 ? chatsStore.messages[idx + 1] : undefined}
          {@const msgDate = extractDate(msg.timestamp)}
          {@const prevDate = prevMsg ? extractDate(prevMsg.timestamp) : ''}
          {@const timeLabel = formatMessageTime(msg.timestamp)}
          {@const nextTimeLabel = nextMsg ? formatMessageTime(nextMsg.timestamp) : ''}
          {@const groupedPrev = isSameMsgGroup(prevMsg, msg)}
          {@const groupedNext = isSameMsgGroup(msg, nextMsg)}
          {@const showTime = Boolean(timeLabel) && (!groupedNext || nextTimeLabel !== timeLabel)}
          {@const tailOffset = Math.max(0, chatsStore.messages.length - 1 - idx)}
          {@const enterDelayMs = tailOffset < 8 ? tailOffset * 20 : 0}
          {@const shouldAnimateRow = !isPrependingOlder && tailOffset < 8}
          {#if msgDate && (idx === 0 || msgDate !== prevDate)}
            <div class="date-badge-pill">
              <span>{msgDate}</span>
            </div>
          {/if}

          {#if isSystem(msg)}
            <!-- Centered FunPay Official Verified Notification Card -->
            <div
              class="message-item-system"
              class:is-search-hit={inChatMatchSet.has(rowKey)}
              class:is-search-current={currentSearchMatchKey === rowKey}
              data-msg-key={rowKey}
              use:iosAppear={{ key: rowKey, dir: 'center', delayMs: enterDelayMs, shouldAnimate: shouldAnimateRow }}
            >
              <div class="system-message-card">
                <div class="system-card-top-row">
                  <div class="system-official-badge">
                    <ShieldCheck size={13} class="system-verified-ico" />
                    <span class="system-verified-brand">FunPay</span>
                    <span class="system-verified-label">Официально</span>
                  </div>
                  {#if msg.badge}
                    <span class="system-tag-pill">{msg.badge}</span>
                  {/if}
                  {#if timeLabel}
                    <span class="system-bullet">•</span>
                    <span class="system-time">{timeLabel}</span>
                  {/if}
                </div>
                <div class="system-body-text">
                  {@html renderMarkdown(msg.text)}
                </div>
              </div>
            </div>
          {:else if isOutgoing(msg)}
            <!-- Outgoing Message (Me): Minimalist iOS Arctic Blue Bubble -->
            <div
              class="message-item-row is-outgoing"
              class:is-grouped-prev={groupedPrev}
              class:is-grouped-next={groupedNext}
              class:is-search-hit={inChatMatchSet.has(rowKey)}
              class:is-search-current={currentSearchMatchKey === rowKey}
              data-msg-key={rowKey}
              use:iosAppear={{ key: rowKey, dir: 'out', delayMs: enterDelayMs, shouldAnimate: shouldAnimateRow }}
            >
              <div class="msg-bubble-col is-outgoing">
                {#if !groupedPrev}
                  <span class="msg-sender-header is-outgoing">
                    <FoxenNickname
                      name={accountsStore.activeAccount?.username || 'Вы'}
                      userId={accountsStore.activeAccount?.id}
                    />
                  </span>
                {/if}

                {#if msg.image_url}
                  <div class="media-card-wrap">
                    {#if msg.image_url.startsWith('data:image/svg')}
                      {@html msg.image_url.replace('data:image/svg+xml;utf8,', '')}
                    {:else}
                      <img
                        src={msg.image_url}
                        alt="Прикрепленное изображение"
                        class="media-img clickable-media"
                        onload={() => { if (isNearBottom(240)) scrollToBottom(); }}
                        onclick={() => openPreview(msg.image_url!, 'Изображение')}
                      />
                    {/if}
                    {#if timeLabel}
                      <div class="media-view-badge">
                        <span class="view-time">{timeLabel}</span>
                      </div>
                    {/if}
                  </div>
                {/if}

                {#if msg.text}
                  <div
                    class="text-bubble-box is-outgoing"
                    class:is-grouped-prev={groupedPrev}
                    class:is-grouped-next={groupedNext}
                  >
                    <p class="bubble-p">{@html renderMarkdown(msg.text)}</p>
                  </div>
                {/if}

                {#if showTime}
                  <span class="msg-time-caption is-outgoing">{timeLabel}</span>
                {/if}
              </div>
            </div>
          {:else}
            <!-- Incoming Message (Peer): Minimalist Left Bubble with Grouped Custom Nickname & End Avatar -->
            <div
              class="message-item-row is-incoming"
              class:is-grouped-prev={groupedPrev}
              class:is-grouped-next={groupedNext}
              class:is-search-hit={inChatMatchSet.has(rowKey)}
              class:is-search-current={currentSearchMatchKey === rowKey}
              data-msg-key={rowKey}
              use:iosAppear={{ key: rowKey, dir: 'in', delayMs: enterDelayMs, shouldAnimate: shouldAnimateRow }}
            >
              {#if !groupedNext}
                <div class="msg-sender-avatar" class:with-caption={showTime}>
                  <Avatar
                    name={getPeerSenderName(msg)}
                    src={getSenderAvatar(msg)}
                    size={28}
                  />
                </div>
              {:else}
                <div class="msg-avatar-spacer" aria-hidden="true"></div>
              {/if}

              <div class="msg-bubble-col is-incoming">
                {#if !groupedPrev}
                  <span class="msg-sender-header">
                    <FoxenNickname name={getPeerSenderName(msg)} />
                  </span>
                {/if}

                {#if msg.image_url}
                  <div class="media-card-wrap">
                    {#if msg.image_url.startsWith('data:image/svg')}
                      {@html msg.image_url.replace('data:image/svg+xml;utf8,', '')}
                    {:else}
                      <img
                        src={msg.image_url}
                        alt="Прикрепленное изображение"
                        class="media-img clickable-media"
                        onload={() => { if (isNearBottom(240)) scrollToBottom(); }}
                        onclick={() => openPreview(msg.image_url!, 'Изображение')}
                      />
                    {/if}
                    {#if timeLabel}
                      <div class="media-view-badge">
                        <span class="view-time">{timeLabel}</span>
                      </div>
                    {/if}
                  </div>
                {/if}

                {#if msg.text && msg.text.startsWith('https://apple.com')}
                  <!-- Link Preview Card -->
                  <a
                    href={msg.text}
                    target="_blank"
                    rel="noreferrer"
                    class="link-preview-card"
                  >
                    <div class="link-thumbnail-box">
                      <div class="laptop-icon-mock">
                        <Bot size={18} />
                      </div>
                    </div>
                    <div class="link-info-col">
                      <div class="link-title-line">
                        <span class="link-icon"><Link size={12} /></span>
                        <span class="link-title-text">Блог: Полезные аксессуары на Mac</span>
                      </div>
                      <span class="link-desc-text">Последние обновления, советы и гайды по экосистеме Apple.</span>
                    </div>
                    <span class="link-arrow"><ChevronRight size={15} /></span>
                  </a>
                {:else if msg.text}
                  <div
                    class="text-bubble-box is-incoming"
                    class:is-grouped-prev={groupedPrev}
                    class:is-grouped-next={groupedNext}
                  >
                    <p class="bubble-p">{@html renderMarkdown(msg.text)}</p>
                  </div>
                {/if}

                {#if showTime}
                  <span class="msg-time-caption is-incoming">{timeLabel}</span>
                {/if}
              </div>
            </div>
          {/if}
        {/each}
        <div class="messages-bottom-anchor" aria-hidden="true"></div>
        </div>
      {/if}
      </div>

      <!-- Noctilun Slot: chat.input.banner (Flagship AI Draft Banner) -->
      {#if aiDraft}
        <div class="chat-input-banner" role="region" aria-label="Сгенерированный черновик Noctilun AI">
          <div class="banner-top-row">
            <div class="banner-title-box">
              <div class="banner-icon-circle">
                <Bot size={14} />
              </div>
              <div class="banner-headings">
                <span class="banner-title">Ответ подготовлен ассистентом Noctilun</span>
                <span class="banner-source-tag">{aiDraft.source}</span>
              </div>
            </div>
            <button type="button" class="banner-dismiss-btn" onclick={dismissAiDraft} title="Отклонить черновик">
              <X size={14} />
            </button>
          </div>

          <div class="banner-body">
            <p class="banner-draft-text">{aiDraft.text}</p>
          </div>

          <div class="banner-footer-actions">
            <button type="button" class="banner-apply-btn" onclick={applyAiDraft} title="Вставить текст в поле ввода">
              <Check size={13} />
              <span>Вставить в поле ввода</span>
            </button>
            <button type="button" class="banner-cancel-btn" onclick={dismissAiDraft}>
              Отклонить
            </button>
            <span class="banner-hint">Решение за вами: текст не будет отправлен автоматически</span>
          </div>
        </div>
      {/if}

      <!-- Bottom Floating Capsule Input Bar (Matching Screenshot) -->
      <div class="input-capsule-container">
        <!-- Hidden file input triggered by paperclip -->
        <input
          type="file"
          accept="image/*"
          bind:this={fileInputRef}
          onchange={handleFileSelect}
          style="display: none;"
        />

        {#if attachedImage}
          <div class="attachment-preview-card">
            <button
              type="button"
              class="attachment-thumb-wrap"
              onclick={() => openPreview(attachedImage!.dataUrl, attachedImage!.name)}
              title="Нажмите для предпросмотра в полный размер"
            >
              <img src={attachedImage.dataUrl} alt={attachedImage.name} class="attachment-thumb-img" />
              <div class="attachment-thumb-hover">
                <Eye size={13} />
              </div>
            </button>

            <button
              type="button"
              class="attachment-info"
              onclick={() => openPreview(attachedImage!.dataUrl, attachedImage!.name)}
            >
              <span class="attachment-filename">{attachedImage.name}</span>
              <span class="attachment-filesize">{attachedImage.sizeFormatted}</span>
            </button>

            <div class="attachment-actions">
              <button
                type="button"
                class="attachment-action-btn edit-btn"
                onclick={openEditor}
                title="Редактировать изображение (кадрирование, стрелки, блюр, текст)"
              >
                <Pencil size={12} />
                <span>Редактор</span>
              </button>

              <button
                type="button"
                class="attachment-action-btn remove-btn"
                onclick={removeAttachedImage}
                title="Удалить прикрепленное изображение"
              >
                <X size={13} />
              </button>
            </div>
          </div>
        {/if}

        <div class="input-pill-capsule">
          <button
            type="button"
            class="capsule-icon-btn"
            onclick={handleAttachClick}
            title="Прикрепить скриншот или фото"
          >
            <Paperclip size={18} />
          </button>

          <div class="capsule-divider"></div>

          <textarea
            bind:this={chatInputRef}
            bind:value={inputText}
            onkeydown={handleKeydown}
            oninput={handleInputChange}
            onpaste={handlePaste}
            placeholder="Написать сообщение..."
            rows="1"
            class="capsule-textarea"
          ></textarea>

          <div class="capsule-divider"></div>

          <div class="capsule-actions-right">
            <button
              type="button"
              class="capsule-icon-btn"
              onclick={generateAiDraft}
              disabled={isAiGeneratingDraft}
              title="Подготовить ответ через ИИ (Ctrl+Shift+Space)"
            >
              <Bot size={17} />
            </button>

            <button
              type="button"
              class="capsule-icon-btn"
              onclick={handleStickerClick}
              title="Стикеры"
            >
              <Sticker size={18} />
            </button>

            <button
              type="button"
              class="capsule-icon-btn btn-send-active"
              onclick={handleSend}
              disabled={!inputText.trim() && !attachedImage}
              title="Отправить (Enter)"
            >
              <Send size={16} />
            </button>
          </div>
        </div>
      </div>
    {/if}
  </main>

  {#if chatsStore.activeChat}
    <div
      class="peer-sidebar-shell"
      class:is-open={isPeerSidebarOpen}
      inert={!isPeerSidebarOpen}
      aria-hidden={!isPeerSidebarOpen}
    >
      <PeerInfoSidebar
        chat={chatsStore.activeChat}
        cleanUsername={activePeerCleanName}
        messages={chatsStore.messages}
        hasMoreHistory={chatsStore.hasMoreHistory}
        isLoadingOlder={chatsStore.isLoadingOlderMessages}
        peerStatus={chatsStore.activePeerStatus}
        peerOnline={chatsStore.activePeerOnline}
        isPinned={Boolean(pinnedChats[chatsStore.activeChat.id])}
        label={activePeerLabel}
        note={activePeerNote}
        buyerOrders={activeBuyerOrders}
        presetLabels={chatTagCatalog}
        onClose={togglePeerSidebar}
        onOpenProfile={() => openProfileForChat(chatsStore.activeChat)}
        onTogglePin={() => togglePinChat(chatsStore.activeChat)}
        onOpenFunPay={() => openChatOnFunPay(chatsStore.activeChat)}
        onSetLabel={(lbl) => setLabelForChat(chatsStore.activeChat, lbl)}
        onUpdateTagCatalog={updateTagCatalog}
        onSaveNote={(text) => savePeerNoteForChat(chatsStore.activeChat, text)}
        onOpenOrder={openOrderOnFunPay}
        onOpenImage={openPreview}
        onOpenUrl={openExternalLink}
        onOpenSearch={toggleInChatSearch}
        onLoadOlder={() => void chatsStore.loadOlderMessages()}
        onCopyTranscript={copyChatTranscript}
        onHideChat={() => toggleHideChat(chatsStore.activeChat)}
      />
    </div>
  {/if}
</div>

<!-- Cursor-anchored Chat List Right-Click Context Menu -->
<span class="chat-context-anchor" bind:this={contextAnchorEl} aria-hidden="true"></span>
<div
  id="chat-list-context-menu"
  bind:this={contextMenuEl}
  class="chat-actions-menu chat-context-popover"
  {...({ popover: 'auto' } as Record<string, any>)}
  ontoggle={handleContextMenuToggle}
>
  {#if contextMenuChat}
    {@const ctxChat = contextMenuChat}
    {@const ctxLabel = getLabelForChat(ctxChat)}
    {@const ctxPinned = Boolean(pinnedChats[ctxChat.id])}
    {@const ctxHidden = hiddenChatIds.includes(ctxChat.id)}
    {@const ctxNote = peerNotes[getPeerStorageKey(ctxChat)] || ''}
    <div class="chat-context-peer-head">
      <span class="ccp-name">{cleanNickname(ctxChat.peer_username)}</span>
      <span class="ccp-id">#{ctxChat.id}</span>
    </div>

    <div
      bind:this={contextMenuGroupEl}
      class="chat-context-group"
      {...({ focusgroup: 'menu nomemory' } as Record<string, any>)}
      role={supportsNativeFocusGroup ? undefined : 'menu'}
      aria-label={`Действия для ${cleanNickname(ctxChat.peer_username)}`}
      onkeydown={handleContextMenuKeydown}
    >
      <button
        type="button"
        class="chat-menu-item"
        role={supportsNativeFocusGroup ? undefined : 'menuitem'}
        onclick={() => togglePinChat(ctxChat)}
      >
        {#if ctxPinned}
          <PinOff size={14} />
          <span>Открепить диалог</span>
        {:else}
          <Pin size={14} />
          <span>Закрепить диалог</span>
        {/if}
      </button>

      {#if ctxChat.unread}
        <button
          type="button"
          class="chat-menu-item"
          role={supportsNativeFocusGroup ? undefined : 'menuitem'}
          onclick={() => markChatReadLocally(ctxChat)}
        >
          <CheckCheck size={14} />
          <span>Отметить прочитанным</span>
        </button>
      {/if}

      <button
        type="button"
        class="chat-menu-item"
        role={supportsNativeFocusGroup ? undefined : 'menuitem'}
        onclick={() => openNoteForChat(ctxChat)}
      >
        <StickyNote size={14} />
        <span>{ctxNote ? 'Изменить заметку' : 'Добавить заметку'}</span>
      </button>

      <button
        type="button"
        class="chat-menu-item"
        role={supportsNativeFocusGroup ? undefined : 'menuitem'}
        onclick={() => openOrdersForChat(ctxChat)}
      >
        <ShoppingBag size={14} />
        <span>Заказы покупателя</span>
      </button>

      <hr class="chat-menu-divider" />

      <div class="chat-menu-section-label">
        <Tag size={12} />
        <span>Добавить тег</span>
      </div>
      <div class="chat-menu-labels-row">
        {#each chatTagCatalog as lbl (lbl.id)}
          {@const isSel = ctxLabel?.name === lbl.name}
          <button
            type="button"
            class="chat-label-chip"
            class:is-selected={isSel}
            onclick={() => {
              setLabelForChat(ctxChat, isSel ? null : { id: lbl.id, name: lbl.name, color: lbl.color });
              closeAllChatPopovers();
            }}
          >
            <span class="chat-label-dot" style:background-color={lbl.color}></span>
            <span>{lbl.name}</span>
          </button>
        {/each}
      </div>

      <hr class="chat-menu-divider" />

      <button
        type="button"
        class="chat-menu-item"
        role={supportsNativeFocusGroup ? undefined : 'menuitem'}
        onclick={() => openProfileForChat(ctxChat)}
      >
        <User size={14} />
        <span>Профиль собеседника</span>
      </button>

      <button
        type="button"
        class="chat-menu-item"
        role={supportsNativeFocusGroup ? undefined : 'menuitem'}
        onclick={() => openChatOnFunPay(ctxChat)}
      >
        <ExternalLink size={14} />
        <span>Открыть чат на FunPay</span>
      </button>

      <button
        type="button"
        class="chat-menu-item"
        role={supportsNativeFocusGroup ? undefined : 'menuitem'}
        onclick={() => copyPeerUsername(ctxChat)}
      >
        <Copy size={14} />
        <span>Скопировать никнейм</span>
      </button>

      <hr class="chat-menu-divider" />

      <button
        type="button"
        class="chat-menu-item"
        class:is-danger={!ctxHidden}
        role={supportsNativeFocusGroup ? undefined : 'menuitem'}
        onclick={() => toggleHideChat(ctxChat)}
      >
        {#if ctxHidden}
          <Eye size={14} />
          <span>Вернуть в список</span>
        {:else}
          <EyeOff size={14} />
          <span>Скрыть диалог</span>
        {/if}
      </button>
    </div>
  {/if}
</div>

<!-- Full Image Preview Modal -->
<ImagePreviewModal
  isOpen={isPreviewModalOpen}
  imageUrl={previewModalUrl}
  imageName={previewModalName}
  onClose={() => (isPreviewModalOpen = false)}
  onOpenEditor={() => {
    if (attachedImage) {
      isEditorModalOpen = true;
    }
  }}
/>

<!-- Full Image Editor Modal -->
{#if attachedImage}
  <ImageEditorModal
    isOpen={isEditorModalOpen}
    imageUrl={attachedImage.dataUrl}
    imageName={attachedImage.name}
    onSave={handleEditorSave}
    onClose={() => (isEditorModalOpen = false)}
  />
{/if}

<!-- Peer FunPay Profile Modal -->
<UserProfileModal
  bind:open={isPeerProfileModalOpen}
  chatId={modalTargetChat?.id || null}
  username={cleanNickname(modalTargetChat?.peer_username)}
  avatarUrl={modalTargetChat?.peer_avatar_url || null}
  peerStatus={modalTargetChat && modalTargetChat.id === chatsStore.activeChat?.id ? chatsStore.activePeerStatus : undefined}
  peerOnline={modalTargetChat && modalTargetChat.id === chatsStore.activeChat?.id ? chatsStore.activePeerOnline : false}
/>

<style>
  /* 4px Spacing Grid & Minimalist macOS Architecture */
  .chats-workspace {
    display: flex;
    flex-direction: row;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background-color: transparent !important;
  }

  /* Left Panel: Search & Chat List */
  .chats-list-panel {
    width: 310px;
    height: 100%;
    background-color: var(--bg-surface);
    border-right: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
    transition: background-color 0.25s ease, border-color 0.25s ease;
  }

  :root[data-glass="true"] .chats-list-panel,
  :root[data-theme="glass"] .chats-list-panel {
    background-color: var(--bg-glass-surface) !important;
    backdrop-filter: blur(20px) saturate(150%) !important;
    -webkit-backdrop-filter: blur(20px) saturate(150%) !important;
    border-right: 1px solid var(--border-divider) !important;
  }

  .list-header {
    padding: 16px 16px 12px 16px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    -webkit-app-region: drag;
  }

  .search-pill-box {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-radius: 12px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    -webkit-app-region: no-drag;
    transition: border-color var(--duration-fast), box-shadow var(--duration-fast);
  }

  :root[data-glass="true"] .search-pill-box,
  :root[data-theme="glass"] .search-pill-box {
    background: var(--bg-glass-card) !important;
    border: 1px solid var(--border-divider) !important;
    backdrop-filter: blur(8px) !important;
  }

  .search-pill-box:focus-within {
    border-color: var(--color-accent);
    box-shadow: var(--shadow-focus);
  }

  .search-input {
    flex: 1;
    background: transparent;
    border: none;
    outline: none;
    font-size: 13px;
    color: var(--text-primary);
  }

  .search-input::placeholder {
    color: var(--text-muted);
  }

  .section-title-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 4px;
    -webkit-app-region: no-drag;
  }

  .section-title {
    font-size: 14px;
    font-weight: 500;
    color: var(--text-primary);
    margin: 0;
    letter-spacing: -0.01em;
  }

  .filter-action-btn {
    background: transparent;
    border: none;
    color: var(--text-muted);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    border-radius: 6px;
    padding: 4px;
    transition: color var(--duration-fast);
  }

  .filter-action-btn:hover {
    color: var(--text-primary);
  }

  /* Chat List Scroll */
  .chats-scroll-list {
    flex: 1;
    overflow-y: auto;
    padding: 4px 8px 16px 8px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .chat-card-item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 12px;
    background: transparent;
    border: 1px solid transparent;
    text-align: left;
    cursor: pointer;
    transition: background-color var(--duration-fast) var(--anim-ease),
                border-color var(--duration-fast) var(--anim-ease);
    width: 100%;
  }

  .chat-card-item:hover {
    background: var(--bg-hover);
  }

  .chat-card-item.is-active {
    background: var(--color-accent-subtle) !important;
    border: 1px solid var(--color-accent-border) !important;
    box-shadow: var(--shadow-xs);
    position: relative;
  }

  .chat-card-item.is-active::before {
    content: '';
    position: absolute;
    left: 0;
    top: 18%;
    bottom: 18%;
    width: 3px;
    border-radius: 0 4px 4px 0;
    background: var(--color-accent);
  }

  .card-avatar-box {
    position: relative;
    width: 38px;
    height: 38px;
    border-radius: var(--radius-full);
    flex-shrink: 0;
  }

  .chat-unread-dot {
    position: absolute;
    top: 0;
    right: 0;
    width: 8px;
    height: 8px;
    border-radius: var(--radius-full);
    background-color: var(--color-accent, #3b82f6);
    border: 1.5px solid var(--bg-surface);
  }

  .card-text-col {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .card-top-line {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
  }

  .card-peer-name {
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    display: inline-flex;
    align-items: center;
    max-width: 100%;
  }

  .card-bottom-line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .card-snippet-text {
    font-size: 12.5px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Right Column: Conversation */
  .chat-conversation-area {
    flex: 1;
    min-width: 0;
    height: 100%;
    background-color: var(--bg-window);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    transition: background-color 0.25s ease;
  }

  :root[data-glass="true"] .chat-conversation-area,
  :root[data-theme="glass"] .chat-conversation-area {
    background-color: var(--bg-glass-viewport) !important;
    backdrop-filter: blur(16px) !important;
    -webkit-backdrop-filter: blur(16px) !important;
  }

  :root[data-theme="glass"] .chat-conversation-area {
    background-color: transparent !important;
    backdrop-filter: none !important;
    -webkit-backdrop-filter: none !important;
  }

  .empty-conversation-state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--text-muted);
  }

  .empty-chats-placeholder {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    padding: 48px 20px;
    gap: 8px;
    color: var(--text-muted);
  }

  .placeholder-icon {
    color: var(--color-accent);
    opacity: 0.8;
    margin-bottom: 4px;
  }

  .placeholder-title {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .placeholder-desc {
    font-size: 11px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .empty-title {
    font-size: 15px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .empty-sub {
    font-size: 13px;
  }

  /* Conversation Header */
  .conversation-header {
    height: 80px;
    padding: 36px 20px 8px 20px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-bottom: 1px solid var(--border-subtle);
    background: transparent;
    -webkit-app-region: drag;
    flex-shrink: 0;
    transition: background-color 0.25s ease, border-color 0.25s ease;
  }

  :root[data-glass="true"] .conversation-header,
  :root[data-theme="glass"] .conversation-header {
    background: var(--bg-glass-header) !important;
    backdrop-filter: blur(18px) saturate(150%) !important;
    -webkit-backdrop-filter: blur(18px) saturate(150%) !important;
    border-bottom: 1px solid var(--border-subtle) !important;
  }

  .peer-profile-row {
    display: flex;
    align-items: center;
    gap: 12px;
    -webkit-app-region: no-drag;
  }

  .peer-profile-trigger {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 4px 10px 4px 4px;
    margin: -4px 0 -4px -4px;
    border: none;
    border-radius: 12px;
    background: transparent;
    color: inherit;
    text-align: left;
    cursor: pointer;
    -webkit-app-region: no-drag;
    transition: background-color 0.16s ease;
  }

  .peer-profile-trigger:hover {
    background: rgba(255, 255, 255, 0.06);
  }

  .peer-profile-trigger:hover .active-peer-title {
    opacity: 0.92;
  }

  .peer-avatar-circle {
    width: 36px;
    height: 36px;
    border-radius: var(--radius-full);
    overflow: hidden;
    flex-shrink: 0;
  }

  .peer-details-col {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .peer-name-verified-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .active-peer-title {
    font-size: 16.5px;
    font-weight: 600;
    color: var(--text-primary);
    display: inline-flex;
    align-items: center;
  }

  .active-status-text {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-muted);
    font-weight: 500;
  }

  .active-status-text.is-online {
    color: var(--color-success);
  }

  .status-indicator-dot {
    width: 6.5px;
    height: 6.5px;
    border-radius: 50%;
    background-color: var(--text-muted);
    flex-shrink: 0;
  }

  .status-indicator-dot.is-online {
    background-color: var(--color-success);
  }

  .header-action-buttons {
    display: flex;
    align-items: center;
    gap: 4px;
    -webkit-app-region: no-drag;
  }

  .header-round-btn {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    background: transparent;
    border: none;
    color: var(--text-muted);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color var(--duration-fast), color var(--duration-fast);
  }

  .header-round-btn:hover {
    background: var(--bg-hover, rgba(125, 125, 125, 0.08));
    color: var(--text-primary);
  }

  /* Messages Stream */
  .messages-stream-box {
    flex: 1;
    overflow-y: auto;
    overflow-anchor: auto;
    padding: 16px 24px 18px;
    display: flex;
    flex-direction: column;
  }

  .messages-flow-wrap {
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: 100%;
    margin-top: auto;
  }

  .messages-bottom-anchor {
    height: 1px;
    width: 100%;
    flex-shrink: 0;
    scroll-initial-target: nearest;
  }

  /* Real-bubble Skeleton Shimmer (uses actual .message-item-row, .text-bubble-box, .chat-card-item shells) */
  .messages-skeleton-flow {
    margin-top: auto;
  }

  .is-skeleton-row,
  .is-skeleton-card {
    pointer-events: none;
    user-select: none;
  }

  .is-skeleton-row {
    animation: none !important;
  }

  .is-skeleton-bubble {
    position: relative;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    gap: 7px !important;
    padding: 10px 14px !important;
  }

  .is-skeleton-bubble.is-outgoing {
    background: rgba(10, 132, 255, 0.14);
    border-color: rgba(10, 132, 255, 0.22);
    box-shadow: none;
  }

  .bubble-meta-row {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
    align-self: flex-end;
  }

  .is-skeleton-bubble::after {
    content: '';
    position: absolute;
    inset: 0;
    transform: translateX(-100%);
    background: linear-gradient(
      105deg,
      transparent 0%,
      rgba(255, 255, 255, 0.03) 25%,
      rgba(255, 255, 255, 0.14) 50%,
      rgba(255, 255, 255, 0.03) 75%,
      transparent 100%
    );
    pointer-events: none;
  }

  .is-skeleton-bubble.is-outgoing::after {
    background: linear-gradient(
      105deg,
      transparent 0%,
      rgba(96, 165, 250, 0.04) 25%,
      rgba(147, 197, 253, 0.22) 50%,
      rgba(96, 165, 250, 0.04) 75%,
      transparent 100%
    );
  }

  :root[data-theme="light"] .is-skeleton-bubble::after {
    background: linear-gradient(
      105deg,
      transparent 0%,
      rgba(0, 0, 0, 0.01) 25%,
      rgba(0, 0, 0, 0.06) 50%,
      rgba(0, 0, 0, 0.01) 75%,
      transparent 100%
    );
  }

  .sk-shimmer {
    position: relative;
    overflow: hidden;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.09);
  }

  :root[data-theme="light"] .sk-shimmer {
    background: rgba(0, 0, 0, 0.08);
  }

  .sk-shimmer::after {
    content: '';
    position: absolute;
    inset: 0;
    transform: translateX(-100%);
    background: linear-gradient(
      90deg,
      transparent 0%,
      rgba(255, 255, 255, 0.22) 50%,
      transparent 100%
    );
  }

  :root[data-theme="light"] .sk-shimmer::after {
    background: linear-gradient(
      90deg,
      transparent 0%,
      rgba(255, 255, 255, 0.65) 50%,
      transparent 100%
    );
  }

  @media (prefers-reduced-motion: no-preference) {
    .is-skeleton-bubble::after,
    .sk-shimmer::after {
      animation: skShimmerWave 1.35s infinite cubic-bezier(0.4, 0, 0.2, 1);
      animation-delay: var(--sk-delay, 0s);
    }
  }

  .sk-avatar-40 {
    width: 40px;
    height: 40px;
    border-radius: var(--radius-full);
  }

  .sk-avatar-30 {
    width: 30px;
    height: 30px;
    border-radius: var(--radius-full);
  }

  .sk-line {
    height: 12px;
    border-radius: 6px;
  }

  .sk-line-muted {
    background: rgba(255, 255, 255, 0.06);
  }

  :root[data-theme="light"] .sk-line-muted {
    background: rgba(0, 0, 0, 0.05);
  }

  .sk-line-accent {
    background: var(--color-accent-subtle, rgba(59, 130, 246, 0.22));
  }

  .sk-name-pill {
    height: 11px;
    border-radius: 5px;
    display: inline-block;
  }

  .sk-time-pill {
    width: 32px;
    height: 9px;
    border-radius: 4px;
    display: inline-block;
    opacity: 0.7;
  }

  @keyframes skShimmerWave {
    0% {
      transform: translateX(-100%);
    }
    100% {
      transform: translateX(100%);
    }
  }

  .chat-sync-spinner {
    display: inline-flex;
    align-items: center;
    color: var(--color-accent-text);
    margin-left: 6px;
  }

  :global(.spin-icon) {
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }

  .older-history-trigger-row {
    align-self: center;
    display: flex;
    justify-content: center;
    margin: 8px 0 4px;
    width: 100%;
  }

  .older-history-loader {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 14px;
    border-radius: 20px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    font-size: 12px;
    color: var(--text-muted);
    backdrop-filter: blur(8px);
  }

  .load-more-history-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 6px 16px;
    border-radius: 20px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    color: var(--text-secondary);
    font-size: 12px;
    cursor: pointer;
    transition: all 0.2s ease;
    box-shadow: var(--shadow-xs);
  }

  .load-more-history-btn:hover {
    background: var(--bg-elevated);
    border-color: var(--border-hover);
    color: var(--text-primary);
  }

  .history-start-badge {
    align-self: center;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    border-radius: 12px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    font-size: 11px;
    color: var(--text-muted);
    opacity: 0.85;
    margin: 6px 0 2px;
    user-select: none;
  }

  :global(.spin-ico) {
    animation: spin 1s linear infinite;
  }

  .date-badge-pill {
    align-self: center;
    padding: 4px 12px;
    border-radius: 12px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    font-size: 11.5px;
    color: var(--text-muted);
    user-select: none;
  }

  /* Centered FunPay Official Verified Notification Card */
  .message-item-system {
    align-self: center;
    width: 100%;
    max-width: 580px;
    display: flex;
    justify-content: center;
    margin: 6px 0;
  }

  .system-message-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 7px;
    padding: 10px 20px;
    border-radius: 14px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    box-shadow: var(--shadow-card);
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
    text-align: center;
    transition: background-color var(--duration-fast), border-color var(--duration-fast);
  }

  .system-card-top-row {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    user-select: none;
  }

  .system-official-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--color-success-subtle);
    border: 1px solid color-mix(in srgb, var(--color-success) 28%, transparent);
    color: var(--color-success);
  }

  :global(.system-verified-ico) {
    color: var(--color-success);
    flex-shrink: 0;
  }

  .system-verified-brand {
    font-weight: 700;
    font-size: 11.5px;
    letter-spacing: 0.03em;
  }

  .system-verified-label {
    font-size: 10px;
    font-weight: 500;
    opacity: 0.85;
  }

  .system-tag-pill {
    font-size: 10.5px;
    padding: 2px 7px;
    border-radius: 6px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
    font-weight: 500;
  }

  .system-bullet {
    color: var(--text-muted);
    font-size: 10px;
  }

  .system-time {
    color: var(--text-muted);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }

  .system-body-text {
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-primary);
    user-select: text;
    -webkit-user-select: text;
    font-weight: 450;
  }

  .system-body-text :global(p) {
    margin: 0;
  }

  .system-body-text :global(a) {
    color: var(--color-accent-text, #3b82f6);
    text-decoration: underline;
    text-underline-offset: 2px;
    font-weight: 600;
    transition: opacity var(--duration-fast);
  }

  .system-body-text :global(a:hover) {
    opacity: 0.8;
  }

  .system-body-text :global(a:hover) {
    opacity: 0.8;
  }

  .message-item-system {
    opacity: 1;
  }

  .message-item-row {
    display: flex;
    align-items: flex-end;
    gap: 8px;
    width: 100%;
    opacity: 1;
  }

  .message-item-row.is-grouped-prev {
    margin-top: -6px;
  }

  .message-item-row.is-incoming {
    align-self: flex-start;
    justify-content: flex-start;
    max-width: 660px;
    transform-origin: left bottom;
  }

  .message-item-row.is-outgoing {
    align-self: flex-end;
    justify-content: flex-end;
    margin-left: auto;
    max-width: 560px;
    transform-origin: right bottom;
  }

  .msg-sender-avatar {
    width: 28px;
    height: 28px;
    border-radius: var(--radius-full);
    overflow: hidden;
    flex-shrink: 0;
    margin-bottom: 1px;
  }

  .msg-sender-avatar.with-caption {
    margin-bottom: 18px;
  }

  .msg-avatar-spacer {
    width: 28px;
    height: 1px;
    flex-shrink: 0;
  }

  .msg-bubble-col {
    display: flex;
    flex-direction: column;
    gap: 3px;
    max-width: 540px;
  }

  .msg-bubble-col.is-outgoing {
    align-items: flex-end;
  }

  .msg-bubble-col.is-incoming {
    align-items: flex-start;
  }

  .msg-sender-header {
    font-size: 12.5px;
    font-weight: 600;
    letter-spacing: -0.005em;
    color: var(--text-secondary);
    margin-left: 6px;
    margin-bottom: 2px;
    display: inline-flex;
    align-items: center;
  }

  .msg-sender-header.is-outgoing {
    margin-left: 0;
    margin-right: 6px;
    align-self: flex-end;
  }

  .text-bubble-box {
    border-radius: 18px;
    padding: 9px 14px;
    max-width: 100%;
    transition:
      background-color var(--duration-fast),
      border-color var(--duration-fast);
  }

  .text-bubble-box.is-outgoing {
    background: var(--bubble-outgoing-bg);
    color: var(--bubble-outgoing-text, #ffffff);
    border: 1px solid var(--bubble-outgoing-border);
    border-radius: 18px;
    box-shadow: 0 1px 2px rgba(0, 113, 227, 0.16);
  }

  .text-bubble-box.is-outgoing.is-grouped-prev {
    border-top-right-radius: 6px;
  }

  .text-bubble-box.is-outgoing.is-grouped-next {
    border-bottom-right-radius: 6px;
  }

  .text-bubble-box.is-outgoing:not(.is-grouped-next) {
    border-bottom-right-radius: 5px;
  }

  .text-bubble-box.is-incoming {
    background: var(--bubble-incoming-bg);
    color: var(--text-primary);
    border: 1px solid var(--bubble-incoming-border);
    border-radius: 18px;
    box-shadow: var(--shadow-xs);
  }

  .text-bubble-box.is-incoming.is-grouped-prev {
    border-top-left-radius: 6px;
  }

  .text-bubble-box.is-incoming.is-grouped-next {
    border-bottom-left-radius: 6px;
  }

  .text-bubble-box.is-incoming:not(.is-grouped-next) {
    border-bottom-left-radius: 5px;
  }

  .bubble-p {
    margin: 0;
    font-size: 13.5px;
    line-height: 1.42;
    color: inherit;
    word-break: break-word;
    user-select: text;
    -webkit-user-select: text;
  }

  .bubble-p :global(p) {
    margin: 0;
  }

  .bubble-p :global(p + p) {
    margin-top: 6px;
  }

  .text-bubble-box.is-outgoing .bubble-p :global(a) {
    color: #eaf5ff;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .msg-time-caption {
    font-size: 10.5px;
    line-height: 1;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
    padding: 2px 6px 0;
    user-select: none;
  }

  .msg-time-caption.is-outgoing {
    align-self: flex-end;
  }

  .msg-time-caption.is-incoming {
    align-self: flex-start;
  }

  /* Media Card */
  .media-card-wrap {
    position: relative;
    max-width: 320px;
    border-radius: 8px;
    overflow: hidden;
    border: 1px solid var(--border-subtle);
  }

  .media-img {
    width: 100%;
    display: block;
    border-radius: 8px;
  }

  .media-view-badge {
    position: absolute;
    bottom: 8px;
    right: 8px;
    display: inline-flex;
    align-items: center;
    padding: 2px 8px;
    border-radius: 6px;
    background: rgba(0, 0, 0, 0.65);
    color: rgba(255, 255, 255, 0.85);
    font-size: 10.5px;
    font-variant-numeric: tabular-nums;
    backdrop-filter: blur(4px);
  }

  .view-time {
    margin-left: 2px;
  }

  /* Link Preview Card */
  .link-preview-card {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    border-radius: 8px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    text-decoration: none;
    transition: background-color var(--duration-fast), border-color var(--duration-fast);
    max-width: 520px;
  }

  .link-preview-card:hover {
    background: var(--bg-elevated);
    border-color: var(--border-divider);
  }

  .link-thumbnail-box {
    width: 44px;
    height: 44px;
    border-radius: 10px;
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .laptop-icon-mock {
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .link-info-col {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .link-title-line {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .link-icon {
    color: var(--color-accent-text, #3b82f6);
  }

  .link-title-text {
    font-size: 13px;
    font-weight: 500;
    color: var(--color-accent-text, #3b82f6);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .link-desc-text {
    font-size: 11.5px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .link-arrow {
    color: var(--text-muted);
    flex-shrink: 0;
  }

  /* Noctilun Flagship AI Draft Banner */
  .chat-input-banner {
    margin: 0 20px 8px 20px;
    padding: 12px 16px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .banner-top-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .banner-title-box {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .banner-icon-circle {
    width: 24px;
    height: 24px;
    border-radius: 8px;
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .banner-headings {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .banner-title {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .banner-source-tag {
    font-size: 11px;
    color: var(--text-muted);
    font-family: var(--font-mono);
  }

  .banner-dismiss-btn {
    width: 22px;
    height: 22px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: transparent;
    border: none;
    color: var(--text-muted);
    border-radius: 4px;
    cursor: pointer;
  }

  .banner-dismiss-btn:hover {
    color: var(--text-primary);
  }

  .banner-body {
    padding: 8px 12px;
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    border-radius: 10px;
  }

  .banner-draft-text {
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-primary);
    margin: 0;
    user-select: text;
    -webkit-user-select: text;
  }

  .banner-footer-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .banner-apply-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border-radius: 8px;
    background: var(--color-accent);
    color: #ffffff;
    font-size: 12px;
    font-weight: 500;
    border: none;
    cursor: pointer;
    transition: background-color var(--duration-fast);
  }

  .banner-apply-btn:hover {
    background: var(--color-accent-hover);
  }

  .banner-cancel-btn {
    padding: 6px 12px;
    border-radius: 8px;
    background: transparent;
    border: 1px solid var(--border-divider);
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
  }

  .banner-cancel-btn:hover {
    color: var(--text-primary);
    border-color: var(--border-hover);
  }

  .banner-hint {
    font-size: 11px;
    color: var(--text-muted);
    margin-left: 4px;
  }

  /* Bottom Floating Pill Input Capsule */
  .input-capsule-container {
    padding: 0 20px 16px 20px;
  }

  /* Miniature Screenshot/Photo Attachment Card */
  .attachment-preview-card {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px 6px 6px;
    margin-bottom: 8px;
    border-radius: 12px;
    background: var(--bg-surface, rgba(255, 255, 255, 0.05));
    border: 1px solid var(--border-divider, rgba(255, 255, 255, 0.1));
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.25);
    max-width: 380px;
    animation: slideUpFade 0.15s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes slideUpFade {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .attachment-thumb-wrap {
    position: relative;
    width: 38px;
    height: 38px;
    border-radius: 8px;
    overflow: hidden;
    background: #000000;
    border: 1px solid rgba(255, 255, 255, 0.1);
    padding: 0;
    cursor: pointer;
    flex-shrink: 0;
  }

  .attachment-thumb-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .attachment-thumb-hover {
    position: absolute;
    inset: 0;
    background: rgba(0, 0, 0, 0.5);
    display: flex;
    align-items: center;
    justify-content: center;
    color: #ffffff;
    opacity: 0;
    transition: opacity 0.12s ease;
  }

  .attachment-thumb-wrap:hover .attachment-thumb-hover {
    opacity: 1;
  }

  .attachment-info {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
    cursor: pointer;
    background: transparent;
    border: none;
    text-align: left;
    padding: 0;
  }

  .attachment-filename {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-primary, #ffffff);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 170px;
  }

  .attachment-filesize {
    font-size: 11px;
    color: var(--text-muted, #94a3b8);
  }

  .attachment-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .attachment-action-btn {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 26px;
    padding: 0 8px;
    border-radius: 6px;
    border: none;
    background: var(--bg-hover);
    color: var(--text-secondary);
    font-size: 11.5px;
    cursor: pointer;
    transition: all 0.12s ease;
  }

  .attachment-action-btn:hover {
    background: var(--bg-elevated);
    color: var(--text-primary);
  }

  .attachment-action-btn.edit-btn {
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
    border: 1px solid var(--color-accent-border);
  }

  .attachment-action-btn.edit-btn:hover {
    background: var(--color-accent);
    color: #ffffff;
  }

  .attachment-action-btn.remove-btn {
    width: 26px;
    padding: 0;
    justify-content: center;
    color: var(--text-muted);
  }

  .attachment-action-btn.remove-btn:hover {
    color: var(--color-danger);
    background: var(--color-danger-subtle);
  }

  /* Thin Divider Line inside Input Capsule */
  .capsule-divider {
    width: 1px;
    height: 18px;
    background: var(--border-divider);
    flex-shrink: 0;
    margin: 0 3px;
    opacity: 0.85;
  }

  .clickable-media {
    cursor: pointer;
    transition: transform 0.15s ease, opacity 0.15s ease;
  }

  .clickable-media:hover {
    opacity: 0.92;
    transform: scale(1.01);
  }

  .input-pill-capsule {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    border-radius: 24px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    box-shadow: var(--shadow-sm);
    transition: border-color var(--duration-fast), background-color var(--duration-fast), box-shadow var(--duration-fast);
  }

  :root[data-glass="true"] .input-pill-capsule,
  :root[data-theme="glass"] .input-pill-capsule {
    background: var(--bg-glass-capsule) !important;
    border: 1px solid var(--border-divider) !important;
    backdrop-filter: blur(12px) !important;
    -webkit-backdrop-filter: blur(12px) !important;
  }

  .input-pill-capsule:focus-within {
    border-color: var(--color-accent);
    box-shadow: var(--shadow-focus);
    background: var(--bg-card);
  }

  .capsule-textarea {
    flex: 1;
    border: none !important;
    background: transparent !important;
    outline: none !important;
    box-shadow: none !important;
    backdrop-filter: none !important;
    resize: none;
    font-size: 13.5px;
    color: var(--text-primary);
    font-family: inherit;
    line-height: 1.45;
    padding: 6px 4px;
    min-height: 24px;
    max-height: 140px;
    field-sizing: content;
    overflow-y: auto;
  }

  .capsule-textarea::placeholder {
    color: var(--text-muted);
  }

  .capsule-actions-right {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .capsule-icon-btn {
    width: 30px;
    height: 30px;
    border-radius: var(--radius-full);
    background: transparent;
    border: none;
    color: var(--text-muted);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: color var(--duration-fast), background-color var(--duration-fast);
  }

  .capsule-icon-btn:hover {
    color: var(--text-primary);
    background: var(--bg-hover, rgba(125, 125, 125, 0.08));
  }

  .btn-send-active {
    color: #ffffff;
    background: var(--color-accent);
  }

  .btn-send-active:hover {
    background: var(--color-accent-hover);
    color: #ffffff;
  }

  /* Foxen-inspired Chat List Settings, Filters, Blur Mode, Context Menu, Pins & Labels */
  .chat-filter-pill {
    margin-left: 6px;
    font-size: 10.5px;
    font-weight: 500;
    padding: 2px 7px;
    border-radius: var(--radius-full);
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
    border: 1px solid var(--color-accent-border);
    vertical-align: middle;
  }

  .chat-filter-pill.is-privacy {
    background: color-mix(in srgb, var(--color-warning, #f59e0b) 15%, transparent);
    border-color: color-mix(in srgb, var(--color-warning, #f59e0b) 40%, transparent);
    color: var(--color-warning, #f59e0b);
  }

  .list-settings-anchor {
    position: relative;
  }

  .filter-action-btn.is-active {
    color: var(--color-accent-text);
    background: var(--color-accent-subtle);
  }

  .chat-settings-popover {
    width: 268px;
    padding: 8px;
    border-radius: 14px;
    background: color-mix(in srgb, var(--bg-elevated, #1c2230) 82%, transparent);
    backdrop-filter: blur(28px) saturate(185%) !important;
    -webkit-backdrop-filter: blur(28px) saturate(185%) !important;
    border: 1px solid var(--border-divider);
    box-shadow: var(--shadow-popup);
    color: var(--text-primary);
    flex-direction: column;
    gap: 4px;
    -webkit-app-region: no-drag;
  }

  .chat-settings-popover:popover-open,
  .chat-actions-menu:popover-open {
    display: flex;
  }

  .chat-settings-popover:not(:popover-open),
  .chat-actions-menu:not(:popover-open) {
    display: none;
  }

  @supports (position-area: block-end) {
    .chat-settings-popover[popover],
    .chat-header-popover[popover] {
      inset: auto;
      margin: 8px 0 0 0;
      position-area: block-end span-inline-start;
      position-try-fallbacks: flip-inline, flip-block, flip-block flip-inline;
    }

    .chat-context-popover[popover] {
      inset: auto;
      margin: 0;
      position-area: block-end span-inline-end;
      position-try-fallbacks: flip-block, flip-inline, flip-block flip-inline;
    }
  }

  @supports not (position-area: block-end) {
    .chat-settings-popover[popover],
    .chat-actions-menu[popover] {
      position: fixed;
      inset: auto;
      margin: 0;
      right: auto;
    }
  }

  @media (prefers-reduced-motion: no-preference) {
    .chat-settings-popover,
    .chat-actions-menu {
      opacity: 0;
      transform: translate3d(0, -4px, 0) scale(0.98);
      transition:
        opacity 0.14s ease,
        transform 0.14s cubic-bezier(0.22, 1, 0.36, 1),
        display 0.14s,
        overlay 0.14s;
      transition-behavior: allow-discrete;
    }

    .chat-settings-popover:popover-open,
    .chat-actions-menu:popover-open {
      opacity: 1;
      transform: translate3d(0, 0, 0) scale(1);
    }

    @starting-style {
      .chat-settings-popover:popover-open,
      .chat-actions-menu:popover-open {
        opacity: 0;
        transform: translate3d(0, -4px, 0) scale(0.98);
      }
    }
  }

  :root[data-theme="light"] .chat-settings-popover,
  :root[data-theme="light"] .chat-actions-menu {
    background: rgba(255, 255, 255, 0.84) !important;
  }

  :root[data-glass="true"] .chat-settings-popover,
  :root[data-theme="glass"] .chat-settings-popover,
  :root[data-glass="true"] .chat-actions-menu,
  :root[data-theme="glass"] .chat-actions-menu {
    background: rgba(18, 22, 31, 0.72) !important;
    border-color: rgba(255, 255, 255, 0.14) !important;
    backdrop-filter: blur(28px) saturate(185%) !important;
    -webkit-backdrop-filter: blur(28px) saturate(185%) !important;
  }

  .chat-settings-head {
    padding: 4px 8px 6px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-muted);
    letter-spacing: -0.01em;
  }

  .chat-setting-toggle-row {
    width: 100%;
    padding: 7px 8px;
    border-radius: 10px;
    border: none;
    background: transparent;
    color: var(--text-primary);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    text-align: left;
    cursor: pointer;
    transition: background-color 0.12s ease;
  }

  .chat-setting-toggle-row:hover {
    background: var(--bg-hover, rgba(125, 125, 125, 0.1));
  }

  .cst-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .cst-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .cst-sub {
    font-size: 10.5px;
    color: var(--text-muted);
    line-height: 1.3;
  }

  .cst-switch {
    width: 32px;
    height: 18px;
    border-radius: var(--radius-full);
    background: var(--border-divider);
    padding: 2px;
    display: inline-flex;
    align-items: center;
    flex-shrink: 0;
    transition: background-color 0.18s ease;
  }

  .cst-switch.is-on {
    background: var(--color-accent);
  }

  .cst-thumb {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #ffffff;
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
    transform: translate3d(0, 0, 0);
    transition: transform 0.18s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .cst-switch.is-on .cst-thumb {
    transform: translate3d(14px, 0, 0);
  }

  .chat-settings-filter-pills {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 4px;
    padding: 4px 6px 2px;
  }

  .chat-filter-seg-btn {
    padding: 5px 6px;
    border-radius: 8px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 11px;
    font-weight: 500;
    cursor: pointer;
    transition: background-color 0.12s ease, border-color 0.12s ease, color 0.12s ease;
  }

  .chat-filter-seg-btn:hover {
    color: var(--text-primary);
    border-color: var(--border-hover);
  }

  .chat-filter-seg-btn.is-selected {
    background: var(--color-accent-subtle);
    border-color: var(--color-accent-border);
    color: var(--color-accent-text);
  }

  /* Compact Chat List Variant */
  .chats-scroll-list.is-compact .chat-card-item {
    padding: 7px 10px;
    gap: 10px;
  }

  .chats-scroll-list.is-compact .card-avatar-box {
    width: 34px;
    height: 34px;
  }

  .chats-scroll-list.is-compact .card-peer-name {
    font-size: 14px;
  }

  /* Privacy Blur Mode: blur all non-active chats, smoothly unblur ONLY the hovered/focused/context card */
  .chats-scroll-list.is-blur-chats .chat-card-item .card-avatar-box,
  .chats-scroll-list.is-blur-chats .chat-card-item .card-text-col {
    filter: blur(0px);
    opacity: 1;
    transition:
      filter 0.32s cubic-bezier(0.22, 1, 0.36, 1),
      opacity 0.28s cubic-bezier(0.22, 1, 0.36, 1);
    will-change: filter, opacity;
  }

  .chats-scroll-list.is-blur-chats .chat-card-item:not(.is-active):not(.is-context-open):not(:hover):not(:focus-visible) .card-avatar-box,
  .chats-scroll-list.is-blur-chats .chat-card-item:not(.is-active):not(.is-context-open):not(:hover):not(:focus-visible) .card-text-col {
    filter: blur(7px);
    opacity: 0.7;
  }

  @media (prefers-reduced-motion: reduce) {
    .chats-scroll-list.is-blur-chats .chat-card-item .card-avatar-box,
    .chats-scroll-list.is-blur-chats .chat-card-item .card-text-col {
      transition-duration: 0.01ms;
    }
  }

  /* Smooth Open & Close Right Peer Info Sidebar Shell */
  .peer-sidebar-shell {
    width: 0;
    height: 100%;
    flex-shrink: 0;
    overflow: hidden;
    opacity: 0;
    transform: translate3d(26px, 0, 0);
    pointer-events: none;
    visibility: hidden;
    transition:
      width 0.36s cubic-bezier(0.22, 1, 0.36, 1),
      opacity 0.28s cubic-bezier(0.22, 1, 0.36, 1),
      transform 0.36s cubic-bezier(0.22, 1, 0.36, 1),
      visibility 0s linear 0.36s;
    will-change: width, opacity, transform;
  }

  .peer-sidebar-shell.is-open {
    width: 304px;
    opacity: 1;
    transform: translate3d(0, 0, 0);
    pointer-events: auto;
    visibility: visible;
    transition:
      width 0.36s cubic-bezier(0.22, 1, 0.36, 1),
      opacity 0.28s cubic-bezier(0.22, 1, 0.36, 1),
      transform 0.36s cubic-bezier(0.22, 1, 0.36, 1),
      visibility 0s linear 0s;
  }

  @media (max-width: 1040px) {
    .peer-sidebar-shell.is-open {
      width: 270px;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .peer-sidebar-shell,
    .peer-sidebar-shell.is-open {
      transition-duration: 0.01ms;
    }
  }

  .chat-card-item.is-context-open {
    background: var(--bg-hover);
    border-color: var(--border-hover);
  }

  .chat-card-item.is-hidden-preview {
    opacity: 0.68;
  }

  .card-meta-badges {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }

  .chat-hidden-pill {
    font-size: 9.5px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: var(--radius-full);
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    color: var(--text-muted);
  }

  .chat-context-anchor {
    position: fixed;
    inline-size: 0;
    block-size: 0;
    pointer-events: none;
  }

  .chat-context-peer-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 5px 10px 6px;
    border-bottom: 1px solid var(--border-subtle);
    margin-bottom: 2px;
  }

  .ccp-name {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ccp-id {
    font-size: 10.5px;
    font-family: var(--font-mono);
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .chat-context-group {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .chat-label-dot {
    width: 8px;
    height: 8px;
    border-radius: var(--radius-full);
    flex-shrink: 0;
    display: inline-block;
    margin-right: 6px;
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.16);
  }

  .chat-pin-badge {
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    flex-shrink: 0;
    margin-left: 4px;
    opacity: 0.85;
  }

  .restore-hidden-chats-btn {
    margin: 8px 4px 4px;
    padding: 8px 12px;
    border-radius: 10px;
    border: 1px dashed var(--border-divider);
    background: transparent;
    color: var(--text-muted);
    font-size: 11.5px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    cursor: pointer;
    transition: background-color var(--duration-fast), color var(--duration-fast);
  }

  .restore-hidden-chats-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  /* Header Note Preview & Pin */
  .header-pin-ico {
    color: var(--color-accent-text);
    display: inline-flex;
    align-items: center;
    opacity: 0.9;
  }

  .header-note-preview {
    color: var(--text-secondary);
    max-width: 240px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .header-round-btn.is-active {
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
  }

  .chat-menu-anchor {
    position: relative;
  }

  .chat-actions-menu {
    width: 248px;
    padding: 6px;
    border-radius: 14px;
    background: color-mix(in srgb, var(--bg-elevated, #1c2230) 82%, transparent);
    backdrop-filter: blur(28px) saturate(185%) !important;
    -webkit-backdrop-filter: blur(28px) saturate(185%) !important;
    border: 1px solid var(--border-divider);
    box-shadow: var(--shadow-popup);
    color: var(--text-primary);
    flex-direction: column;
    gap: 2px;
    -webkit-app-region: no-drag;
  }

  .chat-actions-menu.chat-context-popover {
    width: 256px;
  }

  .chat-menu-item {
    width: 100%;
    min-height: 32px;
    padding: 7px 10px;
    border-radius: 9px;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 12.5px;
    font-weight: 500;
    display: flex;
    align-items: center;
    gap: 9px;
    text-align: left;
    cursor: pointer;
    transition: background-color 0.12s ease, color 0.12s ease;
  }

  .chat-menu-item:hover,
  .chat-menu-item:focus-visible {
    background: var(--bg-hover, rgba(125, 125, 125, 0.12));
    outline: none;
  }

  .chat-menu-item.is-danger {
    color: var(--color-danger, #ef4444);
  }

  .chat-menu-item.is-danger:hover,
  .chat-menu-item.is-danger:focus-visible {
    background: var(--color-danger-subtle, rgba(239, 68, 68, 0.12));
  }

  .chat-menu-divider {
    width: calc(100% - 12px);
    height: 1px;
    border: none;
    background: var(--border-subtle);
    margin: 4px 6px;
  }

  .chat-menu-section-label {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px 2px;
    font-size: 11px;
    font-weight: 600;
    color: var(--text-muted);
  }

  .chat-menu-labels-row {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    padding: 4px 8px 6px;
  }

  .chat-label-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 8px;
    border-radius: var(--radius-full);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 11px;
    font-weight: 500;
    cursor: pointer;
    transition: border-color 0.12s ease, background-color 0.12s ease, color 0.12s ease;
  }

  .chat-label-chip .chat-label-dot {
    margin-right: 0;
  }

  .chat-label-chip:hover {
    border-color: var(--border-hover);
    color: var(--text-primary);
  }

  .chat-label-chip.is-selected {
    background: var(--color-accent-subtle);
    border-color: var(--color-accent-border);
    color: var(--text-primary);
  }

  /* In-Chat Search Bar & Note/Orders Utility Strips */
  .inchat-search-bar,
  .chat-utility-strip,
  .buyer-orders-strip {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 20px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    flex-shrink: 0;
    -webkit-app-region: no-drag;
  }

  .buyer-orders-strip {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
    padding: 10px 20px 12px;
    max-height: 220px;
  }

  :root[data-glass="true"] .inchat-search-bar,
  :root[data-theme="glass"] .inchat-search-bar,
  :root[data-glass="true"] .chat-utility-strip,
  :root[data-theme="glass"] .chat-utility-strip,
  :root[data-glass="true"] .buyer-orders-strip,
  :root[data-theme="glass"] .buyer-orders-strip {
    background: var(--bg-glass-surface) !important;
  }

  :global(.inchat-search-ico),
  :global(.utility-ico) {
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .inchat-search-input,
  .utility-note-input {
    flex: 1;
    min-width: 0;
    border: 1px solid var(--border-subtle);
    border-radius: 9px;
    background: var(--bg-input, var(--bg-card));
    color: var(--text-primary);
    font-size: 12.5px;
    padding: 6px 10px;
    outline: none;
  }

  .inchat-search-input:focus,
  .utility-note-input:focus {
    border-color: var(--color-accent);
  }

  .inchat-search-count {
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
    min-width: 44px;
    text-align: right;
  }

  .inchat-nav-btn {
    min-width: 28px;
    min-height: 28px;
    border-radius: 8px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color 0.12s ease, color 0.12s ease;
  }

  .inchat-nav-btn:hover:not(:disabled) {
    background: var(--bg-hover, rgba(125, 125, 125, 0.12));
    color: var(--text-primary);
  }

  .inchat-nav-btn:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .utility-save-btn {
    padding: 5px 12px;
    border-radius: 8px;
    border: 1px solid var(--color-accent-border);
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    flex-shrink: 0;
  }

  .utility-save-btn:hover:not(:disabled) {
    background: var(--color-accent);
    color: #ffffff;
  }

  .buyer-orders-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .buyer-orders-title {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12.5px;
    color: var(--text-primary);
  }

  .buyer-orders-count {
    font-size: 11px;
    padding: 1px 7px;
    border-radius: var(--radius-full);
    background: var(--bg-card);
    color: var(--text-secondary);
  }

  .buyer-orders-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .buyer-orders-empty {
    font-size: 12px;
    color: var(--text-muted);
    padding: 4px 0;
  }

  .buyer-orders-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    overflow-y: auto;
    max-height: 150px;
  }

  .buyer-order-row {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 10px;
    padding: 6px 10px;
    border-radius: 9px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-card);
    color: var(--text-primary);
    font-size: 12px;
    text-align: left;
    cursor: pointer;
    transition: border-color 0.12s ease, background-color 0.12s ease;
  }

  .buyer-order-row:hover {
    border-color: var(--border-hover);
    background: var(--bg-elevated);
  }

  .bo-id {
    font-family: var(--font-mono);
    color: var(--text-secondary);
  }

  .bo-desc {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .bo-amount {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .bo-status {
    font-size: 11px;
    color: var(--text-muted);
  }

  /* In-Chat Search Match Highlighting */
  .message-item-row.is-search-hit .text-bubble-box,
  .message-item-system.is-search-hit .system-message-card {
    box-shadow: 0 0 0 1.5px rgba(245, 158, 11, 0.55);
  }

  .message-item-row.is-search-current .text-bubble-box,
  .message-item-system.is-search-current .system-message-card {
    box-shadow: 0 0 0 2px var(--color-accent, #3b82f6), 0 4px 16px rgba(59, 130, 246, 0.25);
  }
</style>
