<script module lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import type { FunPayLotRecord } from '../lib/lots';

  export interface FunPayReviewItem {
    id: string;
    author: string;
    avatar_url?: string | null;
    rating: number;
    text: string;
    date_str: string;
    seller_reply?: string | null;
    product_name?: string | null;
  }

  export interface FunPayUserProfileData {
    user_id: string;
    username: string;
    avatar_url?: string | null;
    cover_url?: string | null;
    status_text: string;
    is_online: boolean;
    registered_at?: string | null;
    registered_ago?: string | null;
    rating_value?: number | null;
    reviews_count?: number | null;
    rating_distribution: number[];
    lots: FunPayLotRecord[];
    reviews: FunPayReviewItem[];
  }

  const PROFILE_MODAL_TTL_MS = 3 * 60 * 1000;
  const profileModalCache = new Map<string, { profile: FunPayUserProfileData; ts: number }>();

  export function getCachedFunPayProfile(
    userId?: string | null,
    chatId?: string | null
  ): { profile: FunPayUserProfileData; isFresh: boolean } | null {
    const now = Date.now();
    const keys: string[] = [];
    if (userId) keys.push(`uid:${userId}`);
    if (chatId) keys.push(`chat:${chatId}`);
    for (const k of keys) {
      const hit = profileModalCache.get(k);
      if (hit) {
        return { profile: hit.profile, isFresh: now - hit.ts < PROFILE_MODAL_TTL_MS };
      }
    }
    return null;
  }

  export async function fetchFunPayProfile(
    userId?: string | null,
    chatId?: string | null,
    force = false
  ): Promise<FunPayUserProfileData> {
    if (!force) {
      const cached = getCachedFunPayProfile(userId, chatId);
      if (cached?.isFresh) {
        return cached.profile;
      }
    }
    const data = await invoke<FunPayUserProfileData>('get_funpay_user_profile', {
      userId: userId || null,
      chatId: chatId || null,
    });
    const entry = { profile: data, ts: Date.now() };
    if (data.user_id) profileModalCache.set(`uid:${data.user_id}`, entry);
    if (chatId) profileModalCache.set(`chat:${chatId}`, entry);
    return data;
  }
</script>

<script lang="ts">
  import {
    X,
    Star,
    ExternalLink,
    RefreshCw,
    Layers,
    MessageSquare,
    Calendar,
    Search,
    PackageOpen,
    AlertCircle,
  } from '@lucide/svelte';
  import Avatar from './Avatar.svelte';
  import FoxenNickname from './FoxenNickname.svelte';
  import { bannersService } from '../lib/banners.svelte';
  import { foxenEffects } from '../lib/foxenEffects.svelte';

  let {
    open = $bindable(false),
    userId = null,
    chatId = null,
    username = '',
    avatarUrl = null,
    peerStatus = '',
    peerOnline = false,
  }: {
    open: boolean;
    userId?: string | null;
    chatId?: string | null;
    username?: string;
    avatarUrl?: string | null;
    peerStatus?: string;
    peerOnline?: boolean;
  } = $props();

  let activeTab = $state<'lots' | 'reviews'>('lots');
  let profile = $state<FunPayUserProfileData | null>(null);
  let isLoading = $state(false);
  let isRefreshing = $state(false);
  let errorMsg = $state<string | null>(null);
  let lotQuery = $state('');
  let lastOpenedKey = '';
  let bannerImageReady = $state(false);
  let bannerCandidateIdx = $state(0);
  let dialogEl = $state<HTMLDialogElement | null>(null);
  let pressedOutside = false;

  const resolvedUserId = $derived(profile?.user_id || userId || '');
  const resolvedUsername = $derived(profile?.username || username || 'Пользователь');
  const resolvedAvatar = $derived(profile?.avatar_url || avatarUrl || null);
  const resolvedOnline = $derived(profile ? profile.is_online : peerOnline);
  const resolvedStatusText = $derived(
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

  // Verify the banner URL actually loads (prevents empty black header when legacy Foxen CDN URLs 404)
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

  const filteredLots = $derived.by(() => {
    const items = profile?.lots ?? [];
    const q = lotQuery.trim().toLowerCase();
    if (!q) return items;
    return items.filter(
      (lot) =>
        lot.title.toLowerCase().includes(q) ||
        lot.category.toLowerCase().includes(q) ||
        lot.price_text.toLowerCase().includes(q)
    );
  });

  const lotCategoriesCount = $derived.by(() => {
    const cats = new Set<string>();
    for (const lot of profile?.lots ?? []) {
      if (lot.category) cats.add(lot.category);
    }
    return cats.size;
  });

  const fiveStarPct = $derived(profile?.rating_distribution?.[0] ?? null);

  function closeModal() {
    open = false;
  }

  function isPointerOutsideModal(e: PointerEvent): boolean {
    if (!dialogEl) return false;
    const r = dialogEl.getBoundingClientRect();
    return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
  }

  function handleDialogPointerDown(e: PointerEvent) {
    pressedOutside = isPointerOutsideModal(e);
  }

  function handleDialogPointerUp(e: PointerEvent) {
    if (pressedOutside && isPointerOutsideModal(e)) {
      closeModal();
    }
    pressedOutside = false;
  }

  function handleDialogCancel(e: Event) {
    e.preventDefault();
    closeModal();
  }

  $effect(() => {
    if (!dialogEl) return;
    if (open) {
      if (!dialogEl.open) {
        dialogEl.showModal();
      }
    } else if (dialogEl.open) {
      dialogEl.close();
    }
  });

  async function loadProfile(force = false) {
    if (!force) {
      const hit = getCachedFunPayProfile(userId, chatId);
      if (hit) {
        profile = hit.profile;
        errorMsg = null;
        void syncFoxenMetadata(hit.profile, false);
        if (hit.isFresh) {
          return;
        }
      }
    }

    if (profile) {
      isRefreshing = true;
    } else {
      isLoading = true;
    }
    errorMsg = null;

    try {
      const data = await fetchFunPayProfile(userId, chatId, force);
      profile = data;

      if (data.lots.length === 0 && data.reviews.length > 0) {
        activeTab = 'reviews';
      }

      void syncFoxenMetadata(data, force);
    } catch (err: any) {
      if (!profile) {
        errorMsg = String(err?.message || err || 'Не удалось загрузить профиль с FunPay');
      }
    } finally {
      isLoading = false;
      isRefreshing = false;
    }
  }

  async function syncFoxenMetadata(data: FunPayUserProfileData, force = false) {
    if (!data.user_id && !data.username) return;
    await Promise.all([
      bannersService.syncUserBannerFromRemote(data.user_id, data.username, force),
      foxenEffects.syncUserFromRemote(data.user_id, data.username, force),
    ]);
  }

  function openExternalUrl(url?: string | null) {
    if (!url) return;
    invoke('open_external_url', { url }).catch(() => {});
  }

  $effect(() => {
    if (!open) {
      lastOpenedKey = '';
      return;
    }
    const key = `${userId || ''}:${chatId || ''}:${username || ''}`;
    if (key !== lastOpenedKey) {
      lastOpenedKey = key;
      profile = null;
      errorMsg = null;
      lotQuery = '';
      activeTab = 'lots';
      bannerCandidateIdx = 0;
      bannerImageReady = false;
      void loadProfile(false);
    }
  });
</script>

{#if open}
  <dialog
    bind:this={dialogEl}
    class="upm-modal"
    closedby="any"
    aria-labelledby="upm-dialog-title"
    oncancel={handleDialogCancel}
    onpointerdown={handleDialogPointerDown}
    onpointerup={handleDialogPointerUp}
  >
      <!-- Header / Banner Plate -->
      <div
        class="upm-hero"
        class:has-banner={Boolean(activeBannerUrl)}
        style:background-image={activeBannerUrl ? `url(${activeBannerUrl})` : undefined}
      >
        {#if activeBannerUrl}
          <div class="upm-hero-scrim"></div>
        {/if}

        <div class="upm-hero-actions">
          <button
            type="button"
            class="upm-icon-btn"
            onclick={() => loadProfile(true)}
            disabled={isLoading || isRefreshing}
            title="Обновить профиль с FunPay"
            aria-label="Обновить профиль"
          >
            <RefreshCw size={14} class={isLoading || isRefreshing ? 'spin-icon' : ''} />
          </button>

          {#if resolvedUserId}
            <button
              type="button"
              class="upm-icon-btn"
              onclick={() => openExternalUrl(`https://funpay.com/users/${resolvedUserId}/`)}
              title="Открыть профиль на FunPay"
              aria-label="Открыть на FunPay"
            >
              <ExternalLink size={14} />
            </button>
          {/if}

          <button
            type="button"
            class="upm-icon-btn"
            onclick={closeModal}
            title="Закрыть"
            aria-label="Закрыть"
          >
            <X size={15} />
          </button>
        </div>

        <div class="upm-identity-bar">
          <div class="upm-avatar-anchor">
            <div class="upm-avatar-wrap">
              <Avatar name={resolvedUsername} src={resolvedAvatar || undefined} size={68} />
            </div>
            <span
              class="upm-online-dot"
              class:is-online={resolvedOnline}
              title={resolvedStatusText}
            ></span>
          </div>

          <div class="upm-identity-text">
            <h1 id="upm-dialog-title" class="upm-username">
              <FoxenNickname
                name={resolvedUsername}
                userId={resolvedUserId || null}
                showBadge={false}
              />
            </h1>

            <div class="upm-meta-row">
              <span class="upm-status-label" class:is-online={resolvedOnline}>
                {resolvedStatusText}
              </span>
              {#if resolvedUserId}
                <span class="upm-dot-sep">•</span>
                <span class="upm-id-tag">ID #{resolvedUserId}</span>
              {/if}
              {#if isFoxenUser}
                <span class="upm-dot-sep">•</span>
                <span class="upm-foxen-meta" title="Пользователь Foxen">
                  <span>Foxen</span>
                </span>
              {/if}
            </div>
            {#if foxenDescription}
              <p class="upm-foxen-bio">{foxenDescription}</p>
            {/if}
          </div>
        </div>
      </div>

      <!-- Body -->
      <div class="upm-body">
        {#if isLoading && !profile}
          <div class="upm-state-box">
            <RefreshCw size={18} class="spin-icon" />
            <span>Загрузка профиля с FunPay...</span>
          </div>
        {:else if errorMsg && !profile}
          <div class="upm-state-box is-error">
            <AlertCircle size={20} />
            <div class="upm-error-text">
              <strong>Не удалось загрузить профиль</strong>
              <span>{errorMsg}</span>
            </div>
            <button type="button" class="upm-retry-btn" onclick={() => loadProfile(true)}>
              Повторить
            </button>
          </div>
        {:else if profile}
          <!-- Summary Metrics -->
          <div class="upm-summary-grid">
            <div class="upm-stat-box">
              <div class="upm-stat-head">
                <Star size={13} strokeWidth={1.6} />
                <span>Рейтинг продавца</span>
              </div>
              <div class="upm-stat-row">
                <span class="upm-stat-val">
                  {profile.rating_value !== null && profile.rating_value !== undefined
                    ? `${profile.rating_value.toFixed(1).replace(/\.0$/, '')} / 5`
                    : '—'}
                </span>
                <span class="upm-stat-sub">
                  {profile.reviews_count !== null && profile.reviews_count !== undefined
                    ? `${profile.reviews_count} отзывов`
                    : `${profile.reviews.length} шт.`}
                  {fiveStarPct !== null && fiveStarPct > 0 ? ` · 5★ ${fiveStarPct}%` : ''}
                </span>
              </div>
            </div>

            <div class="upm-stat-box">
              <div class="upm-stat-head">
                <Layers size={13} strokeWidth={1.6} />
                <span>Активные лоты</span>
              </div>
              <div class="upm-stat-row">
                <span class="upm-stat-val">{profile.lots.length}</span>
                <span class="upm-stat-sub">
                  {lotCategoriesCount > 0 ? `${lotCategoriesCount} категорий` : 'Нет активных лотов'}
                </span>
              </div>
            </div>

            <div class="upm-stat-box">
              <div class="upm-stat-head">
                <Calendar size={13} strokeWidth={1.6} />
                <span>На FunPay с</span>
              </div>
              <div class="upm-stat-row is-col">
                <span class="upm-stat-date">{profile.registered_at || 'Не указано'}</span>
                {#if profile.registered_ago}
                  <span class="upm-stat-sub">{profile.registered_ago}</span>
                {/if}
              </div>
            </div>
          </div>

          <!-- Tabs + Search -->
          <div class="upm-tabs-bar">
            <div class="upm-tabs-group">
              <button
                type="button"
                class="upm-tab-btn"
                class:is-active={activeTab === 'lots'}
                onclick={() => (activeTab = 'lots')}
              >
                <Layers size={14} strokeWidth={1.6} />
                <span>Лоты</span>
                <span class="upm-count-pill">{profile.lots.length}</span>
              </button>

              <button
                type="button"
                class="upm-tab-btn"
                class:is-active={activeTab === 'reviews'}
                onclick={() => (activeTab = 'reviews')}
              >
                <MessageSquare size={14} strokeWidth={1.6} />
                <span>Отзывы</span>
                <span class="upm-count-pill">{profile.reviews.length}</span>
              </button>
            </div>

            {#if activeTab === 'lots' && profile.lots.length > 4}
              <div class="upm-search-wrap">
                <Search size={13} strokeWidth={1.6} />
                <input
                  type="text"
                  class="upm-search-input search-input clean-search-field"
                  placeholder="Поиск по лотам"
                  bind:value={lotQuery}
                />
              </div>
            {/if}
          </div>

          <!-- Scrollable List -->
          <div class="upm-list-scroll">
            {#if activeTab === 'lots'}
              {#if filteredLots.length === 0}
                <div class="upm-empty-list">
                  <PackageOpen size={22} strokeWidth={1.5} />
                  <span>{lotQuery.trim() ? 'Ничего не найдено' : 'У пользователя нет активных лотов'}</span>
                </div>
              {:else}
                <div class="upm-lots-list">
                  {#each filteredLots as lot (lot.id)}
                    <button
                      type="button"
                      class="upm-lot-row"
                      onclick={() => openExternalUrl(lot.url)}
                      title="Открыть лот на FunPay"
                    >
                      <div class="upm-lot-left">
                        <span class="upm-lot-cat">{lot.category}</span>
                        <span class="upm-lot-title">{lot.title}</span>
                      </div>
                      <div class="upm-lot-right">
                        <span class="upm-lot-price">{lot.price_text || '—'}</span>
                        {#if lot.amount_text}
                          <span class="upm-lot-amount">{lot.amount_text} шт.</span>
                        {/if}
                      </div>
                    </button>
                  {/each}
                </div>
              {/if}
            {:else if profile.reviews.length === 0}
              <div class="upm-empty-list">
                <MessageSquare size={22} strokeWidth={1.5} />
                <span>Отзывов пока нет</span>
              </div>
            {:else}
              <div class="upm-reviews-list">
                {#each profile.reviews as rev (rev.id)}
                  <div class="upm-review-card">
                    <div class="upm-review-head">
                      <div class="upm-review-stars">
                        {#each Array(5) as _, i}
                          <Star
                            size={12}
                            class={i < rev.rating ? 'upm-star-filled' : 'upm-star-muted'}
                          />
                        {/each}
                        {#if rev.product_name}
                          <span class="upm-review-product">{rev.product_name}</span>
                        {/if}
                      </div>
                      <span class="upm-review-date">{rev.date_str}</span>
                    </div>
                    <p class="upm-review-text">{rev.text || 'Без текста'}</p>
                    {#if rev.seller_reply}
                      <div class="upm-review-reply-wrap">
                        <span class="upm-reply-label">Ответ продавца</span>
                        <div class="upm-review-reply">
                          {rev.seller_reply}
                        </div>
                      </div>
                    {/if}
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
      </div>
  </dialog>
{/if}

<style>
  dialog.upm-modal {
    margin: auto;
    padding: 0;
    width: min(760px, calc(100vw - 40px));
    max-width: 760px;
    max-height: 88vh;
    flex-direction: column;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: var(--radius-xl, 20px);
    box-shadow: var(--shadow-popup);
    overflow: hidden;
    color: var(--text-primary);
    -webkit-app-region: no-drag;
    animation: popIn var(--duration-normal) var(--anim-ease);
  }

  dialog.upm-modal[open] {
    display: flex;
  }

  dialog.upm-modal:modal {
    overscroll-behavior: contain;
  }

  dialog.upm-modal::backdrop {
    background-color: var(--bg-backdrop);
    backdrop-filter: blur(8px);
    -webkit-backdrop-filter: blur(8px);
    overflow: hidden;
    overscroll-behavior: contain;
    animation: fadeIn var(--duration-fast) var(--anim-ease);
  }

  :global(:root[data-theme="glass"]) .upm-modal,
  :global(:root[data-glass="true"]) .upm-modal {
    background: var(--bg-glass-card);
    backdrop-filter: blur(28px) saturate(165%);
    -webkit-backdrop-filter: blur(28px) saturate(165%);
    border-color: var(--border-hover);
  }

  /* Header Plate */
  .upm-hero {
    position: relative;
    flex-shrink: 0;
    display: flex;
    align-items: flex-end;
    padding: 24px 24px 20px;
    background-color: var(--bg-surface);
    border-bottom: 1px solid var(--border-subtle);
  }

  :global(:root[data-theme="glass"]) .upm-hero:not(.has-banner),
  :global(:root[data-glass="true"]) .upm-hero:not(.has-banner) {
    background-color: var(--bg-glass-surface);
  }

  .upm-hero.has-banner {
    height: 236px;
    padding: 24px 24px 22px;
    background-size: cover;
    background-position: center;
    background-repeat: no-repeat;
    border-bottom-color: rgba(255, 255, 255, 0.08);
  }

  .upm-hero-scrim {
    position: absolute;
    inset: 0;
    background: linear-gradient(
      to top,
      rgba(0, 0, 0, 0.92) 0%,
      rgba(0, 0, 0, 0.56) 42%,
      rgba(0, 0, 0, 0.14) 78%,
      transparent 100%
    );
    pointer-events: none;
  }

  .upm-hero-actions {
    position: absolute;
    top: 14px;
    right: 14px;
    z-index: 10;
    display: flex;
    align-items: center;
    gap: 6px;
    pointer-events: auto;
    -webkit-app-region: no-drag;
  }

  .upm-icon-btn {
    width: 30px;
    height: 30px;
    border-radius: var(--radius-sm, 10px);
    border: 1px solid var(--border-divider);
    background: var(--bg-card);
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    pointer-events: auto;
    -webkit-app-region: no-drag;
    transition: background-color 0.15s ease, color 0.15s ease, border-color 0.15s ease;
  }

  .upm-icon-btn:hover:not(:disabled) {
    background: var(--bg-elevated);
    color: var(--text-primary);
    border-color: var(--border-hover);
  }

  .upm-hero.has-banner .upm-icon-btn {
    border-color: rgba(255, 255, 255, 0.16);
    background: rgba(12, 16, 24, 0.58);
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
    color: rgba(255, 255, 255, 0.88);
  }

  .upm-hero.has-banner .upm-icon-btn:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.18);
    color: #ffffff;
    border-color: rgba(255, 255, 255, 0.30);
  }

  .upm-icon-btn:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .upm-identity-bar {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 16px;
    min-width: 0;
    width: 100%;
    padding-right: 96px;
  }

  .upm-avatar-anchor {
    position: relative;
    flex-shrink: 0;
  }

  .upm-avatar-wrap {
    width: 68px;
    height: 68px;
    border-radius: var(--radius-full);
    overflow: hidden;
    border: 2px solid var(--border-divider);
    background: var(--bg-card);
  }

  .upm-hero.has-banner .upm-avatar-wrap {
    border-color: rgba(255, 255, 255, 0.24);
  }

  .upm-online-dot {
    position: absolute;
    right: 2px;
    bottom: 2px;
    width: 14px;
    height: 14px;
    border-radius: var(--radius-full);
    background: var(--text-muted);
    border: 2.5px solid var(--bg-surface);
  }

  .upm-hero.has-banner .upm-online-dot {
    border-color: #0b0e14;
  }

  .upm-online-dot.is-online {
    background: var(--color-success);
  }

  .upm-identity-text {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .upm-username {
    margin: 0;
    font-size: 20px;
    font-weight: 600;
    line-height: 1.2;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .upm-hero.has-banner .upm-username {
    color: #ffffff;
    text-shadow: 0 2px 10px rgba(0, 0, 0, 0.55);
  }

  .upm-meta-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 12.5px;
    color: var(--text-secondary);
  }

  .upm-hero.has-banner .upm-meta-row {
    color: rgba(255, 255, 255, 0.78);
  }

  .upm-status-label.is-online {
    color: var(--color-success);
    font-weight: 500;
  }

  .upm-dot-sep {
    opacity: 0.45;
  }

  .upm-id-tag {
    font-family: var(--font-mono);
    font-size: 12px;
    opacity: 0.85;
  }

  .upm-foxen-meta {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .upm-hero.has-banner .upm-foxen-meta {
    color: rgba(255, 255, 255, 0.88);
  }

  .upm-foxen-bio {
    margin: 2px 0 0;
    font-size: 12px;
    line-height: 1.35;
    color: var(--text-secondary);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .upm-hero.has-banner .upm-foxen-bio {
    color: rgba(255, 255, 255, 0.84);
  }

  /* Body */
  .upm-body {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 18px 24px 22px;
    min-height: 0;
    flex: 1;
    overflow: hidden;
  }

  .upm-state-box {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 48px 16px;
    font-size: 13px;
    color: var(--text-secondary);
  }

  .upm-state-box.is-error {
    flex-direction: column;
    text-align: center;
    color: var(--color-danger);
  }

  .upm-error-text {
    display: flex;
    flex-direction: column;
    gap: 4px;
    color: var(--text-secondary);
  }

  .upm-error-text strong {
    color: var(--text-primary);
  }

  .upm-retry-btn {
    padding: 7px 16px;
    border-radius: var(--radius-sm, 10px);
    border: 1px solid var(--border-divider);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 12.5px;
    font-weight: 500;
    cursor: pointer;
  }

  .upm-retry-btn:hover {
    background: var(--bg-elevated);
  }

  /* Summary Grid */
  .upm-summary-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }

  .upm-stat-box {
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md, 12px);
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  :global(:root[data-theme="glass"]) .upm-stat-box,
  :global(:root[data-glass="true"]) .upm-stat-box {
    background: var(--bg-glass-surface);
    border-color: var(--border-divider);
  }

  .upm-stat-head {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .upm-stat-row {
    display: flex;
    align-items: baseline;
    gap: 8px;
    flex-wrap: wrap;
  }

  .upm-stat-row.is-col {
    flex-direction: column;
    gap: 2px;
  }

  .upm-stat-val {
    font-size: 17px;
    font-weight: 600;
    color: var(--text-primary);
    line-height: 1.15;
  }

  .upm-stat-date {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 100%;
  }

  .upm-stat-sub {
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  /* Tabs & Search */
  .upm-tabs-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .upm-tabs-group {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 3px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md, 12px);
  }

  :global(:root[data-theme="glass"]) .upm-tabs-group,
  :global(:root[data-glass="true"]) .upm-tabs-group {
    background: var(--bg-glass-surface);
  }

  .upm-tab-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border-radius: 9px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12.5px;
    font-weight: 500;
    cursor: pointer;
    transition: background-color 0.15s ease, color 0.15s ease, border-color 0.15s ease;
  }

  .upm-tab-btn:hover {
    color: var(--text-primary);
  }

  .upm-tab-btn.is-active {
    background: var(--color-accent-subtle);
    border-color: var(--color-accent-border);
    color: var(--color-accent-text, var(--text-primary));
  }

  .upm-count-pill {
    font-size: 11px;
    padding: 1px 6px;
    border-radius: var(--radius-full);
    background: var(--bg-card);
    color: var(--text-secondary);
  }

  .upm-search-wrap {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 6px 12px;
    border-radius: var(--radius-full);
    background: var(--bg-input);
    border: 1px solid var(--border-subtle);
    color: var(--text-muted);
    flex: 1;
    max-width: 240px;
  }

  :global(:root[data-theme="glass"]) .upm-search-wrap,
  :global(:root[data-glass="true"]) .upm-search-wrap {
    background: var(--bg-glass-surface);
    border-color: var(--border-divider);
  }

  .upm-search-wrap:focus-within {
    border-color: var(--color-accent-border);
  }

  .upm-search-input {
    width: 100%;
    padding: 0 !important;
    margin: 0 !important;
    border: none !important;
    border-radius: 0 !important;
    background: transparent !important;
    box-shadow: none !important;
    color: var(--text-primary);
    font-size: 12.5px;
    outline: none !important;
  }

  .upm-search-input:focus {
    border: none !important;
    box-shadow: none !important;
    outline: none !important;
  }

  .upm-search-input::placeholder {
    color: var(--text-muted);
  }

  /* Scroll List */
  .upm-list-scroll {
    overflow-y: auto;
    flex: 1;
    min-height: 220px;
    max-height: 360px;
    padding-right: 4px;
  }

  .upm-empty-list {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 48px 12px;
    font-size: 12.5px;
    color: var(--text-muted);
  }

  .upm-lots-list,
  .upm-reviews-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .upm-lot-row {
    width: 100%;
    text-align: left;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding: 11px 14px;
    border-radius: var(--radius-md, 12px);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    color: var(--text-primary);
    cursor: pointer;
    transition: background-color 0.14s ease, border-color 0.14s ease;
  }

  :global(:root[data-theme="glass"]) .upm-lot-row,
  :global(:root[data-glass="true"]) .upm-lot-row {
    background: var(--bg-glass-surface);
  }

  .upm-lot-row:hover {
    background: var(--bg-elevated);
    border-color: var(--border-hover);
  }

  .upm-lot-left {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .upm-lot-cat {
    font-size: 11px;
    font-weight: 500;
    color: var(--color-accent-text, var(--text-secondary));
  }

  .upm-lot-title {
    font-size: 13px;
    line-height: 1.35;
    color: var(--text-primary);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .upm-lot-right {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 2px;
    flex-shrink: 0;
  }

  .upm-lot-price {
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .upm-lot-amount {
    font-size: 11px;
    color: var(--text-muted);
  }

  .upm-review-card {
    padding: 11px 14px;
    border-radius: var(--radius-md, 12px);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  :global(:root[data-theme="glass"]) .upm-review-card,
  :global(:root[data-glass="true"]) .upm-review-card {
    background: var(--bg-glass-surface);
  }

  .upm-review-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .upm-review-stars {
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
  }

  :global(.upm-star-filled) {
    color: var(--color-warning, #eab308);
    fill: var(--color-warning, #eab308);
    flex-shrink: 0;
  }

  :global(.upm-star-muted) {
    color: var(--border-hover);
    flex-shrink: 0;
  }

  .upm-review-product {
    margin-left: 8px;
    font-size: 11.5px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .upm-review-date {
    font-size: 11.5px;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .upm-review-text {
    margin: 0;
    font-size: 13px;
    line-height: 1.42;
    color: var(--text-primary);
  }

  .upm-review-reply-wrap {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 2px;
  }

  .upm-reply-label {
    font-size: 11px;
    font-weight: 500;
    color: var(--text-muted);
  }

  .upm-review-reply {
    font-size: 12px;
    line-height: 1.4;
    color: var(--text-secondary);
    padding: 7px 10px;
    border-radius: var(--radius-sm, 10px);
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
  }

  :global(.spin-icon) {
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    from {
      transform: rotate(0deg);
    }
    to {
      transform: rotate(360deg);
    }
  }
</style>
