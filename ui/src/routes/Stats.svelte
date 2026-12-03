<script lang="ts">
  import Card from '../components/Card.svelte';
  import Badge from '../components/Badge.svelte';
  import Chart from '../components/Chart.svelte';
  import SecondaryButton from '../components/SecondaryButton.svelte';
  import SearchField from '../components/SearchField.svelte';
  import SegmentedControl from '../components/SegmentedControl.svelte';
  import Avatar from '../components/Avatar.svelte';
  import { statsStore, type OrderRecord } from '../lib/stats.svelte';
  import { chatsStore } from '../lib/chats.svelte';
  import { toastStore } from '../lib/toast.svelte';
  import { invoke } from '@tauri-apps/api/core';
  import {
    RefreshCw,
    TrendingUp,
    CheckCircle2,
    Clock,
    ShoppingCart,
    ExternalLink,
    Copy,
    X,
    Calendar,
    FileText,
    ShieldCheck,
    RotateCcw
  } from '@lucide/svelte';

  // Period filter: 24h, 7d, 30d, all
  type PeriodKey = '24h' | '7d' | '30d' | 'all';
  let selectedPeriod = $state<PeriodKey>('all');

  const periodOptions: { value: PeriodKey; label: string }[] = [
    { value: '24h', label: '24 часа' },
    { value: '7d', label: '7 дней' },
    { value: '30d', label: '30 дней' },
    { value: 'all', label: 'Всё время' },
  ];

  // Table status and search filters
  let statusFilter = $state('all');
  let searchQuery = $state('');

  const filterOptions = [
    { value: 'all', label: 'Все заказы' },
    { value: 'completed', label: 'Закрытые' },
    { value: 'paid', label: 'Оплаченные' },
  ];

  // Modal order details
  let selectedOrder = $state<OrderRecord | null>(null);
  let isPageInitialSync = $state(true);

  // Auto-sync with FunPay when opening the statistics page (respecting 3m cooldown)
  $effect(() => {
    isPageInitialSync = statsStore.orders.length === 0;
    statsStore.syncOrders(false).finally(() => {
      isPageInitialSync = false;
    });
  });

  const now = $derived(Date.now());
  const DAY_MS = 86_400_000;
  const HOUR_MS = 3_600_000;

  // Real filtered orders according to chosen period
  const periodOrders = $derived.by(() => {
    const orders = statsStore.orders;
    if (selectedPeriod === '24h') {
      const cutoff = now - 24 * HOUR_MS;
      return orders.filter((o) => o.created_at >= cutoff);
    }
    if (selectedPeriod === '7d') {
      const cutoff = now - 7 * DAY_MS;
      return orders.filter((o) => o.created_at >= cutoff);
    }
    if (selectedPeriod === '30d') {
      const cutoff = now - 30 * DAY_MS;
      return orders.filter((o) => o.created_at >= cutoff);
    }
    return orders;
  });

  function normalizeCurrencySymbol(raw?: string | null): string {
    const up = (raw || '').trim().toUpperCase();
    if (up.includes('$') || up.includes('USD')) return '$';
    if (up.includes('€') || up.includes('EUR')) return '€';
    if (!up || up.includes('₽') || up.includes('RUB') || up.includes('РУБ')) return '₽';
    return (raw || '₽').trim();
  }

  function isCompletedOrder(o: OrderRecord): boolean {
    const s = o.status.toLowerCase();
    return o.status === 'completed' || s.includes('закрыт');
  }

  function isRefundedOrder(o: OrderRecord): boolean {
    const s = o.status.toLowerCase();
    return (
      o.status === 'refunded' ||
      s.includes('возврат') ||
      s.includes('отмен') ||
      s.includes('refund')
    );
  }

  function isPendingOrder(o: OrderRecord): boolean {
    const s = o.status.toLowerCase();
    return (
      !isCompletedOrder(o) &&
      !isRefundedOrder(o) &&
      (o.status === 'paid' || s.includes('оплач') || s.includes('работе'))
    );
  }

  function sumByCurrency(orders: OrderRecord[]): Record<string, number> {
    const totals: Record<string, number> = {};
    for (const o of orders) {
      const cur = normalizeCurrencySymbol(o.currency);
      totals[cur] = (totals[cur] || 0) + (o.amount_rub || 0);
    }
    for (const k of Object.keys(totals)) {
      totals[k] = Math.round(totals[k] * 100) / 100;
    }
    return totals;
  }

  function formatMultiCurrency(map: Record<string, number>): string {
    const order = ['₽', '$', '€'];
    const keys = Object.keys(map)
      .filter((k) => (map[k] || 0) > 0)
      .sort((a, b) => {
        const ia = order.indexOf(a);
        const ib = order.indexOf(b);
        if (ia !== -1 && ib !== -1) return ia - ib;
        if (ia !== -1) return -1;
        if (ib !== -1) return 1;
        return a.localeCompare(b);
      });
    if (keys.length === 0) return '0 ₽';
    return keys
      .map(
        (k) =>
          `${map[k].toLocaleString('ru-RU', {
            minimumFractionDigits: 0,
            maximumFractionDigits: 2,
          })} ${k}`
      )
      .join(' · ');
  }

  function pluralizeRefunds(count: number): string {
    const mod10 = count % 10;
    const mod100 = count % 100;
    if (mod10 === 1 && mod100 !== 11) return `${count} возврат`;
    if (mod10 >= 2 && mod10 <= 4 && (mod100 < 12 || mod100 > 14)) return `${count} возврата`;
    return `${count} возвратов`;
  }

  const periodCompletedOrders = $derived(periodOrders.filter(isCompletedOrder));
  const periodRefundedOrders = $derived(periodOrders.filter(isRefundedOrder));
  const periodPendingOrders = $derived(periodOrders.filter(isPendingOrder));

  // All-time totals from SQLite via statsStore.stats (single source of truth shared with MCP storage_get_stats)
  const allTimeCompletedOrders = $derived(statsStore.orders.filter(isCompletedOrder));
  const allTimeRefundedOrders = $derived(statsStore.orders.filter(isRefundedOrder));
  const allTimePendingOrders = $derived(statsStore.orders.filter(isPendingOrder));

  const allTimeRevenueByCurrency = $derived.by(() => {
    const backendMap = statsStore.stats.revenue_by_currency;
    if (statsStore.stats.total_orders > 0 && backendMap && Object.keys(backendMap).length > 0) {
      return backendMap;
    }
    return sumByCurrency(allTimeCompletedOrders);
  });

  const allTimeOrdersCount = $derived(
    statsStore.stats.total_orders > 0 ? statsStore.stats.total_orders : statsStore.orders.length
  );

  const allTimeCompletedCount = $derived(
    statsStore.stats.total_orders > 0 ? statsStore.stats.completed_orders : allTimeCompletedOrders.length
  );

  const periodRevenueByCurrency = $derived.by(() => {
    if (selectedPeriod === 'all') return allTimeRevenueByCurrency;
    const backend7d = statsStore.stats.seven_days_revenue_by_currency;
    if (
      selectedPeriod === '7d' &&
      statsStore.stats.total_orders > 0 &&
      backend7d &&
      Object.keys(backend7d).length > 0
    ) {
      return backend7d;
    }
    return sumByCurrency(periodCompletedOrders);
  });

  const periodOrdersCount = $derived(
    selectedPeriod === 'all'
      ? allTimeCompletedCount
      : selectedPeriod === '7d' && statsStore.stats.total_orders > 0
      ? statsStore.stats.seven_days_orders
      : periodCompletedOrders.length
  );

  const periodAverageCheckByCurrency = $derived.by(() => {
    if (
      selectedPeriod === 'all' &&
      statsStore.stats.total_orders > 0 &&
      statsStore.stats.average_check_by_currency &&
      Object.keys(statsStore.stats.average_check_by_currency).length > 0
    ) {
      return statsStore.stats.average_check_by_currency;
    }
    if (periodOrdersCount <= 0) return {};
    const avg: Record<string, number> = {};
    for (const [cur, rev] of Object.entries(periodRevenueByCurrency)) {
      if (rev > 0) {
        avg[cur] = Math.round((rev / periodOrdersCount) * 100) / 100;
      }
    }
    return avg;
  });

  const periodRefundedCount = $derived(
    selectedPeriod === 'all' && statsStore.stats.total_orders > 0
      ? statsStore.stats.refunded_orders ?? allTimeRefundedOrders.length
      : periodRefundedOrders.length
  );

  const periodPendingCount = $derived(
    selectedPeriod === 'all' && statsStore.stats.total_orders > 0
      ? statsStore.stats.pending_orders ?? allTimePendingOrders.length
      : periodPendingOrders.length
  );

  const successRate = $derived.by(() => {
    const settled = periodOrdersCount + periodRefundedCount;
    if (settled === 0) return '100%';
    const pct = Math.round((periodOrdersCount / settled) * 100);
    return `${pct}%`;
  });

  const successSubtitle = $derived.by(() => {
    const base = pluralizeRefunds(periodRefundedCount);
    return periodPendingCount > 0 ? `${base} · ${periodPendingCount} в работе` : base;
  });

  // Dynamic Chart Data Buckets for the selected period
  const chartData = $derived.by(() => {
    const orders = statsStore.orders;

    if (selectedPeriod === '24h') {
      // 6 buckets of 4 hours
      const buckets: { label: string; value: number; orders: number }[] = [];
      for (let i = 5; i >= 0; i--) {
        const start = now - (i + 1) * 4 * HOUR_MS;
        const end = now - i * 4 * HOUR_MS;
        const matching = orders.filter(
          (o) =>
            o.created_at >= start &&
            o.created_at < end &&
            (o.status === 'completed' || o.status.toLowerCase().includes('закрыт'))
        );
        const val = matching.reduce((sum, o) => sum + (o.amount_rub || 0), 0);
        const label = i === 0 ? 'Сейчас' : `-${i * 4}ч`;
        buckets.push({ label, value: Math.round(val), orders: matching.length });
      }
      return buckets;
    }

    if (selectedPeriod === '7d') {
      // 7 daily buckets
      const buckets: { label: string; value: number; orders: number }[] = [];
      for (let i = 6; i >= 0; i--) {
        const start = now - (i + 1) * DAY_MS;
        const end = now - i * DAY_MS;
        const matching = orders.filter(
          (o) =>
            o.created_at >= start &&
            o.created_at < end &&
            (o.status === 'completed' || o.status.toLowerCase().includes('закрыт'))
        );
        const val = matching.reduce((sum, o) => sum + (o.amount_rub || 0), 0);
        const label = i === 0 ? 'Сегодня' : i === 1 ? 'Вчера' : `-${i} дн.`;
        buckets.push({ label, value: Math.round(val), orders: matching.length });
      }
      return buckets;
    }

    if (selectedPeriod === '30d') {
      // 6 buckets of 5 days
      const buckets: { label: string; value: number; orders: number }[] = [];
      for (let i = 5; i >= 0; i--) {
        const start = now - (i + 1) * 5 * DAY_MS;
        const end = now - i * 5 * DAY_MS;
        const matching = orders.filter(
          (o) =>
            o.created_at >= start &&
            o.created_at < end &&
            (o.status === 'completed' || o.status.toLowerCase().includes('закрыт'))
        );
        const val = matching.reduce((sum, o) => sum + (o.amount_rub || 0), 0);
        const label = i === 0 ? 'Сегодня' : `-${i * 5} дн.`;
        buckets.push({ label, value: Math.round(val), orders: matching.length });
      }
      return buckets;
    }

    // 'all' - All time buckets based on real completed orders
    const completed = orders.filter(
      (o) => o.status === 'completed' || o.status.toLowerCase().includes('закрыт')
    );
    if (completed.length === 0) {
      return [
        { label: 'Ранее', value: 0, orders: 0 },
        { label: 'Сегодня', value: 0, orders: 0 },
      ];
    }

    const sorted = [...completed].sort((a, b) => a.created_at - b.created_at);
    const oldest = sorted[0].created_at;
    const span = Math.max(now - oldest, 7 * DAY_MS);
    const numBuckets = Math.min(Math.max(sorted.length, 5), 7);
    const bucketDuration = span / numBuckets;

    const buckets: { label: string; value: number; orders: number }[] = [];
    for (let i = 0; i < numBuckets; i++) {
      const bStart = oldest + i * bucketDuration;
      const bEnd = oldest + (i + 1) * bucketDuration;
      const matching = sorted.filter(
        (o) =>
          o.created_at >= bStart &&
          o.created_at < (i === numBuckets - 1 ? now + 1000 : bEnd)
      );
      const val = matching.reduce((sum, o) => sum + (o.amount_rub || 0), 0);
      const d = new Date(bStart);
      const label = d.toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' });
      buckets.push({ label, value: Math.round(val), orders: matching.length });
    }
    return buckets;
  });

  // Filtered orders table
  const filteredOrders = $derived(
    statsStore.orders.filter((order) => {
      const matchesStatus =
        statusFilter === 'all' ||
        (statusFilter === 'completed' &&
          (order.status === 'completed' || order.status.toLowerCase().includes('закрыт'))) ||
        (statusFilter === 'paid' &&
          (order.status === 'paid' || order.status.toLowerCase().includes('оплачен')));

      const q = searchQuery.toLowerCase().trim();
      const matchesQuery =
        !q ||
        order.order_id.toLowerCase().includes(q) ||
        order.buyer_name.toLowerCase().includes(q) ||
        order.description.toLowerCase().includes(q);

      return matchesStatus && matchesQuery;
    })
  );

  function formatTime(ts: number): string {
    const d = new Date(ts);
    return d.toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' });
  }

  function formatDate(ts: number): string {
    const d = new Date(ts);
    return d.toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' });
  }

  function formatFullDateTime(ts: number): string {
    const d = new Date(ts);
    return d.toLocaleDateString('ru-RU', {
      day: 'numeric',
      month: 'long',
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
    });
  }

  function getPeriodTitle(prefix: string): string {
    if (selectedPeriod === '24h') return `${prefix} (24 часа)`;
    if (selectedPeriod === '7d') return `${prefix} (7 дней)`;
    if (selectedPeriod === '30d') return `${prefix} (30 дней)`;
    return `${prefix} (всё время)`;
  }

  function openOrderModal(order: OrderRecord) {
    selectedOrder = order;
  }

  function closeOrderModal() {
    selectedOrder = null;
  }

  function handleModalKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      closeOrderModal();
    }
  }

  function copyOrderId(id: string) {
    const text = `#${id.replace('#', '')}`;
    navigator.clipboard.writeText(text);
    toastStore.success(`Номер заказа ${text} скопирован`, 'Буфер обмена');
  }

  function formatMoney(amount: number, currency?: string): string {
    return `${(amount || 0).toLocaleString('ru-RU')} ${currency || '₽'}`;
  }

  function cleanDescriptionText(raw?: string | null): string {
    return (raw || '').replace(/\s+/g, ' ').trim();
  }

  const chatAvatarByBuyer = $derived.by(() => {
    const map = new Map<string, string>();
    for (const chat of chatsStore.chats) {
      const uname = (chat.peer_username || '').trim().toLowerCase();
      const avatar = (chat.peer_avatar_url || '').trim();
      if (uname && avatar && !map.has(uname)) {
        map.set(uname, avatar);
      }
    }
    return map;
  });

  function getOrderBuyerAvatar(order: OrderRecord): string | undefined {
    const direct = order.buyer_avatar_url?.trim();
    if (direct) return direct;
    const key = (order.buyer_name || '').trim().toLowerCase();
    return key ? chatAvatarByBuyer.get(key) : undefined;
  }

  function copyOrderDetails(order: OrderRecord) {
    const text = [
      `Заказ #${order.order_id}`,
      `Покупатель: ${order.buyer_name}`,
      `Сумма: ${formatMoney(order.amount_rub, order.currency)}`,
      `Статус: ${order.status}`,
      `Товар: ${cleanDescriptionText(order.description)}`,
      `Дата: ${formatFullDateTime(order.created_at)}`,
    ].join('\n');
    navigator.clipboard.writeText(text);
    toastStore.success('Полная информация о заказе скопирована', 'Буфер обмена');
  }

  async function openOnFunPay(orderId: string) {
    const id = orderId.replace('#', '').trim();
    const url = `https://funpay.com/orders/${id}/`;
    try {
      await invoke('open_external_url', { url });
    } catch {
      window.open(url, '_blank');
    }
  }

  const showSkeleton = $derived(isPageInitialSync || (statsStore.isLoading && statsStore.orders.length === 0));
</script>

<svelte:window onkeydown={handleModalKeyDown} />

<div class="stats-scroll">
  <div class="stats-container">
    <!-- Top Action & Sync Bar -->
    <header class="stats-header">
      <div class="stats-title-col">
        <div class="stats-tag-row">
          <span class="stats-tag">Аналитика заказов</span>
        </div>
        <h1 class="stats-main-heading">Статистика и аналитика</h1>
      </div>

      <div class="sync-actions">
        <SecondaryButton
          onclick={() => statsStore.syncOrders(true)}
          disabled={statsStore.isSyncing}
          size="sm"
        >
          <RefreshCw size={13} class={statsStore.isSyncing ? 'spinning' : ''} />
          <span>{statsStore.isSyncing ? 'Синхронизация...' : 'Синхронизировать'}</span>
        </SecondaryButton>
      </div>
    </header>

    {#if showSkeleton}
      <!-- Skeleton Loading State -->
      <div class="kpi-grid">
        {#each [1, 2, 3, 4] as _}
          <div class="kpi-card skeleton-card">
            <div class="skeleton-bar pill"></div>
            <div class="skeleton-bar val"></div>
            <div class="skeleton-bar sub"></div>
          </div>
        {/each}
      </div>

      <Card padding={false}>
        <div class="chart-header-row">
          <div class="skeleton-bar title-bar"></div>
          <div class="skeleton-bar pill-bar"></div>
        </div>
        <div class="chart-skeleton-box">
          <div class="skeleton-bar chart-ph"></div>
        </div>
      </Card>

      <Card padding={false}>
        <div class="orders-head-bar">
          <div class="skeleton-bar title-bar"></div>
        </div>
        <div class="skeleton-table-rows">
          {#each [1, 2, 3, 4, 5] as _}
            <div class="skeleton-row-line">
              <div class="skeleton-bar id-ph"></div>
              <div class="skeleton-bar user-ph"></div>
              <div class="skeleton-bar desc-ph"></div>
              <div class="skeleton-bar price-ph"></div>
            </div>
          {/each}
        </div>
      </Card>
    {:else}
      <!-- KPI Grid: Dynamic to Selected Period -->
      <div class="kpi-grid">
        <div class="kpi-card">
          <span class="kpi-title">{getPeriodTitle('Выручка')}</span>
          <div class="kpi-value-row">
            <span class="kpi-val">{formatMultiCurrency(periodRevenueByCurrency)}</span>
          </div>
          <span class="kpi-sub">
            Всего: {formatMultiCurrency(allTimeRevenueByCurrency)}
          </span>
        </div>

        <div class="kpi-card">
          <span class="kpi-title">{getPeriodTitle('Заказов')}</span>
          <div class="kpi-value-row">
            <span class="kpi-val">{periodOrdersCount}</span>
          </div>
          <span class="kpi-sub">
            Всего в базе: {allTimeOrdersCount}
          </span>
        </div>

        <div class="kpi-card">
          <span class="kpi-title">Средний чек</span>
          <div class="kpi-value-row">
            <span class="kpi-val">{formatMultiCurrency(periodAverageCheckByCurrency)}</span>
          </div>
          <span class="kpi-sub">На одну сделку за период</span>
        </div>

        <div class="kpi-card">
          <span class="kpi-title">Успешность сделок</span>
          <div class="kpi-value-row">
            <span class="kpi-val success">{successRate}</span>
          </div>
          <span class="kpi-sub">{successSubtitle}</span>
        </div>
      </div>

      <!-- Sales Dynamics Card with Period Selector -->
      <Card padding={false}>
        <div class="chart-header-row">
          <div class="title-with-desc">
            <span class="card-title">Динамика продаж</span>
            <span class="card-subtitle">Выручка и количество закрытых заказов</span>
          </div>

          <!-- Period Selector Control -->
          <div class="period-selector-wrap">
            <SegmentedControl
              options={periodOptions}
              value={selectedPeriod}
              onchange={(v) => (selectedPeriod = v as PeriodKey)}
              size="sm"
            />
          </div>
        </div>

        <div class="chart-wrapper">
          <Chart data={chartData} height={170} showHarmonics={false} />
        </div>
      </Card>

      <!-- Orders Filter & Table Card -->
      <Card padding={false}>
        <div class="orders-head-bar">
          <div class="orders-title-group">
            <span class="card-title">История заказов</span>
            <Badge variant="neutral">{filteredOrders.length}</Badge>
          </div>

          <div class="filters-row">
            <div class="search-input-wrap">
              <SearchField bind:value={searchQuery} placeholder="Поиск по номеру, нику или товару..." />
            </div>
            <SegmentedControl
              options={filterOptions}
              value={statusFilter}
              onchange={(v) => (statusFilter = v)}
              size="sm"
            />
          </div>
        </div>

        <div class="table-container">
          <table class="orders-table">
            <thead>
              <tr>
                <th>Номер заказа</th>
                <th>Покупатель</th>
                <th>Товар / Описание</th>
                <th>Дата и время</th>
                <th class="text-right">Сумма</th>
                <th>Статус</th>
              </tr>
            </thead>
            <tbody>
              {#if filteredOrders.length === 0}
                <tr>
                  <td colspan="6" class="empty-table-cell">
                    <span>Заказы не найдены</span>
                  </td>
                </tr>
              {:else}
                {#each filteredOrders as order, idx (order.order_id ? `${order.order_id}::${idx}` : idx)}
                  <tr
                    class="order-row clickable"
                    onclick={() => openOrderModal(order)}
                    onkeydown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') {
                        e.preventDefault();
                        openOrderModal(order);
                      }
                    }}
                    tabindex="0"
                    role="button"
                    aria-label="Подробнее о заказе #{order.order_id}"
                  >
                    <td class="id-cell">
                      <span class="order-id">#{order.order_id}</span>
                    </td>
                    <td class="buyer-cell">
                      <div class="buyer-group">
                        <Avatar name={order.buyer_name} src={getOrderBuyerAvatar(order)} size={24} />
                        <span class="buyer-name">{order.buyer_name}</span>
                      </div>
                    </td>
                    <td class="desc-cell">
                      <span class="order-desc">
                        {cleanDescriptionText(order.description)}
                      </span>
                    </td>
                    <td class="date-cell">
                      <div class="date-group">
                        <span class="date-main">{formatDate(order.created_at)}</span>
                        <span class="date-sub">{formatTime(order.created_at)}</span>
                      </div>
                    </td>
                    <td class="price-cell text-right">
                      <span class="order-amount">
                        {formatMoney(order.amount_rub, order.currency)}
                      </span>
                    </td>
                    <td class="status-cell">
                      {#if order.status === 'completed' || order.status.toLowerCase().includes('закрыт')}
                        <span class="status-badge-completed">
                          <CheckCircle2 size={11} />
                          Закрыт
                        </span>
                      {:else if order.status === 'refunded' || order.status.toLowerCase().includes('возврат') || order.status.toLowerCase().includes('refund')}
                        <span class="status-badge-refunded">
                          <RotateCcw size={11} />
                          Возврат
                        </span>
                      {:else}
                        <span class="status-badge-paid">
                          <Clock size={11} />
                          Оплачен
                        </span>
                      {/if}
                    </td>
                  </tr>
                {/each}
              {/if}
            </tbody>
          </table>
        </div>
      </Card>
    {/if}
  </div>
</div>

<!-- Bottom-Sheet Order Details Modal (modalwindowexample.png) -->
{#if selectedOrder}
  <div
    class="order-modal-backdrop"
    onclick={closeOrderModal}
    role="presentation"
  >
    <div
      class="order-detail-sheet"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
      tabindex="-1"
      role="dialog"
      aria-modal="true"
      aria-label="Детали заказа #{selectedOrder.order_id}"
    >
      <!-- Modal Top Header -->
      <header class="sheet-header">
        <div class="sheet-header-left">
          <div class="order-id-badge-row">
            <span class="sheet-order-id">#{selectedOrder.order_id}</span>
            <button
              type="button"
              class="copy-id-btn"
              onclick={() => copyOrderId(selectedOrder?.order_id ?? '')}
              title="Скопировать номер заказа"
            >
              <Copy size={13} />
            </button>
          </div>
          <span class="sheet-order-date">{formatFullDateTime(selectedOrder.created_at)}</span>
        </div>

        <div class="sheet-header-right">
          {#if selectedOrder.status === 'completed' || selectedOrder.status.toLowerCase().includes('закрыт')}
            <span class="status-badge-completed sheet-badge">
              <CheckCircle2 size={13} />
              Заказ закрыт
            </span>
          {:else if selectedOrder.status === 'refunded' || selectedOrder.status.toLowerCase().includes('возврат') || selectedOrder.status.toLowerCase().includes('refund')}
            <span class="status-badge-refunded sheet-badge">
              <RotateCcw size={13} />
              Возврат средств
            </span>
          {:else if selectedOrder.status === 'paid' || selectedOrder.status.toLowerCase().includes('оплачен')}
            <span class="status-badge-paid sheet-badge">
              <Clock size={13} />
              Оплачен покупателем
            </span>
          {:else}
            <span class="status-badge-paid sheet-badge">
              <Clock size={13} />
              {selectedOrder.status}
            </span>
          {/if}

          <button
            type="button"
            class="sheet-close-btn"
            onclick={closeOrderModal}
            aria-label="Закрыть окно"
            title="Закрыть (Esc)"
          >
            <X size={16} />
          </button>
        </div>
      </header>

      <!-- Scrollable Sheet Content -->
      <div class="sheet-body-scroll">
        <!-- Hero Metrics Row -->
        <div class="sheet-hero-grid">
          <div class="sheet-hero-card price-hero">
            <span class="hero-card-label">Сумма к получению</span>
            <div class="hero-price-val">
              {formatMoney(selectedOrder.amount_rub, selectedOrder.currency)}
            </div>
            <span class="hero-card-sub">Баланс FunPay с учётом комиссии</span>
          </div>

          <div class="sheet-hero-card buyer-hero">
            <span class="hero-card-label">Покупатель</span>
            <div class="buyer-profile-row">
              <Avatar name={selectedOrder.buyer_name} src={getOrderBuyerAvatar(selectedOrder)} size={36} />
              <div class="buyer-meta">
                <span class="buyer-username">{selectedOrder.buyer_name}</span>
                <span class="buyer-platform-tag">Клиент на FunPay</span>
              </div>
            </div>
            <span class="hero-card-sub">Прямой диалог в чате</span>
          </div>
        </div>

        <!-- Order Description Box -->
        <div class="sheet-section">
          <div class="sheet-section-title">
            <FileText size={14} />
            <span>Товар / Описание лота</span>
          </div>
          <div class="order-description-card">
            <p class="description-text">{cleanDescriptionText(selectedOrder.description) || 'Описание отсутствует'}</p>
          </div>
        </div>

        <!-- Technical Attributes Grid -->
        <div class="sheet-section">
          <div class="sheet-section-title">
            <ShieldCheck size={14} />
            <span>Параметры транзакции</span>
          </div>
          <div class="order-specs-grid">
            <div class="spec-item">
              <span class="spec-label">ID заказа</span>
              <span class="spec-value mono">#{selectedOrder.order_id}</span>
            </div>
            <div class="spec-item">
              <span class="spec-label">Дата регистрации</span>
              <span class="spec-value">{formatDate(selectedOrder.created_at)}</span>
            </div>
            <div class="spec-item">
              <span class="spec-label">Время сделки</span>
              <span class="spec-value">{formatTime(selectedOrder.created_at)}</span>
            </div>
            <div class="spec-item">
              <span class="spec-label">Источник</span>
              <span class="spec-value">FunPay</span>
            </div>
          </div>
        </div>
      </div>

      <!-- Footer Action Buttons -->
      <footer class="sheet-footer">
        <button
          type="button"
          class="sheet-action-secondary"
          onclick={() => copyOrderDetails(selectedOrder!)}
        >
          <Copy size={14} />
          <span>Скопировать детали</span>
        </button>

        <button
          type="button"
          class="sheet-action-primary"
          onclick={() => openOnFunPay(selectedOrder!.order_id)}
        >
          <ExternalLink size={14} />
          <span>Открыть на FunPay</span>
        </button>
      </footer>
    </div>
  </div>
{/if}

<style>
  .stats-scroll {
    width: 100%;
    height: 100%;
    overflow-y: auto;
    background-color: transparent !important;
  }

  .stats-container {
    max-width: 1140px;
    margin: 0 auto;
    padding: 24px 24px 60px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  /* Header */
  .stats-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }

  .stats-title-col {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .stats-tag-row {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
  }

  .stats-tag {
    color: var(--text-muted);
  }

  .tag-sep {
    color: var(--text-muted);
    opacity: 0.5;
  }

  .stats-db-tag {
    color: var(--color-accent);
    font-family: var(--font-mono);
  }

  .stats-main-heading {
    font-size: 24px;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
    letter-spacing: -0.02em;
  }

  .sync-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  :global(.spinning) {
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }

  /* KPI Grid */
  .kpi-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 12px;
  }

  @media (max-width: 900px) {
    .kpi-grid {
      grid-template-columns: repeat(2, 1fr);
    }
  }

  .kpi-card {
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-card);
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    transition: border-color var(--duration-fast),
                box-shadow var(--duration-fast),
                filter 120ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .kpi-card:hover {
    border-color: var(--border-hover);
    box-shadow: var(--shadow-card-hover);
  }

  .kpi-title {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .kpi-value-row {
    display: flex;
    align-items: baseline;
    margin: 4px 0 2px;
  }

  .kpi-val {
    font-size: clamp(18px, 1.9vw, 23px);
    line-height: 1.22;
    font-weight: 600;
    letter-spacing: -0.02em;
    color: var(--text-primary);
    font-variant-numeric: tabular-nums;
  }

  .kpi-val.success {
    color: var(--color-success);
  }

  .kpi-sub {
    font-size: 11px;
    color: var(--text-tertiary);
    font-variant-numeric: tabular-nums;
  }

  /* Chart Header & Wrapper */
  .chart-header-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 20px;
    border-bottom: 1px solid var(--border-subtle);
    gap: 12px;
    flex-wrap: wrap;
  }

  .title-with-desc {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .card-title {
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
    letter-spacing: -0.015em;
  }

  .card-subtitle {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .period-selector-wrap {
    display: flex;
    align-items: center;
  }

  .chart-wrapper {
    padding: 12px 16px 8px;
  }

  /* Orders Head Bar */
  .orders-head-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 16px 20px;
    border-bottom: 1px solid var(--border-subtle);
    flex-wrap: wrap;
  }

  .orders-title-group {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .filters-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .search-input-wrap {
    width: 260px;
  }

  /* Table */
  .table-container {
    width: 100%;
    overflow-x: auto;
  }

  .orders-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }

  :global(:root[data-theme="glass"]) .orders-table th {
    background: rgba(255, 255, 255, 0.03);
  }

  .orders-table th {
    padding: 12px 16px;
    text-align: left;
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-secondary);
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    white-space: nowrap;
    user-select: none;
  }

  .orders-table td {
    padding: 12px 16px;
    border-bottom: 1px solid var(--border-subtle);
    vertical-align: middle;
  }

  .order-row.clickable {
    cursor: pointer;
    transition: background-color var(--duration-fast);
  }

  .order-row.clickable:hover {
    background: var(--bg-hover, rgba(125, 125, 125, 0.06));
  }

  .order-row.clickable:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: -2px;
  }

  .empty-table-cell {
    text-align: center;
    padding: 36px 16px;
    color: var(--text-muted);
  }

  .order-id {
    font-family: var(--font-mono);
    font-weight: 500;
    color: var(--text-primary);
  }

  .buyer-group {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .buyer-name {
    font-weight: 500;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .desc-cell {
    max-width: 320px;
  }

  .order-desc {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-secondary);
  }

  .date-group {
    display: flex;
    flex-direction: column;
    gap: 2px;
    white-space: nowrap;
  }

  .date-main {
    font-size: 12px;
    color: var(--text-primary);
  }

  .date-sub {
    font-size: 10.5px;
    color: var(--text-tertiary);
  }

  .text-right {
    text-align: right;
  }

  .order-amount {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--text-primary);
  }

  .status-badge-completed {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    font-weight: 500;
    padding: 2px 8px;
    border-radius: var(--radius-full);
    background: var(--color-success-subtle);
    color: var(--color-success);
    border: 1px solid color-mix(in srgb, var(--color-success) 25%, transparent);
    white-space: nowrap;
  }

  .status-badge-paid {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    font-weight: 500;
    padding: 2px 8px;
    border-radius: var(--radius-full);
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
    border: 1px solid var(--color-accent-border);
    white-space: nowrap;
  }

  .status-badge-refunded {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    font-weight: 500;
    padding: 2px 8px;
    border-radius: var(--radius-full);
    background: var(--color-danger-subtle);
    color: var(--color-danger);
    border: 1px solid color-mix(in srgb, var(--color-danger) 25%, transparent);
    white-space: nowrap;
  }

  /* Skeletons */
  .skeleton-card {
    pointer-events: none;
  }

  .skeleton-bar {
    background: linear-gradient(
      90deg,
      var(--bg-surface) 25%,
      var(--border-subtle) 50%,
      var(--bg-surface) 75%
    );
    background-size: 200% 100%;
    animation: shimmer 1.5s infinite ease-in-out;
    border-radius: var(--radius-sm);
  }

  @keyframes shimmer {
    0% { background-position: -200% 0; }
    100% { background-position: 200% 0; }
  }

  .skeleton-bar.pill {
    width: 80px;
    height: 12px;
  }

  .skeleton-bar.val {
    width: 140px;
    height: 26px;
    margin: 6px 0 4px;
  }

  .skeleton-bar.sub {
    width: 90px;
    height: 10px;
  }

  .skeleton-bar.title-bar {
    width: 160px;
    height: 18px;
  }

  .skeleton-bar.pill-bar {
    width: 200px;
    height: 28px;
    border-radius: var(--radius-sm);
  }

  .chart-skeleton-box {
    padding: 24px;
  }

  .skeleton-bar.chart-ph {
    width: 100%;
    height: 130px;
    border-radius: var(--radius-md);
  }

  .skeleton-table-rows {
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .skeleton-row-line {
    display: flex;
    align-items: center;
    gap: 20px;
  }

  .skeleton-bar.id-ph { width: 70px; height: 16px; }
  .skeleton-bar.user-ph { width: 100px; height: 16px; }
  .skeleton-bar.desc-ph { flex: 1; height: 16px; }
  .skeleton-bar.price-ph { width: 80px; height: 16px; }

  /* =========================================================================
     Centered Glass Modal Window for Order Details
     ========================================================================= */
  .order-modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 10000;
    background: var(--bg-backdrop);
    backdrop-filter: blur(6px);
    -webkit-backdrop-filter: blur(6px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
    animation: fadeIn 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  :global(:root[data-theme="glass"]) .order-modal-backdrop {
    background: rgba(0, 0, 0, 0.26);
    backdrop-filter: blur(3px);
    -webkit-backdrop-filter: blur(3px);
  }

  @keyframes fadeIn {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  .order-detail-sheet {
    width: 100%;
    max-width: 740px;
    height: auto;
    max-height: 85vh;
    min-height: 380px;
    background: var(--bg-modal, var(--bg-card));
    backdrop-filter: blur(20px) saturate(145%);
    -webkit-backdrop-filter: blur(20px) saturate(145%);
    border: 1px solid var(--border-divider);
    border-radius: 22px;
    box-shadow: var(--shadow-popup);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    animation: modalScaleIn 0.22s cubic-bezier(0.16, 1, 0.3, 1);
  }

  :global(:root[data-theme="glass"]) .order-detail-sheet {
    background: rgba(255, 255, 255, 0.08);
    border-color: rgba(255, 255, 255, 0.16);
    backdrop-filter: blur(22px) saturate(150%);
    -webkit-backdrop-filter: blur(22px) saturate(150%);
  }

  @keyframes modalScaleIn {
    from {
      opacity: 0;
      transform: scale(0.96) translateY(8px);
    }
    to {
      opacity: 1;
      transform: scale(1) translateY(0);
    }
  }

  /* Modal Header */
  .sheet-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 18px 24px 16px;
    border-bottom: 1px solid var(--border-subtle);
    gap: 16px;
  }

  .sheet-header-left {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .order-id-badge-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .sheet-order-id {
    font-size: 18px;
    font-weight: 600;
    color: var(--text-primary);
    font-family: var(--font-mono);
  }

  .copy-id-btn {
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    padding: 4px;
    border-radius: 6px;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: color var(--duration-fast), background-color var(--duration-fast);
  }

  .copy-id-btn:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }

  .sheet-order-date {
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .sheet-header-right {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .sheet-badge {
    padding: 4px 10px;
    font-size: 12px;
  }

  .sheet-close-btn {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: background-color var(--duration-fast), color var(--duration-fast);
  }

  .sheet-close-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  /* Sheet Body */
  .sheet-body-scroll {
    flex: 1;
    overflow-y: auto;
    padding: 20px 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  /* Hero Cards Grid */
  .sheet-hero-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }

  @media (max-width: 640px) {
    .sheet-hero-grid {
      grid-template-columns: 1fr;
    }
  }

  .sheet-hero-card {
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .hero-card-label {
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-muted);
  }

  .hero-price-val {
    font-size: 26px;
    font-weight: 600;
    color: var(--text-primary);
    font-variant-numeric: tabular-nums;
  }

  .hero-card-sub {
    font-size: 11px;
    color: var(--text-tertiary);
  }

  .buyer-profile-row {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 2px 0;
  }

  .buyer-meta {
    display: flex;
    flex-direction: column;
  }

  .buyer-username {
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .buyer-platform-tag {
    font-size: 11px;
    color: var(--text-muted);
  }

  /* Description & Specs */
  .sheet-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .sheet-section-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .order-description-card {
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 14px 16px;
  }

  .description-text {
    margin: 0;
    font-size: 13.5px;
    line-height: 1.5;
    color: var(--text-primary);
    word-break: break-word;
    white-space: normal;
  }

  .order-specs-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 10px;
  }

  @media (max-width: 720px) {
    .order-specs-grid {
      grid-template-columns: repeat(2, 1fr);
    }
  }

  .spec-item {
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .spec-label {
    font-size: 11px;
    color: var(--text-muted);
  }

  .spec-value {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .spec-value.mono {
    font-family: var(--font-mono);
  }

  /* Sheet Footer */
  .sheet-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    padding: 14px 24px;
    background: var(--bg-card);
    border-top: 1px solid var(--border-subtle);
  }

  .sheet-action-secondary {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    transition: background-color var(--duration-fast), border-color var(--duration-fast);
  }

  .sheet-action-secondary:hover {
    background: var(--bg-hover);
    border-color: var(--border-hover);
  }

  .sheet-action-primary {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 16px;
    border-radius: var(--radius-md);
    border: 1px solid transparent;
    background: var(--color-accent);
    color: #ffffff;
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    transition: background-color var(--duration-fast);
  }

  .sheet-action-primary:hover {
    background: var(--color-accent-hover);
  }

  :root[data-theme="light"] .sheet-footer {
    background: var(--bg-surface);
  }

  :global(:root[data-theme="glass"]) .sheet-hero-card,
  :global(:root[data-theme="glass"]) .order-description-card,
  :global(:root[data-theme="glass"]) .spec-item {
    background: rgba(255, 255, 255, 0.05);
    border-color: rgba(255, 255, 255, 0.10);
  }
</style>
