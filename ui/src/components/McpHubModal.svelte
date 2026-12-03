<script lang="ts">
  import {
    aiBridge,
    type McpAuditEntry,
    type McpServerStatus,
    type ExternalMcpServerInput,
  } from '../lib/ai-bridge';
  import { toastStore } from '../lib/toast.svelte';
  import Toggle from './Toggle.svelte';
  import {
    X,
    Server,
    Plus,
    RefreshCw,
    Trash2,
    ShieldCheck,
    Copy,
    Check,
    Terminal,
    Play,
    Globe,
  } from '@lucide/svelte';

  let {
    open = $bindable(false),
    onChanged,
  }: {
    open?: boolean;
    onChanged?: () => void;
  } = $props();

  type McpTab = 'servers' | 'add' | 'client' | 'audit';
  let activeTab = $state<McpTab>('servers');
  let servers = $state<McpServerStatus[]>([]);
  let audit = $state<McpAuditEntry[]>([]);
  let requireWriteConfirm = $state(true);
  let clientConfigJson = $state('');
  let isLoading = $state(false);
  let refreshingId = $state<string | null>(null);
  let testOutput = $state<{ tool: string; output: string; ok: boolean } | null>(null);
  let isCopiedConfig = $state(false);

  // Add External Server form state
  let newId = $state('');
  let newName = $state('');
  let newDesc = $state('');
  let newTransport = $state<'stdio' | 'http'>('stdio');
  let newCommand = $state('');
  let newArgsText = $state('');
  let newEnvText = $state('');
  let newHttpUrl = $state('');
  let newHeadersText = $state('');
  let isSavingExternal = $state(false);

  const EXTERNAL_TEMPLATES = [
    {
      label: 'Filesystem',
      id: 'filesystem',
      name: 'Filesystem MCP',
      desc: 'Чтение и работа с файлами локальной директории через npx',
      transport: 'stdio' as const,
      command: 'npx',
      args: '-y @modelcontextprotocol/server-filesystem .',
    },
    {
      label: 'Fetch Web',
      id: 'fetch',
      name: 'Web Fetch MCP',
      desc: 'Загрузка веб-страниц и преобразование HTML в Markdown',
      transport: 'stdio' as const,
      command: 'uvx',
      args: 'mcp-server-fetch',
    },
    {
      label: 'Memory',
      id: 'memory',
      name: 'Knowledge Memory MCP',
      desc: 'Граф долговременной памяти между сессиями',
      transport: 'stdio' as const,
      command: 'npx',
      args: '-y @modelcontextprotocol/server-memory',
    },
    {
      label: 'Local HTTP',
      id: 'local_http',
      name: 'HTTP MCP Server',
      desc: 'Внешний MCP-сервер по JSON-RPC / Streamable HTTP',
      transport: 'http' as const,
      url: 'http://127.0.0.1:8787/mcp',
    },
  ];

  $effect(() => {
    if (open) {
      void loadAll();
    }
  });

  async function loadAll() {
    isLoading = true;
    try {
      const [srvList, auditList, confirmFlag, snippet] = await Promise.all([
        aiBridge.listMcpServers(),
        aiBridge.getMcpAuditLog(),
        aiBridge.getWriteConfirmation(),
        aiBridge.getMcpClientConfigSnippet().catch(() => null),
      ]);
      servers = srvList;
      audit = auditList;
      requireWriteConfirm = confirmFlag;
      if (snippet) {
        clientConfigJson = JSON.stringify(snippet, null, 2);
      }
    } finally {
      isLoading = false;
    }
  }

  function applyTemplate(tpl: (typeof EXTERNAL_TEMPLATES)[number]) {
    newId = tpl.id;
    newName = tpl.name;
    newDesc = tpl.desc;
    newTransport = tpl.transport;
    if (tpl.transport === 'stdio') {
      newCommand = tpl.command;
      newArgsText = tpl.args;
      newHttpUrl = '';
    } else {
      newHttpUrl = tpl.url;
      newCommand = '';
      newArgsText = '';
    }
  }

  async function handleToggleServer(serverId: string, enabled: boolean) {
    servers = await aiBridge.toggleMcpServer(serverId, enabled);
    onChanged?.();
  }

  async function handleToggleTool(toolName: string, enabled: boolean) {
    servers = await aiBridge.toggleMcpTool(toolName, enabled);
    onChanged?.();
  }

  async function handleRefreshServer(serverId: string) {
    refreshingId = serverId;
    try {
      servers = await aiBridge.refreshExternalMcp(serverId);
      toastStore.success(`Инструменты сервера «${serverId}» обновлены`, 'MCP Hub');
      onChanged?.();
    } catch (e: any) {
      toastStore.error(String(e), 'Ошибка MCP');
      servers = await aiBridge.listMcpServers();
    } finally {
      refreshingId = null;
    }
  }

  async function handleRemoveServer(serverId: string) {
    try {
      servers = await aiBridge.removeExternalMcpServer(serverId);
      toastStore.info(`Внешний сервер «${serverId}» удалён`, 'MCP Hub');
      onChanged?.();
    } catch (e: any) {
      toastStore.error(String(e), 'Ошибка удаления');
    }
  }

  function parseKeyValueLines(raw: string): Record<string, string> {
    const out: Record<string, string> = {};
    for (const line of raw.split(/\r?\n/)) {
      const clean = line.trim();
      if (!clean) continue;
      const idx = clean.indexOf('=');
      if (idx > 0) {
        out[clean.slice(0, idx).trim()] = clean.slice(idx + 1).trim();
      }
    }
    return out;
  }

  async function handleAddExternalServer() {
    const cleanId = newId.trim().toLowerCase().replace(/[^a-z0-9_-]/g, '_');
    const cleanName = newName.trim() || cleanId;
    if (!cleanId) {
      toastStore.warning('Укажите ID сервера (латиница/цифры)', 'MCP Hub');
      return;
    }

    let payload: ExternalMcpServerInput;
    if (newTransport === 'stdio') {
      if (!newCommand.trim()) {
        toastStore.warning('Укажите команду запуска (например npx, uvx, python)', 'MCP Hub');
        return;
      }
      const args = newArgsText
        .trim()
        .split(/\s+/)
        .filter(Boolean);
      payload = {
        id: cleanId,
        name: cleanName,
        description: newDesc.trim() || `Внешний Stdio MCP (${newCommand.trim()})`,
        enabled: true,
        transport: 'stdio',
        command: newCommand.trim(),
        args,
        env: parseKeyValueLines(newEnvText),
      };
    } else {
      if (!newHttpUrl.trim()) {
        toastStore.warning('Укажите URL HTTP MCP-сервера', 'MCP Hub');
        return;
      }
      payload = {
        id: cleanId,
        name: cleanName,
        description: newDesc.trim() || `Внешний HTTP MCP (${newHttpUrl.trim()})`,
        enabled: true,
        transport: 'http',
        url: newHttpUrl.trim(),
        headers: parseKeyValueLines(newHeadersText),
      };
    }

    isSavingExternal = true;
    try {
      servers = await aiBridge.upsertExternalMcpServer(payload);
      toastStore.success(`MCP-сервер «${cleanName}» подключён`, 'MCP Hub');
      newId = '';
      newName = '';
      newDesc = '';
      newCommand = '';
      newArgsText = '';
      newEnvText = '';
      newHttpUrl = '';
      newHeadersText = '';
      activeTab = 'servers';
      onChanged?.();
    } catch (e: any) {
      toastStore.error(String(e), 'Ошибка подключения MCP');
    } finally {
      isSavingExternal = false;
    }
  }

  async function runQuickTool(toolName: string, risk: string) {
    try {
      const out = await aiBridge.callMcpTool(toolName, {}, false);
      testOutput = { tool: toolName, output: JSON.stringify(out, null, 2), ok: true };
      audit = await aiBridge.getMcpAuditLog();
    } catch (e: any) {
      const msg = String(e);
      testOutput = {
        tool: toolName,
        output:
          risk !== 'read' && msg.includes('Missing')
            ? `Инструмент требует входные параметры — ИИ-агент передаёт их автоматически.`
            : msg,
        ok: false,
      };
    }
  }

  async function copyClientSnippet() {
    if (!clientConfigJson) return;
    try {
      await navigator.clipboard.writeText(clientConfigJson);
      isCopiedConfig = true;
      setTimeout(() => (isCopiedConfig = false), 1600);
      toastStore.success('Конфиг noctilun-mcp скопирован', 'MCP Hub');
    } catch {}
  }

  const totalEnabledTools = $derived(
    servers.filter((s) => s.enabled).reduce((acc, s) => acc + s.tools.filter((t) => t.enabled).length, 0)
  );
</script>

{#if open}
  <div
    class="mcp-modal-backdrop"
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    onclick={(e) => {
      if (e.target === e.currentTarget) open = false;
    }}
    onkeydown={(e) => {
      if (e.key === 'Escape') open = false;
    }}
  >
    <div class="mcp-modal-sheet">
      <div class="mcp-modal-header">
        <div class="header-left">
          <div class="header-title-row">
            <Server size={17} class="accent-ico" />
            <h3 class="header-title">Экосистема MCP (Model Context Protocol)</h3>
          </div>
          <span class="header-sub">
            Серверов: {servers.filter((s) => s.enabled).length}/{servers.length} · Активных инструментов: {totalEnabledTools}
          </span>
        </div>

        <button type="button" class="close-btn" onclick={() => (open = false)} aria-label="Закрыть">
          <X size={16} />
        </button>
      </div>

      <div class="mcp-tabs-bar">
        <button type="button" class="tab-pill" class:active={activeTab === 'servers'} onclick={() => (activeTab = 'servers')}>
          Серверы и инструменты ({servers.length})
        </button>
        <button type="button" class="tab-pill" class:active={activeTab === 'add'} onclick={() => (activeTab = 'add')}>
          + Внешний MCP
        </button>
        <button type="button" class="tab-pill" class:active={activeTab === 'client'} onclick={() => (activeTab = 'client')}>
          Сервер Noctilun MCP
        </button>
        <button type="button" class="tab-pill" class:active={activeTab === 'audit'} onclick={() => (activeTab = 'audit')}>
          Политика и аудит ({audit.length})
        </button>
      </div>

      <div class="mcp-modal-body">
        {#if activeTab === 'servers'}
          {#if isLoading && servers.length === 0}
            <div class="empty-box">Загрузка серверов MCP...</div>
          {:else}
            <div class="servers-stack">
              {#each servers as srv (srv.id)}
                <div class="server-card" class:disabled-card={!srv.enabled}>
                  <div class="server-head">
                    <div class="server-id-col">
                      <div class="server-name-row">
                        <span class="dot-status" class:online={srv.enabled && srv.connected} class:err={srv.enabled && !srv.connected}></span>
                        <strong class="srv-name">{srv.name}</strong>
                        <code class="srv-id-code">{srv.id}</code>
                        <span class="kind-chip">{srv.kind.toUpperCase()}</span>
                      </div>
                      <p class="srv-desc">{srv.error || srv.description}</p>
                    </div>

                    <div class="server-controls">
                      {#if srv.kind !== 'builtin'}
                        <button
                          type="button"
                          class="mini-icon-btn"
                          onclick={() => handleRefreshServer(srv.id)}
                          title="Обновить список инструментов"
                        >
                          <RefreshCw size={13} class={refreshingId === srv.id ? 'spin' : ''} />
                        </button>
                        <button
                          type="button"
                          class="mini-icon-btn danger"
                          onclick={() => handleRemoveServer(srv.id)}
                          title="Удалить внешний сервер"
                        >
                          <Trash2 size={13} />
                        </button>
                      {/if}
                      <Toggle
                        checked={srv.enabled}
                        onchange={(val) => handleToggleServer(srv.id, val)}
                      />
                    </div>
                  </div>

                  {#if srv.tools.length > 0}
                    <div class="tools-chips-wrap">
                      {#each srv.tools as tool (tool.name)}
                        <div class="tool-chip" class:tool-off={!tool.enabled}>
                          <button
                            type="button"
                            class="tool-toggle-dot"
                            class:on={tool.enabled}
                            onclick={() => handleToggleTool(tool.name, !tool.enabled)}
                            title={tool.enabled ? 'Отключить инструмент' : 'Включить инструмент'}
                          ></button>
                          <button
                            type="button"
                            class="tool-run-btn"
                            onclick={() => runQuickTool(tool.name, tool.risk)}
                            title={tool.description}
                          >
                            <span>{tool.name}</span>
                            {#if tool.requires_confirmation}
                              <span class="risk-tag confirm">Confirm</span>
                            {:else if tool.risk === 'write'}
                              <span class="risk-tag write">Write</span>
                            {/if}
                            {#if tool.risk === 'read'}
                              <Play size={10} />
                            {/if}
                          </button>
                        </div>
                      {/each}
                    </div>
                  {:else}
                    <div class="no-tools-note">Нет загруженных инструментов (нажмите «Обновить» для stdio/HTTP).</div>
                  {/if}
                </div>
              {/each}
            </div>

            {#if testOutput}
              <div class="test-output-box" class:err={!testOutput.ok}>
                <div class="test-output-head">
                  <span>Тест: <code>{testOutput.tool}</code></span>
                  <button type="button" class="mini-close" onclick={() => (testOutput = null)}>Скрыть</button>
                </div>
                <pre class="test-pre">{testOutput.output}</pre>
              </div>
            {/if}
          {/if}
        {:else if activeTab === 'add'}
          <div class="add-external-pane">
            <div class="templates-row">
              <span class="tpl-label">Быстрые шаблоны:</span>
              {#each EXTERNAL_TEMPLATES as tpl (tpl.id)}
                <button type="button" class="tpl-pill" onclick={() => applyTemplate(tpl)}>
                  <Plus size={11} />
                  <span>{tpl.label}</span>
                </button>
              {/each}
            </div>

            <div class="form-grid-two">
              <div class="field">
                <label for="mcp-ext-id">ID сервера (латиница)</label>
                <input id="mcp-ext-id" class="field-input" bind:value={newId} placeholder="filesystem" />
              </div>
              <div class="field">
                <label for="mcp-ext-name">Название</label>
                <input id="mcp-ext-name" class="field-input" bind:value={newName} placeholder="Filesystem MCP" />
              </div>
            </div>

            <div class="field">
              <label for="mcp-ext-desc">Описание</label>
              <input id="mcp-ext-desc" class="field-input" bind:value={newDesc} placeholder="Краткое назначение сервера" />
            </div>

            <div class="transport-switch">
              <button type="button" class="tr-btn" class:active={newTransport === 'stdio'} onclick={() => (newTransport = 'stdio')}>
                <Terminal size={13} />
                <span>Stdio (локальная CLI-команда)</span>
              </button>
              <button type="button" class="tr-btn" class:active={newTransport === 'http'} onclick={() => (newTransport = 'http')}>
                <Globe size={13} />
                <span>HTTP / Streamable SSE</span>
              </button>
            </div>

            {#if newTransport === 'stdio'}
              <div class="form-grid-two">
                <div class="field">
                  <label for="mcp-ext-cmd">Команда</label>
                  <input id="mcp-ext-cmd" class="field-input" bind:value={newCommand} placeholder="npx" />
                </div>
                <div class="field">
                  <label for="mcp-ext-args">Аргументы (через пробел)</label>
                  <input id="mcp-ext-args" class="field-input" bind:value={newArgsText} placeholder="-y @modelcontextprotocol/server-filesystem ." />
                </div>
              </div>
              <div class="field">
                <label for="mcp-ext-env">Переменные окружения (`KEY=VALUE`, по строке)</label>
                <textarea id="mcp-ext-env" class="field-textarea" rows="2" bind:value={newEnvText} placeholder="API_KEY=..."></textarea>
              </div>
            {:else}
              <div class="field">
                <label for="mcp-ext-url">URL MCP-эндпоинта</label>
                <input id="mcp-ext-url" class="field-input" bind:value={newHttpUrl} placeholder="http://127.0.0.1:8787/mcp" />
              </div>
              <div class="field">
                <label for="mcp-ext-hdr">Заголовки (`Authorization=Bearer ...`, по строке)</label>
                <textarea id="mcp-ext-hdr" class="field-textarea" rows="2" bind:value={newHeadersText} placeholder="Authorization=Bearer ..."></textarea>
              </div>
            {/if}

            <div class="add-actions-row">
              <button type="button" class="save-primary-btn" disabled={isSavingExternal} onclick={handleAddExternalServer}>
                {isSavingExternal ? 'Подключение и проверка...' : 'Подключить MCP-сервер'}
              </button>
            </div>
          </div>
        {:else if activeTab === 'client'}
          <div class="client-info-pane">
            <p class="info-text">
              Noctilun сам может выступать полноценным MCP-сервером (<code>noctilun-mcp</code>) для Cursor, Claude Desktop или Antigravity — с инструментами FunPay, QuickJS, ресурсами <code>noctilun://...</code> и промптами.
            </p>
            <div class="snippet-header">
              <span>Конфиг <code>mcpServers</code> (JSON)</span>
              <button type="button" class="copy-pill" onclick={copyClientSnippet}>
                {#if isCopiedConfig}
                  <Check size={12} />
                  <span>Скопировано</span>
                {:else}
                  <Copy size={12} />
                  <span>Копировать JSON</span>
                {/if}
              </button>
            </div>
            <pre class="code-pre">{clientConfigJson || 'Доступно в desktop-версии Noctilun'}</pre>

            <div class="resources-list-box">
              <strong>Ресурсы MCP (Resources):</strong>
              <code>noctilun://status</code>, <code>noctilun://plugins</code>, <code>noctilun://orders/recent</code>, <code>noctilun://stats</code>, <code>noctilun://mcp/servers</code>, <code>noctilun://mcp/audit</code>
            </div>
          </div>
        {:else}
          <div class="audit-pane">
            <div class="policy-card">
              <div class="policy-text">
                <span class="policy-title">
                  <ShieldCheck size={15} />
                  <span>Спрашивать подтверждение перед отправкой / ответом на отзыв</span>
                </span>
                <span class="policy-sub">
                  При включённой настройке в чате с ИИ появляется кнопка «Подтвердить и выполнить». Финансовые операции (возврат, отмена, удаление) всегда требуют явного подтверждения.
                </span>
              </div>
              <Toggle
                checked={requireWriteConfirm}
                onchange={async (val) => {
                  requireWriteConfirm = await aiBridge.setWriteConfirmation(val);
                  onChanged?.();
                }}
              />
            </div>

            {#if audit.length === 0}
              <div class="empty-box">Журнал вызовов MCP пока пуст.</div>
            {:else}
              <div class="audit-list">
                {#each [...audit].reverse().slice(0, 30) as entry, idx (`${entry.timestamp_ms}-${idx}`)}
                  <div class="audit-row" class:deny={!entry.ok}>
                    <span class="audit-status">{entry.ok ? 'OK' : 'POLICY / ERR'}</span>
                    <span class="audit-tool">{entry.server_id}.{entry.tool_name}</span>
                    <span class="audit-ms">{entry.duration_ms} мс</span>
                    <div class="audit-preview">{entry.result_preview}</div>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .mcp-modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 1100;
    background: var(--bg-backdrop, rgba(0, 0, 0, 0.38));
    backdrop-filter: blur(6px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
  }

  .mcp-modal-sheet {
    width: min(820px, 100%);
    max-height: 86vh;
    display: flex;
    flex-direction: column;
    border-radius: 16px;
    background: var(--bg-modal, rgba(24, 24, 28, 0.92));
    border: 1px solid var(--border-subtle);
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.48);
    overflow: hidden;
  }

  :global(:root[data-theme="glass"]) .mcp-modal-sheet {
    background: rgba(255, 255, 255, 0.09);
    backdrop-filter: blur(24px) saturate(150%);
    -webkit-backdrop-filter: blur(24px) saturate(150%);
    border-color: rgba(255, 255, 255, 0.16);
  }

  .mcp-modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 20px 12px;
    border-bottom: 1px solid var(--border-divider);
  }

  .header-left {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .header-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  :global(.accent-ico) {
    color: var(--color-accent);
  }

  .header-title {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .header-sub {
    font-size: 12px;
    color: var(--text-muted);
  }

  .close-btn {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .close-btn:hover {
    background: rgba(255, 255, 255, 0.08);
    color: var(--text-primary);
  }

  .mcp-tabs-bar {
    display: flex;
    gap: 6px;
    padding: 10px 20px;
    border-bottom: 1px solid var(--border-divider);
    overflow-x: auto;
  }

  .tab-pill {
    height: 30px;
    padding: 0 12px;
    border-radius: 8px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12.5px;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
  }

  .tab-pill.active {
    background: rgba(255, 255, 255, 0.12);
    border-color: rgba(255, 255, 255, 0.16);
    color: var(--text-primary);
  }

  .mcp-modal-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 16px 20px 20px;
  }

  .servers-stack {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .server-card {
    padding: 12px 14px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--border-divider);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .server-card.disabled-card {
    opacity: 0.65;
  }

  .server-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }

  .server-id-col {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .server-name-row {
    display: flex;
    align-items: center;
    gap: 7px;
    flex-wrap: wrap;
  }

  .dot-status {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: var(--text-muted);
  }

  .dot-status.online {
    background: #22c55e;
    box-shadow: 0 0 8px rgba(34, 197, 94, 0.5);
  }

  .dot-status.err {
    background: #ef4444;
  }

  .srv-name {
    font-size: 13.5px;
    color: var(--text-primary);
  }

  .srv-id-code {
    font-size: 11px;
    padding: 1px 6px;
    border-radius: 5px;
    background: rgba(255, 255, 255, 0.07);
    color: var(--text-secondary);
  }

  .kind-chip {
    font-size: 10px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 5px;
    background: rgba(59, 130, 246, 0.16);
    color: #93c5fd;
  }

  .srv-desc {
    margin: 0;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .server-controls {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .mini-icon-btn {
    width: 28px;
    height: 28px;
    border-radius: 7px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .mini-icon-btn:hover {
    color: var(--text-primary);
    background: rgba(255, 255, 255, 0.1);
  }

  .mini-icon-btn.danger:hover {
    color: #f87171;
    border-color: rgba(239, 68, 68, 0.4);
  }

  .tools-chips-wrap {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .tool-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 8px 3px 6px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.1);
    font-size: 11.5px;
  }

  .tool-chip.tool-off {
    opacity: 0.48;
  }

  .tool-toggle-dot {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    border: none;
    padding: 0;
    background: var(--text-muted);
    cursor: pointer;
  }

  .tool-toggle-dot.on {
    background: #22c55e;
  }

  .tool-run-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-family: var(--font-mono);
    font-size: 11.5px;
    padding: 0;
    cursor: pointer;
  }

  .risk-tag {
    font-family: var(--font-sans);
    font-size: 9.5px;
    padding: 1px 4px;
    border-radius: 4px;
    font-weight: 600;
  }

  .risk-tag.confirm {
    background: rgba(245, 158, 11, 0.2);
    color: #fbbf24;
  }

  .risk-tag.write {
    background: rgba(168, 85, 247, 0.2);
    color: #d8b4fe;
  }

  .no-tools-note,
  .empty-box {
    font-size: 12px;
    color: var(--text-muted);
    padding: 10px 0;
  }

  .test-output-box {
    margin-top: 12px;
    padding: 10px 12px;
    border-radius: 10px;
    background: rgba(0, 0, 0, 0.25);
    border: 1px solid var(--border-divider);
  }

  .test-output-box.err {
    border-color: rgba(239, 68, 68, 0.35);
  }

  .test-output-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 12px;
    margin-bottom: 6px;
    color: var(--text-secondary);
  }

  .mini-close {
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-size: 11px;
    cursor: pointer;
  }

  .test-pre,
  .code-pre {
    margin: 0;
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--text-primary);
    white-space: pre-wrap;
    word-break: break-word;
    max-height: 220px;
    overflow-y: auto;
  }

  .add-external-pane {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .templates-row {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .tpl-label {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .tpl-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 26px;
    padding: 0 10px;
    border-radius: 999px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.06);
    color: var(--text-primary);
    font-size: 11.5px;
    cursor: pointer;
  }

  .form-grid-two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .field label {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .field-input,
  .field-textarea {
    padding: 8px 10px;
    border-radius: 8px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-primary);
    font-size: 12.5px;
  }

  .transport-switch {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }

  .tr-btn {
    height: 34px;
    border-radius: 9px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.04);
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    font-size: 12px;
    cursor: pointer;
  }

  .tr-btn.active {
    background: rgba(255, 255, 255, 0.12);
    border-color: var(--color-accent);
    color: var(--text-primary);
  }

  .add-actions-row {
    display: flex;
    justify-content: flex-end;
  }

  .save-primary-btn {
    height: 34px;
    padding: 0 16px;
    border-radius: 9px;
    border: none;
    background: var(--color-accent);
    color: #fff;
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }

  .save-primary-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .client-info-pane {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .info-text {
    margin: 0;
    font-size: 12.5px;
    color: var(--text-secondary);
    line-height: 1.45;
  }

  .snippet-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .copy-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 10px;
    border-radius: 7px;
    border: 1px solid var(--border-divider);
    background: rgba(255, 255, 255, 0.06);
    color: var(--text-primary);
    font-size: 11.5px;
    cursor: pointer;
  }

  .resources-list-box {
    padding: 10px 12px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--border-divider);
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.5;
  }

  .audit-pane {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .policy-card {
    padding: 12px 14px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--border-divider);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .policy-text {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .policy-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .policy-sub {
    font-size: 11.5px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .audit-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .audit-row {
    padding: 8px 10px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--border-divider);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    font-size: 11.5px;
  }

  .audit-row.deny {
    border-color: rgba(245, 158, 11, 0.35);
  }

  .audit-status {
    font-weight: 700;
    font-size: 10.5px;
    color: #22c55e;
  }

  .audit-row.deny .audit-status {
    color: #fbbf24;
  }

  .audit-tool {
    font-family: var(--font-mono);
    color: var(--text-primary);
  }

  .audit-ms {
    color: var(--text-muted);
    margin-left: auto;
  }

  .audit-preview {
    width: 100%;
    color: var(--text-secondary);
    font-family: var(--font-mono);
    font-size: 11px;
    white-space: pre-wrap;
    word-break: break-word;
  }

  :global(.spin) {
    animation: mcpSpin 0.9s linear infinite;
  }

  @keyframes mcpSpin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
</style>
