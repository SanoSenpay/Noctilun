<script lang="ts">
  import {
    Bot,
    Cpu,
    ArrowUp,
    Shield,
    Check,
    Copy,
    ChevronUp,
    ChevronRight,
    Terminal,
    X,
    Plus,
    RefreshCw,
    Server,
    AlertCircle,
    ExternalLink,
    Settings as SettingsIcon,
  } from '@lucide/svelte';
  import { tick } from 'svelte';
  import { accountsStore } from '../lib/accounts.svelte';
  import {
    aiBridge,
    AI_PROVIDER_PRESETS,
    type DiscoveredModel,
    type AiProvider,
    type ExecutedMcpToolCall,
    type McpServerStatus,
    type McpAuditEntry,
    type PendingMcpConfirmation,
  } from '../lib/ai-bridge';
  import { toastStore } from '../lib/toast.svelte';
  import RunActionButton, { type StepItem } from '../components/RunActionButton.svelte';
  import AgentMessageActions from '../components/AgentMessageActions.svelte';
  import FoxenNickname from '../components/FoxenNickname.svelte';
  import McpHubModal from '../components/McpHubModal.svelte';
  import { renderMarkdown } from '../lib/markdown';

  let { onNavigate }: { onNavigate?: (route: string) => void } = $props();

  // Dynamic AI Configuration & Discovered Models
  let aiConfig = $state(aiBridge.getConfig());
  let discoveredModels = $state<DiscoveredModel[]>([]);
  let selectedModelId = $state<string>(aiConfig.model || 'local-model');
  let isModelMenuOpen = $state(false);
  let modelDropdownRef = $state<HTMLElement | null>(null);
  let isMcpModalOpen = $state(false);
  let isGenerating = $state(false);
  let isScanningServers = $state(false);
  let scanError = $state<string | null>(null);
  let showCustomEndpointBox = $state(false);
  let customEndpointInput = $state(aiConfig.endpoint);
  let isCopiedCommand = $state<string | null>(null);
  let promptTextareaRef = $state<HTMLTextAreaElement | null>(null);

  function autoResizePrompt(el: HTMLTextAreaElement | null) {
    if (!el) return;
    el.style.height = 'auto';
    const newHeight = Math.min(el.scrollHeight, 180);
    el.style.height = `${newHeight}px`;
  }

  export interface ChatPendingConfirmation extends PendingMcpConfirmation {
    status?: 'pending' | 'running' | 'approved' | 'rejected';
    execOutput?: string;
    execError?: string;
  }

  export interface AgentMessage {
    id: string;
    role: 'user' | 'assistant';
    content: string;
    modelName?: string;
    durationMs?: number;
    thinking?: string;
    toolCall?: {
      tool: string;
      params: string;
      output: string;
    };
    toolCalls?: ExecutedMcpToolCall[];
    pendingConfirmations?: ChatPendingConfirmation[];
    codeSnippet?: {
      language: string;
      code: string;
    };
  }

  const DEFAULT_WELCOME_MESSAGE: AgentMessage = {
    id: 'welcome-seed',
    role: 'assistant',
    content: 'Здравствуйте! Я ИИ-ассистент Noctilun для работы с FunPay и плагинами. Могу анализировать чаты и заказы, помогать со спорами и создавать QuickJS-плагины через MCP.',
    modelName: aiConfig.model || 'ИИ-ассистент',
    durationMs: 0,
  };

  let messages = $state<AgentMessage[]>([DEFAULT_WELCOME_MESSAGE]);

  // Load chat history from localStorage
  $effect(() => {
    try {
      const saved = localStorage.getItem('noctilun_agent_chat_history');
      if (saved) {
        const parsed = JSON.parse(saved);
        if (Array.isArray(parsed) && parsed.length > 0) {
          messages = parsed;
        }
      }
    } catch {}
  });

  function saveHistory(msgs: AgentMessage[]) {
    try {
      localStorage.setItem('noctilun_agent_chat_history', JSON.stringify(msgs));
    } catch {}
  }

  let inputText = $state('');
  let messagesContainer = $state<HTMLElement | null>(null);
  let actionStatus = $state<'idle' | 'running' | 'done'>('idle');
  let isCopiedSnippet = $state<string | null>(null);

  // Live MCP Connected Servers & Audit
  let mcpServers = $state<McpServerStatus[]>([]);
  let mcpAudit = $state<McpAuditEntry[]>([]);
  let mcpTestResult = $state<{ tool: string; output: string } | null>(null);

  const activeMcpServersCount = $derived(mcpServers.filter((s) => s.enabled).length);
  const activeMcpToolsCount = $derived(
    mcpServers.filter((s) => s.enabled).reduce((sum, s) => sum + s.tools.filter((t) => t.enabled).length, 0)
  );

  async function refreshMcpPanel() {
    mcpServers = await aiBridge.listMcpServers();
    mcpAudit = await aiBridge.getMcpAuditLog();
  }

  async function runQuickMcpTool(toolName: string) {
    try {
      const out = await aiBridge.callMcpTool(toolName, {}, false);
      mcpTestResult = { tool: toolName, output: JSON.stringify(out, null, 2) };
      mcpAudit = await aiBridge.getMcpAuditLog();
    } catch (err: any) {
      mcpTestResult = { tool: toolName, output: `Error: ${String(err)}` };
    }
  }

  async function scanAndLoadModels(deepScan = false) {
    isScanningServers = true;
    scanError = null;
    try {
      // 1. Fetch models from current configured endpoint
      const models = await aiBridge.fetchServerModels(aiConfig.provider, aiConfig.endpoint);
      if (models.length > 0) {
        discoveredModels = models;
        if (!models.some((m) => m.id === selectedModelId)) {
          selectedModelId = models[0].id;
          aiConfig.model = selectedModelId;
          aiBridge.saveConfig({ model: selectedModelId });
        }
        return;
      }

      // 2. If 0 models found, or if user explicitly requested deep scan, probe all known ports
      if (deepScan || models.length === 0) {
        const scanResults = await aiBridge.scanAllServers();
        const activeServer = scanResults.find((s) => s.online && s.models.length > 0);
        if (activeServer) {
          aiConfig.provider = activeServer.provider;
          aiConfig.endpoint = activeServer.endpoint;
          discoveredModels = activeServer.models;
          selectedModelId = activeServer.models[0].id;
          aiConfig.model = selectedModelId;
          aiBridge.saveConfig({
            provider: activeServer.provider,
            endpoint: activeServer.endpoint,
            model: selectedModelId,
          });
          toastStore.success(`Подключен ${activeServer.name} (${activeServer.models.length} моделей)`, 'Сервер найден');
          return;
        }
      }

      discoveredModels = [];
    } catch (err: any) {
      discoveredModels = [];
      scanError = err?.message || 'Не удалось связаться с локальным сервером';
    } finally {
      isScanningServers = false;
    }
  }

  function handleSelectModel(modelId: string) {
    selectedModelId = modelId;
    aiConfig.model = modelId;
    aiBridge.saveConfig({ model: modelId });
    isModelMenuOpen = false;
  }

  async function applyCustomEndpoint() {
    if (!customEndpointInput.trim()) return;
    const url = customEndpointInput.trim();
    aiConfig.endpoint = url;
    aiBridge.saveConfig({ endpoint: url });
    showCustomEndpointBox = false;
    await scanAndLoadModels(false);
  }

  async function copyTerminalCommand(cmd: string, id: string) {
    try {
      await navigator.clipboard.writeText(cmd);
      isCopiedCommand = id;
      setTimeout(() => {
        isCopiedCommand = null;
      }, 1800);
      toastStore.info('Команда скопирована', 'Терминал');
    } catch {}
  }

  $effect(() => {
    scanAndLoadModels();
    refreshMcpPanel();
  });

  async function scrollToBottom() {
    await tick();
    if (messagesContainer) {
      messagesContainer.scrollTop = messagesContainer.scrollHeight;
    }
  }

  async function handleSend() {
    if (!inputText.trim() || isGenerating) return;
    const prompt = inputText.trim();
    inputText = '';

    if (promptTextareaRef) {
      promptTextareaRef.style.height = 'auto';
    }

    // If owner replies with an explicit confirmation phrase while a confirmation card is waiting, execute directly
    const lastAssistant = [...messages]
      .reverse()
      .find((m) => m.role === 'assistant');
    const waitingConfirmations =
      lastAssistant?.pendingConfirmations?.filter((c) => !c.status || c.status === 'pending') || [];
    const isDirectConfirmText =
      /^(да|подтверждаю|разрешаю|даю разрешение|выполняй|выполни|подтвердить|ок|окей|yes|confirm|ok)[!.\s]*$/i.test(
        prompt
      );

    messages = [
      ...messages,
      {
        id: `user-${Date.now()}`,
        role: 'user',
        content: prompt,
      },
    ];
    saveHistory(messages);
    await scrollToBottom();

    if (lastAssistant && waitingConfirmations.length > 0 && isDirectConfirmText) {
      for (const item of waitingConfirmations) {
        await confirmPendingAction(lastAssistant.id, item.id);
      }
      return;
    }

    // Trigger loading spinner reasoning animation under the response position
    isGenerating = true;
    actionStatus = 'running';

    executeAgentPrompt(prompt);
  }

  function updatePendingConfirmation(
    msgId: string,
    confirmId: string,
    patch: Partial<ChatPendingConfirmation>
  ) {
    messages = messages.map((m) => {
      if (m.id !== msgId || !m.pendingConfirmations) return m;
      return {
        ...m,
        pendingConfirmations: m.pendingConfirmations.map((c) =>
          c.id === confirmId ? { ...c, ...patch } : c
        ),
      };
    });
    saveHistory(messages);
  }

  async function confirmPendingAction(msgId: string, confirmId: string) {
    const msg = messages.find((m) => m.id === msgId);
    const target = msg?.pendingConfirmations?.find((c) => c.id === confirmId);
    if (!target || target.status === 'running' || target.status === 'approved') return;

    updatePendingConfirmation(msgId, confirmId, { status: 'running', execError: undefined });
    try {
      const result = await aiBridge.callMcpTool(target.tool_name, target.arguments, true);
      const pretty =
        typeof result === 'string' ? result : JSON.stringify(result, null, 2);
      updatePendingConfirmation(msgId, confirmId, {
        status: 'approved',
        execOutput: pretty,
      });
      await refreshMcpPanel();
      toastStore.success(`Действие ${target.tool_name} выполнено`, 'Подтверждено');
    } catch (err: any) {
      const errMsg = String(err?.message || err);
      updatePendingConfirmation(msgId, confirmId, {
        status: 'pending',
        execError: errMsg,
      });
      toastStore.error(errMsg, 'Ошибка выполнения MCP');
    }
  }

  function rejectPendingAction(msgId: string, confirmId: string) {
    updatePendingConfirmation(msgId, confirmId, { status: 'rejected' });
    toastStore.info('Действие отклонено владельцем', 'Политика MCP');
  }

  function handleCancelGeneration() {
    isGenerating = false;
    actionStatus = 'idle';
  }

  function clearConversation() {
    messages = [];
    saveHistory(messages);
    isGenerating = false;
    actionStatus = 'idle';
  }

  async function executeAgentPrompt(prompt: string) {
    const activeModel = discoveredModels.find((m) => m.id === selectedModelId);
    const modelName = activeModel?.name || selectedModelId || aiConfig.model || 'Агент';

    let pendingMsg: AgentMessage | null = null;

    try {
      const historyTurns = messages
        .filter((m) => m.id !== 'welcome-seed')
        .slice(-10)
        .map((m) => ({ role: m.role, content: m.content }));

      const res = await aiBridge.queryAgent({
        prompt,
        model: selectedModelId || aiConfig.model,
        history: historyTurns,
        enableMcpTools: aiConfig.enableMcpTools ?? true,
        timeoutMs: 60000,
      });

      if (!isGenerating) return;

      pendingMsg = {
        id: `asst-${Date.now()}`,
        role: 'assistant',
        content: res.text,
        thinking: res.thinking,
        modelName: res.modelUsed || modelName,
        durationMs: res.durationMs,
        toolCalls: res.toolCalls,
        pendingConfirmations: (res.pendingConfirmations || []).map((c) => ({
          ...c,
          status: 'pending',
        })),
      };
      refreshMcpPanel();
    } catch (err: any) {
      if (!isGenerating) return;
      pendingMsg = {
        id: `asst-err-${Date.now()}`,
        role: 'assistant',
        content: `Ошибка связи с ИИ-агентом: ${err?.message || err}`,
        modelName: modelName,
        durationMs: 450,
      };
    } finally {
      if (isGenerating && pendingMsg) {
        actionStatus = 'done';
        await new Promise((r) => setTimeout(r, 300));
        messages = [...messages, pendingMsg];
        saveHistory(messages);
      }
      isGenerating = false;
      actionStatus = 'idle';
      await scrollToBottom();
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      // IME composition safety check per modern-web-guidance
      if (e.isComposing || e.keyCode === 229) {
        return;
      }
      handleSend();
    }
  }

  async function copyCode(code: string, id: string) {
    try {
      await navigator.clipboard.writeText(code);
      isCopiedSnippet = id;
      setTimeout(() => {
        isCopiedSnippet = null;
      }, 1500);
    } catch {}
  }

  function deleteMessage(msgId: string) {
    messages = messages.filter((m) => m.id !== msgId);
    saveHistory(messages);
  }

  // Close model dropdown on outside click
  $effect(() => {
    if (!isModelMenuOpen) return;
    const handleOutside = (e: PointerEvent) => {
      if (modelDropdownRef && !modelDropdownRef.contains(e.target as Node)) {
        isModelMenuOpen = false;
      }
    };
    window.addEventListener('pointerdown', handleOutside);
    return () => window.removeEventListener('pointerdown', handleOutside);
  });
</script>

<div class="ai-chat-root">
  <!-- Conversation Viewport (Strictly above the input bar) -->
  <main class="chat-viewport" bind:this={messagesContainer}>
    {#if messages.length === 0 && !isGenerating}
      <!-- Ultra-Clean Unslopped Apple/Obsidian Workspace Canvas -->
      <div class="empty-agent-workspace">
        <div class="workspace-card">
          <div class="card-icon-slot">
            <Cpu size={20} strokeWidth={1.75} />
          </div>
          <h2 class="workspace-title">Локальный ИИ-ассистент</h2>
          <p class="workspace-desc">
            Изолированная нейросеть для анализа диалогов FunPay, проверки заказов и безопасной генерации скриптов автовыдачи QuickJS.
          </p>

          <div class="workspace-status-row">
            {#if discoveredModels.length > 0}
              <div class="status-badge connected">
                <span class="status-live-dot"></span>
                <span>{discoveredModels.length} {discoveredModels.length === 1 ? 'модель готова' : 'моделей доступно'}</span>
              </div>
            {:else}
              <button
                type="button"
                class="status-badge disconnected clickable"
                onclick={() => (isModelMenuOpen = true)}
              >
                <span class="status-warn-dot"></span>
                <span>Сервер не обнаружен · Нажмите для поиска</span>
              </button>
            {/if}

            <div class="status-badge neutral">
              <Shield size={11} />
              <span>100% Offline · DPAPI Vault</span>
            </div>
          </div>

          <div class="workspace-hints-line">
            <span class="hint-item"><kbd class="key-tag">Enter</kbd> отправить</span>
            <span class="hint-dot">·</span>
            <span class="hint-item"><kbd class="key-tag">Shift + Enter</kbd> новая строка</span>
          </div>
        </div>
      </div>
    {:else}
      <!-- Messages Thread -->
      <div class="thread-container">
        <div class="thread-top-bar">
          <span class="thread-bar-title">Локальная сессия</span>
          <button
            type="button"
            class="new-chat-pill-btn"
            onclick={clearConversation}
            title="Начать новый диалог и очистить историю"
          >
            <Plus size={12} />
            <span>Новый чат</span>
          </button>
        </div>

        {#each messages as msg, idx (msg.id ? `${msg.id}::${idx}` : idx)}
          <div
            class="thread-row"
            class:row-user={msg.role === 'user'}
            class:row-assistant={msg.role === 'assistant'}
          >
            {#if msg.role === 'user'}
              <div class="user-bubble-wrap">
                <div class="bubble-header">
                  <span class="sender-name">
                    <FoxenNickname
                      name={accountsStore.activeAccount?.username || 'Вы'}
                      userId={accountsStore.activeAccount?.id}
                    />
                  </span>
                </div>
                <div class="user-bubble">
                  <div class="user-markdown-content">{@html renderMarkdown(msg.content)}</div>
                </div>
              </div>
            {:else}
              <div class="agent-msg-wrap">
                <div class="agent-msg-header">
                  <span class="agent-name">{msg.modelName || 'ИИ-ассистент'}</span>
                  <span class="agent-duration-badge">
                    {msg.durationMs ? (msg.durationMs >= 1000 ? `${(msg.durationMs / 1000).toFixed(1)} сек` : `${msg.durationMs} мс`) : '0.8 сек'}
                  </span>
                </div>

                <!-- Thinking Block (Minimalist Disclosure) -->
                {#if msg.thinking}
                  <details class="minimal-thinking">
                    <summary class="thinking-summary">
                      <span class="arrow-wrap"><ChevronRight size={11} /></span>
                      <span>Рассуждения модели</span>
                    </summary>
                    <div class="thinking-body">
                      <pre class="thinking-pre">{msg.thinking}</pre>
                    </div>
                  </details>
                {/if}

                <!-- Real Executed MCP Tool Calls -->
                {#if msg.toolCalls && msg.toolCalls.length > 0}
                  {#each msg.toolCalls as tc}
                    <details class="minimal-thinking">
                      <summary class="thinking-summary">
                        <span class="arrow-wrap"><ChevronRight size={11} /></span>
                        <span class="tool-dot"></span>
                        <span class="tool-name">{tc.server_id}.{tc.tool_name}</span>
                        <span class="tool-output-sep">·</span>
                        <span>{tc.ok ? `${tc.duration_ms} мс` : 'Ошибка политики'}</span>
                      </summary>
                      <div class="thinking-body">
                        <pre class="thinking-pre">{tc.output}</pre>
                      </div>
                    </details>
                  {/each}
                {:else if msg.toolCall}
                  <div class="minimal-mcp-pill">
                    <span class="tool-dot"></span>
                    <span class="tool-name">{msg.toolCall.tool}</span>
                    <span class="tool-output-sep">→</span>
                    <span class="tool-out">{msg.toolCall.output}</span>
                  </div>
                {/if}

                <!-- Response Text (Full Markdown & Line-Breaks Support) -->
                <div class="agent-prose">
                  {@html renderMarkdown(msg.content)}
                </div>

                <!-- Interactive Policy Confirmation Cards -->
                {#if msg.pendingConfirmations && msg.pendingConfirmations.length > 0}
                  <div class="pending-confirm-list">
                    {#each msg.pendingConfirmations as pc (pc.id)}
                      <div
                        class="pending-confirm-card"
                        class:is-approved={pc.status === 'approved'}
                        class:is-rejected={pc.status === 'rejected'}
                      >
                        <div class="confirm-head">
                          <span class="confirm-badge">
                            <Shield size={12} />
                            <span>{pc.server_id}.{pc.tool_name}</span>
                          </span>
                          <span class="confirm-state-tag">
                            {#if pc.status === 'approved'}
                              Выполнено
                            {:else if pc.status === 'rejected'}
                              Отклонено
                            {:else if pc.status === 'running'}
                              Выполняется...
                            {:else}
                              Требует подтверждения
                            {/if}
                          </span>
                        </div>

                        <div class="confirm-summary">{pc.summary}</div>

                        {#if pc.execError}
                          <div class="confirm-err">{pc.execError}</div>
                        {/if}

                        {#if pc.execOutput}
                          <details class="minimal-thinking" style="margin-top: 6px;">
                            <summary class="thinking-summary">Результат выполнения</summary>
                            <div class="thinking-body">
                              <pre class="thinking-pre">{pc.execOutput}</pre>
                            </div>
                          </details>
                        {/if}

                        {#if !pc.status || pc.status === 'pending' || pc.status === 'running'}
                          <div class="confirm-actions">
                            <button
                              type="button"
                              class="confirm-btn-approve"
                              disabled={pc.status === 'running'}
                              onclick={() => confirmPendingAction(msg.id, pc.id)}
                            >
                              <Check size={13} />
                              <span>{pc.status === 'running' ? 'Отправка...' : 'Подтвердить и выполнить'}</span>
                            </button>
                            <button
                              type="button"
                              class="confirm-btn-reject"
                              disabled={pc.status === 'running'}
                              onclick={() => rejectPendingAction(msg.id, pc.id)}
                            >
                              <X size={13} />
                              <span>Отклонить</span>
                            </button>
                          </div>
                        {/if}
                      </div>
                    {/each}
                  </div>
                {/if}

                <!-- Code Block (Minimalist Obsidian) -->
                {#if msg.codeSnippet}
                  <div class="minimal-code-block">
                    <div class="code-top">
                      <span class="code-lang">{msg.codeSnippet.language}</span>
                      <button
                        type="button"
                        class="copy-btn"
                        onclick={() => copyCode(msg.codeSnippet!.code, msg.id)}
                      >
                        {#if isCopiedSnippet === msg.id}
                          <span class="green-check"><Check size={11} /></span>
                          <span>Скопировано</span>
                        {:else}
                          <Copy size={11} />
                          <span>Копировать</span>
                        {/if}
                      </button>
                    </div>
                    <pre class="code-content"><code>{msg.codeSnippet.code}</code></pre>
                  </div>
                {/if}

                <!-- Inline Action Disclosure -->
                <div class="agent-actions-row">
                  <AgentMessageActions
                    content={msg.content}
                    onRegenerate={() => executeAgentPrompt(msg.content)}
                    onDelete={() => deleteMessage(msg.id)}
                  />
                </div>
              </div>
            {/if}
          </div>
        {/each}

        <!-- Reasoning Animation: Bare loading spinner + animated text (No Noctilun label, No plate) -->
        {#if isGenerating}
          <div class="thread-row row-assistant">
            <div class="bare-reasoning-row">
              <RunActionButton
                bind:status={actionStatus}
                onCancel={handleCancelGeneration}
              />
            </div>
          </div>
        {/if}
      </div>
    {/if}
  </main>

  <!-- Modern Prompt Input Capsule with Integrated Bottom Toolbar (Screenshot 1 Style) -->
  <div class="prompt-capsule-container">
    <div class="prompt-capsule">
      <!-- Input Textarea on Top (Auto-expanding) -->
      <div class="input-line">
        <textarea
          bind:this={promptTextareaRef}
          bind:value={inputText}
          onkeydown={handleKeydown}
          oninput={(e) => autoResizePrompt(e.currentTarget)}
          placeholder="Спросите Noctilun, @ для контекста, / для действий..."
          rows="1"
          class="minimal-textarea"
        ></textarea>
      </div>

      <!-- Bottom Integrated Toolbar inside Capsule -->
      <div class="capsule-toolbar">
        <div class="toolbar-left">
          <!-- Model Dropdown Menu with Analysis & Corporate Recommendations -->
          <div class="dropdown-anchor" bind:this={modelDropdownRef}>
            <button
              type="button"
              class="toolbar-pill-btn"
              class:menu-active={isModelMenuOpen}
              onclick={() => (isModelMenuOpen = !isModelMenuOpen)}
              title="Выбор локального ИИ-агента"
            >
              <span class="pill-plus">+</span>
              <span class="pill-model-text">
                {discoveredModels.find((m) => m.id === selectedModelId)?.name || (discoveredModels.length > 0 ? discoveredModels[0].name : 'Локальный агент')}
              </span>
              <span class="chevron-wrap" class:open={isModelMenuOpen}>
                <ChevronUp size={11} />
              </span>
            </button>

            <!-- Upward Floating Animated Dropdown Menu -->
            {#if isModelMenuOpen}
              <div class="model-dropdown-menu">
                <div class="menu-head">
                  <div class="menu-head-title-col">
                    <span class="menu-title">Локальные ИИ-агенты</span>
                    <span class="menu-sub-prov">{aiConfig.provider.toUpperCase()} · {aiConfig.endpoint}</span>
                  </div>
                  <button
                    type="button"
                    class="menu-refresh-btn"
                    onclick={() => scanAndLoadModels(true)}
                    disabled={isScanningServers}
                    title="Анализ и сканирование локальных серверов на портах 1234, 11434, 1337..."
                  >
                    <span class={isScanningServers ? 'spin' : ''}>
                      <RefreshCw size={11} />
                    </span>
                    <span>Анализ</span>
                  </button>
                </div>

                {#if isScanningServers}
                  <div class="menu-scanning-box">
                    <span class="spin"><RefreshCw size={13} /></span>
                    <span class="scanning-text">Сканирование LM Studio, Ollama, Bionic...</span>
                  </div>
                {:else if discoveredModels.length > 0}
                  <div class="menu-items-list">
                    {#each discoveredModels as m}
                      <button
                        type="button"
                        class="menu-option-btn"
                        class:is-active={selectedModelId === m.id}
                        onclick={() => handleSelectModel(m.id)}
                      >
                        <div class="option-text-group">
                          <span class="opt-name">{m.name || m.id}</span>
                          <span class="opt-tag">{m.provider ? m.provider.toUpperCase() : 'OPENAI'}</span>
                        </div>
                        {#if selectedModelId === m.id}
                          <Check size={12} class="check-blue" />
                        {/if}
                      </button>
                    {/each}
                  </div>

                  <div class="menu-footer-actions">
                    {#if showCustomEndpointBox}
                      <div class="custom-endpoint-row">
                        <input
                          type="text"
                          class="menu-mini-input"
                          bind:value={customEndpointInput}
                          placeholder="http://localhost:1234/v1"
                        />
                        <button
                          type="button"
                          class="menu-apply-btn"
                          onclick={applyCustomEndpoint}
                        >
                          ОК
                        </button>
                      </div>
                    {:else}
                      <button
                        type="button"
                        class="footer-action-link"
                        onclick={() => (showCustomEndpointBox = true)}
                      >
                        + Указать адрес агента вручную
                      </button>
                    {/if}
                  </div>
                {:else}
                  <!-- Corporate-grade guidance when 0 models found -->
                  <div class="corporate-empty-guide">
                    <div class="empty-warn-badge">
                      <AlertCircle size={11} />
                      <span>Модели не обнаружены</span>
                    </div>

                    <p class="guide-lead-text">
                      Локальный сервер не запущен или модели не загружены в память.
                    </p>

                    <div class="recommendations-block">
                      <div class="rec-card">
                        <div class="rec-card-top">
                          <span class="rec-name">Ollama (Лёгкая локальная модель)</span>
                          <button
                            type="button"
                            class="copy-cmd-btn"
                            onclick={() => copyTerminalCommand('ollama pull qwen2.5:1.5b', 'ollama-qwen15')}
                          >
                            {#if isCopiedCommand === 'ollama-qwen15'}
                              <Check size={10} class="green" />
                              <span>Скопировано</span>
                            {:else}
                              <Copy size={10} />
                              <span>Команда</span>
                            {/if}
                          </button>
                        </div>
                        <code class="rec-code">ollama pull qwen2.5:1.5b</code>
                      </div>

                      <div class="rec-card">
                        <div class="rec-card-top">
                          <span class="rec-name">LM Studio (OpenAI API · порт 1234)</span>
                          <button
                            type="button"
                            class="copy-cmd-btn"
                            onclick={() => copyTerminalCommand('lms server start', 'lms-srv')}
                          >
                            {#if isCopiedCommand === 'lms-srv'}
                              <Check size={10} class="green" />
                              <span>Скопировано</span>
                            {:else}
                              <Copy size={10} />
                              <span>Команда</span>
                            {/if}
                          </button>
                        </div>
                        <code class="rec-code">lms server start</code>
                      </div>
                    </div>

                    <div class="custom-endpoint-row mt-2">
                      <input
                        type="text"
                        class="menu-mini-input"
                        bind:value={customEndpointInput}
                        placeholder="http://localhost:1234/v1"
                      />
                      <button
                        type="button"
                        class="menu-apply-btn"
                        onclick={applyCustomEndpoint}
                      >
                        Подключить
                      </button>
                    </div>

                    <div class="guide-actions-row">
                      <button
                        type="button"
                        class="btn-scan-deep"
                        onclick={() => scanAndLoadModels(true)}
                        disabled={isScanningServers}
                      >
                        <RefreshCw size={11} class={isScanningServers ? 'spin' : ''} />
                        <span>Сканировать порты</span>
                      </button>

                      {#if onNavigate}
                        <button
                          type="button"
                          class="btn-open-settings"
                          onclick={() => {
                            isModelMenuOpen = false;
                            onNavigate('settings');
                          }}
                        >
                          <SettingsIcon size={11} />
                          <span>Настройки ИИ</span>
                        </button>
                      {/if}
                    </div>
                  </div>
                {/if}
              </div>
            {/if}
          </div>

          <!-- MCP Status Button -->
          <button
            type="button"
            class="toolbar-pill-btn mcp-pill"
            onclick={() => {
              refreshMcpPanel();
              isMcpModalOpen = true;
            }}
            title="Управление MCP серверами и инструментами"
          >
            <Shield size={12} class="shield-green" />
            <span>MCP ({activeMcpServersCount} · {activeMcpToolsCount})</span>
            <span class="chevron-wrap"><ChevronUp size={11} /></span>
          </button>
        </div>

        <div class="toolbar-right">
          <!-- Circular White Send Button (Screenshot 1 Style) -->
          <button
            type="button"
            class="apple-send-btn"
            class:can-send={inputText.trim().length > 0 && !isGenerating}
            disabled={!inputText.trim() || isGenerating}
            onclick={handleSend}
            title="Отправить (Enter)"
            aria-label="Отправить запрос агенту"
          >
            <ArrowUp size={15} strokeWidth={2.4} />
          </button>
        </div>
      </div>
    </div>
  </div>

  <!-- Live MCP Hub Details Modal -->
  <McpHubModal bind:open={isMcpModalOpen} onChanged={refreshMcpPanel} />
</div>

<style>
  .ai-chat-root {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    background-color: transparent !important;
    overflow: hidden;
    position: relative;
    user-select: text;
  }

  /* Chat Viewport (Strictly above input bar with no overlap) */
  .chat-viewport {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 24px 24px 16px;
    display: flex;
    flex-direction: column;
  }

  /* Unslopped Apple/Obsidian Workspace */
  .empty-agent-workspace {
    margin: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    max-width: 480px;
    padding: 32px 16px;
    animation: fadeIn 220ms ease;
  }

  @keyframes fadeIn {
    from { opacity: 0; transform: translateY(6px); }
    to { opacity: 1; transform: translateY(0); }
  }

  .workspace-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 100%;
  }

  .card-icon-slot {
    width: 40px;
    height: 40px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-secondary);
    margin-bottom: 16px;
  }

  .workspace-title {
    font-size: 17px;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0 0 6px 0;
    letter-spacing: -0.015em;
  }

  .workspace-desc {
    font-size: 12.5px;
    color: var(--text-secondary);
    line-height: 1.5;
    margin: 0 0 16px 0;
  }

  .workspace-status-row {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 16px;
  }

  .status-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    border-radius: var(--radius-full);
    font-size: 11px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-secondary);
  }

  .status-badge.connected {
    color: var(--color-success);
    border-color: rgba(16, 185, 129, 0.25);
    background: rgba(16, 185, 129, 0.08);
  }

  .status-badge.disconnected {
    color: var(--color-warning);
    border-color: rgba(245, 158, 11, 0.25);
    background: rgba(245, 158, 11, 0.08);
  }

  .status-badge.clickable {
    cursor: pointer;
    transition: all var(--anim-ease);
  }

  .status-badge.clickable:hover {
    border-color: var(--color-warning);
  }

  .status-badge.neutral {
    color: var(--text-secondary);
  }

  .status-live-dot {
    width: 6px;
    height: 6px;
    border-radius: var(--radius-full);
    background-color: var(--color-success);
  }

  .status-warn-dot {
    width: 6px;
    height: 6px;
    border-radius: var(--radius-full);
    background-color: var(--color-warning);
  }

  .workspace-hints-line {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--text-tertiary);
  }

  .key-tag {
    font-family: var(--font-mono);
    font-size: 10px;
    padding: 2px 6px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-xs);
    color: var(--text-secondary);
  }

  .hint-dot {
    opacity: 0.4;
  }

  /* Thread Container */
  .thread-container {
    max-width: 780px;
    width: 100%;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .thread-row {
    display: flex;
    width: 100%;
  }

  .row-user {
    justify-content: flex-end;
  }

  .row-assistant {
    justify-content: flex-start;
  }

  /* User Bubble (Minimalist Obsidian) */
  .user-bubble-wrap {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    max-width: 76%;
  }

  .bubble-header {
    margin-bottom: 4px;
    padding: 0 4px;
  }

  .sender-name {
    font-size: 11px;
    font-weight: 500;
    color: var(--text-tertiary);
  }

  .user-bubble {
    padding: 12px 16px;
    background: var(--bubble-outgoing-bg);
    border: 1px solid var(--bubble-outgoing-border);
    border-radius: 16px;
    border-bottom-right-radius: 4px;
    color: var(--text-primary);
  }

  .user-markdown-content {
    font-size: 13.5px;
    line-height: 1.5;
    color: var(--text-primary);
  }

  .user-markdown-content :global(p) {
    margin: 0 0 6px 0;
    white-space: pre-wrap;
    word-break: break-word;
  }

  .user-markdown-content :global(p:last-child) {
    margin-bottom: 0;
  }

  .user-markdown-content :global(code) {
    font-family: var(--font-mono);
    font-size: 12px;
    background: var(--bg-code);
    border: 1px solid var(--border-code);
    color: var(--text-code);
    padding: 2px 6px;
    border-radius: 4px;
  }

  /* Assistant Message */
  .agent-msg-wrap {
    display: flex;
    flex-direction: column;
    max-width: 90%;
    width: 100%;
    gap: 8px;
    animation: fadeInMsg 220ms ease;
  }

  @keyframes fadeInMsg {
    from { opacity: 0; transform: translateY(4px); }
    to { opacity: 1; transform: translateY(0); }
  }

  .agent-msg-header {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .agent-name {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .agent-duration-badge {
    font-size: 10px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    padding: 1px 6px;
    border-radius: var(--radius-full);
    letter-spacing: 0.01em;
  }

  .thread-top-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 4px 2px 10px 2px;
    border-bottom: 1px solid var(--border-subtle);
    margin-bottom: 8px;
  }

  .thread-bar-title {
    font-size: 11px;
    font-weight: 500;
    color: var(--text-muted);
  }

  .new-chat-pill-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    border-radius: var(--radius-full);
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
    transition: background 0.16s ease, color 0.16s ease, border-color 0.16s ease;
  }

  .new-chat-pill-btn:hover {
    background: var(--bg-elevated);
    border-color: var(--border-hover);
    color: var(--text-primary);
  }

  /* Bare reasoning slot without header or plate */
  .bare-reasoning-row {
    display: flex;
    align-items: center;
    padding: 4px 0;
  }

  /* Minimalist Thinking Block (Apple Disclosure) */
  .minimal-thinking {
    background: transparent;
    border-left: 2px solid var(--border-divider);
    padding-left: 12px;
    margin: 2px 0;
  }

  .thinking-summary {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-tertiary);
    cursor: pointer;
    user-select: none;
    list-style: none;
    transition: color 150ms ease;
  }

  .thinking-summary::-webkit-details-marker {
    display: none;
  }

  .thinking-summary:hover {
    color: var(--text-secondary);
  }

  .arrow-wrap {
    display: flex;
    align-items: center;
    transition: transform 180ms ease;
  }

  .minimal-thinking[open] .arrow-wrap {
    transform: rotate(90deg);
  }

  .thinking-body {
    padding-top: 4px;
  }

  .thinking-pre {
    margin: 0;
    font-size: 11px;
    font-family: var(--font-mono);
    color: var(--text-tertiary);
    white-space: pre-wrap;
    line-height: 1.45;
  }

  /* Minimalist MCP Call Pill */
  .minimal-mcp-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-family: var(--font-mono);
    font-size: 11px;
    padding: 4px 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
    margin: 2px 0;
  }

  .tool-dot {
    width: 6px;
    height: 6px;
    border-radius: var(--radius-full);
    background-color: var(--color-success);
  }

  .tool-name {
    color: var(--color-accent-text);
  }

  .tool-output-sep {
    color: var(--text-tertiary);
  }

  .tool-out {
    color: var(--text-tertiary);
  }

  /* Agent Prose */
  .agent-prose {
    font-size: 13.5px;
    line-height: 1.6;
    color: var(--text-primary);
    word-break: break-word;
  }

  .agent-prose :global(p) {
    margin: 0 0 10px 0;
    line-height: 1.6;
    white-space: pre-wrap;
    word-break: break-word;
  }

  .agent-prose :global(p:last-child) {
    margin-bottom: 0;
  }

  .agent-prose :global(strong) {
    font-weight: 600;
    color: var(--text-primary);
  }

  .agent-prose :global(em) {
    font-style: italic;
    color: var(--text-secondary);
  }

  .agent-prose :global(ul),
  .agent-prose :global(ol) {
    margin: 8px 0 12px 0;
    padding-left: 20px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .agent-prose :global(ol) {
    list-style-type: decimal;
  }

  .agent-prose :global(ul) {
    list-style-type: disc;
  }

  .agent-prose :global(li) {
    line-height: 1.55;
    color: var(--text-primary);
  }

  .agent-prose :global(li > p) {
    margin: 0;
  }

  .agent-prose :global(code) {
    font-family: var(--font-mono);
    font-size: 12px;
    background: var(--bg-code);
    border: 1px solid var(--border-code);
    padding: 2px 6px;
    border-radius: 4px;
    color: var(--color-accent-text);
  }

  .agent-prose :global(pre) {
    margin: 8px 0;
    padding: 12px 16px;
    background: var(--bg-code);
    border: 1px solid var(--border-code);
    border-radius: 8px;
    overflow-x: auto;
  }

  .agent-prose :global(pre code) {
    background: transparent;
    border: none;
    padding: 0;
    color: var(--text-code);
    font-size: 12px;
    line-height: 1.5;
  }

  .agent-prose :global(blockquote) {
    margin: 8px 0;
    padding: 4px 16px;
    border-left: 3px solid var(--color-accent);
    color: var(--text-secondary);
    background: var(--bg-surface);
    border-radius: 0 4px 4px 0;
  }

  .agent-prose :global(h1),
  .agent-prose :global(h2),
  .agent-prose :global(h3),
  .agent-prose :global(h4) {
    font-weight: 600;
    color: var(--text-primary);
    margin: 16px 0 8px 0;
    line-height: 1.35;
  }

  .agent-prose :global(h1) { font-size: 17px; }
  .agent-prose :global(h2) { font-size: 15.5px; }
  .agent-prose :global(h3) { font-size: 14px; }
  .agent-prose :global(h4) { font-size: 13px; }

  .agent-prose :global(a),
  .agent-prose :global(.chat-link) {
    color: var(--color-accent-text);
    text-decoration: underline;
    text-underline-offset: 3px;
    transition: color 150ms ease;
  }

  .agent-prose :global(a:hover),
  .agent-prose :global(.chat-link:hover) {
    color: var(--color-accent-hover);
  }

  .agent-prose :global(hr) {
    border: none;
    border-top: 1px solid var(--border-subtle);
    margin: 16px 0;
  }

  /* Minimal Code Block */
  .minimal-code-block {
    background: var(--bg-code);
    border: 1px solid var(--border-code);
    border-radius: var(--radius-sm);
    overflow: hidden;
    margin: 4px 0;
  }

  .code-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 12px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border-subtle);
  }

  .code-lang {
    font-size: 10.5px;
    font-family: var(--font-mono);
    color: var(--text-tertiary);
  }

  .copy-btn {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 2px 6px;
    border-radius: var(--radius-xs);
    background: transparent;
    border: none;
    color: var(--text-tertiary);
    font-size: 10.5px;
    cursor: pointer;
    transition: color 150ms ease;
  }

  .copy-btn:hover {
    color: var(--text-primary);
  }

  .green-check {
    color: var(--color-success);
    display: flex;
    align-items: center;
  }

  .code-content {
    margin: 0;
    padding: 12px 16px;
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.5;
    color: var(--text-code);
    overflow-x: auto;
  }

  .agent-actions-row {
    display: flex;
    align-items: center;
    margin-top: 2px;
  }

  /* === Modern Prompt Capsule with Bottom Toolbar (Screenshot 1 Style) === */
  .prompt-capsule-container {
    flex-shrink: 0;
    padding: 8px 24px 20px;
    background: transparent !important;
    border-top: none !important;
    display: flex;
    justify-content: center;
    position: relative;
    z-index: 20;
  }

  .prompt-capsule {
    width: 100%;
    max-width: 780px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 18px;
    padding: 12px 16px 10px;
    box-shadow: var(--shadow-card);
    display: flex;
    flex-direction: column;
    gap: 8px;
    transition: border-color 180ms ease, box-shadow 180ms ease;
  }

  :root[data-glass="true"] .prompt-capsule,
  :root[data-theme="glass"] .prompt-capsule {
    background: var(--bg-glass-capsule) !important;
    border: 1px solid var(--border-divider) !important;
    backdrop-filter: blur(14px) !important;
    -webkit-backdrop-filter: blur(14px) !important;
  }

  .prompt-capsule:focus-within {
    border-color: var(--color-accent-border);
    box-shadow: var(--shadow-card-hover);
  }

  .input-line {
    display: flex;
    align-items: flex-start;
  }

  .minimal-textarea {
    flex: 1;
    border: none !important;
    background: transparent !important;
    outline: none !important;
    box-shadow: none !important;
    backdrop-filter: none !important;
    -webkit-backdrop-filter: none !important;
    resize: none;
    font-size: 13.5px;
    color: var(--text-primary);
    font-family: inherit;
    line-height: 1.45;
    min-height: 24px;
    max-height: 180px;
    field-sizing: content;
    min-block-size: 1.5lh;
    max-block-size: 8lh;
    overflow-y: auto;
    padding: 2px 0 6px;
    transition: height 120ms ease;
  }

  .minimal-textarea:focus {
    border: none !important;
    background: transparent !important;
    outline: none !important;
    box-shadow: none !important;
  }

  /* Integrated Bottom Toolbar inside Capsule */
  .capsule-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-top: 4px;
    border-top: 1px solid var(--border-subtle);
  }

  .toolbar-left {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .dropdown-anchor {
    position: relative;
  }

  /* Toolbar Button (like + Gemini 3.8 Flash High ^) */
  .toolbar-pill-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    border-radius: var(--radius-full);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    transition: all 150ms ease;
    user-select: none;
  }

  .toolbar-pill-btn:hover, .toolbar-pill-btn.menu-active {
    background: var(--bg-elevated);
    border-color: var(--border-divider);
    color: var(--text-primary);
  }

  .pill-plus {
    font-size: 13px;
    line-height: 1;
    color: var(--text-tertiary);
  }

  .pill-model-text {
    letter-spacing: -0.01em;
  }

  .chevron-wrap {
    display: flex;
    align-items: center;
    color: var(--text-tertiary);
    transition: transform 180ms ease;
  }

  .chevron-wrap.open {
    transform: rotate(180deg);
  }

  /* MCP Pill */
  .mcp-pill {
    background: rgba(16, 185, 129, 0.08);
    border-color: rgba(16, 185, 129, 0.18);
    color: #10b981;
  }

  .mcp-pill:hover {
    background: rgba(16, 185, 129, 0.15);
    border-color: rgba(16, 185, 129, 0.28);
    color: #10b981;
  }

  :global(.shield-green) {
    color: #10b981;
  }

  /* Upward Popover Menu with Analysis & Corporate Recommendations */
  .model-dropdown-menu {
    position: absolute;
    bottom: calc(100% + 8px);
    left: 0;
    z-index: 100;
    width: 320px;
    background: var(--bg-card);
    backdrop-filter: blur(28px);
    -webkit-backdrop-filter: blur(28px);
    border: 1px solid var(--border-divider);
    border-radius: 14px;
    box-shadow: var(--shadow-popup);
    overflow: hidden;
    animation: menuPop 180ms cubic-bezier(0.32, 0.72, 0, 1);
  }

  @keyframes menuPop {
    from { opacity: 0; transform: translateY(6px) scale(0.96); }
    to { opacity: 1; transform: translateY(0) scale(1); }
  }

  .menu-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }

  .menu-head-title-col {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .menu-title {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .menu-sub-prov {
    font-size: 9.5px;
    font-family: var(--font-mono);
    color: var(--text-tertiary);
  }

  .menu-refresh-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 4px 8px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: var(--radius-xs);
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
    transition: all var(--anim-ease);
  }

  .menu-refresh-btn:hover:not(:disabled) {
    color: var(--text-primary);
    border-color: var(--color-accent);
  }

  .menu-scanning-box {
    padding: 20px 16px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    color: var(--text-secondary);
    font-size: 12px;
    text-align: center;
  }

  .scanning-text {
    line-height: 1.4;
  }

  .menu-items-list {
    display: flex;
    flex-direction: column;
    padding: 4px;
    gap: 2px;
    max-height: 220px;
    overflow-y: auto;
  }

  .menu-option-btn {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 6px 12px;
    border-radius: var(--radius-sm);
    background: transparent;
    border: none;
    cursor: pointer;
    text-align: left;
    transition: background 150ms ease;
  }

  .menu-option-btn:hover {
    background: var(--bg-hover);
  }

  .menu-option-btn.is-active {
    background: var(--color-accent-subtle);
  }

  .option-text-group {
    display: flex;
    flex-direction: column;
  }

  .opt-name {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .opt-tag {
    font-size: 10px;
    color: var(--text-tertiary);
  }

  .menu-footer-actions {
    padding: 8px;
    border-top: 1px solid var(--border-subtle);
  }

  .footer-action-link {
    width: 100%;
    text-align: left;
    background: transparent;
    border: none;
    font-size: 11.5px;
    color: var(--color-accent-text);
    cursor: pointer;
    padding: 4px 6px;
    border-radius: var(--radius-xs);
    transition: background var(--anim-ease);
  }

  .footer-action-link:hover {
    background: var(--bg-hover);
  }

  .custom-endpoint-row {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
  }

  .menu-mini-input {
    flex: 1;
    background: var(--bg-input);
    border: 1px solid var(--border-divider);
    border-radius: var(--radius-xs);
    padding: 4px 8px;
    color: var(--text-primary);
    font-family: var(--font-mono);
    font-size: 11px;
    outline: none;
  }

  .menu-mini-input:focus {
    border-color: var(--color-accent);
  }

  .menu-apply-btn {
    padding: 4px 8px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-xs);
    color: var(--text-primary);
    font-size: 11px;
    cursor: pointer;
    transition: all var(--anim-ease);
  }

  .menu-apply-btn:hover {
    border-color: var(--color-accent);
  }

  /* Corporate Empty Guide */
  .corporate-empty-guide {
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .empty-warn-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    font-weight: 600;
    color: var(--color-warning);
    background: rgba(245, 158, 11, 0.1);
    border: 1px solid rgba(245, 158, 11, 0.2);
    padding: 2px 8px;
    border-radius: var(--radius-full);
    width: fit-content;
  }

  .guide-lead-text {
    font-size: 11.5px;
    color: var(--text-secondary);
    line-height: 1.4;
    margin: 0;
  }

  .recommendations-block {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .rec-card {
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    padding: 8px 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .rec-card.note-only {
    padding: 8px 12px;
  }

  .rec-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .rec-name {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .rec-desc {
    font-size: 10.5px;
    color: var(--text-tertiary);
    line-height: 1.35;
  }

  .rec-code {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--color-accent-text);
    background: var(--bg-code);
    padding: 2px 6px;
    border-radius: var(--radius-xs);
  }

  .copy-cmd-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10px;
    padding: 2px 6px;
    background: transparent;
    border: 1px solid var(--border-divider);
    border-radius: var(--radius-xs);
    color: var(--text-secondary);
    cursor: pointer;
  }

  .copy-cmd-btn:hover {
    color: var(--text-primary);
    border-color: var(--color-accent);
  }

  :global(.copy-cmd-btn .green) {
    color: var(--color-success);
  }

  .guide-actions-row {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
  }

  .btn-scan-deep, .btn-open-settings {
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    padding: 6px 8px;
    font-size: 11px;
    border-radius: var(--radius-xs);
    cursor: pointer;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    color: var(--text-primary);
    transition: all var(--anim-ease);
  }

  .btn-scan-deep:hover, .btn-open-settings:hover {
    border-color: var(--color-accent);
  }

  .mt-2 {
    margin-top: 8px;
  }

  :global(.check-blue) {
    color: var(--color-accent-text);
  }

  .toolbar-right {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  /* Circular Apple Send Button */
  .apple-send-btn {
    width: 32px;
    height: 32px;
    border-radius: var(--radius-full);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    color: var(--text-tertiary);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: default;
    transition: background 180ms ease, color 180ms ease, transform 180ms ease, border-color 180ms ease;
    flex-shrink: 0;
  }

  .apple-send-btn.can-send {
    background: var(--color-accent);
    border-color: transparent;
    color: #ffffff;
    cursor: pointer;
    box-shadow: var(--shadow-sm);
  }

  .apple-send-btn.can-send:hover {
    background: var(--color-accent-hover);
  }

  .apple-send-btn.can-send:active {
    transform: scale(0.95);
  }

  /* Modal */
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: var(--bg-backdrop);
    backdrop-filter: blur(10px);
    -webkit-backdrop-filter: blur(10px);
    z-index: 1000;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
    animation: fadeIn 180ms ease;
  }

  .modal-box {
    width: 100%;
    max-width: 480px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: var(--radius-lg);
    padding: 20px;
    box-shadow: var(--shadow-popup);
  }

  .modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 6px;
  }

  .modal-h {
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .modal-x {
    width: 24px;
    height: 24px;
    border-radius: var(--radius-full);
    background: transparent;
    border: none;
    color: var(--text-tertiary);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .modal-x:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .modal-desc {
    font-size: 12px;
    color: var(--text-secondary);
    margin-bottom: 16px;
    line-height: 1.5;
  }

  .mcp-cards {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .mcp-item {
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 12px;
  }

  .item-head {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 4px;
  }

  .dot-green {
    width: 6px;
    height: 6px;
    border-radius: var(--radius-full);
    background: var(--color-success);
  }

  .item-name {
    font-size: 12.5px;
    font-family: var(--font-mono);
    font-weight: 600;
    color: var(--text-primary);
  }

  .active-tag {
    font-size: 9.5px;
    font-weight: 600;
    color: var(--color-success);
    background: var(--color-success-subtle);
    padding: 2px 6px;
    border-radius: var(--radius-xs);
    margin-left: auto;
  }

  .item-desc {
    font-size: 11.5px;
    color: var(--text-secondary);
    margin-bottom: 6px;
  }

  .tool-badges {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .badge-code {
    font-size: 10px;
    font-family: var(--font-mono);
    color: var(--text-secondary);
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    padding: 2px 6px;
    border-radius: var(--radius-xs);
  }

  .pending-confirm-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 10px;
  }

  .pending-confirm-card {
    padding: 12px 14px;
    border-radius: 12px;
    background: rgba(245, 158, 11, 0.08);
    border: 1px solid rgba(245, 158, 11, 0.34);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .pending-confirm-card.is-approved {
    background: rgba(34, 197, 94, 0.08);
    border-color: rgba(34, 197, 94, 0.35);
  }

  .pending-confirm-card.is-rejected {
    background: rgba(255, 255, 255, 0.04);
    border-color: var(--border-divider);
    opacity: 0.72;
  }

  .confirm-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .confirm-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--text-primary);
  }

  .confirm-state-tag {
    font-size: 11px;
    font-weight: 600;
    color: #fbbf24;
  }

  .pending-confirm-card.is-approved .confirm-state-tag {
    color: #4ade80;
  }

  .pending-confirm-card.is-rejected .confirm-state-tag {
    color: var(--text-muted);
  }

  .confirm-summary {
    font-size: 13px;
    color: var(--text-primary);
    white-space: pre-wrap;
    word-break: break-word;
    line-height: 1.45;
  }

  .confirm-err {
    font-size: 12px;
    color: #f87171;
  }

  .confirm-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 2px;
  }

  .confirm-btn-approve,
  .confirm-btn-reject {
    height: 30px;
    padding: 0 12px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    border: 1px solid transparent;
  }

  .confirm-btn-approve {
    background: var(--color-accent);
    color: #fff;
  }

  .confirm-btn-approve:disabled,
  .confirm-btn-reject:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .confirm-btn-reject {
    background: rgba(255, 255, 255, 0.06);
    border-color: var(--border-divider);
    color: var(--text-secondary);
  }
</style>
