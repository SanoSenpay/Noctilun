import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface AccountProfile {
  id: string;
  username: string;
  avatar_url?: string | null;
  balance_rub: number;
  currency?: string;
  active_orders_count: number;
  unread_chats_count: number;
  is_online: boolean;
}

export interface MultiAccountState {
  active_account_id?: string | null;
  accounts: AccountProfile[];
}

export interface BrowserAuthSessionInfo {
  port: number;
  session_id: string;
  url: string;
}

function getCachedAccounts(): { accounts: AccountProfile[]; activeId: string | null } {
  try {
    const raw = localStorage.getItem('noctilun_accounts_cache');
    if (raw) {
      const parsed = JSON.parse(raw);
      return {
        accounts: Array.isArray(parsed.accounts) ? parsed.accounts : [],
        activeId: parsed.activeId ?? null,
      };
    }
  } catch {}
  return { accounts: [], activeId: null };
}

const initialAccounts = typeof window !== 'undefined' ? getCachedAccounts() : { accounts: [], activeId: null };

class AccountsStore {
  accounts = $state<AccountProfile[]>(initialAccounts.accounts);
  activeAccountId = $state<string | null>(initialAccounts.activeId);
  isLoading = $state(false);
  error = $state<string | null>(null);

  activeAccount = $derived(
    this.accounts.find((a) => a.id === this.activeAccountId) ?? null
  );

  constructor() {
    if (typeof window !== 'undefined') {
      this.refresh();
      this.refreshActive();
      this.listenEvents();
    }
  }

  async refreshActive(): Promise<AccountProfile | null> {
    try {
      const updated = await invoke<AccountProfile | null>('refresh_active_account');
      if (updated) {
        await this.refresh();
      }
      return updated;
    } catch {
      return null;
    }
  }

  async refresh() {
    try {
      this.isLoading = true;
      this.error = null;
      const state = await invoke<MultiAccountState>('get_accounts_state');
      this.accounts = state.accounts;
      this.activeAccountId = state.active_account_id ?? null;
      try {
        localStorage.setItem(
          'noctilun_accounts_cache',
          JSON.stringify({ accounts: this.accounts, activeId: this.activeAccountId })
        );
      } catch {}
    } catch (e: any) {
      console.warn('Failed to load accounts state:', e);
      this.error = String(e);
    } finally {
      this.isLoading = false;
    }
  }

  async login(goldenKey: string): Promise<AccountProfile> {
    try {
      this.isLoading = true;
      this.error = null;
      const profile = await invoke<AccountProfile>('login_account', { goldenKey });
      await this.refresh();
      return profile;
    } catch (e: any) {
      const msg = typeof e === 'string' ? e : e?.message ?? 'Ошибка авторизации';
      this.error = msg;
      throw new Error(msg);
    } finally {
      this.isLoading = false;
    }
  }

  async startBrowserLogin(): Promise<BrowserAuthSessionInfo> {
    try {
      this.isLoading = true;
      this.error = null;
      const session = await invoke<BrowserAuthSessionInfo>('start_browser_login');
      return session;
    } catch (e: any) {
      const msg = typeof e === 'string' ? e : e?.message ?? 'Ошибка запуска браузерного входа';
      this.error = msg;
      throw new Error(msg);
    } finally {
      this.isLoading = false;
    }
  }

  async cancelBrowserLogin(): Promise<void> {
    try {
      await invoke('cancel_browser_login');
    } catch {}
  }

  async setActive(accountId: string) {
    try {
      await invoke('set_active_account', { accountId });
      this.activeAccountId = accountId;
    } catch (e: any) {
      this.error = String(e);
      throw e;
    }
  }

  async remove(accountId: string) {
    try {
      await invoke('remove_account', { accountId });
      await this.refresh();
    } catch (e: any) {
      this.error = String(e);
      throw e;
    }
  }

  private async listenEvents() {
    try {
      await listen('account://updated', () => this.refresh());
      await listen('auth://browser_login_success', () => this.refresh());
      await listen('account://active_changed', (ev) => {
        this.activeAccountId = ev.payload as string;
      });
      await listen('account://removed', () => this.refresh());
    } catch (e) {
      // In non-Tauri browser dev mode, ignore
    }
  }
}

export const accountsStore = new AccountsStore();
