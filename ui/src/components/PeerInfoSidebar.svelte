<script lang="ts">
  import {
    X,
    RefreshCw,
    User,
    Pin,
    PinOff,
    ExternalLink,
    Calendar,
    Star,
    StickyNote,
    Tag,
    ShoppingBag,
    Layers,
    MessageSquare,
    Image,
    Link2,
    Copy,
    EyeOff,
    Check,
    Hash,
    Pencil,
    Plus,
    Trash2,
    ChevronDown,
    ChevronRight,
    Search,
    History,
  } from '@lucide/svelte';
  import Avatar from './Avatar.svelte';
  import FoxenNickname from './FoxenNickname.svelte';
  import {
    fetchFunPayProfile,
    getCachedFunPayProfile,
    type FunPayUserProfileData,
  } from './UserProfileModal.svelte';
  import { bannersService } from '../lib/banners.svelte';
  import { foxenEffects } from '../lib/foxenEffects.svelte';
  import { toastStore } from '../lib/toast.svelte';
  import { isSystemMessage, type FunPayChatSummary, type FunPayMessage } from '../lib/chats.svelte';
  import type { OrderRecord } from '../lib/stats.svelte';

  export interface ChatLabelItem {
    id?: string;
    name: string;
    color: string;
  }

  export interface ChatTagDef {
    id: string;
    name: string;
    color: string;
  }

  const TAG_PALETTE = [
    '#22c55e',
    '#3b82f6',
    '#a855f7',
    '#f59e0b',
    '#ef4444',
    '#ec4899',
    '#14b8a6',
    '#64748b',
  ];

  let {
    chat,
    cleanUsername,
    messages = [],
    hasMoreHistory = false,
    isLoadingOlder = false,
    peerStatus = '',
    peerOnline = false,
    isPinned = false,
    label = null,
    note = '',
    buyerOrders = [],
    presetLabels = [],
    onClose,
    onOpenProfile,
    onTogglePin,
    onOpenFunPay,
    onSetLabel,
    onUpdateTagCatalog,
    onSaveNote,
    onOpenOrder,
    onOpenImage,
    onOpenUrl,
    onOpenSearch,
    onLoadOlder,
    onCopyTranscript,
    onHideChat,
  }: {
    chat: FunPayChatSummary;
    cleanUsername: string;
    messages: FunPayMessage[];
    hasMoreHistory?: boolean;
    isLoadingOlder?: boolean;
    peerStatus?: string;
    peerOnline?: boolean;
    isPinned?: boolean;
    label?: ChatLabelItem | null;
    note?: string;
    buyerOrders?: OrderRecord[];
    presetLabels?: ChatTagDef[];
    onClose: () => void;
    onOpenProfile: () => void;
    onTogglePin: () => void;
    onOpenFunPay: () => void;
    onSetLabel: (next: ChatLabelItem | null) => void;
    onUpdateTagCatalog: (nextCatalog: ChatTagDef[], renamedFrom?: { oldName: string; nextTag: ChatTagDef }, deletedName?: string) => void;
    onSaveNote: (text: string) => void;
    onOpenOrder: (orderId: string) => void;
    onOpenImage: (url: string, title: string) => void;
    onOpenUrl: (url: string) => void;
    onOpenSearch: () => void;
    onLoadOlder: () => void;
    onCopyTranscript: () => void;
    onHideChat: () => void;
  } = $props();

  let profile = $state<FunPayUserProfileData | null>(null);
  let isLoadingProfile = $state(false);
  let lastLoadedChatId = '';

  let noteDraft = $state('');
  let lastNoteChatId = '';
  let isNoteFocused = false;
  let noteSavedHint = $state(false);

  let showOrdersExpanded = $state(true);
  let expandedStat = $state<'photos' | 'links' | 'messages' | null>(null);

  let isEditingTags = $state(false);
  let editingTagId = $state<string | null>(null);
  let editingTagName = $state('');
  let editingTagColor = $state(TAG_PALETTE[0]);
  let newTagName = $state('');
  let newTagColor = $state(TAG_PALETTE[1]);

  let bannerCandidateIdx = $state(0);
  let bannerImageReady = $state(false);

  const resolvedUserId = $derived(profile?.user_id || '');
  const resolvedUsername = $derived(profile?.username || cleanUsername || 'Пользователь');
  const resolvedAvatar = $derived(profile?.avatar_url || chat.peer_avatar_url || null);
  const resolvedOnline = $derived(profile ? profile.is_online : peerOnline);
  const resolvedStatus = $derived(
    profile?.status_text || peerStatus || (peerOnline ? 'В сети' : 'Не в сети')
  );

  const foxenRecord = $derived(
    (resolvedUserId ? foxenEffects.getEffect(resolvedUserId) : null) ||
      (resolvedUsername ? foxenEffects.getEffect(resolvedUsername) : null)
  );

  const foxenBannerUrl = $derived(
    (resolvedUserId ? bannersService.getBannerForUser(resolvedUserId) : null) ||
      (resolvedUsername ? bannersService.getBannerForUser(resolvedUsername) : null) ||
      null
  );

  const foxenDescription = $derived(
    (resolvedUserId ? bannersService.getDescriptionForUser(resolvedUserId) : null) ||
      (resolvedUsername ? bannersService.getDescriptionForUser(resolvedUsername) : null) ||
      null
  );

  const isFoxenUser = $derived(
    Boolean(
      foxenBannerUrl ||
        foxenDescription ||
        foxenRecord?.is_foxen_user ||
        foxenRecord?.is_premium ||
        foxenRecord?.effect
    )
  );

  const candidateBannerUrls = $derived.by(() => {
    const urls: string[] = [];
    const add = (u?: string | null) => {
      const clean = u?.trim();
      if (clean && !urls.includes(clean)) urls.push(clean);
    };
    if (foxenBannerUrl) {
      add(foxenBannerUrl);
      const fxnbMatch = foxenBannerUrl.match(/(FXNB-\d+)/i);
      if (fxnbMatch) {
        const code = fxnbMatch[1].toUpperCase();
        add(`https://cdn.foxen.site/download/Catalog/Banners/${code}.png`);
        add(`https://cdn.foxen.site/download/Catalog/Banners/${code}.jpg`);
        add(`https://cdn.foxen.site/download/Catalog/Banners/${code}.webp`);
        add(`https://cdn.foxen.site/download/Catalog/Banners/${code}.gif`);
      }
    }
    if (profile?.cover_url) {
      add(profile.cover_url);
    }
    return urls;
  });

  const candidateBannerUrl = $derived(candidateBannerUrls[bannerCandidateIdx] ?? null);

  $effect(() => {
    const url = candidateBannerUrl;
    if (!url || typeof window === 'undefined') {
      bannerImageReady = false;
      return;
    }
    let cancelled = false;
    bannerImageReady = false;
    const img = new window.Image();
    img.onload = () => {
      if (!cancelled) bannerImageReady = true;
    };
    img.onerror = () => {
      if (cancelled) return;
      if (bannerCandidateIdx + 1 < candidateBannerUrls.length) {
        bannerCandidateIdx += 1;
      } else {
        bannerImageReady = false;
      }
    };
    img.src = url;
    return () => {
      cancelled = true;
    };
  });

  const activeBannerUrl = $derived(bannerImageReady && candidateBannerUrl ? candidateBannerUrl : null);

  const chatPhotos = $derived.by(() => {
    const out: Array<{ key: string; url: string; sender: string; timestamp: string }> = [];
    const seen = new Set<string>();
    for (let i = messages.length - 1; i >= 0; i--) {
      const m = messages[i];
      const url = m.image_url?.trim();
      if (!url || url.startsWith('data:image/svg') || seen.has(url)) continue;
      seen.add(url);
      out.push({
        key: m._uid || m.id || `photo_${i}`,
        url,
        sender: m.sender || resolvedUsername,
        timestamp: m.timestamp || '',
      });
    }
    return out;
  });

  const chatLinks = $derived.by(() => {
    const out: Array<{ url: string; host: string; path: string; timestamp: string }> = [];
    const seen = new Set<string>();
    const urlRe = /https?:\/\/[^\s<>"')\]]+/gi;
    for (let i = messages.length - 1; i >= 0; i--) {
      const m = messages[i];
      const text = m.text || '';
      const rawMatches = text.match(urlRe);
      if (!rawMatches) continue;
      for (const raw of rawMatches) {
        const cleaned = raw.replace(/[.,;:!?)'"\]]+$/, '');
        if (!cleaned || cleaned === m.image_url || seen.has(cleaned)) continue;
        seen.add(cleaned);
        let host = cleaned;
        let path = '';
        try {
          const parsed = new URL(cleaned);
          host = parsed.hostname.replace(/^www\./i, '');
          path = (parsed.pathname === '/' ? '' : parsed.pathname) + parsed.search;
        } catch {}
        out.push({
          url: cleaned,
          host,
          path,
          timestamp: m.timestamp || '',
        });
      }
    }
    return out;
  });

  const messagesBreakdown = $derived.by(() => {
    let incoming = 0;
    let outgoing = 0;
    let system = 0;
    for (const m of messages) {
      if (isSystemMessage(m)) system += 1;
      else if (m.is_outgoing) outgoing += 1;
      else incoming += 1;
    }
    return { total: messages.length, incoming, outgoing, system };
  });

  const buyerTotalSummary = $derived.by(() => {
    if (buyerOrders.length === 0) return '';
    const byCurr = new Map<string, number>();
    for (const o of buyerOrders) {
      const cur = (o.currency || '₽').trim() || '₽';
      const amt = Number.isFinite(o.amount_rub) ? o.amount_rub : 0;
      byCurr.set(cur, (byCurr.get(cur) || 0) + amt);
    }
    if (byCurr.size === 1) {
      const [cur, sum] = Array.from(byCurr.entries())[0];
      return `${sum.toLocaleString('ru-RU', { maximumFractionDigits: 2 })} ${cur}`;
    }
    return `${buyerOrders.length} шт.`;
  });

  const isNoteDirty = $derived(noteDraft.trim() !== (note || '').trim());

  async function loadPeerSidebarProfile(force = false) {
    const cid = chat.id;
    if (!cid) return;

    if (!force) {
      const hit = getCachedFunPayProfile(null, cid);
      if (hit) {
        profile = hit.profile;
        void Promise.all([
          bannersService.syncUserBannerFromRemote(hit.profile.user_id, hit.profile.username, false),
          foxenEffects.syncUserFromRemote(hit.profile.user_id, hit.profile.username, false),
        ]);
        if (hit.isFresh) return;
      }
    }

    isLoadingProfile = true;
    try {
      const data = await fetchFunPayProfile(null, cid, force);
      if (chat.id !== cid) return;
      profile = data;
      void Promise.all([
        bannersService.syncUserBannerFromRemote(data.user_id, data.username, force),
        foxenEffects.syncUserFromRemote(data.user_id, data.username, force),
      ]);
    } catch {
      // Optional enrichment; keep cached/basic peer details visible
    } finally {
      if (chat.id === cid) {
        isLoadingProfile = false;
      }
    }
  }

  $effect(() => {
    const cid = chat.id;
    if (cid !== lastLoadedChatId) {
      lastLoadedChatId = cid;
      profile = null;
      bannerCandidateIdx = 0;
      bannerImageReady = false;
      expandedStat = null;
      void loadPeerSidebarProfile(false);
    }
  });

  $effect(() => {
    const cid = chat.id;
    const incomingNote = note || '';
    if (cid !== lastNoteChatId || !isNoteFocused) {
      lastNoteChatId = cid;
      noteDraft = incomingNote;
    }
  });

  function commitNote() {
    if (!isNoteDirty) return;
    onSaveNote(noteDraft);
    noteSavedHint = true;
    setTimeout(() => {
      noteSavedHint = false;
    }, 1800);
  }

  function startEditTag(tag: ChatTagDef) {
    editingTagId = tag.id;
    editingTagName = tag.name;
    editingTagColor = tag.color;
  }

  function saveEditedTag(tag: ChatTagDef) {
    const cleanName = editingTagName.trim();
    if (!cleanName) return;
    const updatedTag: ChatTagDef = { ...tag, name: cleanName, color: editingTagColor };
    const nextCatalog = presetLabels.map((t) => (t.id === tag.id ? updatedTag : t));
    onUpdateTagCatalog(nextCatalog, { oldName: tag.name, nextTag: updatedTag });
    editingTagId = null;
  }

  function deleteTag(tag: ChatTagDef) {
    const nextCatalog = presetLabels.filter((t) => t.id !== tag.id);
    if (editingTagId === tag.id) editingTagId = null;
    onUpdateTagCatalog(nextCatalog, undefined, tag.name);
  }

  function addCustomTag() {
    const cleanName = newTagName.trim();
    if (!cleanName) return;
    if (presetLabels.some((t) => t.name.toLowerCase() === cleanName.toLowerCase())) {
      toastStore.info('Тег с таким названием уже существует', 'Теги');
      return;
    }
    const created: ChatTagDef = {
      id: `tag_${Date.now().toString(36)}`,
      name: cleanName,
      color: newTagColor,
    };
    onUpdateTagCatalog([...presetLabels, created]);
    newTagName = '';
  }

  function orderStatusTone(status: string): 'ok' | 'bad' | 'warn' {
    const s = (status || '').toLowerCase();
    if (s.includes('закрыт') || s.includes('выполн')) return 'ok';
    if (s.includes('возврат') || s.includes('отмен')) return 'bad';
    return 'warn';
  }

  function toggleStatSection(section: 'photos' | 'links' | 'messages') {
    expandedStat = expandedStat === section ? null : section;
  }

  async function copyText(val: string, labelText: string) {
    try {
      await navigator.clipboard.writeText(val);
      toastStore.success(`${labelText} скопирован`, 'Информация');
    } catch {}
  }
</script>

<aside class="peer-info-sidebar" aria-label="Информация о собеседнике">
  <header class="peer-sb-header" data-tauri-drag-region>
    <span class="peer-sb-title">Информация</span>
    <div class="peer-sb-head-actions">
      <button
        type="button"
        class="peer-sb-icon-btn"
        onclick={() => loadPeerSidebarProfile(true)}
        disabled={isLoadingProfile}
        title="Обновить профиль с FunPay"
        aria-label="Обновить профиль собеседника"
      >
        <RefreshCw size={14} class={isLoadingProfile ? 'spin-icon' : ''} />
      </button>
      <button
        type="button"
        class="peer-sb-icon-btn"
        onclick={onClose}
        title="Скрыть боковую панель"
        aria-label="Закрыть панель информации"
      >
        <X size={15} />
      </button>
    </div>
  </header>

  <div class="peer-sb-scroll">
    <!-- Hero Block -->
    <section class="peer-sb-hero" class:has-banner={Boolean(activeBannerUrl)}>
      {#if activeBannerUrl}
        <div
          class="peer-sb-banner-bg"
          style:background-image={`url("${activeBannerUrl}")`}
          aria-hidden="true"
        ></div>
      {/if}

      <div class="peer-sb-hero-content">
        <button
          type="button"
          class="peer-sb-avatar-btn"
          onclick={onOpenProfile}
          title="Открыть подробный профиль"
        >
          <Avatar name={resolvedUsername} src={resolvedAvatar || undefined} size={72} />
          {#if resolvedOnline}
            <span class="peer-sb-online-dot" aria-hidden="true"></span>
          {/if}
        </button>

        <div class="peer-sb-name-wrap">
          <button type="button" class="peer-sb-name-btn" onclick={onOpenProfile}>
            <FoxenNickname name={resolvedUsername} />
          </button>
          {#if isFoxenUser}
            <span class="peer-sb-foxen-pill">Foxen</span>
          {/if}
        </div>

        <div class="peer-sb-status-row" class:is-online={resolvedOnline}>
          <span class="peer-sb-status-text">{resolvedStatus}</span>
          {#if profile?.rating_value}
            <span class="peer-sb-sep">·</span>
            <span class="peer-sb-rating-chip">
              <Star size={11} />
              <span>{profile.rating_value.toFixed(1)}</span>
            </span>
          {/if}
        </div>

        {#if label}
          <span class="peer-sb-active-label" style:--label-color={label.color}>
            {label.name}
          </span>
        {/if}
      </div>
    </section>

    <!-- 3 Quick Action Tiles -->
    <div class="peer-sb-tiles">
      <button type="button" class="peer-sb-tile" onclick={onOpenProfile}>
        <User size={16} />
        <span>Профиль</span>
      </button>
      <button
        type="button"
        class="peer-sb-tile"
        class:is-active={isPinned}
        onclick={onTogglePin}
      >
        {#if isPinned}
          <PinOff size={16} />
          <span>Открепить</span>
        {:else}
          <Pin size={16} />
          <span>Закрепить</span>
        {/if}
      </button>
      <button type="button" class="peer-sb-tile" onclick={onOpenFunPay}>
        <ExternalLink size={16} />
        <span>FunPay</span>
      </button>
    </div>

    <!-- Primary Metadata Card -->
    <section class="peer-sb-card">
      <button
        type="button"
        class="peer-sb-info-row is-clickable"
        onclick={() => copyText(resolvedUserId ? `#${resolvedUserId}` : `#${chat.id}`, 'ID')}
        title="Нажмите, чтобы скопировать"
      >
        <span class="peer-sb-row-ico"><Hash size={15} /></span>
        <span class="peer-sb-row-body">
          <span class="peer-sb-row-val">
            {resolvedUserId ? `ID ${resolvedUserId}` : `Чат #${chat.id}`}
          </span>
          <span class="peer-sb-row-sub">
            {resolvedUserId ? `Диалог #${chat.id} · нажми для копирования` : 'ID диалога FunPay'}
          </span>
        </span>
      </button>

      {#if profile?.registered_at}
        <div class="peer-sb-info-row">
          <span class="peer-sb-row-ico"><Calendar size={15} /></span>
          <span class="peer-sb-row-body">
            <span class="peer-sb-row-val">{profile.registered_at}</span>
            <span class="peer-sb-row-sub">
              На FunPay{profile.registered_ago ? ` · ${profile.registered_ago}` : ''}
            </span>
          </span>
        </div>
      {/if}

      {#if foxenDescription}
        <div class="peer-sb-bio-box">
          <span class="peer-sb-bio-text">{foxenDescription}</span>
          <span class="peer-sb-row-sub">Описание профиля (Foxen)</span>
        </div>
      {/if}
    </section>

    <!-- Prominent Notes & Editable Tags Card -->
    <section class="peer-sb-card peer-sb-note-card">
      <div class="peer-sb-card-head">
        <span class="peer-sb-card-title">
          <StickyNote size={14} />
          <span>Заметки о собеседнике</span>
        </span>
        {#if noteSavedHint}
          <span class="peer-sb-saved-pill">
            <Check size={11} />
            <span>Сохранено</span>
          </span>
        {:else if isNoteDirty}
          <button type="button" class="peer-sb-save-mini" onclick={commitNote}>
            Сохранить
          </button>
        {/if}
      </div>

      <textarea
        class="peer-sb-note-textarea"
        rows={3}
        bind:value={noteDraft}
        placeholder="Добавьте личную заметку о клиенте (Ctrl+Enter или клик вне поля для сохранения)..."
        onfocus={() => (isNoteFocused = true)}
        onblur={() => {
          isNoteFocused = false;
          commitNote();
        }}
        onkeydown={(e) => {
          if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
            e.preventDefault();
            commitNote();
          }
        }}
      ></textarea>

      <div class="peer-sb-tags-block">
        <div class="peer-sb-tags-head-row">
          <span class="peer-sb-tags-head">
            <Tag size={12} />
            <span>Тег</span>
          </span>
          <button
            type="button"
            class="peer-sb-edit-tags-btn"
            class:is-active={isEditingTags}
            onclick={() => {
              isEditingTags = !isEditingTags;
              editingTagId = null;
            }}
          >
            {#if isEditingTags}
              <Check size={11} />
              <span>Готово</span>
            {:else}
              <Pencil size={11} />
              <span>Изменить</span>
            {/if}
          </button>
        </div>

        {#if !isEditingTags}
          <div class="peer-sb-tags-row">
            {#each presetLabels as lbl (lbl.id)}
              {@const isSel = label?.name === lbl.name}
              <button
                type="button"
                class="peer-sb-tag-chip"
                class:is-selected={isSel}
                onclick={() => onSetLabel(isSel ? null : { id: lbl.id, name: lbl.name, color: lbl.color })}
              >
                <span class="peer-sb-tag-dot" style:background-color={lbl.color}></span>
                <span>{lbl.name}</span>
              </button>
            {/each}
          </div>
        {:else}
          <div class="peer-sb-tag-editor">
            {#each presetLabels as lbl (lbl.id)}
              {#if editingTagId === lbl.id}
                <div class="peer-sb-tag-edit-row is-editing">
                  <div class="peer-sb-tag-edit-top">
                    <span class="peer-sb-tag-dot" style:background-color={editingTagColor}></span>
                    <input
                      type="text"
                      class="peer-sb-tag-input"
                      bind:value={editingTagName}
                      placeholder="Название тега"
                      maxlength={24}
                      onkeydown={(e) => {
                        if (e.key === 'Enter') saveEditedTag(lbl);
                        else if (e.key === 'Escape') editingTagId = null;
                      }}
                    />
                    <button
                      type="button"
                      class="peer-sb-mini-ico-btn is-confirm"
                      onclick={() => saveEditedTag(lbl)}
                      title="Сохранить"
                      aria-label="Сохранить тег"
                    >
                      <Check size={12} />
                    </button>
                    <button
                      type="button"
                      class="peer-sb-mini-ico-btn"
                      onclick={() => (editingTagId = null)}
                      title="Отмена"
                      aria-label="Отменить редактирование"
                    >
                      <X size={12} />
                    </button>
                  </div>
                  <div class="peer-sb-palette-row">
                    {#each TAG_PALETTE as swatch}
                      <button
                        type="button"
                        class="peer-sb-swatch"
                        class:is-selected={editingTagColor === swatch}
                        style:background-color={swatch}
                        onclick={() => (editingTagColor = swatch)}
                        aria-label={`Цвет ${swatch}`}
                      ></button>
                    {/each}
                  </div>
                </div>
              {:else}
                <div class="peer-sb-tag-edit-row">
                  <span class="peer-sb-tag-dot" style:background-color={lbl.color}></span>
                  <span class="peer-sb-tag-edit-name">{lbl.name}</span>
                  <button
                    type="button"
                    class="peer-sb-mini-ico-btn"
                    onclick={() => startEditTag(lbl)}
                    title="Редактировать тег"
                    aria-label={`Редактировать ${lbl.name}`}
                  >
                    <Pencil size={11} />
                  </button>
                  <button
                    type="button"
                    class="peer-sb-mini-ico-btn is-danger"
                    onclick={() => deleteTag(lbl)}
                    title="Удалить тег"
                    aria-label={`Удалить ${lbl.name}`}
                  >
                    <Trash2 size={11} />
                  </button>
                </div>
              {/if}
            {/each}

            <div class="peer-sb-tag-add-box">
              <div class="peer-sb-tag-edit-top">
                <span class="peer-sb-tag-dot" style:background-color={newTagColor}></span>
                <input
                  type="text"
                  class="peer-sb-tag-input"
                  bind:value={newTagName}
                  placeholder="Новый тег..."
                  maxlength={24}
                  onkeydown={(e) => {
                    if (e.key === 'Enter') addCustomTag();
                  }}
                />
                <button
                  type="button"
                  class="peer-sb-mini-ico-btn is-confirm"
                  onclick={addCustomTag}
                  disabled={!newTagName.trim()}
                  title="Добавить тег"
                  aria-label="Добавить тег"
                >
                  <Plus size={12} />
                </button>
              </div>
              <div class="peer-sb-palette-row">
                {#each TAG_PALETTE as swatch}
                  <button
                    type="button"
                    class="peer-sb-swatch"
                    class:is-selected={newTagColor === swatch}
                    style:background-color={swatch}
                    onclick={() => (newTagColor = swatch)}
                    aria-label={`Выбрать цвет ${swatch}`}
                  ></button>
                {/each}
              </div>
            </div>
          </div>
        {/if}
      </div>
    </section>

    <!-- Stats & Interactive Media / Orders Card -->
    <section class="peer-sb-card">
      <button
        type="button"
        class="peer-sb-stat-row"
        aria-expanded={showOrdersExpanded}
        onclick={() => (showOrdersExpanded = !showOrdersExpanded)}
      >
        <span class="peer-sb-row-ico"><ShoppingBag size={15} /></span>
        <span class="peer-sb-stat-label">Заказы покупателя</span>
        <span class="peer-sb-stat-val">
          {buyerOrders.length}
          {#if buyerTotalSummary && buyerOrders.length > 0 && !buyerTotalSummary.endsWith('шт.')}
            <span class="peer-sb-stat-muted">· {buyerTotalSummary}</span>
          {/if}
        </span>
        <span class="peer-sb-stat-chev">
          {#if showOrdersExpanded && buyerOrders.length > 0}
            <ChevronDown size={13} />
          {:else}
            <ChevronRight size={13} />
          {/if}
        </span>
      </button>

      {#if showOrdersExpanded && buyerOrders.length > 0}
        <div class="peer-sb-orders-list">
          {#each buyerOrders.slice(0, 4) as ord (ord.order_id)}
            {@const tone = orderStatusTone(ord.status)}
            <button
              type="button"
              class="peer-sb-order-item"
              onclick={() => onOpenOrder(ord.order_id)}
              title="Открыть заказ на FunPay"
            >
              <div class="psb-ord-top">
                <span class="psb-ord-id-group">
                  <span class="psb-ord-id">#{ord.order_id}</span>
                  {#if ord.status}
                    <span class="psb-ord-status is-{tone}">{ord.status}</span>
                  {/if}
                </span>
                <span class="psb-ord-amt">
                  {ord.amount_rub.toLocaleString('ru-RU', { maximumFractionDigits: 2 })} {ord.currency || '₽'}
                </span>
              </div>
              <span class="psb-ord-desc">{ord.description || 'Заказ'}</span>
            </button>
          {/each}
        </div>
      {/if}

      <button type="button" class="peer-sb-stat-row" onclick={onOpenProfile}>
        <span class="peer-sb-row-ico"><Layers size={15} /></span>
        <span class="peer-sb-stat-label">Активные лоты</span>
        <span class="peer-sb-stat-val">{profile ? profile.lots.length : '—'}</span>
        <span class="peer-sb-stat-chev"><ChevronRight size={13} /></span>
      </button>

      <button type="button" class="peer-sb-stat-row" onclick={onOpenProfile}>
        <span class="peer-sb-row-ico"><Star size={15} /></span>
        <span class="peer-sb-stat-label">Отзывы</span>
        <span class="peer-sb-stat-val">
          {profile ? (profile.reviews_count ?? profile.reviews.length) : '—'}
        </span>
        <span class="peer-sb-stat-chev"><ChevronRight size={13} /></span>
      </button>

      <button
        type="button"
        class="peer-sb-stat-row"
        class:is-open={expandedStat === 'photos'}
        aria-expanded={expandedStat === 'photos'}
        onclick={() => toggleStatSection('photos')}
      >
        <span class="peer-sb-row-ico"><Image size={15} /></span>
        <span class="peer-sb-stat-label">Фотографии</span>
        <span class="peer-sb-stat-val">{chatPhotos.length}</span>
        <span class="peer-sb-stat-chev">
          {#if expandedStat === 'photos'}
            <ChevronDown size={13} />
          {:else}
            <ChevronRight size={13} />
          {/if}
        </span>
      </button>

      {#if expandedStat === 'photos'}
        <div class="peer-sb-expand-panel">
          {#if chatPhotos.length === 0}
            <span class="peer-sb-expand-empty">В загруженной переписке нет фотографий</span>
          {:else}
            <div class="peer-sb-photos-grid">
              {#each chatPhotos.slice(0, 12) as photo (photo.key)}
                <button
                  type="button"
                  class="peer-sb-photo-thumb"
                  onclick={() => onOpenImage(photo.url, `Фото от ${photo.sender}`)}
                  title="Открыть фото"
                >
                  <img src={photo.url} alt="Фото из переписки" loading="lazy" />
                </button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}

      <button
        type="button"
        class="peer-sb-stat-row"
        class:is-open={expandedStat === 'links'}
        aria-expanded={expandedStat === 'links'}
        onclick={() => toggleStatSection('links')}
      >
        <span class="peer-sb-row-ico"><Link2 size={15} /></span>
        <span class="peer-sb-stat-label">Ссылки</span>
        <span class="peer-sb-stat-val">{chatLinks.length}</span>
        <span class="peer-sb-stat-chev">
          {#if expandedStat === 'links'}
            <ChevronDown size={13} />
          {:else}
            <ChevronRight size={13} />
          {/if}
        </span>
      </button>

      {#if expandedStat === 'links'}
        <div class="peer-sb-expand-panel">
          {#if chatLinks.length === 0}
            <span class="peer-sb-expand-empty">Ссылок в загруженной переписке нет</span>
          {:else}
            <div class="peer-sb-links-list">
              {#each chatLinks.slice(0, 10) as link (link.url)}
                <button
                  type="button"
                  class="peer-sb-link-item"
                  onclick={() => onOpenUrl(link.url)}
                  title={link.url}
                >
                  <span class="psb-link-main">
                    <span class="psb-link-host">{link.host}</span>
                    {#if link.path}
                      <span class="psb-link-path">{link.path}</span>
                    {/if}
                  </span>
                  <ExternalLink size={12} class="psb-link-ico" />
                </button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}

      <button
        type="button"
        class="peer-sb-stat-row"
        class:is-open={expandedStat === 'messages'}
        aria-expanded={expandedStat === 'messages'}
        onclick={() => toggleStatSection('messages')}
      >
        <span class="peer-sb-row-ico"><MessageSquare size={15} /></span>
        <span class="peer-sb-stat-label">Сообщений</span>
        <span class="peer-sb-stat-val">{messagesBreakdown.total}</span>
        <span class="peer-sb-stat-chev">
          {#if expandedStat === 'messages'}
            <ChevronDown size={13} />
          {:else}
            <ChevronRight size={13} />
          {/if}
        </span>
      </button>

      {#if expandedStat === 'messages'}
        <div class="peer-sb-expand-panel peer-sb-msg-stats">
          <div class="psb-msg-chips">
            <span class="psb-msg-chip">Входящих: <strong>{messagesBreakdown.incoming}</strong></span>
            <span class="psb-msg-chip">Исходящих: <strong>{messagesBreakdown.outgoing}</strong></span>
            {#if messagesBreakdown.system > 0}
              <span class="psb-msg-chip">Система: <strong>{messagesBreakdown.system}</strong></span>
            {/if}
          </div>
          <div class="psb-msg-actions">
            <button type="button" class="psb-msg-btn" onclick={onOpenSearch}>
              <Search size={12} />
              <span>Поиск по тексту</span>
            </button>
            {#if hasMoreHistory}
              <button
                type="button"
                class="psb-msg-btn"
                onclick={onLoadOlder}
                disabled={isLoadingOlder}
              >
                <History size={12} />
                <span>{isLoadingOlder ? 'Загрузка...' : 'Загрузить старые'}</span>
              </button>
            {/if}
          </div>
        </div>
      {/if}
    </section>

    <!-- Bottom Utility Card -->
    <section class="peer-sb-card">
      <button type="button" class="peer-sb-action-row" onclick={onCopyTranscript}>
        <Copy size={14} />
        <span>Скопировать переписку</span>
      </button>
      <button type="button" class="peer-sb-action-row is-danger" onclick={onHideChat}>
        <EyeOff size={14} />
        <span>Скрыть диалог</span>
      </button>
    </section>
  </div>
</aside>

<style>
  .peer-info-sidebar {
    width: 304px;
    height: 100%;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    border-left: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    overflow: hidden;
    transition: background-color 0.25s ease, border-color 0.25s ease;
  }

  :root[data-glass="true"] .peer-info-sidebar,
  :root[data-theme="glass"] .peer-info-sidebar {
    background: var(--bg-glass-sidebar) !important;
    backdrop-filter: blur(20px) saturate(150%) !important;
    -webkit-backdrop-filter: blur(20px) saturate(150%) !important;
    border-left: 1px solid var(--border-divider) !important;
  }

  /* Match exact 80px height & 36px top clearance of .conversation-header so bottom divider lines align & traffic lights sit above */
  .peer-sb-header {
    height: 80px;
    padding: 36px 14px 8px 16px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
    -webkit-app-region: drag;
  }

  :root[data-glass="true"] .peer-sb-header,
  :root[data-theme="glass"] .peer-sb-header {
    background: var(--bg-glass-header) !important;
    backdrop-filter: blur(18px) saturate(150%) !important;
    -webkit-backdrop-filter: blur(18px) saturate(150%) !important;
  }

  .peer-sb-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--text-primary);
    letter-spacing: -0.01em;
  }

  .peer-sb-head-actions {
    display: flex;
    align-items: center;
    gap: 2px;
    -webkit-app-region: no-drag;
  }

  .peer-sb-icon-btn {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    border: none;
    background: transparent;
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color 0.14s ease, color 0.14s ease;
  }

  .peer-sb-icon-btn:hover:not(:disabled) {
    background: var(--bg-hover, rgba(125, 125, 125, 0.1));
    color: var(--text-primary);
  }

  .peer-sb-icon-btn:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .peer-sb-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .peer-sb-hero {
    position: relative;
    flex-shrink: 0;
    border-radius: 16px;
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    padding: 18px 14px 16px;
    overflow: hidden;
  }

  :root[data-glass="true"] .peer-sb-hero,
  :root[data-theme="glass"] .peer-sb-hero,
  :root[data-glass="true"] .peer-sb-card,
  :root[data-theme="glass"] .peer-sb-card {
    background: var(--bg-glass-card) !important;
    border-color: var(--border-divider) !important;
  }

  .peer-sb-banner-bg {
    position: absolute;
    inset: 0;
    background-size: cover;
    background-position: center;
    opacity: 0.32;
    filter: blur(3px);
    transform: scale(1.06);
    pointer-events: none;
  }

  .peer-sb-hero.has-banner::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, rgba(12, 16, 24, 0.35) 0%, rgba(12, 16, 24, 0.85) 100%);
    pointer-events: none;
  }

  .peer-sb-hero-content {
    position: relative;
    z-index: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 6px;
  }

  .peer-sb-avatar-btn {
    position: relative;
    padding: 0;
    border: none;
    background: transparent;
    border-radius: 50%;
    cursor: pointer;
    margin-bottom: 4px;
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.24);
    transition: transform 0.16s ease;
  }

  .peer-sb-avatar-btn:hover {
    transform: scale(1.03);
  }

  .peer-sb-online-dot {
    position: absolute;
    right: 3px;
    bottom: 3px;
    width: 13px;
    height: 13px;
    border-radius: 50%;
    background: var(--color-success, #22c55e);
    border: 2.5px solid var(--bg-card, #181c24);
  }

  .peer-sb-name-wrap {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-wrap: wrap;
    gap: 6px;
    max-width: 100%;
  }

  .peer-sb-name-btn {
    border: none;
    background: transparent;
    padding: 0;
    color: var(--text-primary);
    font-size: 16px;
    font-weight: 700;
    cursor: pointer;
  }

  .peer-sb-foxen-pill {
    font-size: 10px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: var(--radius-full);
    background: rgba(255, 138, 60, 0.16);
    border: 1px solid rgba(255, 138, 60, 0.35);
    color: #fb923c;
  }

  .peer-sb-status-row {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    color: var(--text-muted);
  }

  .peer-sb-status-row.is-online .peer-sb-status-text {
    color: var(--color-success, #22c55e);
  }

  .peer-sb-sep {
    opacity: 0.5;
  }

  .peer-sb-rating-chip {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    color: var(--color-warning, #f59e0b);
    font-weight: 600;
  }

  .peer-sb-active-label {
    margin-top: 2px;
    font-size: 11px;
    font-weight: 600;
    padding: 2px 9px;
    border-radius: var(--radius-full);
    background: color-mix(in srgb, var(--label-color) 18%, transparent);
    border: 1px solid color-mix(in srgb, var(--label-color) 45%, transparent);
    color: var(--text-primary);
  }

  /* 3 Quick Action Tiles */
  .peer-sb-tiles {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
    flex-shrink: 0;
  }

  .peer-sb-tile {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 10px 6px;
    border-radius: 12px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-card);
    color: var(--text-secondary);
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    transition: background-color 0.14s ease, border-color 0.14s ease, color 0.14s ease;
  }

  :root[data-glass="true"] .peer-sb-tile,
  :root[data-theme="glass"] .peer-sb-tile {
    background: var(--bg-glass-card) !important;
    border-color: var(--border-divider) !important;
  }

  .peer-sb-tile:hover {
    background: var(--bg-hover);
    border-color: var(--border-hover);
    color: var(--text-primary);
  }

  .peer-sb-tile.is-active {
    background: var(--color-accent-subtle);
    border-color: var(--color-accent-border);
    color: var(--color-accent-text);
  }

  /* Grouped Cards */
  .peer-sb-card {
    border-radius: 14px;
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex-shrink: 0;
  }

  .peer-sb-info-row {
    width: 100%;
    padding: 7px 8px;
    border-radius: 9px;
    border: none;
    background: transparent;
    color: var(--text-primary);
    display: flex;
    align-items: flex-start;
    gap: 10px;
    text-align: left;
  }

  .peer-sb-info-row.is-clickable {
    cursor: pointer;
    transition: background-color 0.12s ease;
  }

  .peer-sb-info-row.is-clickable:hover {
    background: var(--bg-hover, rgba(125, 125, 125, 0.1));
  }

  .peer-sb-row-ico {
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    margin-top: 1px;
    flex-shrink: 0;
  }

  .peer-sb-row-body {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .peer-sb-row-val {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .peer-sb-row-sub {
    font-size: 11px;
    color: var(--text-muted);
  }

  .peer-sb-bio-box {
    padding: 6px 8px 8px;
    border-top: 1px solid var(--border-subtle);
    margin-top: 2px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .peer-sb-bio-text {
    font-size: 12px;
    line-height: 1.45;
    color: var(--text-primary);
    white-space: pre-wrap;
    word-break: break-word;
  }

  /* Notes & Tags Card */
  .peer-sb-note-card {
    padding: 10px;
    gap: 8px;
  }

  .peer-sb-card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .peer-sb-card-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .peer-sb-saved-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10.5px;
    color: var(--color-success, #22c55e);
  }

  .peer-sb-save-mini {
    border: 1px solid var(--color-accent-border);
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
    font-size: 11px;
    font-weight: 500;
    padding: 2px 8px;
    border-radius: 7px;
    cursor: pointer;
  }

  .peer-sb-note-textarea {
    width: 100%;
    box-sizing: border-box;
    resize: vertical;
    min-height: 62px;
    max-height: 160px;
    padding: 8px 10px;
    border-radius: 10px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-input, var(--bg-surface));
    color: var(--text-primary);
    font-family: inherit;
    font-size: 12px;
    line-height: 1.45;
    outline: none;
    transition: border-color 0.14s ease;
  }

  .peer-sb-note-textarea:focus {
    border-color: var(--color-accent);
  }

  .peer-sb-tags-block {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 2px;
  }

  .peer-sb-tags-head-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .peer-sb-tags-head {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: var(--text-muted);
  }

  .peer-sb-edit-tags-btn {
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-size: 11px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 6px;
    border-radius: 6px;
    cursor: pointer;
    transition: background-color 0.12s ease, color 0.12s ease;
  }

  .peer-sb-edit-tags-btn:hover,
  .peer-sb-edit-tags-btn.is-active {
    background: var(--bg-hover, rgba(125, 125, 125, 0.12));
    color: var(--text-primary);
  }

  .peer-sb-tags-row {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }

  .peer-sb-tag-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 8px;
    border-radius: var(--radius-full);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
    transition: border-color 0.12s ease, background-color 0.12s ease, color 0.12s ease;
  }

  .peer-sb-tag-chip:hover {
    border-color: var(--border-hover);
    color: var(--text-primary);
  }

  .peer-sb-tag-chip.is-selected {
    background: var(--color-accent-subtle);
    border-color: var(--color-accent-border);
    color: var(--text-primary);
  }

  .peer-sb-tag-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  /* Inline Tag Editor */
  .peer-sb-tag-editor {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 6px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
  }

  .peer-sb-tag-edit-row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 6px;
    border-radius: 8px;
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
  }

  .peer-sb-tag-edit-row.is-editing {
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
    padding: 6px;
  }

  .peer-sb-tag-edit-name {
    flex: 1;
    min-width: 0;
    font-size: 11.5px;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .peer-sb-tag-edit-top {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .peer-sb-tag-input {
    flex: 1;
    min-width: 0;
    padding: 4px 7px;
    border-radius: 7px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-input, var(--bg-surface));
    color: var(--text-primary);
    font-size: 11.5px;
    outline: none;
  }

  .peer-sb-tag-input:focus {
    border-color: var(--color-accent);
  }

  .peer-sb-mini-ico-btn {
    width: 22px;
    height: 22px;
    border-radius: 6px;
    border: none;
    background: transparent;
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
  }

  .peer-sb-mini-ico-btn:hover:not(:disabled) {
    background: var(--bg-hover, rgba(125, 125, 125, 0.14));
    color: var(--text-primary);
  }

  .peer-sb-mini-ico-btn.is-confirm {
    color: var(--color-accent-text);
  }

  .peer-sb-mini-ico-btn.is-danger:hover {
    color: var(--color-danger, #ef4444);
  }

  .peer-sb-mini-ico-btn:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .peer-sb-palette-row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-left: 2px;
  }

  .peer-sb-swatch {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 2px solid transparent;
    padding: 0;
    cursor: pointer;
    transition: transform 0.12s ease, border-color 0.12s ease;
  }

  .peer-sb-swatch:hover {
    transform: scale(1.12);
  }

  .peer-sb-swatch.is-selected {
    border-color: #ffffff;
    transform: scale(1.12);
  }

  .peer-sb-tag-add-box {
    margin-top: 2px;
    padding-top: 6px;
    border-top: 1px dashed var(--border-subtle);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  /* Stat Counters Rows */
  .peer-sb-stat-row {
    width: 100%;
    padding: 7px 8px;
    border-radius: 9px;
    border: none;
    background: transparent;
    color: var(--text-primary);
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    text-align: left;
    cursor: pointer;
    transition: background-color 0.12s ease;
  }

  .peer-sb-stat-row:hover,
  .peer-sb-stat-row.is-open {
    background: var(--bg-hover, rgba(125, 125, 125, 0.1));
  }

  .peer-sb-stat-label {
    flex: 1;
    color: var(--text-secondary);
  }

  .peer-sb-stat-val {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--text-primary);
  }

  .peer-sb-stat-muted {
    font-weight: 500;
    color: var(--text-muted);
  }

  .peer-sb-stat-chev {
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    opacity: 0.7;
  }

  /* Clean Full-Width Orders List */
  .peer-sb-orders-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 4px 2px 6px;
  }

  .peer-sb-order-item {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 10px;
    border-radius: 10px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    text-align: left;
    cursor: pointer;
    transition: border-color 0.12s ease, background-color 0.12s ease;
  }

  .peer-sb-order-item:hover {
    border-color: var(--border-hover);
    background: var(--bg-elevated);
  }

  .psb-ord-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .psb-ord-id-group {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .psb-ord-id {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-muted);
  }

  .psb-ord-status {
    font-size: 10px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: var(--radius-full);
    white-space: nowrap;
  }

  .psb-ord-status.is-ok {
    background: rgba(34, 197, 94, 0.15);
    color: var(--color-success, #22c55e);
  }

  .psb-ord-status.is-bad {
    background: rgba(239, 68, 68, 0.15);
    color: var(--color-danger, #ef4444);
  }

  .psb-ord-status.is-warn {
    background: rgba(245, 158, 11, 0.15);
    color: var(--color-warning, #f59e0b);
  }

  .psb-ord-amt {
    font-size: 12px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    color: var(--text-primary);
  }

  .psb-ord-desc {
    font-size: 11.5px;
    line-height: 1.35;
    color: var(--text-secondary);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  /* Expandable Photos / Links / Messages Panels */
  .peer-sb-expand-panel {
    padding: 6px 4px 8px;
  }

  .peer-sb-expand-empty {
    display: block;
    font-size: 11.5px;
    color: var(--text-muted);
    padding: 4px 6px;
  }

  .peer-sb-photos-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 5px;
  }

  .peer-sb-photo-thumb {
    aspect-ratio: 1;
    padding: 0;
    border-radius: 9px;
    overflow: hidden;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    cursor: pointer;
    transition: transform 0.14s ease, border-color 0.14s ease;
  }

  .peer-sb-photo-thumb:hover {
    transform: scale(1.03);
    border-color: var(--border-hover);
  }

  .peer-sb-photo-thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .peer-sb-links-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 190px;
    overflow-y: auto;
  }

  .peer-sb-link-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 8px;
    border-radius: 8px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    text-align: left;
    cursor: pointer;
    transition: border-color 0.12s ease, background-color 0.12s ease;
  }

  .peer-sb-link-item:hover {
    border-color: var(--border-hover);
    background: var(--bg-elevated);
  }

  .psb-link-main {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .psb-link-host {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--color-accent-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .psb-link-path {
    font-size: 10.5px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  :global(.psb-link-ico) {
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .peer-sb-msg-stats {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .psb-msg-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }

  .psb-msg-chip {
    font-size: 11px;
    padding: 3px 8px;
    border-radius: 7px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
  }

  .psb-msg-chip strong {
    color: var(--text-primary);
  }

  .psb-msg-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .psb-msg-btn {
    flex: 1;
    min-width: 110px;
    padding: 6px 8px;
    border-radius: 8px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 11.5px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    cursor: pointer;
    transition: border-color 0.12s ease, background-color 0.12s ease;
  }

  .psb-msg-btn:hover:not(:disabled) {
    border-color: var(--border-hover);
    background: var(--bg-elevated);
  }

  .psb-msg-btn:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .peer-sb-action-row {
    width: 100%;
    padding: 8px 10px;
    border-radius: 9px;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 12.5px;
    font-weight: 500;
    display: flex;
    align-items: center;
    gap: 9px;
    cursor: pointer;
    transition: background-color 0.12s ease, color 0.12s ease;
  }

  .peer-sb-action-row:hover {
    background: var(--bg-hover, rgba(125, 125, 125, 0.1));
  }

  .peer-sb-action-row.is-danger {
    color: var(--color-danger, #ef4444);
  }

  .peer-sb-action-row.is-danger:hover {
    background: var(--color-danger-subtle, rgba(239, 68, 68, 0.12));
  }

  @media (max-width: 1040px) {
    .peer-info-sidebar {
      width: 270px;
    }
  }
</style>
