<script lang="ts">
  import Dialog from './Dialog.svelte';
  import PrimaryButton from './PrimaryButton.svelte';
  import SecondaryButton from './SecondaryButton.svelte';
  import { accountsStore } from '../lib/accounts.svelte';
  import { toastStore } from '../lib/toast.svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import {
    Globe,
    KeyRound,
    ShieldCheck,
    Eye,
    EyeOff,
    AlertCircle,
    CheckCircle2,
    ClipboardPaste,
    ExternalLink,
    X,
  } from '@lucide/svelte';

  let { open = $bindable(false) }: { open?: boolean } = $props();

  let activeTab = $state<'webview' | 'manual'>('webview');
  let goldenKey = $state('');
  let showKey = $state(false);
  let isSubmitting = $state(false);
  let errorMessage = $state<string | null>(null);

  // WebView login state
  let isLoginWindowOpen = $state(false);
  let browserAuthSuccess = $state<string | null>(null);

  $effect(() => {
    let unlistenSuccess: (() => void) | null = null;
    let unlistenClosed: (() => void) | null = null;
    if (open) {
      listen('auth://browser_login_success', (ev: any) => {
        const username = ev.payload?.username || 'пользователь';
        browserAuthSuccess = username;
        isLoginWindowOpen = false;
        toastStore.success(`Аккаунт ${username} успешно подключен!`, 'Авторизация');
        setTimeout(() => {
          open = false;
          resetState();
        }, 1200);
      }).then((un) => {
        unlistenSuccess = un;
      });

      listen('auth://browser_login_closed', () => {
        isLoginWindowOpen = false;
      }).then((un) => {
        unlistenClosed = un;
      });
    }

    return () => {
      if (unlistenSuccess) unlistenSuccess();
      if (unlistenClosed) unlistenClosed();
    };
  });

  function resetState() {
    goldenKey = '';
    showKey = false;
    isSubmitting = false;
    errorMessage = null;
    isLoginWindowOpen = false;
    browserAuthSuccess = null;
  }

  async function handleOpenLoginWindow() {
    try {
      errorMessage = null;
      isLoginWindowOpen = true;
      await invoke('open_funpay_login_window');
    } catch (e: any) {
      isLoginWindowOpen = false;
      errorMessage = typeof e === 'string' ? e : e?.message || 'Ошибка открытия окна входа';
    }
  }

  async function handleCloseLoginWindow() {
    try {
      await invoke('close_funpay_login_window');
    } catch {}
    isLoginWindowOpen = false;
  }

  async function handlePasteFromClipboard() {
    try {
      const text = await navigator.clipboard.readText();
      const trimmed = text.trim();
      if (trimmed) {
        goldenKey = trimmed;
        toastStore.info('Ключ вставлен из буфера обмена');
      }
    } catch {
      toastStore.warning('Не удалось прочитать буфер обмена');
    }
  }

  async function handleManualLogin() {
    if (!goldenKey.trim()) {
      errorMessage = 'Введите golden_key из cookies FunPay';
      return;
    }

    try {
      isSubmitting = true;
      errorMessage = null;
      const profile = await accountsStore.login(goldenKey);
      toastStore.success(`Аккаунт ${profile.username} успешно подключен!`, 'Авторизация');
      open = false;
      resetState();
    } catch (e: any) {
      errorMessage = typeof e === 'string' ? e : e?.message || 'Ошибка подключения к FunPay';
    } finally {
      isSubmitting = false;
    }
  }

  function handleCancel() {
    if (isLoginWindowOpen) {
      handleCloseLoginWindow();
    }
    open = false;
    resetState();
  }
</script>

<Dialog bind:open title="Подключение аккаунта FunPay">
  <div class="login-modal-body">
    <!-- Tab Switcher -->
    <div class="modal-tab-bar" role="tablist">
      <button
        type="button"
        class="modal-tab-btn"
        class:is-active={activeTab === 'webview'}
        onclick={() => (activeTab = 'webview')}
      >
        <Globe size={14} />
        <span>Окно входа FunPay</span>
        <span class="rec-badge">В 1 клик</span>
      </button>

      <button
        type="button"
        class="modal-tab-btn"
        class:is-active={activeTab === 'manual'}
        onclick={() => (activeTab = 'manual')}
      >
        <KeyRound size={14} />
        <span>Ввести golden_key вручную</span>
      </button>
    </div>

    <!-- Security Guarantee Badge -->
    <div class="security-banner">
      <ShieldCheck size={18} class="security-icon" />
      <div class="security-text">
        <span class="security-title">Безопасное хранение данных (Windows DPAPI)</span>
        <span class="security-desc">
          Ключи шифруются системным криптопровайдером Windows Credential Manager и привязаны к вашей учётной записи Windows.
        </span>
      </div>
    </div>

    {#if errorMessage}
      <div class="error-banner">
        <AlertCircle size={15} class="error-icon" />
        <span>{errorMessage}</span>
      </div>
    {/if}

    {#if activeTab === 'webview'}
      <!-- TAB 1: WebView Automatic Login -->
      <div class="browser-flow-box">
        {#if browserAuthSuccess}
          <div class="auth-success-card">
            <CheckCircle2 size={36} class="success-icon" />
            <h3 class="success-title">Авторизация успешна!</h3>
            <p class="success-sub">Аккаунт <b>{browserAuthSuccess}</b> привязан к Noctilun.</p>
          </div>
        {:else if isLoginWindowOpen}
          <!-- Waiting for login inside the popup window -->
          <div class="waiting-box">
            <div class="pulse-indicator-row">
              <span class="pulse-ring"></span>
              <span class="waiting-title">Окно авторизации открыто</span>
            </div>

            <p class="waiting-desc">
              Войдите в свой аккаунт FunPay в открывшемся окне. Как только авторизация завершится, окно закроется автоматически, а данные сохранятся в Noctilun.
            </p>

            <div class="actions-row">
              <SecondaryButton onclick={handleCloseLoginWindow}>
                <X size={14} />
                <span>Закрыть окно входа</span>
              </SecondaryButton>
            </div>
          </div>
        {:else}
          <!-- Initial Call to Action -->
          <div class="browser-intro-card">
            <p class="intro-desc">
              Откроется защищенное окно с официальной страницей входа FunPay. Вы сможете войти через логин, пароль, Google или соцсети. Приложение само перехватит сессию и закроет окно.
            </p>

            <PrimaryButton onclick={handleOpenLoginWindow}>
              <Globe size={15} />
              <span>Открыть окно входа FunPay</span>
            </PrimaryButton>
          </div>
        {/if}
      </div>
    {:else}
      <!-- TAB 2: Manual Key Entry -->
      <div class="input-group">
        <div class="input-header-row">
          <label for="golden-key-input" class="input-label">
            <span>Ключ авторизации (golden_key)</span>
          </label>
          <button type="button" class="paste-text-btn" onclick={handlePasteFromClipboard}>
            <ClipboardPaste size={12} />
            <span>Вставить из буфера</span>
          </button>
        </div>

        <div class="key-input-wrap">
          <KeyRound size={15} class="field-icon" />
          <input
            id="golden-key-input"
            type={showKey ? 'text' : 'password'}
            bind:value={goldenKey}
            placeholder="Вставьте 32-значный golden_key..."
            class="key-input"
            autocomplete="off"
            spellcheck="false"
          />
          <button
            type="button"
            class="visibility-toggle"
            onclick={() => (showKey = !showKey)}
            title={showKey ? 'Скрыть ключ' : 'Показать ключ'}
          >
            {#if showKey}
              <EyeOff size={14} />
            {:else}
              <Eye size={14} />
            {/if}
          </button>
        </div>
        <span class="helper-hint">
          Значение cookie с именем <code>golden_key</code> из cookies сайта funpay.com (32 символа).
        </span>
      </div>
    {/if}
  </div>

  {#snippet footer()}
    <SecondaryButton onclick={handleCancel}>Отмена</SecondaryButton>
    {#if activeTab === 'manual'}
      <PrimaryButton onclick={handleManualLogin} loading={isSubmitting} disabled={isSubmitting}>
        {isSubmitting ? 'Проверка...' : 'Войти в аккаунт'}
      </PrimaryButton>
    {/if}
  {/snippet}
</Dialog>

<style>
  .login-modal-body {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding-top: 4px;
  }

  .modal-tab-bar {
    display: flex;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    padding: 3px;
    gap: 4px;
  }

  .modal-tab-btn {
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 8px 12px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-secondary);
    background: transparent;
    border: 1px solid transparent;
    border-radius: var(--radius-xs);
    cursor: pointer;
    transition: background 0.15s, color 0.15s;
  }

  .modal-tab-btn:hover {
    color: var(--text-primary);
  }

  .modal-tab-btn.is-active {
    background: var(--bg-card);
    color: var(--text-primary);
    border-color: var(--border-divider);
    box-shadow: var(--shadow-sm);
  }

  .rec-badge {
    font-size: 10px;
    font-weight: 600;
    padding: 1px 5px;
    border-radius: var(--radius-xs);
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
    border: 1px solid var(--color-accent-border);
  }

  .security-banner {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 12px;
    background: var(--color-success-subtle);
    border: 1px solid color-mix(in srgb, var(--color-success) 24%, transparent);
    border-radius: var(--radius-sm);
  }

  .security-icon {
    color: var(--color-success);
    flex-shrink: 0;
    margin-top: 1px;
  }

  .security-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .security-title {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--color-success);
  }

  .security-desc {
    font-size: 11px;
    color: var(--text-muted);
    line-height: 1.4;
  }

  .error-banner {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 10px 14px;
    background: var(--color-danger-subtle);
    border: 1px solid color-mix(in srgb, var(--color-danger) 28%, transparent);
    border-radius: var(--radius-xs);
    color: var(--color-danger);
    font-size: 12.5px;
  }

  .error-icon {
    flex-shrink: 0;
  }

  .browser-flow-box {
    display: flex;
    flex-direction: column;
  }

  .browser-intro-card {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 20px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    text-align: center;
    align-items: center;
  }

  .intro-desc {
    font-size: 12.5px;
    color: var(--text-secondary);
    line-height: 1.5;
    max-width: 440px;
  }

  .waiting-box {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 20px;
    background: var(--color-accent-surface);
    border: 1px solid var(--color-accent-border);
    border-radius: var(--radius-sm);
    align-items: center;
    text-align: center;
  }

  .pulse-indicator-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .pulse-ring {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--color-accent);
    box-shadow: 0 0 0 0 var(--color-accent-subtle);
    animation: pulseRing 1.8s infinite;
  }

  @keyframes pulseRing {
    0% {
      transform: scale(0.95);
      box-shadow: 0 0 0 0 var(--color-accent-border);
    }
    70% {
      transform: scale(1);
      box-shadow: 0 0 0 10px transparent;
    }
    100% {
      transform: scale(0.95);
      box-shadow: 0 0 0 0 transparent;
    }
  }

  .waiting-title {
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .waiting-desc {
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.45;
    max-width: 420px;
  }

  .actions-row {
    display: flex;
    justify-content: center;
    margin-top: 4px;
  }

  .auth-success-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 28px 20px;
    background: var(--color-success-subtle);
    border: 1px solid color-mix(in srgb, var(--color-success) 25%, transparent);
    border-radius: var(--radius-sm);
    text-align: center;
  }

  .success-icon {
    color: var(--color-success);
  }

  .success-title {
    font-size: 16px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .success-sub {
    font-size: 13px;
    color: var(--text-secondary);
  }

  .input-group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .input-header-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .input-label {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .paste-text-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    background: transparent;
    border: none;
    color: var(--color-accent-text);
    font-size: 11.5px;
    cursor: pointer;
    padding: 2px 6px;
    border-radius: 4px;
    transition: background 0.12s, color 0.12s;
  }

  .paste-text-btn:hover {
    background: var(--color-accent-subtle);
    color: var(--color-accent-hover);
  }

  .key-input-wrap {
    position: relative;
    display: flex;
    align-items: center;
  }

  .field-icon {
    position: absolute;
    left: 12px;
    color: var(--text-muted);
    pointer-events: none;
  }

  .key-input {
    width: 100%;
    padding: 9px 38px 9px 36px;
    background: var(--bg-input);
    border: 1px solid var(--border-divider);
    border-radius: var(--radius-xs);
    color: var(--text-primary);
    font-size: 12.5px;
    font-family: var(--font-mono);
    outline: none;
    transition: border-color 0.15s, box-shadow 0.15s;
  }

  .key-input:focus {
    border-color: var(--color-accent);
    box-shadow: var(--shadow-focus);
  }

  .visibility-toggle {
    position: absolute;
    right: 10px;
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 4px;
    border-radius: 4px;
  }

  .visibility-toggle:hover {
    color: var(--text-primary);
  }

  .helper-hint {
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .helper-hint code {
    background: var(--bg-code);
    border: 1px solid var(--border-code);
    padding: 1px 4px;
    border-radius: 4px;
    font-family: var(--font-mono);
    color: var(--text-code);
  }
</style>
