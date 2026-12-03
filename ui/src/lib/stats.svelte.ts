import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface OrderRecord {
  order_id: string;
  buyer_name: string;
  buyer_avatar_url?: string | null;
  description: string;
  amount_rub: number;
  currency?: string;
  status: string;
  created_at: number;
}

export interface DailyRevenue {
  date: string;
  amount_rub: number;
  order_count: number;
}

export interface SalesStats {
  total_revenue_rub: number;
  total_orders: number;
  average_check_rub: number;
  completed_orders: number;
  seven_days_revenue_rub: number;
  seven_days_orders: number;
  daily: DailyRevenue[];
  refunded_orders?: number;
  pending_orders?: number;
  revenue_by_currency?: Record<string, number>;
  average_check_by_currency?: Record<string, number>;
  seven_days_revenue_by_currency?: Record<string, number>;
}

const EMPTY_STATS: SalesStats = {
  total_revenue_rub: 0,
  total_orders: 0,
  average_check_rub: 0,
  completed_orders: 0,
  seven_days_revenue_rub: 0,
  seven_days_orders: 0,
  daily: [],
  refunded_orders: 0,
  pending_orders: 0,
  revenue_by_currency: {},
  average_check_by_currency: {},
  seven_days_revenue_by_currency: {},
};

const ORDERS_SYNC_COOLDOWN_MS = 3 * 60 * 1000;

class StatsStore {
  stats = $state<SalesStats>(EMPTY_STATS);
  orders = $state<OrderRecord[]>([]);
  isLoading = $state(true);
  isSyncing = $state(false);
  hasLoadedOnce = $state(false);
  private lastSyncTs = 0;
  private inFlightSync: Promise<void> | null = null;

  constructor() {
    this.refresh();
    if (typeof window !== 'undefined') {
      listen('account://active_changed', async () => {
        this.orders = [];
        this.lastSyncTs = 0;
        await this.refresh();
        await this.syncOrders(true);
      });
      listen('account://updated', async () => {
        await this.refresh();
      });
    }
  }

  async refresh() {
    this.isLoading = true;
    try {
      const [statsRes, ordersRes] = await Promise.all([
        invoke<SalesStats>('get_sales_stats'),
        invoke<OrderRecord[]>('get_orders', { limit: 5000 }),
      ]);
      if (statsRes) this.stats = statsRes;
      if (ordersRes) this.orders = ordersRes;
    } catch (e) {
      console.warn('Failed to load stats:', e);
    } finally {
      this.isLoading = false;
      this.hasLoadedOnce = true;
    }
  }

  async syncOrders(force = false) {
    if (this.inFlightSync) return this.inFlightSync;
    const now = Date.now();
    if (!force && this.lastSyncTs > 0 && now - this.lastSyncTs < ORDERS_SYNC_COOLDOWN_MS) {
      this.isLoading = false;
      this.hasLoadedOnce = true;
      return;
    }

    this.inFlightSync = (async () => {
      this.isSyncing = true;
      try {
        const updated = await invoke<OrderRecord[]>('sync_orders_from_funpay');
        if (updated && updated.length > 0) {
          this.orders = updated;
        }
        const statsRes = await invoke<SalesStats>('get_sales_stats');
        if (statsRes) this.stats = statsRes;
        this.lastSyncTs = Date.now();
      } catch (e) {
        console.warn('Failed to sync orders from FunPay:', e);
      } finally {
        this.isSyncing = false;
        this.isLoading = false;
        this.hasLoadedOnce = true;
        this.inFlightSync = null;
      }
    })();

    return this.inFlightSync;
  }
}

export const statsStore = new StatsStore();
