<script lang="ts">
  import { onDestroy } from 'svelte';
  import {
    ChevronLeft,
    ChevronRight,
    Check,
    Cpu,
    Bot,
    Server,
    RefreshCw,
    Globe,
    Sparkles,
    MessageSquare,
    ShieldCheck,
    Loader2,
  } from '@lucide/svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { accountsStore } from '../lib/accounts.svelte';
  import { aiBridge, type AiProvider } from '../lib/ai-bridge';
  import { toastStore } from '../lib/toast.svelte';
  import firstFrameImg from '../assets/FirstFrameOnboarding.png';
  import secondFrameImg from '../assets/SecondFrameOnboarding.png';
  import thirdFrameImg from '../assets/ThirdFrameOnboarding.png';

  let {
    isOpen = $bindable(false),
    onComplete,
    onStartTour,
  }: {
    isOpen: boolean;
    onComplete?: () => void;
    onStartTour?: () => void;
  } = $props();

  let currentStep = $state(1);
  const totalSteps = 3;

  // Step 1: FunPay Account (WebView2 + manual golden_key fallback)
  let goldenKeyInput = $state('');
  let isBrowserLoginActive = $state(false);
  let isLoggingInKey = $state(false);
  let browserLoggedInUser = $state<string | null>(null);
  let unlistenSuccess: UnlistenFn | null = null;
  let unlistenClosed: UnlistenFn | null = null;

  const isAccountConnected = $derived(
    Boolean(browserLoggedInUser || accountsStore.activeAccount)
  );
  const canProceedStep1 = $derived(
    isAccountConnected || goldenKeyInput.trim().length >= 8
  );

  // Step 2: Local AI Provider
  let selectedProvider = $state<AiProvider>('lm-studio');
  let customEndpoint = $state('http://localhost:1234/v1');
  let isScanningServers = $state(false);
  let detectedServers = $state<Record<string, { online: boolean; count: number }>>({});

  const stepImages = [firstFrameImg, secondFrameImg, thirdFrameImg];

  function cleanupBrowserListeners() {
    if (unlistenSuccess) {
      unlistenSuccess();
      unlistenSuccess = null;
    }
    if (unlistenClosed) {
      unlistenClosed();
      unlistenClosed = null;
    }
  }

  $effect(() => {
    if (isOpen) {
      currentStep = 1;
      isBrowserLoginActive = false;
      browserLoggedInUser = accountsStore.activeAccount?.username ?? null;
    } else {
      cleanupBrowserListeners();
      isBrowserLoginActive = false;
    }
  });

  onDestroy(() => {
    cleanupBrowserListeners();
  });

  async function handleWebViewLogin() {
    if (isBrowserLoginActive) {
      try {
        await invoke('close_funpay_login_window');
      } catch {}
      isBrowserLoginActive = false;
      cleanupBrowserListeners();
      return;
    }

    isBrowserLoginActive = true;
    cleanupBrowserListeners();

    try {
      unlistenSuccess = await listen<{ username?: string }>('auth://browser_login_success', async (ev) => {
        const username = ev.payload?.username || 'Аккаунт FunPay';
        browserLoggedInUser = username;
        isBrowserLoginActive = false;
        cleanupBrowserListeners();
        try {
          await accountsStore.refresh();
        } catch {}
        toastStore.success(`Вход выполнен: ${username}`, 'FunPay подключён');
      });

      unlistenClosed = await listen('auth://browser_login_closed', () => {
        isBrowserLoginActive = false;
        cleanupBrowserListeners();
      });

      await invoke('open_funpay_login_window');
    } catch (err) {
      isBrowserLoginActive = false;
      cleanupBrowserListeners();
      toastStore.error('Не удалось открыть окно входа: ' + String(err), 'Ошибка WebView2');
    }
  }

  async function scanAiServers() {
    isScanningServers = true;
    try {
      const results = await aiBridge.scanAllServers();
      const map: Record<string, { online: boolean; count: number }> = {};
      for (const r of results) {
        map[r.provider] = { online: r.online, count: r.models.length };
        if (r.online && !detectedServers[selectedProvider]?.online) {
          selectedProvider = r.provider;
          customEndpoint = r.endpoint;
        }
      }
      detectedServers = map;
    } catch {} finally {
      isScanningServers = false;
    }
  }

  function handleProviderSelect(prov: AiProvider, defaultUrl: string) {
    selectedProvider = prov;
    customEndpoint = defaultUrl;
  }

  async function handleNext() {
    if (currentStep === 1) {
      if (!canProceedStep1 || isLoggingInKey) return;
      if (!isAccountConnected && goldenKeyInput.trim()) {
        isLoggingInKey = true;
        try {
          await accountsStore.login(goldenKeyInput.trim());
          browserLoggedInUser = accountsStore.activeAccount?.username || 'Аккаунт подключён';
          goldenKeyInput = '';
          toastStore.success(`Вход выполнен: ${browserLoggedInUser}`, 'FunPay подключён');
        } catch (err) {
          toastStore.error('Неверный ключ или ошибка входа: ' + String(err), 'Ошибка FunPay');
          isLoggingInKey = false;
          return;
        }
        isLoggingInKey = false;
      }
    }

    if (currentStep < totalSteps) {
      currentStep += 1;
      if (currentStep === 2 && Object.keys(detectedServers).length === 0) {
        scanAiServers();
      }
    }
  }

  function handleBack() {
    if (currentStep > 1) {
      currentStep -= 1;
    }
  }

  function persistSetup() {
    if (!isAccountConnected && goldenKeyInput.trim()) {
      accountsStore.login(goldenKeyInput.trim()).catch((err) => {
        toastStore.error('Не удалось авторизоваться: ' + String(err), 'Ошибка FunPay');
      });
    }

    aiBridge.saveConfig({
      provider: selectedProvider,
      endpoint: customEndpoint.trim(),
    });

    try {
      localStorage.setItem('noctilun_onboarding_completed', 'true');
    } catch {}
  }

  function finishSetup(startTour: boolean) {
    cleanupBrowserListeners();
    persistSetup();
    isOpen = false;
    if (startTour) {
      onStartTour?.();
    } else {
      toastStore.success('Noctilun готов к работе!', 'Настройка завершена');
    }
    onComplete?.();
  }
</script>

{#if isOpen}
  <div class="onboarding-overlay" role="dialog" aria-modal="true" aria-label="Первичная настройка Noctilun">
    <div class="onboarding-card">
      <!-- Left Panel: Controls & Inputs -->
      <div class="step-panel-left">
        <div class="left-top-group">
          <div class="brand-row">
            <div class="brand-badge-icon">
              <span class="brand-logo-accent" aria-hidden="true"></span>
            </div>
            <span class="brand-badge-text">Noctilun</span>
          </div>

          <h1 class="step-title">
            {#if currentStep === 1}
              Вход в Аккаунт
            {:else if currentStep === 2}
              Локальный ИИ и агенты
            {:else}
              Добро пожаловать
            {/if}
          </h1>

          <p class="step-subtitle">
            {#if currentStep === 1}
              Войдите в профиль FunPay через встроенный браузер или вставьте ключ сессии вручную.
            {:else if currentStep === 2}
              Выберите локальный сервер нейросетей для генерации умных ответов и анализа диалогов.
            {:else}
              Всё настроено. Вы можете пройти короткое интерактивное обучение по интерфейсу или сразу начать работу.
            {/if}
          </p>

          <!-- Stepper Progress Bar -->
          <div class="stepper-bar">
            {#each [1, 2, 3] as step}
              <div class="step-track">
                <div
                  class="step-progress"
                  style="width: {step <= currentStep ? '100%' : '0%'};"
                ></div>
              </div>
            {/each}
          </div>

          <!-- Step 1 Body: WebView2 Login + Golden Key -->
          {#if currentStep === 1}
            <div class="step-body">
              <button
                type="button"
                class="webview-login-btn"
                class:is-waiting={isBrowserLoginActive}
                onclick={handleWebViewLogin}
              >
                {#if isBrowserLoginActive}
                  <Loader2 size={16} class="spinning" />
                  <span>Ожидание входа... (нажмите для отмены)</span>
                {:else}
                  <Globe size={16} />
                  <span>Вход через Funpay</span>
                {/if}
              </button>

              {#if browserLoggedInUser}
                <div class="connected-account-pill">
                  <Check size={14} />
                  <span>Подключён аккаунт: <strong>{browserLoggedInUser}</strong></span>
                </div>
              {/if}

              <div class="or-divider">
                <span>или вручную</span>
              </div>

              <div class="field-block">
                <label class="field-label" for="golden-key-input">Ключ авторизации (golden_key)</label>
                <input
                  id="golden-key-input"
                  type="password"
                  bind:value={goldenKeyInput}
                  placeholder="Вставьте значение cookie golden_key..."
                  class="minimal-input"
                />
                <span class="field-helper">
                  Для перехода ко второму шагу необходимо войти в аккаунт FunPay. Ключ шифруется через Windows DPAPI.
                </span>
              </div>
            </div>
          {/if}

          <!-- Step 2 Body: AI Provider Selection (fits without scroll) -->
          {#if currentStep === 2}
            <div class="step-body step-body-compact">
              <div class="field-block">
                <div class="field-header-row">
                  <span class="field-label">Локальный ИИ-сервер</span>
                  <button
                    type="button"
                    class="scan-action-link"
                    onclick={scanAiServers}
                    disabled={isScanningServers}
                  >
                    <RefreshCw size={11} class={isScanningServers ? 'spinning' : ''} />
                    <span>{isScanningServers ? 'Сканирование...' : 'Проверить серверы'}</span>
                  </button>
                </div>

                <div class="providers-list-grid">
                  <button
                    type="button"
                    class="provider-card-btn"
                    class:is-active={selectedProvider === 'lm-studio'}
                    onclick={() => handleProviderSelect('lm-studio', 'http://localhost:1234/v1')}
                  >
                    <div class="prov-info-col">
                      <div class="prov-name-row">
                        <Cpu size={14} class="prov-icon" />
                        <span class="prov-title">LM Studio</span>
                        {#if detectedServers['lm-studio']?.online}
                          <span class="online-tag">В сети ({detectedServers['lm-studio'].count})</span>
                        {/if}
                      </div>
                      <span class="prov-hint">localhost:1234 • OpenAI-совместимый API</span>
                    </div>
                    {#if selectedProvider === 'lm-studio'}
                      <Check size={14} class="prov-check" />
                    {/if}
                  </button>

                  <button
                    type="button"
                    class="provider-card-btn"
                    class:is-active={selectedProvider === 'ollama'}
                    onclick={() => handleProviderSelect('ollama', 'http://localhost:11434')}
                  >
                    <div class="prov-info-col">
                      <div class="prov-name-row">
                        <Server size={14} class="prov-icon" />
                        <span class="prov-title">Ollama</span>
                        {#if detectedServers['ollama']?.online}
                          <span class="online-tag">В сети ({detectedServers['ollama'].count})</span>
                        {/if}
                      </div>
                      <span class="prov-hint">localhost:11434 • DeepSeek R1 / Qwen 2.5</span>
                    </div>
                    {#if selectedProvider === 'ollama'}
                      <Check size={14} class="prov-check" />
                    {/if}
                  </button>

                  <button
                    type="button"
                    class="provider-card-btn"
                    class:is-active={selectedProvider === 'bionic'}
                    onclick={() => handleProviderSelect('bionic', 'http://localhost:1337/v1')}
                  >
                    <div class="prov-info-col">
                      <div class="prov-name-row">
                        <Bot size={14} class="prov-icon" />
                        <span class="prov-title">Bionic GPT / LocalAI</span>
                        {#if detectedServers['bionic']?.online}
                          <span class="online-tag">В сети</span>
                        {/if}
                      </div>
                      <span class="prov-hint">localhost:1337 • Корпоративный локальный стек</span>
                    </div>
                    {#if selectedProvider === 'bionic'}
                      <Check size={14} class="prov-check" />
                    {/if}
                  </button>
                </div>
              </div>

              <div class="field-block">
                <label class="field-label" for="endpoint-url">Адрес эндпоинта (URL)</label>
                <input
                  id="endpoint-url"
                  type="text"
                  bind:value={customEndpoint}
                  placeholder="http://localhost:1234/v1"
                  class="minimal-input"
                />
              </div>
            </div>
          {/if}

          <!-- Step 3 Body: Welcome -->
          {#if currentStep === 3}
            <div class="step-body">
              <div class="welcome-highlights">
                <div class="welcome-item">
                  <div class="welcome-item-icon">
                    <MessageSquare size={15} />
                  </div>
                  <div class="welcome-item-text">
                    <span class="welcome-item-title">Умные диалоги и заказы</span>
                    <span class="welcome-item-desc">Заметки о клиентах, быстрые ответы и история сделок в одном окне</span>
                  </div>
                </div>

                <div class="welcome-item">
                  <div class="welcome-item-icon">
                    <Cpu size={15} />
                  </div>
                  <div class="welcome-item-text">
                    <span class="welcome-item-title">Локальный ИИ-ассистент</span>
                    <span class="welcome-item-desc">Работает на вашем ПК без отправки переписок на внешние серверы</span>
                  </div>
                </div>

                <div class="welcome-item">
                  <div class="welcome-item-icon">
                    <ShieldCheck size={15} />
                  </div>
                  <div class="welcome-item-text">
                    <span class="welcome-item-title">Безопасные плагины</span>
                    <span class="welcome-item-desc">Изолированная песочница QuickJS и защита ключей через DPAPI</span>
                  </div>
                </div>
              </div>
            </div>
          {/if}
        </div>

        <!-- Navigation Actions -->
        <div class="step-actions-footer">
          {#if currentStep > 1}
            <button
              type="button"
              class="nav-back-btn"
              onclick={handleBack}
              title="Назад"
              aria-label="Назад"
            >
              <ChevronLeft size={16} />
            </button>
          {/if}

          {#if currentStep < totalSteps}
            <button
              type="button"
              class="nav-next-btn"
              disabled={(currentStep === 1 && !canProceedStep1) || isLoggingInKey}
              onclick={handleNext}
            >
              {#if isLoggingInKey}
                <Loader2 size={15} class="spinning" />
                <span>Проверка ключа...</span>
              {:else}
                <span>Продолжить</span>
                <ChevronRight size={15} />
              {/if}
            </button>
          {:else}
            <button
              type="button"
              class="nav-secondary-btn"
              onclick={() => finishSetup(false)}
            >
              <span>Начать работу</span>
            </button>
            <button
              type="button"
              class="nav-next-btn nav-tour-btn"
              onclick={() => finishSetup(true)}
            >
              <Sparkles size={15} />
              <span>Пройти обучение</span>
            </button>
          {/if}
        </div>
      </div>

      <!-- Right Panel: Per-Step Visual Artwork -->
      <div class="step-panel-right">
        <div class="visual-stage">
          {#each stepImages as src, idx}
            <img
              {src}
              alt={`Noctilun шаг ${idx + 1}`}
              class="step-artwork-img"
              class:is-visible={currentStep === idx + 1}
            />
          {/each}
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .onboarding-overlay {
    position: fixed;
    inset: 0;
    z-index: 9999;
    background: var(--bg-backdrop);
    backdrop-filter: blur(14px);
    -webkit-backdrop-filter: blur(14px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
    animation: overlayFadeIn 240ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  @keyframes overlayFadeIn {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  .onboarding-card {
    position: relative;
    width: 100%;
    max-width: 920px;
    height: 556px;
    border-radius: 24px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    box-shadow: var(--shadow-popup);
    display: flex;
    overflow: hidden;
  }

  /* Left Panel */
  .step-panel-left {
    flex: 1.25;
    padding: 30px 36px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    background: var(--bg-card);
    border-right: 1px solid var(--border-subtle);
    overflow: hidden;
  }

  .left-top-group {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .brand-row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
  }

  .brand-badge-icon {
    width: 26px;
    height: 26px;
    border-radius: 8px;
    background: var(--color-accent-subtle);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .brand-logo-accent {
    width: 17px;
    height: 17px;
    display: block;
    pointer-events: none;
    background-color: var(--color-accent, #007aff);
    -webkit-mask-image: url('/DarkLogo2K.png');
    mask-image: url('/DarkLogo2K.png');
    -webkit-mask-size: contain;
    mask-size: contain;
    -webkit-mask-repeat: no-repeat;
    mask-repeat: no-repeat;
    -webkit-mask-position: center;
    mask-position: center;
  }

  .brand-badge-text {
    font-size: 11.5px;
    font-weight: 600;
    letter-spacing: 0.02em;
    color: var(--text-muted);
  }

  .step-title {
    font-size: 22px;
    font-weight: 600;
    color: var(--text-primary);
    margin: 4px 0 6px 0;
    letter-spacing: -0.015em;
  }

  .step-subtitle {
    font-size: 12.5px;
    color: var(--text-secondary);
    line-height: 1.42;
    margin: 0 0 14px 0;
  }

  .stepper-bar {
    display: flex;
    gap: 6px;
    margin-bottom: 18px;
  }

  .step-track {
    flex: 1;
    height: 3px;
    border-radius: 2px;
    background: var(--border-divider);
    overflow: hidden;
  }

  .step-progress {
    height: 100%;
    background: var(--color-accent);
    transition: width 260ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .step-body {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .step-body-compact {
    gap: 10px;
  }

  .webview-login-btn {
    width: 100%;
    height: 40px;
    border-radius: 10px;
    background: var(--color-accent-subtle);
    border: 1px solid var(--color-accent-border);
    color: var(--color-accent-text);
    font-size: 13px;
    font-weight: 600;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    cursor: pointer;
    transition: background 0.16s ease, border-color 0.16s ease, transform 0.14s ease;
  }

  .webview-login-btn:hover {
    background: color-mix(in srgb, var(--color-accent) 18%, transparent);
    transform: translateY(-1px);
  }

  .webview-login-btn.is-waiting {
    background: var(--bg-surface);
    border-color: var(--border-hover);
    color: var(--text-secondary);
  }

  .connected-account-pill {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 7px 11px;
    border-radius: 9px;
    background: var(--color-success-subtle);
    color: var(--color-success);
    font-size: 12px;
  }

  .or-divider {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--text-muted);
    font-size: 11px;
    margin: 2px 0;
  }

  .or-divider::before,
  .or-divider::after {
    content: '';
    flex: 1;
    height: 1px;
    background: var(--border-subtle);
  }

  .field-block {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .field-header-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .field-label {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-secondary);
  }

  .scan-action-link {
    background: transparent;
    border: none;
    color: var(--color-accent-text);
    font-size: 11px;
    cursor: pointer;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0;
  }

  .scan-action-link:hover {
    text-decoration: underline;
  }

  .minimal-input {
    width: 100%;
    background: var(--bg-input);
    border: 1px solid var(--border-divider);
    border-radius: var(--radius-sm);
    padding: 8px 12px;
    font-size: 13px;
    color: var(--text-primary);
    outline: none;
    transition: border-color 0.16s ease, box-shadow 0.16s ease;
  }

  .minimal-input:focus {
    border-color: var(--color-accent);
    box-shadow: var(--shadow-focus);
  }

  .field-helper {
    font-size: 11px;
    color: var(--text-tertiary);
    line-height: 1.38;
  }

  .providers-list-grid {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .provider-card-btn {
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: 10px;
    padding: 7px 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    cursor: pointer;
    text-align: left;
    transition: background 0.16s ease, border-color 0.16s ease;
  }

  .provider-card-btn:hover {
    background: var(--bg-elevated);
    border-color: var(--border-hover);
  }

  .provider-card-btn.is-active {
    background: var(--color-accent-subtle);
    border-color: var(--color-accent-border);
  }

  .prov-info-col {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .prov-name-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  :global(.prov-icon) {
    color: var(--text-secondary);
  }

  .prov-title {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .online-tag {
    font-size: 10px;
    color: var(--color-success);
    background: var(--color-success-subtle);
    padding: 1.5px 6px;
    border-radius: var(--radius-xs);
    font-weight: 500;
  }

  .prov-hint {
    font-size: 11px;
    color: var(--text-tertiary);
  }

  :global(.prov-check) {
    color: var(--color-accent-text);
  }

  /* Step 3 Welcome highlights */
  .welcome-highlights {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .welcome-item {
    display: flex;
    align-items: flex-start;
    gap: 11px;
    padding: 10px 12px;
    border-radius: 11px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
  }

  .welcome-item-icon {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .welcome-item-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .welcome-item-title {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .welcome-item-desc {
    font-size: 11px;
    color: var(--text-tertiary);
    line-height: 1.35;
  }

  /* Actions Footer */
  .step-actions-footer {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--border-subtle);
  }

  .nav-back-btn {
    width: 38px;
    height: 38px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    color: var(--text-primary);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
    transition: background 0.16s ease;
  }

  .nav-back-btn:hover {
    background: var(--bg-elevated);
  }

  .nav-secondary-btn {
    height: 38px;
    padding: 0 14px;
    border-radius: 10px;
    background: transparent;
    border: 1px solid var(--border-divider);
    color: var(--text-secondary);
    font-size: 12.5px;
    font-weight: 500;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background 0.16s ease, color 0.16s ease, border-color 0.16s ease;
  }

  .nav-secondary-btn:hover {
    background: var(--bg-surface);
    color: var(--text-primary);
    border-color: var(--border-hover);
  }

  .nav-next-btn {
    flex: 1;
    height: 38px;
    border-radius: 10px;
    background: var(--color-accent);
    color: #ffffff;
    border: none;
    font-size: 13px;
    font-weight: 600;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    cursor: pointer;
    box-shadow: var(--shadow-sm);
    transition: background 0.16s ease, transform 0.14s ease;
  }

  .nav-next-btn:hover:not(:disabled) {
    background: var(--color-accent-hover);
    transform: translateY(-1px);
  }

  .nav-next-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
    box-shadow: none;
  }

  /* Right Panel */
  .step-panel-right {
    flex: 1;
    background: var(--bg-sidebar);
    padding: 18px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .visual-stage {
    position: relative;
    width: 100%;
    height: 100%;
    border-radius: 16px;
    overflow: hidden;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
  }

  .step-artwork-img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0;
    transform: scale(1.03);
    pointer-events: none;
    transition:
      opacity 320ms cubic-bezier(0.22, 1, 0.36, 1),
      transform 420ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .step-artwork-img.is-visible {
    opacity: 1;
    transform: scale(1);
  }

  :global(.spinning) {
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
</style>
