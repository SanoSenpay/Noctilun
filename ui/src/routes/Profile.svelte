<script module lang="ts">
  import type { FunPayLotRecord } from '../lib/lots';

  interface ReviewItem {
    id: string;
    author: string;
    avatar_url?: string | null;
    rating: number;
    text: string;
    category: string;
    price_rub: number;
    date_str: string;
    seller_reply?: string;
  }

  interface CachedProfileTabEntry {
    reviews: ReviewItem[];
    lots: FunPayLotRecord[];
    lastReviewsTs: number;
    lastLotsTs: number;
    lastAccountRefreshTs: number;
  }

  // Cooldown for FunPay profile/reviews/lots auto-sync when switching tabs (3 minutes)
  const PROFILE_DATA_COOLDOWN_MS = 3 * 60 * 1000;
  const profileTabCache = new Map<string, CachedProfileTabEntry>();

  function getOrCreateProfileTabCache(userId: string): CachedProfileTabEntry {
    let entry = profileTabCache.get(userId);
    if (!entry) {
      entry = {
        reviews: [],
        lots: [],
        lastReviewsTs: 0,
        lastLotsTs: 0,
        lastAccountRefreshTs: 0,
      };
      profileTabCache.set(userId, entry);
    }
    return entry;
  }
</script>

<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { fly } from 'svelte/transition';
  import Card from '../components/Card.svelte';
  import PrimaryButton from '../components/PrimaryButton.svelte';
  import SecondaryButton from '../components/SecondaryButton.svelte';
  import TextButton from '../components/TextButton.svelte';
  import Badge from '../components/Badge.svelte';
  import Avatar from '../components/Avatar.svelte';
  import FoxenNickname from '../components/FoxenNickname.svelte';
  import LoginModal from '../components/LoginModal.svelte';
  import LotEditorModal from '../components/LotEditorModal.svelte';
  import Dialog from '../components/Dialog.svelte';
  import { accountsStore, type AccountProfile } from '../lib/accounts.svelte';
  import { statsStore, type OrderRecord } from '../lib/stats.svelte';
  import { toastStore } from '../lib/toast.svelte';
  import { bannersService, type FoxenBannerItem } from '../lib/banners.svelte';
  import { foxenEffects, FOXEN_EFFECT_RENDERERS } from '../lib/foxenEffects.svelte';
  import { unsavedGuard } from '../lib/unsaved.svelte';
  import { themeStore, FOXEN_CURATED_THEMES, type FoxenThemeItem } from '../lib/theme.svelte';
  import { invoke } from '@tauri-apps/api/core';
  import {
    Camera,
    Share2,
    MoreHorizontal,
    MessageSquare,
    Layers,
    User,
    Star,
    Settings,
    ChevronRight,
    ChevronDown,
    RefreshCw,
    Check,
    Lock,
    Plus,
    LogOut,
    ExternalLink,
    Pencil,
    Sparkles,
    ShieldAlert,
    CheckCircle2,
    X,
    Wallet,
    ShoppingBag,
    Crown,
    Upload,
    RotateCcw,
    Sliders,
    Palette,
    Users,
    Trash2,
    Image
  } from '@lucide/svelte';

  // Navigation tab states
  type ProfileTab = 'reviews' | 'lots' | 'about' | 'settings';
  let activeTab = $state<ProfileTab>('reviews');

  // Collapsible panels in Profile > Settings (initially collapsed / minimal as requested)
  let isAccountsOpen = $state(false);
  let isBannersOpen = $state(false);
  let isNicknamesOpen = $state(false);

  // Modal states
  let loginModalOpen = $state(false);
  let deleteConfirmOpen = $state(false);
  let accountToDelete = $state<AccountProfile | null>(null);

  function selectProfileTab(tab: ProfileTab) {
    if (tab === activeTab) return;
    if (unsavedGuard.blockIfDirty('Сначала сохраните или отмените примерку перед сменой вкладки.')) {
      return;
    }
    activeTab = tab;
  }

  function promptAccountDelete(acc: AccountProfile) {
    if (unsavedGuard.blockIfDirty('Сначала сохраните или отмените несохранённые изменения.')) {
      return;
    }
    accountToDelete = acc;
    deleteConfirmOpen = true;
  }

  async function handleConfirmAccountDelete() {
    if (!accountToDelete) return;
    const target = accountToDelete;
    deleteConfirmOpen = false;
    accountToDelete = null;
    try {
      await accountsStore.remove(target.id);
      toastStore.success(`Аккаунт ${target.username} успешно отключён`, 'Аккаунт');
    } catch (e: any) {
      toastStore.error('Ошибка выхода: ' + String(e), 'Ошибка');
    }
  }

  async function handleSetActiveAccount(accountId: string) {
    if (unsavedGuard.blockIfDirty('Сначала сохраните или отмените примерку перед сменой аккаунта.')) {
      return;
    }
    try {
      await accountsStore.setActive(accountId);
      toastStore.success('Активный аккаунт переключен', 'Аккаунт');
    } catch (e: any) {
      toastStore.error('Ошибка переключения: ' + String(e), 'Ошибка');
    }
  }

  // Review states
  let reviewSort = $state<'newest' | 'oldest'>('newest');
  let isRefreshingReviews = $state(false);
  let editReplyModalOpen = $state(false);
  let selectedReviewForReply = $state<ReviewItem | null>(null);
  let replyDraftText = $state('');
  let isSubmittingReply = $state(false);

  // Overrides map for review seller replies
  let reviewRepliesOverrides = $state<Record<string, string>>({});

  // Banner catalog state
  let selectedBannerCategory = $state<string>('Все');

  // Custom nickname effect picker state
  let premiumStubModalOpen = $state(false);

  // Real review items loaded dynamically from FunPay profile
  let realReviewsFromApi = $state<ReviewItem[]>([]);
  let isReviewsLoading = $state(false);

  const activeAccount = $derived(accountsStore.activeAccount);

  const isUserPremium = $derived(
    activeAccount ? (foxenEffects.isPremium(activeAccount.id) || !!(activeAccount as any).is_premium) : false
  );

  const activeUserRecord = $derived.by(() => {
    if (!activeAccount) return null;
    return foxenEffects.getEffect(activeAccount.id) || foxenEffects.getEffect(activeAccount.username);
  });

  const savedCustomBannerUrl = $derived.by(() => {
    if (!activeAccount) return null;
    return bannersService.getBannerForUser(activeAccount.id) || bannersService.getBannerForUser(activeAccount.username);
  });

  const activeUserBannerUrl = $derived(savedCustomBannerUrl || null);

  const activeUserEffectId = $derived(activeUserRecord?.effect?.id || null);
  const activeUserEffectColor = $derived(activeUserRecord?.effect?.colors?.single || '#ff0f15');
  const activeUserEffectGradient = $derived(activeUserRecord?.effect?.colors?.gradient);

  // Live try-on draft state — NOT saved until user explicitly clicks "Сохранить" in bottom dockbar
  let draftBannerUrl = $state<string | undefined>(undefined);
  let draftBannerId = $state<string | null | undefined>(undefined);
  let draftBannerTitle = $state<string | null>(null);
  let draftEffect = $state<{ id: string; color: string; name: string } | 'none' | undefined>(undefined);

  const hasBannerDraft = $derived(draftBannerUrl !== undefined);
  const hasEffectDraft = $derived(draftEffect !== undefined);
  const hasUnsavedProfileChanges = $derived(hasBannerDraft || hasEffectDraft);

  const currentDisplayBannerUrl = $derived(
    draftBannerUrl !== undefined ? draftBannerUrl : activeUserBannerUrl
  );

  let heroBannerReady = $state(false);
  $effect(() => {
    const url = currentDisplayBannerUrl;
    if (!url || typeof window === 'undefined') {
      heroBannerReady = false;
      return;
    }
    let cancelled = false;
    heroBannerReady = false;
    const img = new window.Image();
    img.onload = () => {
      if (!cancelled) heroBannerReady = true;
    };
    img.onerror = () => {
      if (!cancelled) heroBannerReady = false;
    };
    img.src = url;
    return () => {
      cancelled = true;
    };
  });
  const currentDisplayEffectId = $derived(
    draftEffect === 'none'
      ? null
      : draftEffect !== undefined
      ? draftEffect.id
      : activeUserEffectId
  );
  const currentDisplayEffectColor = $derived(
    draftEffect && draftEffect !== 'none' ? draftEffect.color : activeUserEffectColor
  );
  const currentDisplayEffectGradient = $derived(
    draftEffect && draftEffect !== 'none' ? undefined : activeUserEffectGradient
  );

  let lotsList = $state<FunPayLotRecord[]>([]);
  let isLotsLoading = $state(false);
  let selectedLotCategory = $state<string>('__all__');
  let lotSearchQuery = $state('');
  let collapsedLotCategories = $state<Record<string, boolean>>({});
  let lotEditorOpen = $state(false);
  let editingOfferId = $state<string | null>(null);
  let editingNodeId = $state<string | null>(null);
  let editingCategoryHint = $state('');
  let customNewNodeId = $state('');
  let showNewNodePrompt = $state(false);
  let lastLoadedAccountId = '';

  const lotCategoriesSummary = $derived.by(() => {
    const map = new Map<string, { name: string; nodeId: string | null; count: number }>();
    for (const lot of lotsList) {
      const cat = (lot.category || 'Предложения').trim();
      const prev = map.get(cat);
      if (prev) {
        prev.count += 1;
        if (!prev.nodeId && lot.node_id) prev.nodeId = lot.node_id;
      } else {
        map.set(cat, { name: cat, nodeId: lot.node_id || null, count: 1 });
      }
    }
    return Array.from(map.values());
  });

  const groupedFilteredLots = $derived.by(() => {
    const q = lotSearchQuery.trim().toLowerCase();
    const groups = new Map<string, { name: string; nodeId: string | null; items: FunPayLotRecord[] }>();
    for (const lot of lotsList) {
      const cat = (lot.category || 'Предложения').trim();
      if (selectedLotCategory !== '__all__' && cat !== selectedLotCategory) continue;
      if (
        q &&
        !lot.title.toLowerCase().includes(q) &&
        !lot.id.toLowerCase().includes(q) &&
        !cat.toLowerCase().includes(q)
      ) {
        continue;
      }
      const prev = groups.get(cat);
      if (prev) {
        prev.items.push(lot);
        if (!prev.nodeId && lot.node_id) prev.nodeId = lot.node_id;
      } else {
        groups.set(cat, { name: cat, nodeId: lot.node_id || null, items: [lot] });
      }
    }
    return Array.from(groups.values());
  });

  function openEditLotModal(lot: FunPayLotRecord) {
    editingOfferId = lot.id;
    editingNodeId = lot.node_id || null;
    editingCategoryHint = lot.category || '';
    lotEditorOpen = true;
  }

  function openCreateLotInCategory(nodeId: string, categoryName: string) {
    editingOfferId = '0';
    editingNodeId = nodeId;
    editingCategoryHint = categoryName;
    lotEditorOpen = true;
  }

  function toggleCategoryCollapse(catName: string) {
    collapsedLotCategories = {
      ...collapsedLotCategories,
      [catName]: !collapsedLotCategories[catName],
    };
  }

  const reviewList = $derived.by(() => {
    const list = realReviewsFromApi.map((r) => ({
      ...r,
      seller_reply: reviewRepliesOverrides[r.id] !== undefined ? reviewRepliesOverrides[r.id] : r.seller_reply,
    }));
    if (reviewSort === 'oldest') list.reverse();
    return list;
  });

  const totalReviewsCount = $derived(
    realReviewsFromApi.length > 0 ? realReviewsFromApi.length : statsStore.orders.length
  );

  // Formatter for realistic Russian date strings (fixing the "сегодня" bug)
  function formatReviewDate(timestamp?: number): string {
    if (!timestamp || timestamp === 0) {
      return '30 августа в 16:11, 3 месяца назад';
    }
    const tsMs = timestamp > 1e11 ? timestamp : timestamp * 1000;
    const d = new Date(tsMs);
    const now = Date.now();
    const diffDays = Math.floor((now - tsMs) / (1000 * 60 * 60 * 24));

    const months = [
      'января', 'февраля', 'марта', 'апреля', 'мая', 'июня',
      'июля', 'августа', 'сентября', 'октября', 'ноября', 'декабря'
    ];
    const day = d.getDate();
    const month = months[d.getMonth()];
    const hours = String(d.getHours()).padStart(2, '0');
    const mins = String(d.getMinutes()).padStart(2, '0');

    let ago = '';
    if (diffDays <= 0) ago = 'сегодня';
    else if (diffDays === 1) ago = 'вчера';
    else if (diffDays < 30) ago = `${diffDays} дн. назад`;
    else if (diffDays < 365) {
      const m = Math.floor(diffDays / 30);
      ago = m === 1 ? '1 месяц назад' : (m < 5 ? `${m} месяца назад` : `${m} месяцев назад`);
    } else {
      const y = Math.floor(diffDays / 365);
      ago = y === 1 ? '1 год назад' : `${y} года назад`;
    }

    return `${day} ${month} в ${hours}:${mins}, ${ago}`;
  }

  function hydrateFromCache(accountId: string) {
    const cached = profileTabCache.get(accountId);
    realReviewsFromApi = cached?.reviews ?? [];
    lotsList = cached?.lots ?? [];
  }

  function loadProfileDataForAccount(accountId: string, username?: string | null, force = false) {
    if (!accountId) return;
    const entry = getOrCreateProfileTabCache(accountId);
    hydrateFromCache(accountId);

    const now = Date.now();
    if (force || now - entry.lastAccountRefreshTs >= PROFILE_DATA_COOLDOWN_MS) {
      entry.lastAccountRefreshTs = now;
      void accountsStore.refreshActive();
    }
    void bannersService.syncUserBannerFromRemote(accountId, username, force);
    void foxenEffects.syncUserFromRemote(accountId, username, force);
    void loadRealReviews(force);
    void loadUserLots(force);
  }

  // Load custom replies from local storage and fetch real profile data from FunPay
  onMount(() => {
    if (typeof window !== 'undefined' && window.localStorage) {
      try {
        const raw = localStorage.getItem('noctilun_review_replies');
        if (raw) {
          reviewRepliesOverrides = JSON.parse(raw);
        }
      } catch (_) {}
    }
    if (activeAccount?.id) {
      lastLoadedAccountId = activeAccount.id;
      loadProfileDataForAccount(activeAccount.id, activeAccount.username, false);
    }
  });

  onDestroy(() => {
    unsavedGuard.clear();
  });

  $effect(() => {
    const id = activeAccount?.id || '';
    if (id && id !== lastLoadedAccountId) {
      lastLoadedAccountId = id;
      discardProfileChanges();
      loadProfileDataForAccount(id, activeAccount?.username, false);
    }
  });

  async function loadRealReviews(force = false) {
    const accountId = activeAccount?.id;
    if (!accountId) return;
    const entry = getOrCreateProfileTabCache(accountId);
    if (!force && entry.lastReviewsTs > 0 && Date.now() - entry.lastReviewsTs < PROFILE_DATA_COOLDOWN_MS) {
      return;
    }

    isReviewsLoading = true;
    try {
      const res: any = await invoke('get_user_reviews', { userId: accountId });
      if (Array.isArray(res)) {
        const mapped: ReviewItem[] = res.map((r: any) => ({
          id: String(r.id || '').trim(),
          author: r.author || 'Покупатель',
          avatar_url: r.avatar_url || null,
          rating: r.rating || 5,
          text: r.text && r.text.trim().length > 0 ? r.text.trim() : 'Без текста',
          category: r.product_name || '',
          price_rub: 0,
          date_str: r.date_str || '',
          seller_reply: r.seller_reply || undefined,
        }));
        entry.reviews = mapped;
        entry.lastReviewsTs = Date.now();
        if (activeAccount?.id === accountId) {
          realReviewsFromApi = mapped;
        }
      }
    } catch (e) {
      console.warn('[Profile] loadRealReviews error:', e);
    } finally {
      isReviewsLoading = false;
    }
  }

  async function loadUserLots(force = false) {
    const accountId = activeAccount?.id;
    if (!accountId) return;
    const entry = getOrCreateProfileTabCache(accountId);
    if (!force && entry.lastLotsTs > 0 && Date.now() - entry.lastLotsTs < PROFILE_DATA_COOLDOWN_MS) {
      return;
    }

    isLotsLoading = true;
    try {
      const res: any = await invoke('get_user_lots', { userId: accountId });
      if (Array.isArray(res)) {
        entry.lots = res;
        entry.lastLotsTs = Date.now();
        if (activeAccount?.id === accountId) {
          lotsList = res;
        }
      }
    } catch (e) {
      console.warn('[Profile] loadUserLots error:', e);
    } finally {
      isLotsLoading = false;
    }
  }

  function openEditReply(rev: ReviewItem) {
    selectedReviewForReply = rev;
    replyDraftText = rev.seller_reply || '';
    editReplyModalOpen = true;
  }

  async function handleSaveReply() {
    if (!selectedReviewForReply) return;
    const orderId = selectedReviewForReply.id.replace(/^#/, '').trim();
    const textToSave = replyDraftText.trim();

    if (!orderId || orderId.startsWith('REV_')) {
      toastStore.error('Не удалось определить ID заказа FunPay для этого отзыва. Обновите отзывы.');
      return;
    }

    isSubmittingReply = true;
    try {
      await invoke('send_review_reply', {
        orderId,
        text: textToSave,
      });

      reviewRepliesOverrides = {
        ...reviewRepliesOverrides,
        [orderId]: textToSave,
      };
      if (typeof window !== 'undefined' && window.localStorage) {
        localStorage.setItem(
          'noctilun_review_replies',
          JSON.stringify(reviewRepliesOverrides)
        );
      }

      realReviewsFromApi = realReviewsFromApi.map((r) =>
        r.id === orderId ? { ...r, seller_reply: textToSave || undefined } : r
      );
      if (activeAccount?.id) {
        const entry = profileTabCache.get(activeAccount.id);
        if (entry) entry.reviews = realReviewsFromApi;
      }

      toastStore.success('Ответ на отзыв сохранен на FunPay!');
      editReplyModalOpen = false;
      selectedReviewForReply = null;
    } catch (err: any) {
      toastStore.error(`Не удалось сохранить ответ: ${err?.message || err}`);
    } finally {
      isSubmittingReply = false;
    }
  }

  function handleShareProfile() {
    if (activeAccount) {
      const url = `https://funpay.com/users/${activeAccount.id}/`;
      navigator.clipboard.writeText(url);
      toastStore.success('Ссылка на профиль FunPay скопирована в буфер обмена');
    }
  }

  async function syncReviews() {
    isRefreshingReviews = true;
    try {
      const accountId = activeAccount?.id;
      const username = activeAccount?.username;
      if (accountId) {
        getOrCreateProfileTabCache(accountId).lastAccountRefreshTs = Date.now();
      }
      await Promise.all([
        accountsStore.refreshActive(),
        statsStore.syncOrders(true),
        loadRealReviews(true),
        loadUserLots(true),
        accountId ? bannersService.syncUserBannerFromRemote(accountId, username, true) : Promise.resolve(null),
        accountId ? foxenEffects.syncUserFromRemote(accountId, username, true) : Promise.resolve(null),
      ]);
      toastStore.success('Профиль, отзывы и лоты обновлены с FunPay');
    } catch {
      toastStore.error('Не удалось синхронизировать профиль');
    } finally {
      isRefreshingReviews = false;
    }
  }

  let bannersLimit = $state(18);

  // All catalog banners (categories removed per design request)
  const filteredBanners = $derived(bannersService.banners);

  const visibleBanners = $derived(filteredBanners.slice(0, bannersLimit));

  function discardProfileChanges() {
    draftBannerUrl = undefined;
    draftBannerId = undefined;
    draftBannerTitle = null;
    draftEffect = undefined;
  }

  let isSavingProfile = $state(false);

  async function saveProfileChanges() {
    if (isSavingProfile) return;
    if (!activeAccount) {
      discardProfileChanges();
      unsavedGuard.clear();
      return;
    }

    if (hasEffectDraft && draftEffect !== 'none' && !isUserPremium) {
      premiumStubModalOpen = true;
      toastStore.warning(
        'Для сохранения кастомного ника в базу данных требуется подписка Foxen Premium.',
        'Foxen Premium'
      );
      return;
    }

    isSavingProfile = true;
    try {
      const nextBannerUrl = hasBannerDraft ? draftBannerUrl! : savedCustomBannerUrl;
      const matchedBanner = nextBannerUrl ? bannersService.findBannerByUrl(nextBannerUrl) : null;
      const nextBannerId = hasBannerDraft
        ? (draftBannerId ?? matchedBanner?.canonicalId ?? matchedBanner?.id ?? null)
        : (matchedBanner?.canonicalId ?? matchedBanner?.id ?? undefined);

      const nextEffectConfig = hasEffectDraft
        ? draftEffect === 'none'
          ? null
          : {
              id: draftEffect!.id,
              colors: {
                single: draftEffect!.color,
                gradient: activeUserRecord?.effect?.colors?.gradient || ['#f97316', '#cd8857', '#ffc9a2'],
              },
              updated_at: new Date().toISOString(),
            }
        : (activeUserRecord?.effect || null);

      if (hasBannerDraft) {
        const bannerSave = await bannersService.saveBannerToFoxen(nextBannerId);
        if (!bannerSave.ok) {
          toastStore.error(
            bannerSave.error || 'Не удалось сохранить баннер на сервер Foxen.',
            'Ошибка сохранения баннера'
          );
          return;
        }
        if (nextBannerUrl) {
          bannersService.setBannerForUser(activeAccount.id, nextBannerUrl, activeAccount.username);
        }
      }

      if (hasEffectDraft) {
        const res = await foxenEffects.saveNicknameEffect(
          activeAccount.id,
          activeAccount.username,
          nextEffectConfig
        );
        if (!res.ok) {
          toastStore.error(res.error || 'Не удалось сохранить эффект ника в Foxen.', 'Ошибка сохранения');
          return;
        }
        if (draftEffect === 'none') {
          foxenEffects.clearEffectForUser(activeAccount.id, activeAccount.username);
        } else if (draftEffect) {
          foxenEffects.setEffectForUser(
            activeAccount.id,
            draftEffect.id,
            draftEffect.color,
            undefined,
            activeAccount.username
          );
        }
      }

      discardProfileChanges();
      unsavedGuard.clear();
      toastStore.success('Изменения профиля сохранены в Foxen!', 'Сохранено');
    } finally {
      isSavingProfile = false;
    }
  }

  $effect(() => {
    if (!hasUnsavedProfileChanges || !activeAccount) {
      unsavedGuard.clear();
      return;
    }
    const parts: string[] = [];
    if (hasBannerDraft) {
      parts.push(draftBannerTitle ? `Баннер: ${draftBannerTitle}` : 'Баннер профиля');
    }
    if (hasEffectDraft) {
      parts.push(
        draftEffect === 'none'
          ? 'Ник: Без эффекта'
          : `Ник: ${draftEffect?.name || draftEffect?.id}`
      );
    }
    unsavedGuard.register({
      summary: parts.join(' • '),
      onSave: saveProfileChanges,
      onDiscard: discardProfileChanges,
    });
  });

  function handleSelectBanner(banner: FoxenBannerItem) {
    if (!activeAccount) return;
    const url = banner.url || banner.preview;
    if (savedCustomBannerUrl && bannersService.isSameBanner(savedCustomBannerUrl, url)) {
      draftBannerUrl = undefined;
      draftBannerId = undefined;
      draftBannerTitle = null;
      return;
    }
    draftBannerUrl = url;
    draftBannerId = banner.canonicalId || banner.id;
    draftBannerTitle = banner.title;
  }

  // List of all 17 Foxen Effects for preview and selection
  const ALL_FOXEN_EFFECTS = [
    { id: 'magneticSheen', name: 'Магнитный блик', color: '#ff0f15', desc: 'Двухтоновый глубокий неоновый сдвиг' },
    { id: 'auroraRibbon', name: 'Шёлковая лента', color: '#ffffff', desc: 'Волнообразные металлические ленты' },
    { id: 'liquidGold', name: 'Жидкое золото', color: '#ecd08a', desc: 'Мягкие золотые переливы и сияние' },
    { id: 'smokeVeil', name: 'Дымная вуаль', color: '#f0f0f8', desc: 'Таинственные клубящиеся дымные вихри' },
    { id: 'plasmaThreads', name: 'Плазменные нити', color: '#ffffff', desc: 'Быстрые дуговые разряды плазмы' },
    { id: 'auroraFlow', name: 'Северное сияние', color: '#3fb482', desc: 'Эфирные зеленые и лазурные волны' },
    { id: 'rippleReflection', name: 'Водная рябь', color: '#ecd08a', desc: 'Отражение на спокойной воде' },
    { id: 'fallingLeaves', name: 'Золотые листья', color: '#c9a24b', desc: 'Кружащиеся частицы золотой листвы' },
    { id: 'silverMercury', name: 'Ртутный металл', color: '#ffffff', desc: 'Жидкий хромовый металл' },
    { id: 'haloRing', name: 'Кольцо гало', color: '#ecd08a', desc: 'Светящееся орбитальное кольцо' },
    { id: 'mercuryChase', name: 'Ртутная капля', color: '#cbd5e1', desc: 'Плавный световой импульс' },
    { id: 'gravityWells', name: 'Гравитационные вихри', color: '#ecd08a', desc: 'Вращающиеся частицы в вихре' },
    { id: 'waveInterference', name: 'Интерференция волн', color: '#c9a24b', desc: 'Лазерные интерференционные полосы' },
    { id: 'chromeSweep', name: 'Хромовый блик', color: '#ffffff', desc: 'Зеркальный скользящий хромовый срез' },
    { id: 'typewriterCaret', name: 'Бегущая искра', color: '#ffffff', desc: 'Импульсная искра по контуру букв' },
    { id: 'orbitRings', name: 'Орбитальные кольца', color: '#ecd08a', desc: 'Трехмерные орбиты с яркими спутниками' },
    { id: 'oilSlick', name: 'Масляная плёнка', color: '#38bdf8', desc: 'Радужные переливы бензиновой пленки' },
  ];

  function handleSelectEffect(eff: typeof ALL_FOXEN_EFFECTS[0]) {
    if (!activeAccount) return;
    if (activeUserEffectId === eff.id) {
      draftEffect = undefined;
      return;
    }
    draftEffect = { id: eff.id, color: eff.color, name: eff.name };
  }

  function handleClearEffectDraft() {
    if (!activeAccount) return;
    if (!activeUserEffectId) {
      draftEffect = undefined;
      return;
    }
    draftEffect = 'none';
  }
</script>

<div class="profile-scroll">
  <div class="profile-container">
    {#if !activeAccount}
      <!-- Empty state: No accounts connected yet -->
      <div class="empty-state-card">
        <div class="empty-icon-box">
          <Lock size={32} />
        </div>
        <h2 class="empty-title">Подключите аккаунт FunPay</h2>
        <p class="empty-desc">
          Для доступа к профилю, отзывам и моментальной выдаче подключите сессию FunPay через защищенный ключ <code>golden_key</code>. Все учетные данные шифруются через аппаратный Windows DPAPI.
        </p>
        <div class="empty-actions">
          <PrimaryButton onclick={() => (loginModalOpen = true)}>
            <Plus size={15} />
            <span>Подключить FunPay</span>
          </PrimaryButton>
        </div>
      </div>
    {:else}
      <!-- 1. HERO BANNER: INCREASED SIZE, CLEAN AVATAR, NO CHECKMARK, NO EDIT BUTTON -->
      <div
        class="profile-hero-banner"
        class:has-custom-banner={Boolean(currentDisplayBannerUrl && heroBannerReady)}
        style:background-image={currentDisplayBannerUrl && heroBannerReady ? `url(${currentDisplayBannerUrl})` : undefined}
      >
        <!-- Banner Bottom Identity Bar -->
        <div class="banner-bottom-bar">
          <div class="banner-identity-left">
            <!-- Clean Round Avatar with Discord-style online indicator -->
            <div class="avatar-status-anchor">
              <div class="avatar-clean-wrapper">
                {#if activeAccount.avatar_url}
                  <img src={activeAccount.avatar_url} alt={activeAccount.username} class="avatar-clean-img" />
                {:else}
                  <Avatar name={activeAccount.username} size={76} />
                {/if}
              </div>
              <span class="avatar-status-dot" title="Онлайн" aria-label="Онлайн"></span>
            </div>

            <!-- User Text Metadata -->
            <div class="identity-info-col">
              <div class="nickname-verified-row">
                <h2 class="banner-username">
                  <FoxenNickname
                    name={activeAccount.username}
                    userId={activeAccount.id}
                    effectId={currentDisplayEffectId ?? 'none'}
                    effectColor={currentDisplayEffectColor}
                    effectGradient={currentDisplayEffectGradient}
                  />
                </h2>
              </div>

              <div class="banner-meta-row">
                <span class="profile-id-pill">ID #{activeAccount.id}</span>
              </div>
            </div>
          </div>

          <div class="banner-balance-card" title="Текущий баланс FunPay">
            <div class="balance-icon-wrap">
              <Wallet size={15} strokeWidth={1.9} />
            </div>
            <div class="balance-text-col">
              <span class="balance-caption">Кошелёк</span>
              <span class="balance-amount">
                {(activeAccount.balance_rub ?? 0).toLocaleString('ru-RU')} {activeAccount.currency || '₽'}
              </span>
            </div>
          </div>
        </div>
      </div>

      <!-- 2. SEGMENTED NAVIGATION TABS BAR (Favorites replaced with Settings) -->
      <div class="profile-nav-tabs-card">
        <button
          class="nav-tab-item"
          class:is-active={activeTab === 'reviews'}
          onclick={() => selectProfileTab('reviews')}
        >
          <MessageSquare size={15} />
          <span>Отзывы</span>
        </button>

        <button
          class="nav-tab-item"
          class:is-active={activeTab === 'lots'}
          onclick={() => selectProfileTab('lots')}
        >
          <Layers size={15} />
          <span>Лоты</span>
        </button>

        <button
          class="nav-tab-item"
          class:is-active={activeTab === 'about'}
          onclick={() => selectProfileTab('about')}
        >
          <User size={15} />
          <span>О профиле</span>
        </button>

        <button
          class="nav-tab-item"
          class:is-active={activeTab === 'settings'}
          onclick={() => selectProfileTab('settings')}
        >
          <Settings size={15} />
          <span>Настройки</span>
        </button>
      </div>

      <!-- 3. MAIN CONTENT: FULL-WIDTH LAYOUT (Left column removed per user request) -->
      <div class="profile-content-area">
          {#if activeTab === 'reviews'}
            <!-- ================= REVIEWS TAB (Strictly matching media_1795343577110_f68bd74b.png) ================= -->
            <div class="reviews-section-header">
              <h3 class="reviews-section-title">Отзывы</h3>

              <div class="reviews-controls-right">
                <div class="sort-dropdown-wrap">
                  <select
                    class="sort-dropdown-select"
                    bind:value={reviewSort}
                  >
                    <option value="newest">Сначала новые</option>
                    <option value="oldest">Сначала старые</option>
                  </select>
                </div>

                <button
                  class="refresh-reviews-btn"
                  class:spinning={isRefreshingReviews}
                  onclick={syncReviews}
                  title="Обновить отзывы с FunPay"
                >
                  <RefreshCw size={14} />
                </button>
              </div>
            </div>

            <div class="reviews-cards-list">
              {#if isReviewsLoading && reviewList.length === 0}
                <div class="empty-lots-container">
                  <h4 class="empty-lots-title">Загрузка отзывов...</h4>
                  <p class="empty-lots-desc">Получаем отзывы из профиля FunPay.</p>
                </div>
              {:else if reviewList.length === 0}
                <div class="empty-lots-container">
                  <h4 class="empty-lots-title">Отзывы не найдены</h4>
                  <p class="empty-lots-desc">На профиле FunPay пока нет отображаемых отзывов.</p>
                </div>
              {:else}
                {#each reviewList as rev, idx (rev.id ? `${rev.id}::${idx}` : idx)}
                  <div class="review-pixel-card">
                    <!-- Real Buyer Avatar on left -->
                    <div class="spartan-avatar-col">
                      <Avatar name={rev.author} src={rev.avatar_url || undefined} size={40} />
                    </div>

                    <!-- Review Details Body on right -->
                    <div class="review-details-col">
                      <!-- Top Line: Author, Order ID, Real Formatted Date, Gold Stars -->
                      <div class="review-top-meta-line">
                        <div class="meta-left-group">
                          <span class="rev-author-name">
                            <FoxenNickname name={rev.author} />
                          </span>
                          <span class="rev-order-id">Заказ #{rev.id}</span>
                          {#if rev.date_str}
                            <span class="rev-real-date">{rev.date_str}</span>
                          {/if}
                        </div>

                        <div class="rev-stars-group">
                          {#each Array(rev.rating) as _}
                            <Star size={14} class="star-gold" fill="currentColor" />
                          {/each}
                        </div>
                      </div>

                      <!-- Line 2: Review comment text -->
                      <div class="review-comment-line">
                        <p class="rev-comment-text">{rev.text}</p>
                      </div>

                      <!-- Seller Reply Section with Pencil Edit Button -->
                      <div class="review-seller-reply-block">
                        <div class="seller-reply-title-row">
                          <span class="seller-reply-heading">ОТВЕТ ПРОДАВЦА</span>
                          <button
                            type="button"
                            class="edit-reply-pencil-btn"
                            onclick={() => openEditReply(rev)}
                            title="Изменить ответ на этот отзыв"
                          >
                            <Pencil size={12} />
                          </button>
                        </div>

                        <p class="seller-reply-content">
                          {rev.seller_reply || 'Нажмите на карандаш, чтобы написать ответ на отзыв.'}
                        </p>
                      </div>
                    </div>
                  </div>
                {/each}
              {/if}
            </div>

          {:else if activeTab === 'lots'}
            <!-- ================= LOTS TAB: REAL LOTS FROM FUNPAY PROFILE ================= -->
            <div class="tab-panel-box">
              <div class="tab-panel-header">
                <div>
                  <h3 class="panel-title">Лоты и витрина ({lotsList.length})</h3>
                  <span class="panel-subtitle">Разделение по категориям FunPay, полный редактор и ИИ-генерация</span>
                </div>
                <div class="lots-header-actions">
                  <button
                    type="button"
                    class="lot-create-top-btn"
                    onclick={() => {
                      const activeCat = lotCategoriesSummary.find((c) => c.name === selectedLotCategory && c.nodeId);
                      if (activeCat?.nodeId) {
                        openCreateLotInCategory(activeCat.nodeId, activeCat.name);
                      } else {
                        showNewNodePrompt = !showNewNodePrompt;
                      }
                    }}
                  >
                    <Plus size={13} />
                    <span>Новый лот</span>
                  </button>
                  <button
                    type="button"
                    class="refresh-reviews-btn"
                    class:spinning={isLotsLoading}
                    onclick={() => loadUserLots()}
                    title="Обновить лоты с FunPay"
                  >
                    <RefreshCw size={14} />
                  </button>
                </div>
              </div>

              {#if showNewNodePrompt}
                <div class="new-node-prompt-bar">
                  <input
                    type="text"
                    class="lot-search-input"
                    bind:value={customNewNodeId}
                    placeholder="ID категории FunPay (например 99 из funpay.com/lots/99/)"
                  />
                  <button
                    type="button"
                    class="lot-create-top-btn"
                    disabled={!customNewNodeId.trim()}
                    onclick={() => {
                      const nid = customNewNodeId.trim();
                      if (!nid) return;
                      showNewNodePrompt = false;
                      openCreateLotInCategory(nid, `Категория #${nid}`);
                    }}
                  >
                    Открыть редактор
                  </button>
                </div>
              {/if}

              {#if lotsList.length > 0}
                <div class="lots-toolbar-controls">
                  <input
                    type="text"
                    class="lot-search-input"
                    bind:value={lotSearchQuery}
                    placeholder="Поиск по названию, категории или #ID лота..."
                  />
                  <div class="lot-cat-pills">
                    <button
                      type="button"
                      class="lot-cat-pill"
                      class:active={selectedLotCategory === '__all__'}
                      onclick={() => (selectedLotCategory = '__all__')}
                    >
                      Все категории ({lotsList.length})
                    </button>
                    {#each lotCategoriesSummary as cat (cat.name)}
                      <button
                        type="button"
                        class="lot-cat-pill"
                        class:active={selectedLotCategory === cat.name}
                        onclick={() => (selectedLotCategory = cat.name)}
                      >
                        {cat.name} ({cat.count})
                      </button>
                    {/each}
                  </div>
                </div>
              {/if}

              {#if isLotsLoading && lotsList.length === 0}
                <div class="empty-lots-container">
                  <div class="empty-lots-icon-box">
                    <Layers size={36} class="empty-lots-icon" />
                  </div>
                  <h4 class="empty-lots-title">Загрузка лотов...</h4>
                  <p class="empty-lots-desc">Получаем список активных предложений с FunPay.</p>
                </div>
              {:else if lotsList.length === 0}
                <div class="empty-lots-container">
                  <div class="empty-lots-icon-box">
                    <Layers size={36} class="empty-lots-icon" />
                  </div>
                  <h4 class="empty-lots-title">Лоты не найдены</h4>
                  <p class="empty-lots-desc">Нажмите «Новый лот» выше и укажите ID категории FunPay, чтобы создать предложение прямо отсюда.</p>
                </div>
              {:else if groupedFilteredLots.length === 0}
                <div class="empty-lots-container">
                  <h4 class="empty-lots-title">По фильтру ничего не найдено</h4>
                  <p class="empty-lots-desc">Попробуйте сбросить поиск или выбрать другую категорию.</p>
                </div>
              {:else}
                <div class="lot-categories-stack">
                  {#each groupedFilteredLots as group (group.name)}
                    {@const isCollapsed = Boolean(collapsedLotCategories[group.name])}
                    <div class="lot-category-group">
                      <div class="lot-category-header">
                        <button
                          type="button"
                          class="lot-cat-collapse-btn"
                          onclick={() => toggleCategoryCollapse(group.name)}
                        >
                          <span class="cat-chevron" class:collapsed={isCollapsed}>
                            <ChevronDown size={15} />
                          </span>
                          <span class="cat-group-title">{group.name}</span>
                          <span class="cat-count-chip">{group.items.length}</span>
                        </button>

                        <div class="cat-header-actions">
                          {#if group.nodeId}
                            <button
                              type="button"
                              class="lot-cat-add-btn"
                              onclick={() => openCreateLotInCategory(group.nodeId!, group.name)}
                              title="Создать новый лот в этой категории"
                            >
                              <Plus size={12} />
                              <span>Создать лот</span>
                            </button>
                            <button
                              type="button"
                              class="lot-action-icon-btn"
                              onclick={() => invoke('open_external_url', { url: `https://funpay.com/lots/${group.nodeId}/trade` })}
                              title="Управление разделом на FunPay"
                            >
                              <ExternalLink size={12} />
                            </button>
                          {/if}
                        </div>
                      </div>

                      {#if !isCollapsed}
                        <div class="profile-lots-list">
                          {#each group.items as lot, idx (lot.id ? `${lot.id}::${idx}` : idx)}
                            <div class="profile-lot-row">
                              <button
                                type="button"
                                class="lot-row-click-area"
                                onclick={() => openEditLotModal(lot)}
                              >
                                <div class="lot-row-main">
                                  <span class="lot-title-text">{lot.title}</span>
                                  <span class="lot-id-sub">ID #{lot.id}</span>
                                </div>
                                <div class="lot-row-meta">
                                  {#if lot.amount_text}
                                    <span class="lot-amount-pill">{lot.amount_text}</span>
                                  {/if}
                                  {#if lot.price_text}
                                    <span class="lot-price-pill">{lot.price_text}</span>
                                  {/if}
                                </div>
                              </button>

                              <div class="lot-row-actions">
                                <button
                                  type="button"
                                  class="lot-edit-pill-btn"
                                  onclick={() => openEditLotModal(lot)}
                                  title="Открыть редактор FunPay + ИИ"
                                >
                                  <Pencil size={12} />
                                  <span>Редактор</span>
                                </button>
                                {#if lot.url}
                                  <button
                                    type="button"
                                    class="lot-action-icon-btn"
                                    onclick={() => invoke('open_external_url', { url: lot.url })}
                                    title="Открыть на сайте FunPay"
                                  >
                                    <ExternalLink size={12} />
                                  </button>
                                {/if}
                              </div>
                            </div>
                          {/each}
                        </div>
                      {/if}
                    </div>
                  {/each}
                </div>
              {/if}
            </div>

          {:else if activeTab === 'about'}
            <!-- ================= ABOUT TAB ================= -->
            <div class="tab-panel-box">
              <div class="tab-panel-header">
                <div>
                  <h3 class="panel-title">Информация о профиле</h3>
                  <span class="panel-subtitle">Параметры безопасности и статус аккаунта</span>
                </div>
              </div>

              <div class="about-metrics-grid">
                <div class="metric-box">
                  <Wallet size={16} class="metric-ico accent" />
                  <div class="metric-info">
                    <span class="metric-val">{(activeAccount.balance_rub ?? 0).toLocaleString('ru-RU')} {activeAccount.currency || '₽'}</span>
                    <span class="metric-name">Текущий баланс</span>
                  </div>
                </div>

                <div class="metric-box">
                  <ShoppingBag size={16} class="metric-ico blue" />
                  <div class="metric-info">
                    <span class="metric-val">{totalReviewsCount}</span>
                    <span class="metric-name">Успешных сделок</span>
                  </div>
                </div>

                <div class="metric-box">
                  <Star size={16} class="metric-ico gold" />
                  <div class="metric-info">
                    <span class="metric-val">5.0 / 5.0</span>
                    <span class="metric-name">Рейтинг продавца</span>
                  </div>
                </div>

                <div class="metric-box">
                  <Crown size={16} class="metric-ico purple" />
                  <div class="metric-info">
                    <span class="metric-val">{isUserPremium ? 'Активен' : 'Стандартный'}</span>
                    <span class="metric-name">Тариф Foxen</span>
                  </div>
                </div>
              </div>
            </div>

          {:else if activeTab === 'settings'}
            <!-- ================= SETTINGS TAB: COLLAPSIBLE ACCORDIONS (ACCOUNTS, BANNERS, NICKNAMES) ================= -->
            <div class="settings-subviews-container">
              <!-- SECTION 1: Account Management (Collapsible) -->
              <div class="profile-collapsible-block" class:is-expanded={isAccountsOpen}>
                <div
                  class="collapsible-trigger-bar"
                  onclick={() => (isAccountsOpen = !isAccountsOpen)}
                  role="button"
                  tabindex="0"
                  onkeydown={(e) => {
                    if (e.key === 'Enter' || e.key === ' ') isAccountsOpen = !isAccountsOpen;
                  }}
                >
                  <div class="trigger-left">
                    <div class="trigger-icon-wrap account-ico">
                      <Users size={18} />
                    </div>
                    <div class="trigger-text-wrap">
                      <div class="trigger-title-row">
                        <h3 class="trigger-title">Управление аккаунтами</h3>
                        <span class="trigger-badge">
                          {accountsStore.accounts.length} {accountsStore.accounts.length === 1 ? 'аккаунт' : (accountsStore.accounts.length >= 2 && accountsStore.accounts.length <= 4 ? 'аккаунта' : 'аккаунтов')}
                        </span>
                      </div>
                      <span class="trigger-subtitle">
                        {#if activeAccount}
                          Активный: <strong>{activeAccount.username}</strong> (#{activeAccount.id}) • Баланс: {(activeAccount.balance_rub ?? 0).toLocaleString('ru-RU')} {activeAccount.currency || '₽'}
                        {:else}
                          Нет активного аккаунта FunPay
                        {/if}
                      </span>
                    </div>
                  </div>

                  <div class="trigger-right">
                    <button
                      type="button"
                      class="quick-action-pill-btn"
                      onclick={(e) => {
                        e.stopPropagation();
                        if (unsavedGuard.blockIfDirty('Сначала сохраните или отмените примерку.')) return;
                        loginModalOpen = true;
                      }}
                      title="Добавить новый аккаунт FunPay"
                    >
                      <Plus size={13} />
                      <span>Добавить</span>
                    </button>

                    <div class="trigger-expand-btn">
                      <span>{isAccountsOpen ? 'Свернуть' : 'Настроить'}</span>
                      <span class="chevron-rotator" class:rotated={isAccountsOpen}>
                        <ChevronDown size={15} />
                      </span>
                    </div>
                  </div>
                </div>

                {#if isAccountsOpen}
                  <div class="collapsible-content-body" transition:fly={{ y: -8, duration: 200 }}>
                    <div class="accounts-manager-wrap">
                      <div class="accounts-cards-grid">
                        {#each accountsStore.accounts as acc (acc.id)}
                          {@const isActive = acc.id === accountsStore.activeAccountId}
                          <div class="account-item-card" class:is-active-acc={isActive}>
                            <div class="acc-card-left">
                              <Avatar
                                src={acc.avatar_url || undefined}
                                name={acc.username}
                                size={36}
                              />
                              <div class="acc-meta-info">
                                <div class="acc-name-row">
                                  <span class="acc-username-text">{acc.username}</span>
                                  <span class="acc-id-tag">#{acc.id}</span>
                                  {#if isActive}
                                    <span class="acc-active-pill">
                                      <Check size={11} strokeWidth={3} />
                                      <span>Текущий</span>
                                    </span>
                                  {/if}
                                </div>
                                <div class="acc-stats-row">
                                  <span class="acc-balance-badge">{acc.balance_rub.toLocaleString('ru-RU')} ₽</span>
                                  <span class="acc-orders-tag">Заказов: {acc.active_orders_count}</span>
                                  <span class="acc-chats-tag">Чатов: {acc.unread_chats_count}</span>
                                </div>
                              </div>
                            </div>

                            <div class="acc-card-actions">
                              {#if !isActive}
                                <button
                                  type="button"
                                  class="acc-switch-btn"
                                  onclick={() => handleSetActiveAccount(acc.id)}
                                >
                                  Выбрать
                                </button>
                              {/if}

                              <button
                                type="button"
                                class="acc-logout-btn"
                                onclick={() => promptAccountDelete(acc)}
                                title={isActive ? "Выйти из активного аккаунта" : "Удалить аккаунт"}
                              >
                                <LogOut size={13} />
                                <span>{isActive ? 'Выйти' : 'Удалить'}</span>
                              </button>
                            </div>
                          </div>
                        {/each}
                      </div>

                      <div class="accounts-global-actions">
                        <PrimaryButton
                          onclick={() => {
                            if (unsavedGuard.blockIfDirty('Сначала сохраните или отмените примерку.')) return;
                            loginModalOpen = true;
                          }}
                        >
                          <Plus size={15} />
                          <span>Добавить аккаунт</span>
                        </PrimaryButton>

                        <SecondaryButton onclick={() => accountsStore.refresh()}>
                          <RefreshCw size={14} />
                          <span>Синхронизировать</span>
                        </SecondaryButton>
                      </div>
                    </div>
                  </div>
                {/if}
              </div>

              <!-- SECTION 2: Foxen Banner Catalog (Collapsible) -->
              <div class="profile-collapsible-block" class:is-expanded={isBannersOpen}>
                <div
                  class="collapsible-trigger-bar"
                  onclick={() => (isBannersOpen = !isBannersOpen)}
                  role="button"
                  tabindex="0"
                  onkeydown={(e) => {
                    if (e.key === 'Enter' || e.key === ' ') isBannersOpen = !isBannersOpen;
                  }}
                >
                  <div class="trigger-left">
                    <div class="trigger-icon-wrap banners-ico">
                      <Image size={18} />
                    </div>
                    <div class="trigger-text-wrap">
                      <div class="trigger-title-row">
                        <h3 class="trigger-title">Каталог баннеров Foxen</h3>
                        <span class="trigger-badge">{bannersService.banners.length || '570+'} баннеров</span>
                      </div>
                      <span class="trigger-subtitle">
                        Выберите стильный фон профиля из официальной галереи
                      </span>
                    </div>
                  </div>

                  <div class="trigger-right">
                    <div class="trigger-expand-btn">
                      <span>{isBannersOpen ? 'Свернуть' : 'Открыть список'}</span>
                      <span class="chevron-rotator" class:rotated={isBannersOpen}>
                        <ChevronDown size={15} />
                      </span>
                    </div>
                  </div>
                </div>

                {#if isBannersOpen}
                  <div class="collapsible-content-body" transition:fly={{ y: -8, duration: 200 }}>
                    <!-- Banners Grid (3 per row, enlarged cards) -->
                    <div class="banners-catalog-grid">
                      {#each visibleBanners as banner, idx (banner.id ? `${banner.id}::${idx}` : idx)}
                        {@const bannerUrl = banner.url || banner.preview}
                        {@const isSavedBanner = !!savedCustomBannerUrl && bannersService.isSameBanner(savedCustomBannerUrl, bannerUrl)}
                        {@const isCurrent = bannersService.isSameBanner(currentDisplayBannerUrl, bannerUrl)}
                        {@const isDraftPreview = isCurrent && !isSavedBanner && hasBannerDraft}
                        <div
                          class="banner-card-item"
                          class:is-selected={isCurrent}
                          onclick={() => handleSelectBanner(banner)}
                        >
                          <div class="banner-preview-viewport">
                            <img src={banner.preview || banner.url} alt={banner.title} class="banner-preview-img" loading="lazy" />
                            {#if isCurrent}
                              <div class="banner-active-badge" class:is-preview={isDraftPreview}>
                                <Check size={12} strokeWidth={3} />
                                <span>{isDraftPreview ? 'Примерка' : 'Активен'}</span>
                              </div>
                            {/if}
                          </div>

                          <div class="banner-card-meta">
                            <span class="banner-card-title">{banner.title}</span>
                            <span class="banner-card-cat">{banner.category}</span>
                          </div>
                        </div>
                      {/each}
                    </div>

                    {#if filteredBanners.length > bannersLimit}
                      <div class="banners-load-more-row">
                        <button class="load-more-btn" onclick={() => (bannersLimit += 18)}>
                          Показать ещё (+18 из {filteredBanners.length - bannersLimit})
                        </button>
                      </div>
                    {/if}
                  </div>
                {/if}
              </div>

              <!-- SECTION 3: Custom Nickname Effects Selector (Collapsible) -->
              <div class="profile-collapsible-block" class:is-expanded={isNicknamesOpen}>
                <div
                  class="collapsible-trigger-bar"
                  onclick={() => (isNicknamesOpen = !isNicknamesOpen)}
                  role="button"
                  tabindex="0"
                  onkeydown={(e) => {
                    if (e.key === 'Enter' || e.key === ' ') isNicknamesOpen = !isNicknamesOpen;
                  }}
                >
                  <div class="trigger-left">
                    <div class="trigger-icon-wrap effects-ico">
                      <Sparkles size={18} />
                    </div>
                    <div class="trigger-text-wrap">
                      <div class="trigger-title-row">
                        <h3 class="trigger-title">Кастомные эффекты ника Foxen</h3>
                        <span class="trigger-badge">17 шейдеров Canvas 2D</span>
                      </div>
                      <span class="trigger-subtitle">
                        {#if currentDisplayEffectId}
                          Активен эффект: <strong>{ALL_FOXEN_EFFECTS.find(e => e.id === currentDisplayEffectId)?.name || currentDisplayEffectId}</strong>
                        {:else}
                          Математические шейдеры Canvas 2D для отображения в Noctilun и FunPay
                        {/if}
                      </span>
                    </div>
                  </div>

                  <div class="trigger-right">
                    {#if !isUserPremium}
                      <Badge variant="warning">Требуется Premium</Badge>
                    {:else}
                      <Badge variant="success">Доступно</Badge>
                    {/if}

                    <div class="trigger-expand-btn">
                      <span>{isNicknamesOpen ? 'Свернуть' : 'Открыть список'}</span>
                      <span class="chevron-rotator" class:rotated={isNicknamesOpen}>
                        <ChevronDown size={15} />
                      </span>
                    </div>
                  </div>
                </div>

                {#if isNicknamesOpen}
                  <div class="collapsible-content-body" transition:fly={{ y: -8, duration: 200 }}>
                    {#if !isUserPremium}
                      <!-- Premium Lock Notice -->
                      <div class="premium-lock-banner">
                        <ShieldAlert size={20} class="lock-banner-ico" />
                        <div class="lock-banner-text">
                          <strong>Эффекты ника доступны только с подпиской Foxen Premium</strong>
                          <p>Вы можете примерить любой эффект на своём профиле прямо сейчас. Для сохранения в БД необходима активная подписка.</p>
                        </div>
                      </div>
                    {/if}

                    {#if currentDisplayEffectId}
                      <div class="effects-reset-row">
                        <button
                          type="button"
                          class="effects-reset-btn"
                          onclick={handleClearEffectDraft}
                        >
                          Убрать эффект с ника
                        </button>
                      </div>
                    {/if}

                    <!-- Effects Cards Grid with Live Canvas Previews -->
                    <div class="effects-selection-grid">
                      {#each ALL_FOXEN_EFFECTS as eff}
                        {@const isCurrentEff = currentDisplayEffectId === eff.id}
                        {@const isDraftEff = isCurrentEff && hasEffectDraft && draftEffect !== 'none'}
                        <div
                          class="effect-card-box"
                          class:is-active-eff={isCurrentEff}
                          onclick={() => handleSelectEffect(eff)}
                        >
                          <div class="effect-card-top">
                            <div class="effect-live-preview">
                              <FoxenNickname
                                name={activeAccount?.username || 'SanoSenpai'}
                                effectId={eff.id}
                                effectColor={eff.color}
                                showBadge={true}
                              />
                            </div>
                            {#if isCurrentEff}
                              <span class="effect-active-tag" class:is-preview={isDraftEff}>
                                <Check size={11} strokeWidth={3} />
                                <span>{isDraftEff ? 'Примерка' : 'Выбран'}</span>
                              </span>
                            {/if}
                          </div>

                          <div class="effect-card-info">
                            <span class="effect-name-label">{eff.name}</span>
                            <span class="effect-desc-label">{eff.desc}</span>
                          </div>
                        </div>
                      {/each}
                    </div>
                  </div>
                {/if}
              </div>
            </div>
          {/if}
        </div>
      {/if}
    </div>
  </div>

<!-- ================= EDIT SELLER REPLY MODAL ================= -->
<Dialog
  bind:open={editReplyModalOpen}
  title="Изменение ответа на отзыв"
>
  <div class="edit-reply-modal-body">
    <div class="modal-review-summary">
      <span class="modal-author-tag">Отзыв от <strong>{selectedReviewForReply?.author}</strong></span>
      <span class="modal-order-tag">Заказ #{selectedReviewForReply?.id}</span>
      <p class="modal-rev-text">«{selectedReviewForReply?.text}»</p>
    </div>

    <div class="form-field-group">
      <label for="seller-reply-input" class="form-label">Ваш ответ покупателю:</label>
      <textarea
        id="seller-reply-input"
        class="form-textarea"
        rows="4"
        bind:value={replyDraftText}
        placeholder="Напишите вежливый и искренний ответ на отзыв покупателя..."
      ></textarea>
    </div>
  </div>

  {#snippet footer()}
    <SecondaryButton onclick={() => (editReplyModalOpen = false)}>
      Отмена
    </SecondaryButton>
    <PrimaryButton onclick={handleSaveReply} disabled={isSubmittingReply}>
      {#if isSubmittingReply}
        <span>Сохранение…</span>
      {:else}
        <span>Сохранить ответ</span>
      {/if}
    </PrimaryButton>
  {/snippet}
</Dialog>

<!-- ================= PREMIUM SUBSCRIPTION STUB MODAL (Strictly for non-premium) ================= -->
<Dialog
  bind:open={premiumStubModalOpen}
  title="Подписка Foxen Premium"
>
  <div class="premium-stub-content">
    <div class="premium-stub-icon-box">
      <Crown size={38} class="crown-ico" />
    </div>
    <h3 class="premium-stub-title">Кастомные эффекты ника заблокированы</h3>
    <p class="premium-stub-desc">
      Для установки кастомного анимационного ника требуется активная подписка <strong>Foxen Premium</strong>.
    </p>
    <ul class="premium-stub-perks">
      <li>✓ Доступ ко всем 17 математическим эффектам Canvas 2D</li>
      <li>✓ Официальный значок Foxen рядом с ником</li>
      <li>✓ Персонализация профиля и неограниченная смена тем</li>
      <li>✓ Синхронизация между расширением для браузера и десктопным клиентом Noctilun</li>
    </ul>
  </div>

  {#snippet footer()}
    <SecondaryButton onclick={() => (premiumStubModalOpen = false)}>
      Понятно
    </SecondaryButton>
    <PrimaryButton
      onclick={() => {
        premiumStubModalOpen = false;
        invoke('open_external_url', { url: 'https://foxen.site/premium' });
      }}
    >
      <ExternalLink size={14} />
      <span>Оформить подписку</span>
    </PrimaryButton>
  {/snippet}
</Dialog>

<!-- Login Modal -->
<LoginModal bind:open={loginModalOpen} />

<!-- FunPay Lot Editor & AI Generator Modal -->
<LotEditorModal
  bind:open={lotEditorOpen}
  offerId={editingOfferId}
  nodeId={editingNodeId}
  categoryHint={editingCategoryHint}
  onSaved={() => loadUserLots(true)}
/>

<!-- Delete/Logout Account Confirmation Dialog -->
<Dialog
  bind:open={deleteConfirmOpen}
  title="Выход из аккаунта"
>
  <div class="delete-account-dialog-body">
    <p class="dialog-prompt-text">
      Вы действительно хотите выйти из аккаунта <strong>{accountToDelete?.username}</strong> (#{accountToDelete?.id})?
    </p>
    <p class="dialog-hint-text">
      Ключ сессии будет удален из защищённого локального хранилища. Чтобы подключить аккаунт снова, потребуется повторный вход.
    </p>
  </div>

  {#snippet footer()}
    <SecondaryButton onclick={() => (deleteConfirmOpen = false)}>
      Отмена
    </SecondaryButton>
    <PrimaryButton onclick={handleConfirmAccountDelete}>
      <LogOut size={14} />
      <span>Выйти</span>
    </PrimaryButton>
  {/snippet}
</Dialog>

<style>
  .profile-scroll {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
    padding: 20px 24px 40px;
  }

  .profile-container {
    max-width: 1060px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  /* Empty State */
  .empty-state-card {
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 16px;
    padding: 60px 24px;
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    box-shadow: var(--shadow-card);
  }

  .empty-icon-box {
    width: 60px;
    height: 60px;
    border-radius: 50%;
    background: var(--bg-surface);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
    margin-bottom: 8px;
  }

  .empty-title {
    font-size: 19px;
    font-weight: 700;
    color: var(--text-primary);
    margin: 0;
  }

  .empty-desc {
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-secondary);
    max-width: 480px;
    margin: 0 0 12px 0;
  }

  /* 1. HERO BANNER: INCREASED SIZE, CLEAN ROUND AVATAR */
  .profile-hero-banner {
    position: relative;
    height: 310px;
    min-height: 310px;
    border-radius: 18px;
    background-color: var(--bg-card);
    background-size: cover;
    background-position: center;
    background-repeat: no-repeat;
    overflow: hidden;
    box-shadow: var(--shadow-card);
    border: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
  }

  .profile-hero-banner.has-custom-banner {
    border: none;
    box-shadow: 0 12px 36px rgba(0, 0, 0, 0.55);
  }

  .profile-hero-banner:not(.has-custom-banner) .banner-bottom-bar {
    background: transparent;
  }

  .profile-hero-banner:not(.has-custom-banner) .banner-username {
    color: var(--text-primary);
    text-shadow: none;
  }

  .profile-hero-banner:not(.has-custom-banner) .profile-id-pill {
    color: var(--text-secondary);
    text-shadow: none;
  }

  .profile-hero-banner:not(.has-custom-banner) .banner-balance-card {
    background: var(--bg-surface);
    border-color: var(--border-divider);
  }

  .profile-hero-banner:not(.has-custom-banner) .balance-caption {
    color: var(--text-muted);
  }

  .profile-hero-banner:not(.has-custom-banner) .balance-amount {
    color: var(--text-primary);
  }

  :global(:root[data-theme="glass"]) .profile-hero-banner:not(.has-custom-banner),
  :global(:root[data-glass="true"]) .profile-hero-banner:not(.has-custom-banner) {
    background-color: var(--bg-glass-card);
    backdrop-filter: blur(22px) saturate(145%);
    -webkit-backdrop-filter: blur(22px) saturate(145%);
  }

  :global(:root[data-theme="light"]) .profile-hero-banner {
    box-shadow: 0 4px 20px rgba(0, 0, 0, 0.12);
  }

  .banner-bottom-bar {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 16px;
    padding: 64px 28px 26px;
    margin: 0 0 -1px 0;
    width: 100%;
    box-sizing: border-box;
    background: linear-gradient(
      to top,
      rgba(0, 0, 0, 0.98) 0%,
      rgba(0, 0, 0, 0.90) 35%,
      rgba(0, 0, 0, 0.60) 65%,
      rgba(0, 0, 0, 0.20) 85%,
      transparent 100%
    );
  }

  .banner-identity-left {
    display: flex;
    align-items: center;
    gap: 18px;
  }

  /* Avatar wrapper with Discord-style status indicator at bottom-right */
  .avatar-status-anchor {
    position: relative;
    width: 76px;
    height: 76px;
    flex-shrink: 0;
  }

  .avatar-clean-wrapper {
    width: 100%;
    height: 100%;
    border-radius: 50%;
    overflow: hidden;
    border: 2.5px solid rgba(255, 255, 255, 0.22);
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.5);
    background: #181922;
    display: flex;
    align-items: center;
    justify-content: center;
    box-sizing: border-box;
  }

  .avatar-status-dot {
    position: absolute;
    right: -1px;
    bottom: -1px;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: #23a55a;
    border: 3.5px solid #090a0e;
    box-sizing: border-box;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.45);
    pointer-events: none;
  }

  .avatar-clean-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .identity-info-col {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .nickname-verified-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .banner-username {
    font-size: 22px;
    font-weight: 700;
    color: #fff;
    margin: 0;
    line-height: 1.2;
    text-shadow: 0 2px 10px rgba(0, 0, 0, 0.95), 0 0 24px rgba(0, 0, 0, 0.85);
  }

  .banner-meta-row {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    color: rgba(255, 255, 255, 0.78);
    text-shadow: 0 1px 8px rgba(0, 0, 0, 0.9);
  }

  .profile-id-pill {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.68);
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    letter-spacing: 0.02em;
  }

  .banner-balance-card {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    padding: 8px 14px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.075);
    border: 1px solid rgba(255, 255, 255, 0.14);
    backdrop-filter: blur(14px) saturate(140%);
    -webkit-backdrop-filter: blur(14px) saturate(140%);
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.28), inset 0 1px 0 rgba(255, 255, 255, 0.08);
  }

  .balance-icon-wrap {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid rgba(255, 255, 255, 0.10);
    color: rgba(255, 255, 255, 0.84);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .balance-text-col {
    display: flex;
    flex-direction: column;
    gap: 1px;
    line-height: 1.15;
  }

  .balance-caption {
    font-size: 10.5px;
    font-weight: 500;
    color: rgba(255, 255, 255, 0.56);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .balance-amount {
    font-size: 15px;
    font-weight: 700;
    color: #fff;
    font-variant-numeric: tabular-nums;
  }

  .lots-header-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .lot-create-top-btn {
    height: 30px;
    padding: 0 12px;
    border-radius: 8px;
    border: none;
    background: var(--color-accent);
    color: #fff;
    font-size: 12px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    cursor: pointer;
  }

  .lot-create-top-btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .new-node-prompt-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 10px;
  }

  .lots-toolbar-controls {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-top: 12px;
  }

  .lot-search-input {
    width: 100%;
    padding: 8px 12px;
    border-radius: 9px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-primary);
    font-size: 13px;
    box-sizing: border-box;
  }

  .lot-cat-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .lot-cat-pill {
    padding: 4px 10px;
    border-radius: 999px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.04);
    color: var(--text-secondary);
    font-size: 11.5px;
    cursor: pointer;
    transition: all 0.16s ease;
  }

  .lot-cat-pill.active {
    background: var(--color-accent-subtle);
    border-color: var(--color-accent-border);
    color: var(--text-primary);
    font-weight: 600;
  }

  .lot-categories-stack {
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin-top: 14px;
  }

  .lot-category-group {
    border-radius: 13px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.03);
    padding: 10px 12px;
  }

  .lot-category-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .lot-cat-collapse-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    background: transparent;
    border: none;
    padding: 2px 0;
    color: var(--text-primary);
    cursor: pointer;
    text-align: left;
  }

  .cat-chevron {
    display: inline-flex;
    color: var(--text-muted);
    transition: transform 0.16s ease;
  }

  .cat-chevron.collapsed {
    transform: rotate(-90deg);
  }

  .cat-group-title {
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .cat-count-chip {
    font-size: 11px;
    padding: 1px 7px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.08);
    color: var(--text-secondary);
  }

  .cat-header-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .lot-cat-add-btn {
    height: 26px;
    padding: 0 9px;
    border-radius: 7px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-primary);
    font-size: 11.5px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
  }

  .lot-cat-add-btn:hover {
    border-color: var(--color-accent-border);
    background: var(--color-accent-subtle);
  }

  .profile-lots-list {
    display: flex;
    flex-direction: column;
    gap: 7px;
    margin-top: 10px;
  }

  .profile-lot-row {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 11px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    color: var(--text-primary);
    transition: border-color 0.16s ease, background-color 0.16s ease;
  }

  .profile-lot-row:hover {
    border-color: var(--color-accent-border);
    background: var(--bg-hover);
  }

  .lot-row-click-area {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    background: transparent;
    border: none;
    padding: 0;
    text-align: left;
    color: inherit;
    cursor: pointer;
  }

  .lot-row-main {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
    flex: 1;
  }

  .lot-id-sub {
    font-size: 11px;
    font-family: var(--font-mono);
    color: var(--text-muted);
  }

  .lot-row-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .lot-edit-pill-btn {
    height: 27px;
    padding: 0 10px;
    border-radius: 7px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.06);
    color: var(--text-primary);
    font-size: 11.5px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    cursor: pointer;
  }

  .lot-edit-pill-btn:hover {
    border-color: var(--color-accent-border);
    background: var(--color-accent-subtle);
  }

  .lot-action-icon-btn {
    width: 27px;
    height: 27px;
    border-radius: 7px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.04);
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .lot-action-icon-btn:hover {
    color: var(--text-primary);
    background: rgba(255, 255, 255, 0.1);
  }

  .lot-title-text {
    font-size: 13.5px;
    font-weight: 500;
    color: var(--text-primary);
    line-height: 1.35;
    word-break: break-word;
  }

  .lot-row-meta {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .lot-amount-pill {
    font-size: 11.5px;
    padding: 3px 8px;
    border-radius: 999px;
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
  }

  .lot-price-pill {
    font-size: 13px;
    font-weight: 700;
    padding: 4px 10px;
    border-radius: 999px;
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
    font-variant-numeric: tabular-nums;
  }

  :global(.lot-ext-ico) {
    color: var(--text-muted);
  }

  /* 2. SEGMENTED NAVIGATION TABS BAR */
  .profile-nav-tabs-card {
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 14px;
    padding: 6px;
    display: flex;
    align-items: center;
    gap: 6px;
    box-shadow: var(--shadow-card);
  }

  :global(:root[data-theme="light"]) .profile-nav-tabs-card {
    background: var(--bg-surface);
  }

  .nav-tab-item {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 10px 14px;
    border-radius: 10px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-secondary);
    background: transparent;
    border: 1px solid transparent;
    cursor: pointer;
    transition: all 0.18s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .nav-tab-item:hover {
    color: var(--text-primary);
    background: var(--bg-surface);
  }

  .nav-tab-item.is-active {
    color: var(--text-primary);
    background: var(--bg-card);
    border-color: var(--border-subtle);
    box-shadow: var(--shadow-sm);
  }

  :global(:root[data-theme="glass"]) .nav-tab-item.is-active {
    background: rgba(255, 255, 255, 0.14);
    border-color: rgba(255, 255, 255, 0.18);
  }

  /* 3. MAIN FULL-WIDTH CONTENT AREA */
  .profile-content-area {
    display: flex;
    flex-direction: column;
    gap: 14px;
    width: 100%;
    min-width: 0;
  }

  /* ================= REVIEWS SECTION ================= */
  .reviews-section-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 4px;
  }

  .reviews-section-title {
    font-size: 17px;
    font-weight: 700;
    color: var(--text-primary);
    margin: 0;
  }

  .reviews-controls-right {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .sort-dropdown-wrap {
    position: relative;
  }

  .sort-dropdown-select {
    background: var(--bg-card);
    color: var(--text-primary);
    border: 1px solid var(--border-divider);
    border-radius: 10px;
    padding: 6px 12px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    outline: none;
    box-shadow: var(--shadow-xs);
  }

  .refresh-reviews-btn {
    width: 32px;
    height: 32px;
    border-radius: 9px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    color: var(--text-secondary);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: all 0.2s;
    box-shadow: var(--shadow-xs);
  }

  .refresh-reviews-btn:hover {
    color: var(--text-primary);
    background: var(--bg-elevated);
    border-color: var(--border-hover);
  }

  .refresh-reviews-btn.spinning {
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }

  .reviews-cards-list {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  /* Review card matching screenshot */
  .review-pixel-card {
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 14px;
    padding: 18px 20px;
    display: flex;
    gap: 16px;
    transition: border-color 0.2s, box-shadow 0.2s;
    box-shadow: var(--shadow-card);
  }

  .review-pixel-card:hover {
    border-color: var(--border-hover);
    box-shadow: var(--shadow-card-hover);
  }

  /* Avatar Column */
  .spartan-avatar-col {
    flex-shrink: 0;
  }

  .review-details-col {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .review-top-meta-line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .meta-left-group {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .rev-author-name {
    font-size: 15px;
    font-weight: 700;
    color: var(--text-primary);
  }

  .rev-order-id {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  }

  .rev-real-date {
    font-size: 13px;
    color: var(--text-secondary);
    font-weight: 400;
  }

  .rev-stars-group {
    display: flex;
    align-items: center;
    gap: 3px;
    flex-shrink: 0;
  }

  .star-gold {
    color: #eab308;
  }

  .review-product-line {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .product-title-text {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-secondary);
  }

  .review-comment-line {
    margin-top: 2px;
  }

  .rev-comment-text {
    font-size: 14px;
    color: var(--text-primary);
    line-height: 1.5;
    margin: 0;
  }

  /* Seller Reply Section */
  .review-seller-reply-block {
    margin-top: 6px;
    padding-top: 10px;
    display: flex;
    flex-direction: column;
    gap: 5px;
    border-top: 1px solid var(--border-subtle);
  }

  .seller-reply-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .seller-reply-heading {
    font-size: 11px;
    font-weight: 700;
    color: var(--text-muted);
    letter-spacing: 0.5px;
  }

  .edit-reply-pencil-btn {
    width: 20px;
    height: 20px;
    border-radius: 4px;
    background: transparent;
    border: none;
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: all 0.15s;
    padding: 0;
  }

  .edit-reply-pencil-btn:hover {
    color: var(--color-accent);
    background: var(--color-accent-subtle);
  }

  .seller-reply-content {
    font-size: 13px;
    color: var(--text-secondary);
    line-height: 1.5;
    margin: 0;
  }

  /* ================= LOTS TAB: EMPTY STATE "Лоты не найдены" ================= */
  .tab-panel-box {
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 16px;
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 20px;
    box-shadow: var(--shadow-card);
  }

  :global(:root[data-theme="light"]) .empty-lots-container {
    background: transparent;
  }

  .tab-panel-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .panel-title {
    font-size: 17px;
    font-weight: 700;
    color: var(--text-primary);
    margin: 0 0 4px 0;
  }

  .panel-subtitle {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .empty-lots-container {
    padding: 50px 20px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: 10px;
  }

  .empty-lots-icon-box {
    width: 68px;
    height: 68px;
    border-radius: 50%;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
    margin-bottom: 4px;
  }

  .empty-lots-title {
    font-size: 18px;
    font-weight: 700;
    color: var(--text-primary);
    margin: 0;
  }

  .empty-lots-desc {
    font-size: 13px;
    color: var(--text-secondary);
    max-width: 400px;
    margin: 0;
    line-height: 1.4;
  }

  /* ================= ABOUT TAB METRICS ================= */
  .about-metrics-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 14px;
  }

  .metric-box {
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    border-radius: 14px;
    padding: 16px 18px;
    display: flex;
    align-items: center;
    gap: 14px;
    box-shadow: var(--shadow-xs);
  }

  .metric-ico {
    padding: 10px;
    border-radius: 10px;
    box-sizing: content-box;
  }

  .metric-ico.accent {
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
  }

  .metric-ico.blue {
    background: rgba(14, 165, 233, 0.12);
    color: #0284c7;
  }

  :global(:root[data-theme="dark"]) .metric-ico.blue,
  :global(:root[data-theme="glass"]) .metric-ico.blue {
    color: #38bdf8;
  }

  .metric-ico.gold {
    background: var(--color-warning-subtle);
    color: var(--color-warning);
  }

  .metric-ico.purple {
    background: var(--color-accent-surface);
    color: var(--color-accent);
  }

  .metric-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .metric-val {
    font-size: 16px;
    font-weight: 700;
    color: var(--text-primary);
  }

  .metric-name {
    font-size: 11px;
    color: var(--text-secondary);
  }

  /* ================= SETTINGS TAB: COLLAPSIBLE BLOCKS ================= */
  .settings-subviews-container {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .profile-collapsible-block {
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 16px;
    box-shadow: var(--shadow-card);
    overflow: hidden;
    transition: border-color 0.2s cubic-bezier(0.16, 1, 0.3, 1), box-shadow 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  :global(:root[data-glass="true"]) .profile-collapsible-block,
  :global(:root[data-theme="glass"]) .profile-collapsible-block {
    background: var(--bg-glass-card) !important;
    border: 1px solid var(--border-divider) !important;
    backdrop-filter: blur(16px) !important;
    -webkit-backdrop-filter: blur(16px) !important;
  }

  .profile-collapsible-block:hover {
    border-color: var(--border-hover);
  }

  .profile-collapsible-block.is-expanded {
    border-color: var(--border-hover);
  }

  .collapsible-trigger-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 20px;
    cursor: pointer;
    user-select: none;
    transition: background 0.15s ease;
    gap: 16px;
  }

  .collapsible-trigger-bar:hover {
    background: var(--bg-hover);
  }

  .trigger-left {
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
  }

  .trigger-icon-wrap {
    width: 38px;
    height: 38px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .trigger-icon-wrap.account-ico {
    color: var(--color-accent);
  }

  .trigger-icon-wrap.banners-ico {
    color: #38bdf8;
  }

  .trigger-icon-wrap.effects-ico {
    color: #f59e0b;
  }

  .trigger-text-wrap {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .trigger-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .trigger-title {
    font-size: 14.5px;
    font-weight: 700;
    color: var(--text-primary);
    margin: 0;
  }

  .trigger-badge {
    font-size: 11px;
    font-weight: 600;
    padding: 1px 7px;
    border-radius: 6px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
  }

  .trigger-subtitle {
    font-size: 12px;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .trigger-right {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-shrink: 0;
  }

  .quick-action-pill-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 6px 14px;
    border-radius: 999px;
    background: var(--color-accent);
    color: #ffffff;
    font-size: 12px;
    font-weight: 600;
    border: none;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .quick-action-pill-btn:hover {
    filter: brightness(1.1);
    transform: translateY(-1px);
  }

  .trigger-expand-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 14px;
    border-radius: 999px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    color: var(--text-primary);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .trigger-expand-btn:hover {
    background: var(--bg-elevated);
    border-color: var(--border-divider);
  }

  .chevron-rotator {
    transition: transform 0.25s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .chevron-rotator.rotated {
    transform: rotate(180deg);
  }

  .collapsible-content-body {
    border-top: 1px solid var(--border-divider);
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  /* ================= ACCOUNTS MANAGEMENT ================= */
  .accounts-manager-wrap {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .accounts-cards-grid {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .account-item-card {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 16px;
    border-radius: 12px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    transition: all 0.18s ease;
  }

  .account-item-card.is-active-acc {
    border-color: rgba(16, 185, 129, 0.4);
    background: rgba(16, 185, 129, 0.06);
  }

  .acc-card-left {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .acc-meta-info {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .acc-name-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .acc-username-text {
    font-size: 14px;
    font-weight: 700;
    color: var(--text-primary);
  }

  .acc-id-tag {
    font-size: 11px;
    color: var(--text-muted);
    font-family: var(--font-mono, monospace);
  }

  .acc-active-pill {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 1px 7px;
    border-radius: 999px;
    background: rgba(16, 185, 129, 0.15);
    color: #10b981;
    font-size: 10.5px;
    font-weight: 700;
    border: 1px solid rgba(16, 185, 129, 0.3);
  }

  .acc-stats-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11.5px;
  }

  .acc-balance-badge {
    font-weight: 700;
    color: #10b981;
  }

  .acc-orders-tag, .acc-chats-tag {
    color: var(--text-secondary);
  }

  .acc-card-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .acc-switch-btn {
    padding: 5px 14px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    background: var(--bg-elevated);
    color: var(--text-primary);
    border: 1px solid var(--border-divider);
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .acc-switch-btn:hover {
    background: var(--color-accent);
    color: #ffffff;
    border-color: var(--color-accent);
  }

  .acc-logout-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 5px 12px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    background: rgba(239, 68, 68, 0.1);
    color: #ef4444;
    border: 1px solid rgba(239, 68, 68, 0.2);
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .acc-logout-btn:hover {
    background: rgba(239, 68, 68, 0.2);
    border-color: rgba(239, 68, 68, 0.4);
  }

  .accounts-global-actions {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 6px;
  }

  .delete-account-dialog-body {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px 0;
  }

  .dialog-prompt-text {
    font-size: 14px;
    color: var(--text-primary);
    margin: 0;
    line-height: 1.5;
  }

  .dialog-hint-text {
    font-size: 12px;
    color: var(--text-secondary);
    margin: 0;
    line-height: 1.4;
  }

  /* ================= BANNERS & NICKNAMES ================= */
  .banners-catalog-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 16px;
    max-height: 580px;
    overflow-y: auto;
    padding-right: 6px;
  }

  .banner-card-item {
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    border-radius: 12px;
    overflow: hidden;
    cursor: pointer;
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
    display: flex;
    flex-direction: column;
    box-shadow: var(--shadow-xs);
  }

  .banner-card-item:hover {
    border-color: var(--border-hover);
    transform: translateY(-2px);
    box-shadow: var(--shadow-card-hover);
  }

  .banner-card-item.is-selected {
    border-color: #10b981;
    box-shadow: 0 0 0 2px rgba(16, 185, 129, 0.3);
  }

  .banner-preview-viewport {
    position: relative;
    width: 100%;
    height: 160px;
    background: var(--bg-card);
    overflow: hidden;
  }

  .banner-preview-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .banner-active-badge {
    position: absolute;
    top: 6px;
    right: 6px;
    padding: 3px 8px;
    border-radius: 12px;
    background: #10b981;
    color: #ffffff;
    font-size: 10px;
    font-weight: 700;
    display: flex;
    align-items: center;
    gap: 4px;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.4);
  }

  .banner-card-meta {
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .banner-card-title {
    font-size: 12px;
    font-weight: 700;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .banner-card-cat {
    font-size: 10px;
    color: var(--text-secondary);
    font-weight: 500;
  }

  .banners-load-more-row {
    display: flex;
    justify-content: center;
    padding-top: 8px;
  }

  .load-more-btn {
    padding: 8px 16px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    color: var(--text-primary);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.2s;
  }

  .load-more-btn:hover {
    background: var(--bg-elevated);
    border-color: var(--border-hover);
    color: var(--text-primary);
  }

  /* Custom Nickname Effects Grid */
  .premium-lock-banner {
    background: var(--color-warning-subtle);
    border: 1px solid color-mix(in srgb, var(--color-warning) 28%, transparent);
    border-radius: 12px;
    padding: 12px 16px;
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .lock-banner-ico {
    color: var(--color-warning);
    flex-shrink: 0;
  }

  .lock-banner-text {
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .lock-banner-text strong {
    display: block;
    color: var(--text-primary);
    margin-bottom: 2px;
  }

  .lock-banner-text p {
    margin: 0;
    color: var(--text-secondary);
  }

  .effects-selection-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 12px;
  }

  .effect-card-box {
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    border-radius: 12px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    cursor: pointer;
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
    box-shadow: var(--shadow-xs);
  }

  .effect-card-box:hover {
    border-color: var(--border-hover);
    transform: translateY(-2px);
    box-shadow: var(--shadow-card-hover);
  }

  .effect-card-box.is-active-eff {
    border-color: var(--color-accent);
    box-shadow: 0 0 0 2px var(--color-accent-subtle);
  }

  .effect-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 32px;
  }

  .effect-live-preview {
    font-size: 14px;
    font-weight: 700;
  }

  .effect-active-tag {
    padding: 2px 7px;
    border-radius: 10px;
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
    font-size: 10px;
    font-weight: 700;
    display: flex;
    align-items: center;
    gap: 3px;
  }

  .effect-card-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .effect-name-label {
    font-size: 12px;
    font-weight: 700;
    color: var(--text-primary);
  }

  .effect-desc-label {
    font-size: 11px;
    color: var(--text-secondary);
    line-height: 1.3;
  }

  /* Edit Reply Modal */
  .edit-reply-modal-body {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .modal-review-summary {
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    border-radius: 10px;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .modal-author-tag {
    font-size: 13px;
    color: var(--text-primary);
  }

  .modal-order-tag {
    font-size: 11px;
    color: var(--text-muted);
    font-family: ui-monospace, SFMono-Regular, monospace;
  }

  .modal-rev-text {
    font-size: 13px;
    color: var(--text-secondary);
    margin: 4px 0 0 0;
    font-style: italic;
  }

  .form-field-group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .form-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-secondary);
  }

  .form-textarea {
    width: 100%;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    border-radius: 10px;
    padding: 10px 12px;
    color: var(--text-primary);
    font-size: 13px;
    line-height: 1.5;
    outline: none;
    resize: vertical;
    transition: border-color 0.2s;
  }

  .form-textarea:focus {
    border-color: var(--color-accent);
  }

  /* Premium Stub Modal */
  .premium-stub-content {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 12px;
    padding: 10px 0;
  }

  .premium-stub-icon-box {
    width: 68px;
    height: 68px;
    border-radius: 50%;
    background: rgba(245, 158, 11, 0.12);
    border: 1px solid rgba(245, 158, 11, 0.25);
    display: flex;
    align-items: center;
    justify-content: center;
    color: #f59e0b;
  }

  .crown-ico {
    color: #f59e0b;
  }

  .premium-stub-title {
    font-size: 17px;
    font-weight: 700;
    color: var(--text-primary);
    margin: 0;
  }

  .premium-stub-desc {
    font-size: 13px;
    color: var(--text-secondary);
    margin: 0;
    line-height: 1.5;
  }

  .premium-stub-perks {
    list-style: none;
    padding: 0;
    margin: 8px 0 0 0;
    text-align: left;
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .banner-active-badge.is-preview,
  .effect-active-tag.is-preview {
    background: rgba(245, 158, 11, 0.22);
    border-color: rgba(245, 158, 11, 0.5);
    color: #fbbf24;
  }

  .effects-reset-row {
    display: flex;
    justify-content: flex-end;
    margin-bottom: 10px;
  }

  .effects-reset-btn {
    padding: 6px 12px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--border-divider);
    cursor: pointer;
    transition: background 0.16s ease, color 0.16s ease, border-color 0.16s ease;
  }

  .effects-reset-btn:hover {
    color: var(--text-primary);
    border-color: var(--border-hover);
    background: rgba(255, 255, 255, 0.10);
  }
</style>
