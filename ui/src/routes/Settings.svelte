<script lang="ts">
  import { onMount } from 'svelte';
  import Card from '../components/Card.svelte';
  import Badge from '../components/Badge.svelte';
  import Toggle from '../components/Toggle.svelte';
  import SecondaryButton from '../components/SecondaryButton.svelte';
  import McpHubModal from '../components/McpHubModal.svelte';
  import { settingsStore } from '../lib/settings.svelte';
  import { updaterStore } from '../lib/updater.svelte';
  import {
    aiBridge,
    AI_PROVIDER_PRESETS,
    buildConnectionSignature,
    buildFullVerifiedSignature,
    type AiProvider,
    type DiscoveredModel,
  } from '../lib/ai-bridge';
  import { toastStore } from '../lib/toast.svelte';
  import {
    Check,
    CheckCircle2,
    KeyRound,
    Trash2,
    RefreshCw,
    Search,
    Send,
    ShieldCheck,
    Server,
    ArrowRight,
    ChevronDown,
  } from '@lucide/svelte';

  const PROVIDER_DESCRIPTIONS: Record<AiProvider, string> = {
    'lm-studio': 'Программа для запуска ИИ на вашем компьютере',
    ollama: 'Локальный сервис моделей на вашем компьютере',
    bionic: 'Локальный сервер на вашем компьютере',
    jan: 'Локальный клиент Jan',
    localai: 'Домашний сервер моделей',
    openai: 'Модели ChatGPT от OpenAI',
    anthropic: 'Модели Claude от Anthropic',
    gemini: 'Модели Gemini от Google',
    openrouter: 'Общий доступ к разным моделям по одному ключу',
    deepseek: 'Облачная модель DeepSeek',
    groq: 'Быстрые облачные ответы Groq',
    'webhook-agent': 'Ваш подключённый помощник по адресу',
    custom: 'Другой совместимый сервис по вашему адресу',
  };

  const REPLY_STYLE_PRESETS = [
    { id: 'strict', label: 'Точный', hint: 'Коротко и строго по делу', temp: 0.15 },
    { id: 'balanced', label: 'Обычный', hint: 'Сбалансированные ответы', temp: 0.4 },
    { id: 'creative', label: 'Свободный', hint: 'Более живые и развёрнутые ответы', temp: 0.75 },
  ] as const;

  let aiConfig = $state(aiBridge.getConfig());
  let selectedCategory = $state<'local' | 'cloud' | 'agent'>(
    AI_PROVIDER_PRESETS.find((p) => p.provider === aiConfig.provider)?.category ?? 'local'
  );

  // Step & verification state
  let activeStep = $state<1 | 2 | 3>(1);
  let showWizardWhenReady = $state(false);
  let endpointTouched = $state(false);
  let verifiedConnSig = $state<string | null>(null);
  let isScanningLocal = $state(false);
  let isTestingAi = $state(false);
  let isScanningAiModels = $state(false);
  let isTestingReply = $state(false);
  let aiTestResult = $state<{ ok?: boolean; latencyMs?: number; error?: string; modelCount?: number } | null>(null);
  let liveReplyCheck = $state<{ ok: boolean; text: string; durationMs?: number; error?: string } | null>(null);
  let availableAiModels = $state<DiscoveredModel[]>([]);

  // Secret API key UI state
  let apiKeyDraft = $state('');
  let hasSavedApiKey = $state(false);
  let requireWriteConfirm = $state(true);

  const currentPreset = $derived(
    AI_PROVIDER_PRESETS.find((p) => p.provider === aiConfig.provider)
  );
  const categoryPresets = $derived(
    AI_PROVIDER_PRESETS.filter((p) => p.category === selectedCategory)
  );
  const currentConnSig = $derived(
    buildConnectionSignature(aiConfig.provider, aiConfig.endpoint || '')
  );
  const currentFullSig = $derived(
    buildFullVerifiedSignature(aiConfig.provider, aiConfig.endpoint || '', aiConfig.model || '')
  );
  const isEndpointValid = $derived(/^https?:\/\/[^\s/$.?#].[^\s]*$/i.test((aiConfig.endpoint || '').trim()));
  const needsKey = $derived(Boolean(currentPreset?.requiresApiKey));
  const allowsOptionalKey = $derived(
    needsKey || aiConfig.provider === 'custom' || aiConfig.provider === 'webhook-agent'
  );

  const step1Done = $derived(Boolean(aiConfig.provider) && isEndpointValid);
  const step2Done = $derived(
    step1Done &&
      (!needsKey || hasSavedApiKey) &&
      (verifiedConnSig === currentConnSig ||
        (Boolean(aiConfig.verifiedSignature) &&
          aiConfig.verifiedSignature!.startsWith(`${currentConnSig}|`)))
  );
  const step3Done = $derived(
    step2Done &&
      (aiConfig.model || '').trim().length > 0 &&
      aiConfig.verifiedSignature === currentFullSig
  );

  const currentStepNumber = $derived(!step1Done ? 1 : !step2Done ? 2 : 3);
  const selectedReplyStyleId = $derived.by(() => {
    const t = aiConfig.temperature ?? 0.3;
    if (t <= 0.25) return 'strict';
    if (t <= 0.55) return 'balanced';
    return 'creative';
  });

  function invalidateVerification(keepConn = false) {
    if (!keepConn) {
      verifiedConnSig = null;
      aiTestResult = null;
      availableAiModels = [];
    }
    liveReplyCheck = null;
    if (aiConfig.verifiedSignature) {
      aiConfig.verifiedSignature = undefined;
      aiBridge.saveConfig({ verifiedSignature: undefined });
    }
  }

  async function refreshKeyVaultStatus() {
    hasSavedApiKey = await aiBridge.hasApiKey(aiConfig.provider);
  }

  async function selectCategory(cat: 'local' | 'cloud' | 'agent') {
    selectedCategory = cat;
    const inCat = AI_PROVIDER_PRESETS.filter((p) => p.category === cat);
    if (inCat.length > 0 && !inCat.some((p) => p.provider === aiConfig.provider)) {
      await selectProviderPreset(inCat[0].provider);
    }
  }

  async function selectProviderPreset(prov: AiProvider) {
    const preset = AI_PROVIDER_PRESETS.find((p) => p.provider === prov);
    if (!preset) return;
    selectedCategory = preset.category;
    aiConfig.provider = prov;
    aiConfig.endpoint = preset.defaultEndpoint;
    aiConfig.model = preset.defaultModel;
    aiConfig.dialect = preset.defaultDialect;
    endpointTouched = false;
    apiKeyDraft = '';
    invalidateVerification(false);
    aiBridge.saveConfig({
      provider: prov,
      endpoint: preset.defaultEndpoint,
      model: preset.defaultModel,
      dialect: preset.defaultDialect,
      verifiedSignature: undefined,
    });
    await refreshKeyVaultStatus();
  }

  function handleEndpointInput(e: Event) {
    const val = (e.currentTarget as HTMLInputElement).value;
    aiConfig.endpoint = val;
    invalidateVerification(false);
    aiBridge.saveConfig({ endpoint: val, verifiedSignature: undefined });
  }

  async function autoDetectLocalServer() {
    isScanningLocal = true;
    try {
      const results = await aiBridge.scanAllServers();
      const online = results.find((r) => r.online);
      if (!online) {
        toastStore.info('Запущенные программы на компьютере не найдены. Запустите LM Studio или Ollama и повторите.', 'Поиск помощника');
        return;
      }
      const preset = AI_PROVIDER_PRESETS.find((p) => p.provider === online.provider);
      selectedCategory = 'local';
      aiConfig.provider = online.provider;
      aiConfig.endpoint = online.endpoint;
      aiConfig.dialect = preset?.defaultDialect ?? 'auto';
      availableAiModels = online.models;
      if (online.models.length > 0) {
        aiConfig.model = online.models[0].id;
      } else if (preset) {
        aiConfig.model = preset.defaultModel;
      }
      invalidateVerification(true);
      aiBridge.saveConfig({
        provider: aiConfig.provider,
        endpoint: aiConfig.endpoint,
        model: aiConfig.model,
        dialect: aiConfig.dialect,
        verifiedSignature: undefined,
      });
      await refreshKeyVaultStatus();
      verifiedConnSig = buildConnectionSignature(aiConfig.provider, aiConfig.endpoint);
      aiTestResult = {
        ok: true,
        latencyMs: online.latencyMs ?? 0,
        modelCount: online.models.length,
      };
      activeStep = 3;
      toastStore.success(`Найден и подключён ${online.name}`, 'Готово к проверке');
    } finally {
      isScanningLocal = false;
    }
  }

  async function saveApiKeyToVault() {
    const trimmed = apiKeyDraft.trim();
    if (!trimmed) {
      toastStore.error('Вставьте ключ доступа перед сохранением', 'Ключ доступа');
      return;
    }
    try {
      await aiBridge.saveApiKey(aiConfig.provider, trimmed);
      apiKeyDraft = '';
      hasSavedApiKey = true;
      invalidateVerification(false);
      toastStore.success('Ключ доступа сохранён', 'ИИ-помощник');
    } catch (err: any) {
      toastStore.error(String(err), 'Не удалось сохранить ключ');
    }
  }

  async function removeApiKeyFromVault() {
    try {
      await aiBridge.deleteApiKey(aiConfig.provider);
      hasSavedApiKey = false;
      invalidateVerification(false);
      toastStore.info('Ключ доступа удалён', 'ИИ-помощник');
    } catch (err: any) {
      toastStore.error(String(err), 'Ошибка удаления ключа');
    }
  }

  async function testAiConnection() {
    endpointTouched = true;
    if (!step1Done) {
      activeStep = 1;
      toastStore.error('Сначала укажите корректный адрес подключения', 'Шаг 1');
      return;
    }
    if (needsKey && !hasSavedApiKey) {
      toastStore.error('Сначала сохраните ключ доступа', 'Шаг 2');
      return;
    }

    isTestingAi = true;
    aiTestResult = null;
    try {
      const res = await aiBridge.testConnection(aiConfig.provider, aiConfig.endpoint);
      aiTestResult = res;
      if (res.ok) {
        verifiedConnSig = currentConnSig;
        await scanModelsForCurrentEndpoint();
        toastStore.success(`Связь установлена (${res.latencyMs} мс)`, 'Шаг 2 выполнен');
        activeStep = 3;
      } else {
        verifiedConnSig = null;
        toastStore.error(res.error || 'Помощник не отвечает', 'Нет связи');
      }
    } finally {
      isTestingAi = false;
    }
  }

  async function scanModelsForCurrentEndpoint() {
    if (!isEndpointValid) return;
    isScanningAiModels = true;
    try {
      const models = await aiBridge.fetchServerModels(aiConfig.provider, aiConfig.endpoint);
      availableAiModels = models;
      if (models.length > 0 && !models.some((m) => m.id === aiConfig.model)) {
        aiConfig.model = models[0].id;
        aiBridge.saveConfig({ model: models[0].id, verifiedSignature: undefined });
      }
    } catch {
      availableAiModels = [];
    } finally {
      isScanningAiModels = false;
    }
  }

  function handleModelChange(val: string) {
    aiConfig.model = val;
    liveReplyCheck = null;
    aiBridge.saveConfig({ model: val, verifiedSignature: undefined });
    aiConfig.verifiedSignature = undefined;
  }

  function selectReplyStyle(temp: number) {
    aiConfig.temperature = temp;
    aiBridge.saveConfig({ temperature: temp });
  }

  let isMcpHubOpen = $state(false);
  let mcpServersCount = $state(0);
  let mcpToolsCount = $state(0);

  async function refreshMcpSummary() {
    const srvs = await aiBridge.listMcpServers();
    mcpServersCount = srvs.filter((s) => s.enabled).length;
    mcpToolsCount = srvs
      .filter((s) => s.enabled)
      .reduce((acc, s) => acc + s.tools.filter((t) => t.enabled).length, 0);
  }

  $effect(() => {
    void refreshMcpSummary();
  });

  function handleSystemPromptChange(e: Event) {
    const val = (e.currentTarget as HTMLTextAreaElement).value;
    aiConfig.systemPrompt = val;
    aiBridge.saveConfig({ systemPrompt: val });
  }

  function resetSystemPrompt() {
    const def =
      'Ты — встроенный ИИ-ассистент Noctilun по работе с FunPay, анализу заказов, плагинам QuickJS и экосистеме MCP.';
    aiConfig.systemPrompt = def;
    aiBridge.saveConfig({ systemPrompt: def });
    toastStore.info('Инструкция помощника сброшена к стандартной', 'ИИ и MCP');
  }

  async function runFinalReplyCheck() {
    if (!step2Done) {
      activeStep = 2;
      toastStore.error('Сначала подтвердите связь на шаге 2', 'Проверка');
      return;
    }
    if (!(aiConfig.model || '').trim()) {
      toastStore.error('Укажите или выберите модель помощника', 'Шаг 3');
      return;
    }

    isTestingReply = true;
    liveReplyCheck = null;
    try {
      const res = await aiBridge.queryAgent({
        prompt: 'Ответь одним коротким словом на русском: Готов.',
        provider: aiConfig.provider,
        endpoint: aiConfig.endpoint,
        model: aiConfig.model,
        dialect: aiConfig.dialect,
        temperature: 0.1,
        systemPrompt: 'Отвечай максимально кратко на русском языке.',
        enableMcpTools: false,
        timeoutMs: 25000,
      });

      if (res.isFallback || res.error || !res.text?.trim()) {
        const errMsg = res.error || 'Помощник не вернул ответ';
        liveReplyCheck = { ok: false, text: '', error: errMsg };
        toastStore.error(errMsg, 'Проверка не пройдена');
      } else {
        const sig = buildFullVerifiedSignature(aiConfig.provider, aiConfig.endpoint, aiConfig.model);
        aiConfig.verifiedSignature = sig;
        aiBridge.saveConfig({ verifiedSignature: sig });
        liveReplyCheck = {
          ok: true,
          text: res.text.trim().slice(0, 140),
          durationMs: res.durationMs,
        };
        showWizardWhenReady = false;
        toastStore.success('Помощник проверен и полностью готов к работе!', 'Настройка завершена');
      }
    } catch (err: any) {
      const errMsg = err?.message || String(err);
      liveReplyCheck = { ok: false, text: '', error: errMsg };
      toastStore.error(errMsg, 'Ошибка проверки');
    } finally {
      isTestingReply = false;
    }
  }

  function reopenSetup() {
    showWizardWhenReady = true;
    activeStep = !step1Done ? 1 : !step2Done ? 2 : 3;
  }

  onMount(async () => {
    const [, writeConfirm] = await Promise.all([
      refreshKeyVaultStatus(),
      aiBridge.getWriteConfirmation(),
    ]);
    requireWriteConfirm = writeConfirm;

    if (aiConfig.verifiedSignature === buildFullVerifiedSignature(aiConfig.provider, aiConfig.endpoint || '', aiConfig.model || '')) {
      verifiedConnSig = buildConnectionSignature(aiConfig.provider, aiConfig.endpoint || '');
      activeStep = 3;
      showWizardWhenReady = false;
    } else {
      activeStep = !step1Done ? 1 : 2;
      showWizardWhenReady = true;
    }
  });
</script>

<div class="settings-scroll">
  <div class="settings-container">
    <!-- Header -->
    <header class="settings-header">
      <div class="header-titles">
        <div class="tag-row">
          <span class="category-tag">Конфигурация</span>
          <span class="tag-dot">·</span>
          <span class="sub-tag">Параметры клиента</span>
        </div>
        <h1 class="page-title">Настройки</h1>
      </div>
    </header>

    <!-- AI Assistant Guided Setup -->
    <Card>
      {#snippet header()}
        <div class="card-header-row">
          <div class="title-col">
            <span class="card-title">ИИ-помощник</span>
            <span class="card-sub">Пошаговое подключение и проверка готовности к работе</span>
          </div>
          <div class="assistant-header-right">
            {#if step3Done}
              <Badge variant="success">Готов к работе</Badge>
            {:else}
              <Badge variant="accent">Шаг {currentStepNumber} из 3</Badge>
            {/if}
          </div>
        </div>
      {/snippet}

      <div class="assistant-wizard">
        <!-- Live Step Progress Bar -->
        <div class="wizard-progress-rail" role="tablist" aria-label="Шаги настройки помощника">
          <button
            type="button"
            role="tab"
            aria-selected={activeStep === 1 && (showWizardWhenReady || !step3Done)}
            class="wizard-step-tab"
            class:is-done={step1Done}
            class:is-active={activeStep === 1 && (showWizardWhenReady || !step3Done)}
            onclick={() => {
              showWizardWhenReady = true;
              activeStep = 1;
            }}
          >
            <span class="step-num">
              {#if step1Done}
                <Check size={12} strokeWidth={2.8} />
              {:else}
                1
              {/if}
            </span>
            <span class="step-tab-label">1. Выбор помощника</span>
          </button>

          <button
            type="button"
            role="tab"
            aria-selected={activeStep === 2 && (showWizardWhenReady || !step3Done)}
            class="wizard-step-tab"
            class:is-done={step2Done}
            class:is-active={activeStep === 2 && (showWizardWhenReady || !step3Done)}
            class:is-locked={!step1Done}
            onclick={() => {
              if (step1Done) {
                showWizardWhenReady = true;
                activeStep = 2;
              }
            }}
          >
            <span class="step-num">
              {#if step2Done}
                <Check size={12} strokeWidth={2.8} />
              {:else}
                2
              {/if}
            </span>
            <span class="step-tab-label">2. Проверка связи</span>
          </button>

          <button
            type="button"
            role="tab"
            aria-selected={activeStep === 3 && (showWizardWhenReady || !step3Done)}
            class="wizard-step-tab"
            class:is-done={step3Done}
            class:is-active={activeStep === 3 && (showWizardWhenReady || !step3Done)}
            class:is-locked={!step2Done}
            onclick={() => {
              if (step2Done) {
                showWizardWhenReady = true;
                activeStep = 3;
              }
            }}
          >
            <span class="step-num">
              {#if step3Done}
                <Check size={12} strokeWidth={2.8} />
              {:else}
                3
              {/if}
            </span>
            <span class="step-tab-label">3. Пробный ответ</span>
          </button>
        </div>

        {#if step3Done && !showWizardWhenReady}
          <!-- Ready Summary Card -->
          <div class="assistant-ready-box">
            <div class="ready-main">
              <div class="ready-icon">
                <CheckCircle2 size={20} strokeWidth={2} />
              </div>
              <div class="ready-info">
                <span class="ready-title">Помощник подключён и отвечает</span>
                <span class="ready-meta">
                  {currentPreset?.name || aiConfig.provider} · {aiConfig.model}
                </span>
              </div>
            </div>
            <div class="ready-actions">
              <SecondaryButton onclick={reopenSetup} size="sm">
                <span>Изменить</span>
              </SecondaryButton>
            </div>
          </div>
        {:else if activeStep === 1}
          <!-- STEP 1: Choose Assistant & Address -->
          <div class="wizard-step-card">
            <div class="task-prompt-banner" class:is-complete={step1Done}>
              <div class="task-prompt-text">
                <strong>Шаг 1. Подключите помощника</strong>
                <span>
                  {#if step1Done}
                    Отлично, сервис и адрес указаны. Переходите ко второму шагу для проверки связи.
                  {:else}
                    Приложение ждёт: выберите, где работает помощник, и укажите адрес подключения.
                  {/if}
                </span>
              </div>
              {#if step1Done}
                <span class="task-wait-badge done">Указано</span>
              {:else}
                <span class="task-wait-badge waiting">Ждёт выбора</span>
              {/if}
            </div>

            <div class="category-switch-row">
              <div class="category-pills">
                <button
                  type="button"
                  class="cat-pill"
                  class:is-active={selectedCategory === 'local'}
                  onclick={() => selectCategory('local')}
                >
                  На компьютере
                </button>
                <button
                  type="button"
                  class="cat-pill"
                  class:is-active={selectedCategory === 'cloud'}
                  onclick={() => selectCategory('cloud')}
                >
                  В облаке
                </button>
                <button
                  type="button"
                  class="cat-pill"
                  class:is-active={selectedCategory === 'agent'}
                  onclick={() => selectCategory('agent')}
                >
                  Свой агент
                </button>
              </div>

              {#if selectedCategory === 'local'}
                <button
                  type="button"
                  class="test-conn-btn"
                  onclick={autoDetectLocalServer}
                  disabled={isScanningLocal}
                >
                  <Search size={13} class={isScanningLocal ? 'spin' : ''} />
                  <span>{isScanningLocal ? 'Ищем...' : 'Найти на компьютере'}</span>
                </button>
              {/if}
            </div>

            <div class="preset-cards-grid">
              {#each categoryPresets as preset (preset.provider)}
                {@const isSelected = aiConfig.provider === preset.provider}
                <button
                  type="button"
                  class="preset-card-btn"
                  class:is-selected={isSelected}
                  onclick={() => selectProviderPreset(preset.provider)}
                >
                  <span class="preset-card-title">{preset.name}</span>
                  <span class="preset-card-sub">{PROVIDER_DESCRIPTIONS[preset.provider] || ''}</span>
                </button>
              {/each}
            </div>

            <div class="field-group">
              <label for="ai-endpoint-input" class="field-label">Адрес подключения</label>
              <span class="field-hint">
                Например: {currentPreset?.defaultEndpoint || 'http://localhost:1234/v1'}
              </span>
              <input
                id="ai-endpoint-input"
                type="url"
                class="clean-input"
                class:is-invalid={endpointTouched && !isEndpointValid}
                value={aiConfig.endpoint}
                oninput={handleEndpointInput}
                onblur={() => (endpointTouched = true)}
                placeholder={currentPreset?.defaultEndpoint || 'http://localhost:1234/v1'}
                aria-invalid={endpointTouched && !isEndpointValid}
              />
              {#if endpointTouched && !isEndpointValid}
                <span class="field-error-text">
                  Укажите полный адрес, начиная с http:// или https://
                </span>
              {/if}
            </div>

            <div class="step-footer-actions">
              <button
                type="button"
                class="step-primary-btn"
                disabled={!step1Done}
                onclick={() => {
                  endpointTouched = true;
                  if (step1Done) activeStep = 2;
                }}
              >
                <span>Далее: проверить связь</span>
                <ArrowRight size={14} />
              </button>
            </div>
          </div>
        {:else if activeStep === 2}
          <!-- STEP 2: Key & Connection Check -->
          <div class="wizard-step-card">
            <div class="task-prompt-banner" class:is-complete={step2Done}>
              <div class="task-prompt-text">
                <strong>Шаг 2. Проверьте доступ и связь</strong>
                <span>
                  {#if needsKey && !hasSavedApiKey}
                    Приложение ждёт: вставьте ключ доступа для «{currentPreset?.name}» и нажмите «Сохранить».
                  {:else if !step2Done}
                    Приложение ждёт: нажмите «Проверить связь», чтобы убедиться, что помощник отвечает.
                  {:else}
                    Связь с «{currentPreset?.name}» подтверждена. Можно перейти к выбору модели.
                  {/if}
                </span>
              </div>
              {#if step2Done}
                <span class="task-wait-badge done">На связи</span>
              {:else}
                <span class="task-wait-badge waiting">Ждёт проверки</span>
              {/if}
            </div>

            {#if allowsOptionalKey}
              <div class="field-group">
                <label for="ai-key-input" class="field-label">
                  Ключ доступа {needsKey ? '(обязательно)' : '(если требуется)'}
                </label>
                <span class="field-hint">Хранится в зашифрованном виде на этом компьютере</span>
                <div class="input-with-button">
                  <input
                    id="ai-key-input"
                    type="password"
                    class="clean-input"
                    bind:value={apiKeyDraft}
                    placeholder={hasSavedApiKey ? 'Ключ сохранён (можно заменить новым)' : 'Вставьте ключ доступа...'}
                  />
                  <button type="button" class="test-conn-btn" onclick={saveApiKeyToVault}>
                    <KeyRound size={13} />
                    <span>Сохранить</span>
                  </button>
                  {#if hasSavedApiKey}
                    <button
                      type="button"
                      class="icon-refresh-btn"
                      onclick={removeApiKeyFromVault}
                      title="Удалить сохранённый ключ"
                    >
                      <Trash2 size={13} />
                    </button>
                  {/if}
                </div>
                {#if hasSavedApiKey}
                  <span class="status-pill-ok">
                    <Check size={12} />
                    <span>Ключ доступа сохранён</span>
                  </span>
                {/if}
              </div>
            {/if}

            <div class="connection-check-box">
              <div class="conn-target-info">
                <span class="conn-target-label">Выбрано: {currentPreset?.name || aiConfig.provider}</span>
                <span class="conn-target-url">{aiConfig.endpoint}</span>
              </div>
              <button
                type="button"
                class="step-primary-btn"
                onclick={testAiConnection}
                disabled={isTestingAi || (needsKey && !hasSavedApiKey)}
              >
                <RefreshCw size={13} class={isTestingAi ? 'spin' : ''} />
                <span>{isTestingAi ? 'Проверяем связь...' : 'Проверить связь'}</span>
              </button>
            </div>

            {#if aiTestResult}
              <div class="check-result-banner" class:is-ok={aiTestResult.ok} class:is-err={!aiTestResult.ok}>
                {#if aiTestResult.ok}
                  <CheckCircle2 size={15} />
                  <span>
                    Помощник на связи (отклик {aiTestResult.latencyMs} мс{aiTestResult.modelCount ? `, доступно моделей: ${aiTestResult.modelCount}` : ''})
                  </span>
                {:else}
                  <span>{aiTestResult.error || 'Помощник не отвечает по этому адресу'}</span>
                {/if}
              </div>
            {/if}

            <div class="step-footer-actions split">
              <SecondaryButton onclick={() => (activeStep = 1)} size="sm">
                <span>← Назад</span>
              </SecondaryButton>
              <button
                type="button"
                class="step-primary-btn"
                disabled={!step2Done}
                onclick={() => (activeStep = 3)}
              >
                <span>Далее: выбрать модель</span>
                <ArrowRight size={14} />
              </button>
            </div>
          </div>
        {:else}
          <!-- STEP 3: Choose Model & Live Reply Check -->
          <div class="wizard-step-card">
            <div class="task-prompt-banner" class:is-complete={step3Done}>
              <div class="task-prompt-text">
                <strong>Шаг 3. Выберите модель и проверьте ответ</strong>
                <span>
                  {#if step3Done}
                    Помощник проверен и готов помогать в чатах.
                  {:else}
                    Приложение ждёт: выберите модель и нажмите «Проверить ответ», чтобы убедиться в полной работе.
                  {/if}
                </span>
              </div>
              {#if step3Done}
                <span class="task-wait-badge done">Проверено</span>
              {:else}
                <span class="task-wait-badge waiting">Финальный тест</span>
              {/if}
            </div>

            <div class="field-group">
              <div class="field-label-row">
                <label for="ai-model-control" class="field-label">Модель помощника</label>
                <button
                  type="button"
                  class="text-link-btn"
                  onclick={scanModelsForCurrentEndpoint}
                  disabled={isScanningAiModels}
                >
                  <RefreshCw size={12} class={isScanningAiModels ? 'spin' : ''} />
                  <span>Обновить список</span>
                </button>
              </div>
              {#if availableAiModels.length > 0}
                <select
                  id="ai-model-control"
                  class="clean-select full-width"
                  value={aiConfig.model}
                  onchange={(e) => handleModelChange((e.currentTarget as HTMLSelectElement).value)}
                >
                  {#each availableAiModels as m (m.id)}
                    <option value={m.id}>{m.name || m.id}</option>
                  {/each}
                </select>
              {:else}
                <input
                  id="ai-model-control"
                  type="text"
                  class="clean-input"
                  value={aiConfig.model}
                  oninput={(e) => handleModelChange((e.currentTarget as HTMLInputElement).value)}
                  placeholder={currentPreset?.defaultModel || 'Укажите название модели'}
                />
              {/if}
            </div>

            <div class="setting-row compact">
              <div class="setting-info">
                <span class="setting-name">Стиль ответов</span>
                <span class="setting-desc">Насколько точно или свободно помощник формулирует фразы</span>
              </div>
              <div class="style-pills">
                {#each REPLY_STYLE_PRESETS as stylePreset (stylePreset.id)}
                  <button
                    type="button"
                    class="cat-pill"
                    class:is-active={selectedReplyStyleId === stylePreset.id}
                    onclick={() => selectReplyStyle(stylePreset.temp)}
                    title={stylePreset.hint}
                  >
                    {stylePreset.label}
                  </button>
                {/each}
              </div>
            </div>

            <div class="live-test-row">
              <button
                type="button"
                class="step-primary-btn"
                onclick={runFinalReplyCheck}
                disabled={isTestingReply || !(aiConfig.model || '').trim()}
              >
                <Send size={13} />
                <span>{isTestingReply ? 'Ждём ответ от помощника...' : 'Проверить ответ помощника'}</span>
              </button>

              {#if liveReplyCheck}
                <div class="check-result-banner" class:is-ok={liveReplyCheck.ok} class:is-err={!liveReplyCheck.ok}>
                  {#if liveReplyCheck.ok}
                    <CheckCircle2 size={15} />
                    <span>Ответ за {liveReplyCheck.durationMs} мс: «{liveReplyCheck.text}»</span>
                  {:else}
                    <span>{liveReplyCheck.error}</span>
                  {/if}
                </div>
              {/if}
            </div>

            <div class="step-footer-actions split">
              <SecondaryButton onclick={() => (activeStep = 2)} size="sm">
                <span>← Назад</span>
              </SecondaryButton>
              {#if step3Done}
                <SecondaryButton onclick={() => (showWizardWhenReady = false)} size="sm">
                  <span>Свернуть настройку</span>
                </SecondaryButton>
              {/if}
            </div>
          </div>
        {/if}

        <!-- Always visible MCP Ecosystem + safety rule + optional wishes disclosure -->
        <div class="setting-row safety-row">
          <div class="setting-info">
            <span class="setting-name safety-title">
              <Server size={15} />
              <span>Экосистема MCP ({mcpServersCount} серв. · {mcpToolsCount} инстр.)</span>
            </span>
            <span class="setting-desc">
              Встроенные серверы Noctilun, внешние stdio/HTTP MCP и конфиг для Cursor / Claude
            </span>
          </div>
          <div class="setting-control">
            <SecondaryButton size="sm" onclick={() => (isMcpHubOpen = true)}>
              <span>Открыть MCP Hub</span>
            </SecondaryButton>
          </div>
        </div>

        <div class="setting-row safety-row">
          <div class="setting-info">
            <span class="setting-name safety-title">
              <ShieldCheck size={15} />
              <span>Спрашивать подтверждение перед отправкой</span>
            </span>
            <span class="setting-desc">
              Помощник никогда не отправит сообщение покупателю и не изменит заказ без вашего согласия
            </span>
          </div>
          <div class="setting-control">
            <Toggle
              checked={requireWriteConfirm}
              onchange={async (checked) => {
                requireWriteConfirm = await aiBridge.setWriteConfirmation(checked);
              }}
            />
          </div>
        </div>

        <details class="optional-wishes-details">
          <summary class="optional-wishes-summary">
            <ChevronDown size={14} class="summary-chevron" />
            <span>Пожелания к общению помощника (необязательно)</span>
          </summary>
          <div class="optional-wishes-body">
            <div class="field-label-row">
              <span class="field-hint">Напишите простыми словами, каким тоном и как должен отвечать помощник</span>
              <button type="button" class="text-link-btn" onclick={resetSystemPrompt}>Сбросить</button>
            </div>
            <textarea
              class="clean-textarea"
              rows="3"
              value={aiConfig.systemPrompt || ''}
              oninput={handleSystemPromptChange}
              placeholder="Например: Отвечай коротко, вежливо и только по делу на русском языке..."
            ></textarea>
          </div>
        </details>
      </div>
    </Card>

    <!-- Performance & Resource Modes -->
    <Card>
      {#snippet header()}
        <div class="card-header-row">
          <div class="title-col">
            <span class="card-title">Энергосбережение и работа в фоне</span>
            <span class="card-sub">Сверхнизкое потребление ресурсов при минимизации</span>
          </div>
          <Badge variant="accent">Автомат режимов</Badge>
        </div>
      {/snippet}

      <div class="settings-list">
        <div class="setting-row">
          <div class="setting-info">
            <span class="setting-name">Сворачивать в системный трей</span>
            <span class="setting-desc">При закрытии окна WebView уничтожается, ядро работает в фоне (&lt; 40 МБ RAM)</span>
          </div>
          <div class="setting-control">
            <Toggle
              checked={settingsStore.settings.close_to_tray}
              onchange={(checked) => settingsStore.save({ close_to_tray: checked })}
            />
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <span class="setting-name">Агрессивное сбережение памяти</span>
            <span class="setting-desc">Остановка CSS-анимаций и освобождение композитных слоев при потере фокуса</span>
          </div>
          <div class="setting-control">
            <Toggle
              checked={settingsStore.settings.aggressive_memory_saving}
              onchange={(checked) => settingsStore.save({ aggressive_memory_saving: checked })}
            />
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <span class="setting-name">Автозагрузка с Windows</span>
            <span class="setting-desc">Автоматический запуск в свернутом виде при входе в систему</span>
          </div>
          <div class="setting-control">
            <Toggle
              checked={settingsStore.settings.auto_start}
              onchange={(checked) => settingsStore.save({ auto_start: checked })}
            />
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <span class="setting-name">Режим разработчика</span>
            <span class="setting-desc">Показывает иконку Dev в боковом меню для доступа к SDK, логам плагинов и MCP</span>
          </div>
          <div class="setting-control">
            <Toggle
              checked={settingsStore.settings.developer_mode}
              onchange={(checked) => settingsStore.save({ developer_mode: checked })}
            />
          </div>
        </div>
      </div>
    </Card>

    <!-- System Info & Security Diagnostics -->
    <Card>
      {#snippet header()}
        <div class="card-header-row">
          <div class="title-col">
            <span class="card-title">Системные показатели</span>
            <span class="card-sub">Состояние рабочего набора памяти и изоляция секретов</span>
          </div>
          <SecondaryButton onclick={() => settingsStore.refreshSystemInfo()} size="sm">
            <RefreshCw size={13} />
            <span>Обновить</span>
          </SecondaryButton>
        </div>
      {/snippet}

      <div class="diagnostics-grid">
        <div class="diag-card">
          <span class="diag-label">Рабочий набор памяти (RAM)</span>
          <span class="diag-val">{settingsStore.systemInfo.ram_usage_mb} МБ</span>
        </div>

        <div class="diag-card">
          <span class="diag-label">Потоки QuickJS</span>
          <span class="diag-val">{settingsStore.systemInfo.active_plugins_count} / {settingsStore.systemInfo.total_plugins_count} активны</span>
        </div>

        <div class="diag-card">
          <span class="diag-label">Локальная база</span>
          <span class="diag-val secure">Подключена</span>
        </div>

        <div class="diag-card">
          <span class="diag-label">Шифрование данных</span>
          <span class="diag-val secure">Защищено</span>
        </div>

        <div class="diag-card">
          <span class="diag-label">Версия приложения</span>
          <div class="diag-update-row">
            <span class="diag-val">v{settingsStore.systemInfo.version}</span>
            {#if updaterStore.status === 'available'}
              <button
                type="button"
                class="diag-update-btn is-accent"
                onclick={() => updaterStore.installUpdate()}
              >
                Обновить до v{updaterStore.availableVersion}
              </button>
            {:else if updaterStore.status === 'downloading'}
              <span class="diag-update-status">Загрузка {updaterStore.downloadProgress}%</span>
            {:else}
              <button
                type="button"
                class="diag-update-btn"
                disabled={updaterStore.status === 'checking'}
                onclick={() => updaterStore.checkForUpdates(false)}
              >
                {updaterStore.status === 'checking' ? 'Проверка...' : 'Проверить'}
              </button>
            {/if}
          </div>
        </div>

        <div class="diag-card">
          <span class="diag-label">Безопасность</span>
          <span class="diag-val secure">Аппаратная изоляция</span>
        </div>
      </div>
    </Card>
  </div>
</div>

<McpHubModal bind:open={isMcpHubOpen} onChanged={refreshMcpSummary} />

<style>
  .settings-scroll {
    width: 100%;
    height: 100%;
    overflow-y: auto;
    background-color: transparent !important;
  }

  .settings-container {
    max-width: 980px;
    margin: 0 auto;
    padding: 24px 32px 40px;
    display: flex;
    flex-direction: column;
    gap: 24px;
  }

  .settings-header {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .tag-row {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--text-tertiary);
  }

  .category-tag {
    color: var(--text-secondary);
    font-weight: 500;
  }

  .tag-dot {
    opacity: 0.4;
  }

  .sub-tag {
    color: var(--color-accent);
  }

  .page-title {
    font-size: 28px;
    font-weight: 500;
    letter-spacing: -0.025em;
    color: var(--text-primary);
    line-height: 1.15;
  }

  .card-header-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
  }

  .title-col {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .card-title {
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
    letter-spacing: -0.01em;
  }

  .card-sub {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .settings-list {
    display: flex;
    flex-direction: column;
  }

  .setting-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    padding: 12px 0;
    border-bottom: 1px solid var(--border-subtle);
  }

  .setting-row:first-child {
    padding-top: 4px;
  }

  .setting-row:last-child {
    border-bottom: none;
    padding-bottom: 4px;
  }

  .setting-info {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-width: 580px;
  }

  .setting-name {
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .setting-desc {
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .setting-control {
    flex-shrink: 0;
  }

  /* Diagnostics Grid */
  .diagnostics-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    margin-top: 6px;
  }

  @media (max-width: 800px) {
    .diagnostics-grid {
      grid-template-columns: 1fr 1fr;
    }
  }

  .diag-card {
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    padding: 12px 16px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .diag-label {
    font-size: 11px;
    color: var(--text-tertiary);
  }

  .diag-val {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
    font-variant-numeric: tabular-nums;
  }

  .diag-val.secure {
    color: var(--color-success);
  }

  /* Guided AI Assistant Wizard */
  .assistant-header-right {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .assistant-wizard {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .wizard-progress-rail {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }

  @media (max-width: 720px) {
    .wizard-progress-rail {
      grid-template-columns: 1fr;
    }
  }

  .wizard-step-tab {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 9px 12px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 12.5px;
    font-weight: 500;
    cursor: pointer;
    text-align: left;
    transition: border-color var(--duration-fast) var(--anim-ease),
                background-color var(--duration-fast) var(--anim-ease),
                color var(--duration-fast) var(--anim-ease);
  }

  .wizard-step-tab:hover:not(.is-locked) {
    border-color: var(--border-hover);
    color: var(--text-primary);
  }

  .wizard-step-tab.is-active {
    border-color: var(--color-accent-border);
    background: var(--color-accent-surface);
    color: var(--text-primary);
  }

  .wizard-step-tab.is-done {
    border-color: color-mix(in oklab, var(--color-success) 32%, transparent);
  }

  .wizard-step-tab.is-locked {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .step-num {
    width: 22px;
    height: 22px;
    border-radius: 999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 600;
    background: var(--bg-elevated);
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .wizard-step-tab.is-active .step-num {
    background: var(--color-accent);
    color: #ffffff;
  }

  .wizard-step-tab.is-done .step-num {
    background: var(--color-success-subtle);
    color: var(--color-success);
  }

  .step-tab-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .assistant-ready-box {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 14px 16px;
    border-radius: var(--radius-md);
    background: var(--color-success-subtle);
    border: 1px solid color-mix(in oklab, var(--color-success) 28%, transparent);
  }

  .ready-main {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .ready-icon {
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: color-mix(in oklab, var(--color-success) 18%, transparent);
    color: var(--color-success);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .ready-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .ready-title {
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .ready-meta {
    font-size: 12px;
    color: var(--text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .wizard-step-card {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px;
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
  }

  .task-prompt-banner {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--color-accent-surface);
    border: 1px solid var(--color-accent-border);
  }

  .task-prompt-banner.is-complete {
    background: var(--color-success-subtle);
    border-color: color-mix(in oklab, var(--color-success) 28%, transparent);
  }

  .task-prompt-text {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .task-prompt-text strong {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .task-prompt-text span {
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .task-wait-badge {
    font-size: 11px;
    font-weight: 600;
    padding: 3px 9px;
    border-radius: 999px;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .task-wait-badge.waiting {
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
  }

  .task-wait-badge.done {
    background: var(--color-success-subtle);
    color: var(--color-success);
  }

  .category-switch-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .category-pills,
  .style-pills {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .cat-pill {
    padding: 6px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-card);
    color: var(--text-secondary);
    font-size: 12.5px;
    font-weight: 500;
    cursor: pointer;
    transition: border-color var(--duration-fast), background-color var(--duration-fast), color var(--duration-fast);
  }

  .cat-pill:hover {
    color: var(--text-primary);
    border-color: var(--border-hover);
  }

  .cat-pill.is-active {
    background: var(--color-accent-subtle);
    border-color: var(--color-accent-border);
    color: var(--color-accent-text);
    font-weight: 600;
  }

  .preset-cards-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(195px, 1fr));
    gap: 8px;
  }

  .preset-card-btn {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-card);
    text-align: left;
    cursor: pointer;
    transition: border-color var(--duration-fast), background-color var(--duration-fast);
  }

  .preset-card-btn:hover {
    border-color: var(--border-hover);
  }

  .preset-card-btn.is-selected {
    border-color: var(--color-accent);
    background: var(--color-accent-surface);
  }

  .preset-card-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .preset-card-sub {
    font-size: 11.5px;
    color: var(--text-secondary);
    line-height: 1.35;
  }

  .field-group {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .field-label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .field-label {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .field-hint {
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .field-error-text {
    font-size: 11.5px;
    color: var(--color-danger);
  }

  .text-link-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: none;
    background: transparent;
    color: var(--color-accent-text);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    padding: 2px 4px;
  }

  .text-link-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .input-with-button {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
  }

  .clean-input {
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    padding: 8px 12px;
    color: var(--text-primary);
    font-size: 12.5px;
    flex: 1;
    outline: none;
    transition: border-color var(--anim-ease);
  }

  .clean-input:focus {
    border-color: var(--color-accent);
  }

  .clean-input.is-invalid {
    border-color: var(--color-danger);
  }

  .clean-select {
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    padding: 8px 12px;
    color: var(--text-primary);
    font-size: 12.5px;
    min-width: 220px;
    outline: none;
    cursor: pointer;
  }

  .clean-select.full-width {
    width: 100%;
  }

  .test-conn-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-primary);
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    cursor: pointer;
    transition: border-color var(--duration-fast), background-color var(--duration-fast);
    white-space: nowrap;
  }

  .test-conn-btn:hover:not(:disabled) {
    border-color: var(--color-accent);
    background: var(--bg-elevated);
  }

  .test-conn-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .step-primary-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 8px 16px;
    border-radius: var(--radius-sm);
    border: none;
    background: var(--color-accent);
    color: #ffffff;
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    transition: background-color var(--duration-fast), opacity var(--duration-fast);
  }

  .step-primary-btn:hover:not(:disabled) {
    background: var(--color-accent-hover);
  }

  .step-primary-btn:disabled {
    opacity: 0.48;
    cursor: not-allowed;
  }

  .connection-check-box {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    flex-wrap: wrap;
  }

  .conn-target-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .conn-target-label {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .conn-target-url {
    font-size: 11.5px;
    color: var(--text-secondary);
    word-break: break-all;
  }

  .check-result-banner {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 12px;
    border-radius: var(--radius-sm);
    font-size: 12px;
    line-height: 1.4;
  }

  .check-result-banner.is-ok {
    background: var(--color-success-subtle);
    color: var(--color-success);
    border: 1px solid color-mix(in oklab, var(--color-success) 25%, transparent);
  }

  .check-result-banner.is-err {
    background: var(--color-danger-subtle);
    color: var(--color-danger);
    border: 1px solid color-mix(in oklab, var(--color-danger) 25%, transparent);
  }

  .live-test-row {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
  }

  .step-footer-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    padding-top: 4px;
  }

  .step-footer-actions.split {
    justify-content: space-between;
  }

  .status-pill-ok {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--color-success);
    font-size: 11.5px;
    font-weight: 500;
  }

  .icon-refresh-btn {
    width: 34px;
    height: 34px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    cursor: pointer;
    transition: border-color var(--duration-fast), color var(--duration-fast);
  }

  .icon-refresh-btn:hover:not(:disabled) {
    color: var(--text-primary);
    border-color: var(--color-accent);
  }

  .setting-row.compact {
    padding: 6px 0;
    border-bottom: none;
  }

  .safety-row {
    border-top: 1px solid var(--border-subtle);
    border-bottom: none;
    padding-top: 12px;
    padding-bottom: 2px;
  }

  .safety-title {
    display: inline-flex;
    align-items: center;
    gap: 7px;
  }

  .optional-wishes-details {
    border-top: 1px solid var(--border-subtle);
    padding-top: 10px;
  }

  .optional-wishes-summary {
    list-style: none;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
    user-select: none;
  }

  .optional-wishes-summary:hover {
    color: var(--text-primary);
  }

  :global(.summary-chevron) {
    transition: transform var(--duration-fast) var(--anim-ease);
  }

  .optional-wishes-details[open] :global(.summary-chevron) {
    transform: rotate(180deg);
  }

  .optional-wishes-body {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 10px;
  }

  .clean-textarea {
    width: 100%;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    padding: 8px 12px;
    color: var(--text-primary);
    font-size: 12.5px;
    line-height: 1.5;
    resize: vertical;
    outline: none;
    box-sizing: border-box;
  }

  .clean-textarea:focus {
    border-color: var(--color-accent);
  }

  :global(.spin) {
    animation: spin 1s linear infinite;
  }

  .diag-update-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .diag-update-btn {
    padding: 3px 9px;
    border-radius: 7px;
    border: 1px solid var(--border-divider);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 11px;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.16s ease, color 0.16s ease, border-color 0.16s ease;
  }

  .diag-update-btn:hover:not(:disabled) {
    background: var(--bg-elevated);
    color: var(--text-primary);
  }

  .diag-update-btn:disabled {
    opacity: 0.6;
    cursor: default;
  }

  .diag-update-btn.is-accent {
    background: var(--color-accent-subtle);
    border-color: var(--color-accent-border);
    color: var(--color-accent-text);
  }

  .diag-update-status {
    font-size: 11px;
    color: var(--color-accent-text);
    font-variant-numeric: tabular-nums;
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
