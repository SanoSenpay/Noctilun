<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { pluginsStore, type PluginInfo } from '../lib/plugins.svelte';
  import { toastStore } from '../lib/toast.svelte';
  import PluginUiNode from './PluginUiNode.svelte';
  import PrimaryButton from './PrimaryButton.svelte';
  import SecondaryButton from './SecondaryButton.svelte';
  import {
    X,
    Sliders,
    Save,
    RotateCcw,
    Layers,
    MessageSquare,
    Key,
    Play,
    Bell,
    Cpu,
  } from '@lucide/svelte';

  let {
    open = $bindable(false),
    plugin = null,
  }: {
    open: boolean;
    plugin: PluginInfo | null;
  } = $props();

  // State
  let activeTabId = $state<string>('');
  let uiSchema = $state<any | null>(null);
  let formValues = $state<Record<string, any>>({});
  let defaultValues = $state<Record<string, any>>({});
  let isLoading = $state(false);
  let isSaving = $state(false);
  let inputDebounceTimer: any = null;

  // Simulator state
  let simQuery = $state('Здравствуйте! Я оплатил заказ, где мой ключ?');
  let simReply = $state<string | null>(null);
  let simNotification = $state<string | null>(null);

  $effect(() => {
    if (open && plugin) {
      loadPluginConfig(plugin.id);
    }
  });

  $effect(() => {
    if (!open || !plugin) return;
    const pid = plugin.id;
    let unlisten: (() => void) | null = null;
    let cancelled = false;

    listen('plugin://ui_updated', (ev: any) => {
      const payload = ev?.payload;
      if (!payload || payload.plugin_id !== pid || !payload.schema) return;
      applySchemaSnapshot(payload.schema, false);
    }).then((fn) => {
      if (cancelled) {
        fn();
      } else {
        unlisten = fn;
      }
    }).catch(() => {});

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  });

  function applySchemaSnapshot(schema: any, resetDefaults: boolean) {
    if (!schema) return;
    uiSchema = schema;
    const defaults: Record<string, any> = {};
    const liveVals: Record<string, any> = {};
    extractSchemaValues(schema.root, defaults, liveVals);
    if (resetDefaults) {
      defaultValues = { ...defaults };
    }
    formValues = { ...defaults, ...formValues, ...liveVals };
    if (schema.root?.type === 'tabs' && schema.root.tabs?.length > 0) {
      if (!activeTabId || !schema.root.tabs.some((t: any) => t.id === activeTabId)) {
        activeTabId = schema.root.tabs[0].id;
      }
    }
  }

  async function loadPluginConfig(id: string) {
    isLoading = true;
    formValues = {};
    activeTabId = '';
    try {
      // 1. Fetch declarative or live UI schema
      let schema = await pluginsStore.getPluginUi(id, 'settings');
      const saved = await pluginsStore.getPluginSettings(id);

      if (schema?.mode === 'live' && saved && Object.keys(saved).length > 0) {
        const hydrated = await pluginsStore.dispatchUiEvent(id, {
          type: 'hydrate',
          values: saved,
        });
        if (hydrated) {
          schema = hydrated;
        }
      }

      uiSchema = schema;
      const defaults: Record<string, any> = {};
      const liveVals: Record<string, any> = {};
      extractSchemaValues(schema?.root, defaults, liveVals);
      defaultValues = { ...defaults };
      formValues = { ...defaults, ...liveVals, ...(saved || {}) };

      if (schema?.root?.type === 'tabs' && schema.root.tabs?.length > 0) {
        activeTabId = schema.root.tabs[0].id;
      }
    } catch (err) {
      console.error('Error loading plugin config:', err);
      toastStore.error('Не удалось загрузить параметры плагина', 'Ошибка');
    } finally {
      isLoading = false;
      runSimulator();
    }
  }

  function extractSchemaValues(
    node: any,
    defaultsOut: Record<string, any>,
    valuesOut: Record<string, any>
  ) {
    if (!node) return;
    if (node.id && node.default !== undefined) {
      defaultsOut[node.id] = node.default;
    }
    if (node.id && node.value !== undefined) {
      valuesOut[node.id] = node.value;
    }
    if (node.children && Array.isArray(node.children)) {
      for (const child of node.children) {
        extractSchemaValues(child, defaultsOut, valuesOut);
      }
    }
    if (node.tabs && Array.isArray(node.tabs)) {
      for (const tab of node.tabs) {
        extractSchemaValues(tab, defaultsOut, valuesOut);
      }
    }
  }

  function collectErrors(node: any, out: string[] = []): string[] {
    if (!node) return out;
    if (node.error && node.visible !== false) {
      out.push(String(node.error));
    }
    if (Array.isArray(node.children)) {
      for (const c of node.children) collectErrors(c, out);
    }
    if (Array.isArray(node.tabs)) {
      for (const t of node.tabs) collectErrors(t, out);
    }
    return out;
  }

  async function handleNodeEvent(
    type: 'input' | 'change' | 'submit' | 'click',
    componentId: string,
    value?: any
  ) {
    runSimulator();
    if (!plugin || uiSchema?.mode !== 'live') return;

    const pid = plugin.id;
    const send = async () => {
      const updated = await pluginsStore.dispatchUiEvent(pid, {
        type,
        componentId,
        value,
      });
      if (updated) {
        applySchemaSnapshot(updated, false);
      }
    };

    if (type === 'input') {
      if (inputDebounceTimer) clearTimeout(inputDebounceTimer);
      inputDebounceTimer = setTimeout(send, 120);
    } else {
      if (inputDebounceTimer) {
        clearTimeout(inputDebounceTimer);
        inputDebounceTimer = null;
      }
      await send();
    }
  }

  async function resetToDefaults() {
    if (plugin && uiSchema?.mode === 'live') {
      const updated = await pluginsStore.dispatchUiEvent(plugin.id, { type: 'reset' });
      if (updated) {
        formValues = {};
        applySchemaSnapshot(updated, true);
      }
    } else {
      formValues = { ...defaultValues };
    }
    toastStore.info('Значения сброшены до стандартных настроек плагина');
    runSimulator();
  }

  async function handleSave() {
    if (!plugin) return;
    if (uiSchema?.mode === 'live') {
      const errors = collectErrors(uiSchema.root);
      if (errors.length > 0) {
        toastStore.error(errors[0], 'Исправьте ошибки в форме');
        return;
      }
    }
    isSaving = true;
    try {
      const ok = await pluginsStore.savePluginSettings(plugin.id, formValues);
      if (ok) {
        toastStore.success(`Настройки «${plugin.name}» успешно сохранены и применены`, 'Сохранено');
        open = false;
      } else {
        toastStore.error('Не удалось записать конфигурацию в базу данных', 'Ошибка');
      }
    } finally {
      isSaving = false;
    }
  }

  function runSimulator() {
    const q = (simQuery || '').toLowerCase();
    const enabled = formValues.enabled ?? true;
    const instant = formValues.instantDelivery ?? true;
    const keywords = (formValues.deliveryKeywords || 'ключ, код, товар, где товар, оплатил')
      .split(',')
      .map((s: string) => s.trim().toLowerCase())
      .filter((s: string) => s.length > 0);

    if (!enabled) {
      simReply = '(Автоответчик отключен в настройках)';
      simNotification = null;
      return;
    }

    const isTrigger = keywords.some((kw: string) => q.includes(kw));

    if (isTrigger && instant) {
      const keys = (formValues.keyPool || '')
        .split('\n')
        .map((s: string) => s.trim())
        .filter((s: string) => s.length > 0);

      const sampleKey = keys[0] || 'STEAM-MOCK-SAMPLE-KEY';
      const template = formValues.deliveryTemplate || 'Здравствуйте! Ваш цифровой ключ: {KEY}.';
      simReply = template
        .replace('{KEY}', sampleKey)
        .replace('{USER}', 'Buyer_Demo')
        .replace('{ORDER_ID}', '#84920');
      simNotification = `Выдан ключ ${sampleKey} покупателю Buyer_Demo. Остаток в пуле: ${keys.length} шт.`;
    } else if (q.includes('привет') || q.includes('здравствуйте') || q.includes('ку')) {
      simReply = formValues.greetingText || 'Здравствуйте! Товар в наличии.';
      simNotification = 'Отправлено приветствие покупателю';
    } else {
      simReply = 'Сообщение не содержит триггерных слов. Плагин ожидает действий продавца.';
      simNotification = null;
    }
  }

  function handleTabChange(tabId: string) {
    activeTabId = tabId;
    if (tabId === 'simulator') {
      runSimulator();
    }
  }

  function close() {
    open = false;
  }
</script>

{#if open && plugin}
  <div class="modal-backdrop" onclick={close} role="presentation">
    <div
      class="modal-window"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.key === 'Escape' && close()}
      role="dialog"
      aria-modal="true"
      tabindex="-1"
    >
      <!-- Modal Header -->
      <div class="modal-header">
        <div class="header-info">
          <div class="icon-wrap">
            <Sliders size={18} strokeWidth={1.5} />
          </div>
          <div class="title-meta">
            <div class="title-row">
              <h2 class="plugin-title">{uiSchema?.title || plugin.name}</h2>
              <span class="version-tag">v{plugin.version}</span>
            </div>
            <p class="plugin-desc">{uiSchema?.description || plugin.description}</p>
          </div>
        </div>

        <button type="button" class="close-btn" onclick={close} aria-label="Закрыть">
          <X size={16} strokeWidth={1.5} />
        </button>
      </div>

      <!-- Tabs Row -->
      {#if uiSchema?.root?.type === 'tabs' && uiSchema.root.tabs}
        <div class="tabs-bar">
          {#each uiSchema.root.tabs as tab}
            <button
              type="button"
              class="tab-btn"
              class:active={activeTabId === tab.id}
              onclick={() => handleTabChange(tab.id)}
            >
              {#if tab.id === 'general'}
                <Sliders size={14} strokeWidth={1.5} />
              {:else if tab.id === 'templates'}
                <MessageSquare size={14} strokeWidth={1.5} />
              {:else if tab.id === 'keypool'}
                <Key size={14} strokeWidth={1.5} />
              {:else if tab.id === 'simulator'}
                <Play size={14} strokeWidth={1.5} />
              {:else}
                <Layers size={14} strokeWidth={1.5} />
              {/if}
              <span>{tab.label}</span>
            </button>
          {/each}
        </div>
      {/if}

      <!-- Modal Body (Content) -->
      <div class="modal-body">
        {#if isLoading}
          <div class="loading-state">
            <Cpu size={24} class="spin-icon" />
            <span>Загрузка конфигурации...</span>
          </div>
        {:else if uiSchema?.root}
          {#if uiSchema.root.type === 'tabs'}
            {#each uiSchema.root.tabs as tab, tIdx (tab?.id ? `${tab.id}__${tIdx}` : tIdx)}
              {#if activeTabId === tab.id}
                <div class="tab-pane">
                  {#each tab.children || [] as child, cIdx (child?.id ? `${child.id}__${cIdx}` : cIdx)}
                    <PluginUiNode node={child} {formValues} onEvent={handleNodeEvent} />
                  {/each}

                  <!-- Live Interactive Simulator Block if on simulator tab -->
                  {#if tab.id === 'simulator'}
                    <div class="simulator-box">
                      <div class="sim-header">
                        <Play size={14} class="sim-icon" />
                        <span>Результат работы плагина в реальном времени</span>
                      </div>

                      <div class="sim-content">
                        <!-- Buyer Message -->
                        <div class="msg-bubble buyer">
                          <span class="bubble-sender">Покупатель:</span>
                          <span class="bubble-text">{simQuery}</span>
                        </div>

                        <!-- Bot Reply -->
                        <div class="msg-bubble bot">
                          <div class="bot-header">
                            <span class="bubble-sender">Noctilun (Автоответ):</span>
                            <span class="delay-pill">{formValues.typingDelay || 1.5}с задержка</span>
                          </div>
                          <span class="bubble-text reply">{simReply}</span>
                        </div>

                        <!-- Notification trigger preview -->
                        {#if simNotification}
                          <div class="sim-notify">
                            <Bell size={13} class="notify-icon" />
                            <span>{simNotification}</span>
                          </div>
                        {/if}
                      </div>
                    </div>
                  {/if}
                </div>
              {/if}
            {/each}
          {:else}
            <div class="tab-pane">
              <PluginUiNode node={uiSchema.root} {formValues} onEvent={handleNodeEvent} />
            </div>
          {/if}
        {/if}
      </div>

      <!-- Modal Footer -->
      <div class="modal-footer">
        <button type="button" class="reset-link" onclick={resetToDefaults}>
          <RotateCcw size={14} />
          <span>По умолчанию</span>
        </button>

        <div class="action-buttons">
          <SecondaryButton onclick={close}>Отмена</SecondaryButton>
          <PrimaryButton onclick={handleSave} disabled={isSaving}>
            <Save size={15} />
            <span>{isSaving ? 'Сохранение...' : 'Сохранить настройки'}</span>
          </PrimaryButton>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background-color: var(--bg-backdrop);
    backdrop-filter: blur(8px);
    -webkit-backdrop-filter: blur(8px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 10000;
    padding: 20px;
    animation: fadeIn 140ms ease;
  }

  .modal-window {
    width: 100%;
    max-width: 740px;
    height: 82vh;
    max-height: 640px;
    background-color: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 16px;
    box-shadow: var(--shadow-popup);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  /* Header */
  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 16px 20px;
    border-bottom: 1px solid var(--border-divider);
    background-color: var(--bg-card);
  }

  .header-info {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .icon-wrap {
    width: 36px;
    height: 36px;
    border-radius: 8px;
    background-color: var(--bg-surface);
    border: 1px solid var(--border-divider);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-primary);
    flex-shrink: 0;
  }

  .title-meta {
    min-width: 0;
  }

  .title-row {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }

  .plugin-title {
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.015em;
    color: var(--text-primary);
    margin: 0;
  }

  .version-tag {
    font-size: 11px;
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
  }

  .plugin-desc {
    font-size: 12px;
    color: var(--text-secondary);
    margin: 2px 0 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .close-btn {
    width: 28px;
    height: 28px;
    border-radius: 6px;
    border: none;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    transition: background-color 140ms ease, color 140ms ease;
  }

  .close-btn:hover {
    background-color: var(--bg-surface);
    color: var(--text-primary);
  }

  /* Tabs Bar */
  .tabs-bar {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 8px 20px;
    border-bottom: 1px solid var(--border-divider);
    background-color: var(--bg-surface);
    overflow-x: auto;
    flex-shrink: 0;
  }

  .tab-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 12px;
    border-radius: 6px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
    transition: background-color 140ms ease, color 140ms ease, border-color 140ms ease;
  }

  .tab-btn:hover {
    color: var(--text-primary);
    background-color: var(--bg-hover);
  }

  .tab-btn.active {
    color: var(--text-primary);
    background-color: var(--bg-card);
    border-color: var(--border-divider);
  }

  /* Body Content */
  .modal-body {
    flex: 1;
    overflow-y: auto;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .tab-pane {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  /* Live Simulator */
  .simulator-box {
    background-color: var(--bg-surface);
    border: 1px solid var(--border-divider);
    border-radius: 10px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .sim-header {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-secondary);
  }

  .sim-content {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .msg-bubble {
    padding: 10px 12px;
    border-radius: 8px;
    font-size: 13px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    border: 1px solid var(--border-divider);
  }

  .msg-bubble.buyer {
    align-self: flex-start;
    background-color: var(--bg-card);
    max-width: 85%;
  }

  .msg-bubble.bot {
    align-self: flex-end;
    background-color: var(--bg-elevated);
    border-color: var(--border-hover);
    max-width: 85%;
  }

  .bot-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .bubble-sender {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-muted);
  }

  .delay-pill {
    font-size: 11px;
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    color: var(--text-secondary);
  }

  .bubble-text {
    color: var(--text-primary);
    line-height: 1.45;
  }

  .bubble-text.reply {
    color: var(--text-primary);
  }

  .sim-notify {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    background-color: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 8px;
    font-size: 12px;
    color: var(--text-secondary);
  }

  /* Footer */
  .modal-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 20px;
    border-top: 1px solid var(--border-divider);
    background-color: var(--bg-surface);
  }

  .reset-link {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: transparent;
    border: none;
    color: var(--text-muted);
    font-size: 12px;
    cursor: pointer;
    padding: 4px 0;
    transition: color 140ms ease;
  }

  .reset-link:hover {
    color: var(--text-primary);
  }

  .action-buttons {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .loading-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 48px 0;
    color: var(--text-secondary);
    font-size: 13px;
  }

  @keyframes fadeIn {
    from {
      opacity: 0;
      transform: scale(0.985);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }
</style>
