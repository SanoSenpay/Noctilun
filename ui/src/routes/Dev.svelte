<script lang="ts">
  import Card from '../components/Card.svelte';
  import DevModePanel from '../components/DevModePanel.svelte';
  import SecondaryButton from '../components/SecondaryButton.svelte';
  import McpHubModal from '../components/McpHubModal.svelte';
  import { pluginsStore, type PluginLogEntry } from '../lib/plugins.svelte';
  import {
    aiBridge,
    type McpAuditEntry,
    type McpServerStatus,
  } from '../lib/ai-bridge';
  import { toastStore } from '../lib/toast.svelte';
  import {
    Cpu,
    Terminal,
    Server,
    BookOpen,
    Copy,
    RefreshCw,
    Play,
    AlertTriangle,
  } from '@lucide/svelte';

  let { onNavigate }: { onNavigate?: (route: string) => void } = $props();

  type DevSection = 'system' | 'debug' | 'docs' | 'mcp';
  type DocTopic = 'noc' | 'widgets' | 'custom' | 'manifest' | 'cli';

  let activeSection = $state<DevSection>('system');
  let activeDoc = $state<DocTopic>('noc');
  let mcpModalOpen = $state(false);

  // Live MCP state
  let mcpServers = $state<McpServerStatus[]>([]);
  let mcpAudit = $state<McpAuditEntry[]>([]);
  let mcpConfigJson = $state('');
  let isLoadingMcp = $state(false);

  // QuickJS live sandbox validator
  let testJsCode = $state(`const menu = Create.SettingMenu({
  title: "Проверка SDK",
  description: "Выполняется в песочнице QuickJS"
});
const tab = menu.addTab({ id: "main", label: "Тест" });
tab.add([
  Create.SettingsToggle({ id: "active", label: "Активен", defaultValue: true }),
  Create.SettingsSlider({ id: "delay", label: "Пауза", min: 0, max: 10, unit: "с", defaultValue: 2 })
]);
noc.ui.registerSettingsMenu(menu);
noc.log("Схема успешно собрана");`);
  let jsCheckOutput = $state<string | null>(null);
  let isCheckingJs = $state(false);

  // Live plugin logs
  let selectedLogPluginId = $state<string>('');
  let pluginLogs = $state<PluginLogEntry[]>([]);
  let isLoadingLogs = $state(false);
  let isReloadingPlugin = $state(false);

  $effect(() => {
    if (!selectedLogPluginId && pluginsStore.plugins.length > 0) {
      selectedLogPluginId = pluginsStore.plugins[0].id;
    }
  });

  $effect(() => {
    if (activeSection === 'mcp') {
      loadMcpDiagnostics();
    } else if (activeSection === 'debug' && selectedLogPluginId) {
      loadPluginLogs(selectedLogPluginId);
    }
  });

  async function loadMcpDiagnostics() {
    isLoadingMcp = true;
    try {
      const [servers, audit, snippet] = await Promise.all([
        aiBridge.listMcpServers(),
        aiBridge.getMcpAuditLog(),
        aiBridge.getMcpClientConfigSnippet().catch(() => null),
      ]);
      mcpServers = servers;
      mcpAudit = audit;
      if (snippet) {
        mcpConfigJson = JSON.stringify(snippet, null, 2);
      }
    } finally {
      isLoadingMcp = false;
    }
  }

  async function runQuickJsTest() {
    isCheckingJs = true;
    try {
      const result = await aiBridge.callMcpTool('plugins_validate_js', { code: testJsCode });
      jsCheckOutput = typeof result === 'string' ? result : JSON.stringify(result, null, 2);
    } catch (err: any) {
      jsCheckOutput = `Ошибка проверки: ${String(err)}`;
    } finally {
      isCheckingJs = false;
    }
  }

  async function loadPluginLogs(pluginId: string) {
    if (!pluginId) return;
    isLoadingLogs = true;
    try {
      pluginLogs = await pluginsStore.getPluginLogs(pluginId);
    } finally {
      isLoadingLogs = false;
    }
  }

  async function reloadSelectedPlugin() {
    if (!selectedLogPluginId) return;
    isReloadingPlugin = true;
    try {
      await pluginsStore.reloadPlugin(selectedLogPluginId);
      await loadPluginLogs(selectedLogPluginId);
      toastStore.success(`Плагин ${selectedLogPluginId} перезагружен`);
    } catch (err: any) {
      toastStore.error(String(err), 'Ошибка перезагрузки');
    } finally {
      isReloadingPlugin = false;
    }
  }

  async function copySnippet(text: string, title: string) {
    try {
      await navigator.clipboard.writeText(text);
      toastStore.success(`${title} скопирован`);
    } catch {
      toastStore.error('Не удалось скопировать');
    }
  }

  const runtimeSpecs = $derived([
    {
      label: 'Активные плагины',
      desc: 'Запущенные потоки QuickJS и сбои Watchdog',
      value: `${pluginsStore.plugins.filter((p) => p.is_enabled && p.is_running).length} / ${pluginsStore.plugins.length} активно`,
    },
    {
      label: 'Изоляция JS (QuickJS 0.9)',
      desc: 'Отдельный OS-поток на каждый плагин без доступа к DOM и ключам',
      value: '64 МБ RAM · 1 МБ Stack',
    },
    {
      label: 'Таймауты и Watchdog',
      desc: 'Прерывание бесконечных циклов (на Host I/O таймер ставится на паузу)',
      value: '500 мс CPU · 16–18 с RPC',
    },
    {
      label: 'Пакеты .nocpl и сеть',
      desc: 'Проверка Zip Slip перед установкой, Anti-SSRF HTTPS-only прокси',
      value: '≤25 МБ · ≤8 МБ ответ',
    },
  ]);

  const docSnippets: Record<DocTopic, { title: string; subtitle: string; code: string }> = {
    noc: {
      title: 'События и сервисы хоста (noc.*)',
      subtitle: 'Обработка чатов, заказов, хранилища и Anti-SSRF сети',
      code: `// События от ядра Noctilun
noc.on("chat.message", (msg) => {
  noc.log("Новое сообщение от " + msg.author + ": " + msg.text);
});
noc.on("order.new", (order) => {
  if (noc.permissions.has("notifications")) {
    noc.showNotification("Новый заказ #" + order.id, order.title);
  }
});

// Изолированное KV-хранилище (требует право "storage")
noc.storage.set("counter", "1");
const val = noc.storage.get("counter");

// HTTPS-запрос (домен должен быть в manifest.permissions.network)
const res = noc.net.fetch("https://api.jikan.moe/v4/top/anime?limit=3");
if (res.ok) noc.log("Статус: " + res.status);`,
    },
    widgets: {
      title: 'Реактивное меню Create.SettingMenu',
      subtitle: '14 встроенных виджетов: TextInput, NumberInput, Toggle, Select, Slider, ColorPicker, KeyValueTable, Button, Card, Row, Column, Tabs, Heading, Text, Markdown, Badge, Progress, Divider',
      code: `const win = Create.SettingMenu({
  title: "Настройки модуля",
  description: "Живой UI на основе Svelte 5",
  onSave: (values) => noc.log("Сохранено: " + JSON.stringify(values)),
  onReset: () => noc.log("Сброс к defaultValue")
});

const main = win.addTab({ id: "main", label: "Основные" });
main.add([
  Create.SettingsToggle({ id: "enabled", label: "Включить", defaultValue: true }),
  Create.SettingsTextInput({ id: "reply", label: "Шаблон", multiline: true, rows: 3 }),
  Create.SettingsSlider({ id: "delay", label: "Задержка", min: 0, max: 10, unit: "с", defaultValue: 2 }),
  Create.SettingsButton({
    id: "ping",
    label: "Проверка",
    text: "Тест",
    variant: "primary",
    onClick: () => noc.ui.toast("Кнопка нажата")
  })
]);

noc.ui.registerSettingsMenu(win);`,
    },
    custom: {
      title: 'Кастомные страницы и плавающие оверлеи',
      subtitle: 'Загружаются по схеме noc-plugin://<id>/ внутри sandboxed iframe',
      code: `// index.js (QuickJS песочница)
Create.CustomSettingsMenu({
  page: "ui/index.html",
  sidebar: { label: "Anime Hub" },
  onMessage: (payload) => {
    if (payload.action === "openOverlay") {
      noc.ui.openOverlay({ title: "Мини-окно", page: "ui/mini.html", width: 320, height: 220 });
      return { ok: true };
    }
    return { echo: payload };
  }
});

// ui/index.html (изолированный iframe)
window.parent.postMessage({ __nocRpc: true, id: 1, payload: { action: "openOverlay" } }, "*");
window.addEventListener("message", (ev) => {
  if (ev.data && ev.data.__nocRpcReply) console.log(ev.data.result);
});`,
    },
    manifest: {
      title: 'Манифест пакета manifest.json (v2) и права',
      subtitle: 'Права проверяются перед запуском кода (High: chat.send, orders.action, ui.theme; Medium: network:*, chat.read/draft, orders.read, ai.complete, ui.custom_page, ui.overlay; Low: ui.settings, ui.sidebar, storage, notifications)',
      code: `{
  "manifest_version": 2,
  "id": "com.example.myplugin",
  "name": "Мой плагин",
  "version": "1.0.0",
  "description": "Краткое описание плагина",
  "author": "Developer",
  "api_version": "2.0",
  "min_app_version": "0.1.0",
  "entry": "index.js",
  "ui": {
    "sidebar": { "label": "Мой плагин", "icon": "assets/icon.svg" },
    "custom_page": "ui/index.html"
  },
  "permissions": {
    "required": ["ui.settings", "ui.sidebar", "ui.custom_page", "storage"],
    "optional": ["notifications"],
    "network": ["https://api.example.com/*"]
  },
  "permission_reasons": {
    "network:https://api.example.com/*": "Загрузка данных внешнего API."
  }
}`,
    },
    cli: {
      title: 'Инструмент командной строки noc-cli',
      subtitle: 'Генерация шаблонов, проверка безопасности и сборка .nocpl',
      code: `# 1. Создать новый проект (settings или custom-page)
noc-cli init com.example.myplugin --name "My Plugin" --template custom-page

# 2. Проверить manifest, Zip-лимиты и выполнить JS в песочнице
noc-cli validate ./myplugin

# 3. Упаковать в .nocpl архив с SHA-256 контрольной суммой
noc-cli pack ./myplugin --out ./myplugin-1.0.0.nocpl

# 4. Запустить отслеживание изменений и копирование в папку плагинов
noc-cli dev ./myplugin --target "%APPDATA%\\Noctilun\\plugins"`,
    },
  };

  const webhookSpecSnippet = `// Запрос от Noctilun (POST <endpoint>)
{
  "model": "external-agent",
  "prompt": "Запрос пользователя",
  "tools": [{ "name": "funpay_get_chats", "description": "...", "input_schema": {} }],
  "tool_result": null
}

// Ответ А — вызвать инструмент:
{ "tool_calls": [{ "name": "funpay_get_chats", "arguments": { "limit": 10 } }] }

// Ответ Б — финальный ответ:
{ "text": "Готовый ответ", "thinking": "Опциональные рассуждения" }`;

  const selectedLogPlugin = $derived(
    pluginsStore.plugins.find((p) => p.id === selectedLogPluginId) ?? null
  );

  function formatTime(ms: number): string {
    return new Date(ms).toLocaleTimeString('ru-RU', { hour12: false });
  }
</script>

<div class="dev-scroll">
  <div class="dev-container">
    <!-- Clean Settings-matched Header -->
    <header class="dev-header">
      <div class="header-left">
        <h1 class="page-title">Для разработчиков</h1>
        <p class="header-subtitle">
          Среда QuickJS, отладка плагинов, справочник SDK и подключение MCP
        </p>
      </div>

      <div class="header-actions">
        {#if onNavigate}
          <SecondaryButton size="md" onclick={() => onNavigate('plugins')}>
            К плагинам
          </SecondaryButton>
        {/if}
      </div>
    </header>

    <!-- 4 Clean Sections -->
    <nav class="dev-tabs" aria-label="Подразделы разработчика">
      <button type="button" class:active={activeSection === 'system'} onclick={() => (activeSection = 'system')}>
        <Cpu size={14} strokeWidth={1.5} />
        <span>Система и среда</span>
      </button>
      <button type="button" class:active={activeSection === 'debug'} onclick={() => (activeSection = 'debug')}>
        <Terminal size={14} strokeWidth={1.5} />
        <span>Отладка и песочница</span>
      </button>
      <button type="button" class:active={activeSection === 'docs'} onclick={() => (activeSection = 'docs')}>
        <BookOpen size={14} strokeWidth={1.5} />
        <span>SDK, Манифест и CLI</span>
      </button>
      <button type="button" class:active={activeSection === 'mcp'} onclick={() => (activeSection = 'mcp')}>
        <Server size={14} strokeWidth={1.5} />
        <span>MCP и Агенты</span>
      </button>
    </nav>

    <!-- SECTION 1: SYSTEM -->
    {#if activeSection === 'system'}
      <Card>
        {#snippet header()}
          <div class="card-head-row">
            <div>
              <h2 class="card-title">Параметры песочницы и хоста</h2>
              <p class="card-sub">Актуальные квоты безопасности и изоляции Noctilun</p>
            </div>
          </div>
        {/snippet}

        <div class="clean-rows">
          {#each runtimeSpecs as item (item.label)}
            <div class="clean-row">
              <div class="row-info">
                <span class="row-title">{item.label}</span>
                <span class="row-desc">{item.desc}</span>
              </div>
              <span class="row-value">{item.value}</span>
            </div>
          {/each}
        </div>
      </Card>

      <DevModePanel />

    <!-- SECTION 2: DEBUG & LIVE SANDBOX -->
    {:else if activeSection === 'debug'}
      <Card>
        {#snippet header()}
          <div class="card-head-row">
            <div class="log-picker">
              <label for="dev-plugin-select" class="card-title">Логи плагина:</label>
              <select
                id="dev-plugin-select"
                class="clean-select"
                bind:value={selectedLogPluginId}
                onchange={() => loadPluginLogs(selectedLogPluginId)}
              >
                {#each pluginsStore.plugins as p (p.id)}
                  <option value={p.id}>{p.name} ({p.id})</option>
                {/each}
              </select>
            </div>
            <div class="head-btns">
              <SecondaryButton size="sm" onclick={() => loadPluginLogs(selectedLogPluginId)} disabled={isLoadingLogs}>
                <RefreshCw size={12} strokeWidth={1.5} />
                <span>Обновить</span>
              </SecondaryButton>
              <SecondaryButton size="sm" onclick={reloadSelectedPlugin} disabled={isReloadingPlugin || !selectedLogPluginId}>
                <Play size={12} strokeWidth={1.5} />
                <span>Hot Reload</span>
              </SecondaryButton>
            </div>
          </div>
        {/snippet}

        {#if selectedLogPlugin?.crashed_reason}
          <div class="crash-banner">
            <AlertTriangle size={14} strokeWidth={1.5} />
            <span>Watchdog: {selectedLogPlugin.crashed_reason}</span>
          </div>
        {/if}

        <div class="console-box">
          {#each pluginLogs as entry, idx (idx)}
            <div class="console-line" class:err={entry.level === 'error'}>
              <span class="c-time">{formatTime(entry.timestamp_ms)}</span>
              <span class="c-lvl">{entry.level.toUpperCase()}</span>
              <span class="c-msg">{entry.message}</span>
            </div>
          {:else}
            <div class="console-empty">
              Логи плагина пусты. Используйте <code>noc.log(...)</code> или <code>noc.error(...)</code>.
            </div>
          {/each}
        </div>
      </Card>

      <Card>
        {#snippet header()}
          <div class="card-head-row">
            <div>
              <h2 class="card-title">Песочница проверки JS (Live)</h2>
              <p class="card-sub">Тестирование скриптов через MCP-инструмент plugins_validate_js с CPU Watchdog</p>
            </div>
            <SecondaryButton size="sm" onclick={runQuickJsTest} disabled={isCheckingJs}>
              <Play size={12} strokeWidth={1.5} />
              <span>{isCheckingJs ? 'Выполнение...' : 'Запустить в QuickJS'}</span>
            </SecondaryButton>
          </div>
        {/snippet}

        <div class="sandbox-stack">
          <textarea class="code-editor" rows={8} bind:value={testJsCode} spellcheck="false"></textarea>
          {#if jsCheckOutput}
            <pre class="code-output">{jsCheckOutput}</pre>
          {/if}
        </div>
      </Card>

    <!-- SECTION 3: CLEAN FOCUSED DOCS -->
    {:else if activeSection === 'docs'}
      {@const currentDoc = docSnippets[activeDoc]}
      <div class="topic-pills" role="tablist">
        <button type="button" role="tab" aria-selected={activeDoc === 'noc'} class:active={activeDoc === 'noc'} onclick={() => (activeDoc = 'noc')}>
          noc.* API
        </button>
        <button type="button" role="tab" aria-selected={activeDoc === 'widgets'} class:active={activeDoc === 'widgets'} onclick={() => (activeDoc === 'widgets')}>
          Create.SettingMenu
        </button>
        <button type="button" role="tab" aria-selected={activeDoc === 'custom'} class:active={activeDoc === 'custom'} onclick={() => (activeDoc === 'custom')}>
          Custom Page &amp; Overlay
        </button>
        <button type="button" role="tab" aria-selected={activeDoc === 'manifest'} class:active={activeDoc === 'manifest'} onclick={() => (activeDoc === 'manifest')}>
          Manifest v2 и права
        </button>
        <button type="button" role="tab" aria-selected={activeDoc === 'cli'} class:active={activeDoc === 'cli'} onclick={() => (activeDoc === 'cli')}>
          noc-cli
        </button>
      </div>

      <Card>
        {#snippet header()}
          <div class="card-head-row">
            <div>
              <h2 class="card-title">{currentDoc.title}</h2>
              <p class="card-sub">{currentDoc.subtitle}</p>
            </div>
            <SecondaryButton size="sm" onclick={() => copySnippet(currentDoc.code, currentDoc.title)}>
              <Copy size={12} strokeWidth={1.5} />
              <span>Копировать</span>
            </SecondaryButton>
          </div>
        {/snippet}

        <pre class="code-pre">{currentDoc.code}</pre>
      </Card>

    <!-- SECTION 4: MCP & AGENTS -->
    {:else if activeSection === 'mcp'}
      <Card>
        {#snippet header()}
          <div class="card-head-row">
            <div>
              <h2 class="card-title">Конфиг внешнего MCP-клиента (noctilun-mcp)</h2>
              <p class="card-sub">Для Claude Desktop, Cursor, Antigravity или Cline</p>
            </div>
            <div class="head-btns">
              <SecondaryButton size="sm" onclick={loadMcpDiagnostics} disabled={isLoadingMcp}>
                <RefreshCw size={12} strokeWidth={1.5} />
                <span>Обновить</span>
              </SecondaryButton>
              <SecondaryButton size="sm" onclick={() => copySnippet(mcpConfigJson, 'Конфиг noctilun-mcp')} disabled={!mcpConfigJson}>
                <Copy size={12} strokeWidth={1.5} />
                <span>Копировать JSON</span>
              </SecondaryButton>
            </div>
          </div>
        {/snippet}

        <pre class="code-pre">{mcpConfigJson || 'Загрузка конфигурации MCP...'}</pre>
      </Card>

      <Card>
        {#snippet header()}
          <div class="card-head-row">
            <div>
              <h2 class="card-title">Подключённые серверы MCP ({mcpServers.length})</h2>
              <p class="card-sub">Встроенные инструменты Noctilun и внешние stdio / HTTP+SSE серверы</p>
            </div>
            <SecondaryButton size="sm" onclick={() => (mcpModalOpen = true)}>
              <Server size={12} strokeWidth={1.5} />
              <span>Управлять MCP</span>
            </SecondaryButton>
          </div>
        {/snippet}

        {#if mcpServers.length === 0}
          <p class="empty-note">Серверы не загружены или активен веб-режим.</p>
        {:else}
          <div class="clean-rows">
            {#each mcpServers as srv (srv.id)}
              <div class="clean-row">
                <div class="row-info">
                  <span class="row-title">{srv.name} (<code>{srv.id}</code>)</span>
                  <span class="row-desc">{srv.tools.map((t) => t.name).join(', ') || srv.description}</span>
                </div>
                <span class="row-value">{srv.connected ? 'Подключён' : 'Отключён'} · {srv.tools.length} инстр.</span>
              </div>
            {/each}
          </div>
        {/if}
      </Card>

      <Card>
        {#snippet header()}
          <div class="card-head-row">
            <div>
              <h2 class="card-title">Контракт Webhook-агента</h2>
              <p class="card-sub">Цикл tool_calls ↔ tool_result до 5 шагов</p>
            </div>
            <SecondaryButton size="sm" onclick={() => copySnippet(webhookSpecSnippet, 'Контракт Webhook')}>
              <Copy size={12} strokeWidth={1.5} />
              <span>Копировать</span>
            </SecondaryButton>
          </div>
        {/snippet}

        <pre class="code-pre">{webhookSpecSnippet}</pre>
      </Card>

      {#if mcpAudit.length > 0}
        <Card>
          {#snippet header()}
            <div class="card-head-row">
              <div>
                <h2 class="card-title">Журнал вызовов MCP ({mcpAudit.length})</h2>
                <p class="card-sub">Последние обращения агентов к инструментам</p>
              </div>
            </div>
          {/snippet}

          <div class="console-box compact">
            {#each mcpAudit.slice(0, 12) as entry, idx (`${entry.timestamp_ms}_${idx}`)}
              <div class="console-line" class:err={!entry.ok}>
                <span class="c-time">{formatTime(entry.timestamp_ms)}</span>
                <span class="c-lvl">{entry.ok ? 'OK' : 'DENY'}</span>
                <span class="c-msg">{entry.tool_name} ({entry.duration_ms} мс) — {entry.result_preview}</span>
              </div>
            {/each}
          </div>
        </Card>
      {/if}
    {/if}
  </div>
</div>

<McpHubModal bind:open={mcpModalOpen} onChanged={loadMcpDiagnostics} />

<style>
  .dev-scroll {
    width: 100%;
    height: 100%;
    overflow-y: auto;
  }

  .dev-container {
    max-width: 920px;
    margin: 0 auto;
    padding: 24px 32px 48px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .dev-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--border-divider);
  }

  .header-left {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .page-title {
    margin: 0;
    font-size: 24px;
    font-weight: 600;
    letter-spacing: -0.025em;
    color: var(--text-primary);
  }

  .header-subtitle {
    margin: 0;
    font-size: 13px;
    color: var(--text-secondary);
  }

  .header-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .dev-tabs {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 10px;
    overflow-x: auto;
  }

  .dev-tabs button {
    height: 32px;
    padding: 0 12px;
    border-radius: 7px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12.5px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
    cursor: pointer;
    transition: background-color 140ms ease, color 140ms ease;
  }

  .dev-tabs button:hover {
    color: var(--text-primary);
  }

  .dev-tabs button.active {
    background: var(--bg-surface);
    border-color: var(--border-divider);
    color: var(--text-primary);
  }

  .card-head-row {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .card-title {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .card-sub {
    margin: 2px 0 0;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .head-btns {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .clean-rows {
    display: flex;
    flex-direction: column;
  }

  .clean-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 12px 0;
    border-bottom: 1px solid var(--border-divider);
  }

  .clean-row:first-child {
    padding-top: 0;
  }

  .clean-row:last-child {
    padding-bottom: 0;
    border-bottom: none;
  }

  .row-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .row-title {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .row-title code {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .row-desc {
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .row-value {
    font-size: 12px;
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    color: var(--text-primary);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .topic-pills {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .topic-pills button {
    height: 30px;
    padding: 0 12px;
    border-radius: 8px;
    border: 1px solid var(--border-divider);
    background: var(--bg-card);
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
  }

  .topic-pills button:hover {
    color: var(--text-primary);
    border-color: var(--border-hover);
  }

  .topic-pills button.active {
    background: var(--bg-surface);
    border-color: var(--border-hover);
    color: var(--text-primary);
  }

  .sandbox-stack {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .code-editor,
  .code-output,
  .code-pre {
    margin: 0;
    padding: 12px 14px;
    border-radius: 8px;
    border: 1px solid var(--border-divider);
    background: var(--bg-input);
    color: var(--text-primary);
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.5;
    overflow: auto;
  }

  .code-editor {
    width: 100%;
    resize: vertical;
    outline: none;
  }

  .code-editor:focus {
    border-color: var(--border-hover);
  }

  .code-output {
    color: var(--text-secondary);
    max-height: 200px;
  }

  .log-picker {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .clean-select {
    height: 28px;
    padding: 0 10px;
    border-radius: 6px;
    border: 1px solid var(--border-divider);
    background: var(--bg-input);
    color: var(--text-primary);
    font-size: 12px;
    outline: none;
  }

  .crash-banner {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    margin-bottom: 10px;
    border-radius: 8px;
    border: 1px solid rgba(229, 72, 77, 0.35);
    color: var(--color-danger);
    font-family: var(--font-mono);
    font-size: 12px;
  }

  .console-box {
    padding: 12px;
    border-radius: 8px;
    border: 1px solid var(--border-divider);
    background: var(--bg-input);
    min-height: 180px;
    max-height: 320px;
    overflow-y: auto;
    font-family: var(--font-mono);
    font-size: 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .console-box.compact {
    min-height: 80px;
    max-height: 220px;
  }

  .console-line {
    display: grid;
    grid-template-columns: 72px 54px minmax(0, 1fr);
    gap: 12px;
    padding: 4px 6px;
    border-radius: 4px;
    font-variant-numeric: tabular-nums;
  }

  .console-line.err {
    background: rgba(229, 72, 77, 0.1);
    color: var(--color-danger);
  }

  .c-time { color: var(--text-muted); }
  .c-lvl { font-weight: 600; color: var(--text-secondary); }
  .console-line.err .c-lvl { color: var(--color-danger); }
  .c-msg { word-break: break-word; }

  .console-empty,
  .empty-note {
    margin: auto;
    font-size: 12px;
    color: var(--text-muted);
    text-align: center;
  }
</style>
