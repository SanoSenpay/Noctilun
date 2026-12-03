<script lang="ts">
  import Toggle from '../components/Toggle.svelte';
  import SearchField from '../components/SearchField.svelte';
  import PrimaryButton from '../components/PrimaryButton.svelte';
  import PluginSettingsModal from '../components/PluginSettingsModal.svelte';
  import PluginInstallModal from '../components/PluginInstallModal.svelte';
  import PluginDevToolsModal from '../components/PluginDevToolsModal.svelte';
  import { pluginsStore, type PluginInfo, type PluginPackageInspection } from '../lib/plugins.svelte';
  import { toastStore } from '../lib/toast.svelte';
  import {
    Blocks,
    RefreshCw,
    Shield,
    Bot,
    Bell,
    Upload,
    Settings,
    Trash2,
    Terminal,
    ChevronDown,
    ArrowUpRight,
    Globe,
  } from '@lucide/svelte';

  let { onNavigate }: { onNavigate?: (route: string) => void } = $props();

  let searchQuery = $state('');
  let fileInputRef = $state<HTMLInputElement | null>(null);
  let settingsModalOpen = $state(false);
  let selectedPlugin = $state<PluginInfo | null>(null);
  let devToolsOpen = $state(false);
  let devToolsPlugin = $state<PluginInfo | null>(null);
  let expandedPerms = $state<Record<string, boolean>>({});

  let installModalOpen = $state(false);
  let pendingBytes = $state<Uint8Array | null>(null);
  let pendingInspection = $state<PluginPackageInspection | null>(null);
  let isInstalling = $state(false);

  function openSettings(plugin: PluginInfo) {
    selectedPlugin = plugin;
    settingsModalOpen = true;
  }

  function openDevTools(plugin: PluginInfo) {
    devToolsPlugin = plugin;
    devToolsOpen = true;
  }

  function openCustomPage(plugin: PluginInfo) {
    onNavigate?.(`plugin:${plugin.id}`);
  }

  function togglePermDetails(pluginId: string) {
    expandedPerms[pluginId] = !expandedPerms[pluginId];
  }

  function triggerInstall() {
    fileInputRef?.click();
  }

  async function handleFileSelected(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;

    if (!file.name.endsWith('.nocpl') && !file.name.endsWith('.fxnp') && !file.name.endsWith('.zip')) {
      toastStore.error('Поддерживаются только пакеты плагинов .nocpl', 'Неверный формат');
      input.value = '';
      return;
    }

    try {
      const buf = await file.arrayBuffer();
      const bytes = new Uint8Array(buf);
      const inspection = await pluginsStore.inspectPackage(bytes);
      pendingBytes = bytes;
      pendingInspection = inspection;
      installModalOpen = true;
    } catch (err: any) {
      toastStore.error(String(err), 'Пакет плагина отклонён');
    } finally {
      input.value = '';
    }
  }

  async function handleApproveInstall(grantedPermissions: string[]) {
    if (!pendingBytes) return;
    isInstalling = true;
    try {
      const installed = await pluginsStore.installPackage(pendingBytes, grantedPermissions);
      installModalOpen = false;
      pendingBytes = null;
      pendingInspection = null;
      toastStore.success(`Плагин «${installed.name}» v${installed.version} установлен и запущен`, 'Установка завершена');
    } catch (err: any) {
      toastStore.error(String(err), 'Ошибка установки плагина');
    } finally {
      isInstalling = false;
    }
  }

  async function handleUninstall(plugin: PluginInfo) {
    try {
      await pluginsStore.uninstallPlugin(plugin.id);
      toastStore.info(`Плагин «${plugin.name}» удалён`, 'Удаление');
    } catch (err: any) {
      toastStore.error(String(err), 'Не удалось удалить плагин');
    }
  }

  const filteredPlugins = $derived(
    pluginsStore.plugins.filter((p) => {
      const q = searchQuery.toLowerCase().trim();
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.description.toLowerCase().includes(q) ||
        p.author.toLowerCase().includes(q) ||
        p.id.toLowerCase().includes(q)
      );
    })
  );

  const activeCount = $derived(
    pluginsStore.plugins.filter((p) => p.is_enabled).length
  );

  const PERMISSION_LABELS: Record<string, string> = {
    'chat.read': 'Чтение чатов',
    'chat.read.all': 'Все диалоги',
    'chat.draft': 'Подготовка черновиков',
    'chat.send': 'Отправка сообщений',
    'orders.read': 'Чтение заказов',
    'orders.action': 'Управление заказами',
    'kb.read': 'База знаний (чтение)',
    'kb.write': 'База знаний (запись)',
    'ai.complete': 'Запросы к ИИ',
    'ai.infer': 'Запросы к ИИ',
    'storage': 'Локальное хранилище',
    'storage.plugin': 'Локальное хранилище',
    'notifications': 'Уведомления',
    'notify': 'Уведомления',
    'hotkey': 'Горячие клавиши',
    'shortcuts.global': 'Глобальные клавиши',
    'ui.settings': 'Окно настроек',
    'ui.custom_page': 'Страница плагина',
    'ui.sidebar': 'Кнопка в сайдбаре',
    'ui.overlay': 'Плавающий оверлей',
    'ui.theme': 'Токены оформления',
  };

  function getPermissionLabel(perm: string): string {
    if (PERMISSION_LABELS[perm]) return PERMISSION_LABELS[perm];
    if (perm.startsWith('network:')) return `Сеть: ${perm.replace('network:', '')}`;
    if (perm.startsWith('net:')) return `Сеть: ${perm.replace('net:', '')}`;
    return perm;
  }

  function summarizePermissions(plugin: PluginInfo): string {
    const labels = plugin.permissions.map((p) => getPermissionLabel(p));
    const nets = (plugin.network || []).map((n) => n.replace(/^https?:\/\//, ''));
    const total = labels.length + nets.length;
    if (total === 0) return 'Без системных разрешений';
    const preview = labels.slice(0, 2).join(', ');
    if (nets.length > 0) {
      return labels.length > 0
        ? `${preview}${labels.length > 2 ? ` и ещё ${labels.length - 2}` : ''} · Сеть: ${nets[0]}${nets.length > 1 ? ` (+${nets.length - 1})` : ''}`
        : `Сеть: ${nets.join(', ')}`;
    }
    return labels.length > 2 ? `${preview} и ещё ${labels.length - 2}` : labels.join(', ');
  }
</script>

<div class="plugins-scroll">
  <div class="plugins-container">
    <!-- Header Bar -->
    <header class="plugins-header">
      <div class="header-left">
        <div class="title-row">
          <h1 class="page-title">Плагины</h1>
          <span class="active-summary">
            {activeCount} из {pluginsStore.plugins.length} активно
          </span>
        </div>
        <p class="header-subtitle">
          Изолированная среда QuickJS с раздельным контролем прав
        </p>
      </div>

      <div class="header-right">
        <input
          type="file"
          accept=".nocpl,.fxnp,.zip"
          bind:this={fileInputRef}
          onchange={handleFileSelected}
          style="display: none;"
        />
        <div class="search-wrap">
          <SearchField bind:value={searchQuery} placeholder="Поиск плагинов..." />
        </div>
        <PrimaryButton size="md" onclick={triggerInstall}>
          <Upload size={14} strokeWidth={1.5} />
          <span>Установить .nocpl</span>
        </PrimaryButton>
        <button
          type="button"
          class="icon-btn"
          onclick={() => pluginsStore.refresh()}
          title="Перезагрузить список плагинов"
          aria-label="Перезагрузить плагины"
        >
          <RefreshCw size={14} strokeWidth={1.5} />
        </button>
      </div>
    </header>

    <!-- Grouped Extension List -->
    <div class="plugins-list">
      {#each filteredPlugins as plugin, idx (plugin.id ? `${plugin.id}::${idx}` : idx)}
        {@const totalPerms = plugin.permissions.length + (plugin.network?.length ?? 0)}
        {@const isExpanded = Boolean(expandedPerms[plugin.id])}
        <article class="plugin-row" class:disabled={!plugin.is_enabled}>
          <div class="row-main">
            <!-- App-style Icon -->
            <div class="plugin-icon-wrap" class:active={plugin.is_enabled}>
              {#if plugin.sidebar_icon_svg}
                <span class="plugin-svg-icon">
                  <img
                    src={`data:image/svg+xml;utf8,${encodeURIComponent(plugin.sidebar_icon_svg)}`}
                    alt=""
                    style="width:100%;height:100%;object-fit:contain;display:block;"
                  />
                </span>
              {:else if plugin.id.includes('autoreply')}
                <Bot size={20} strokeWidth={1.5} />
              {:else if plugin.id.includes('sound') || plugin.id.includes('notification')}
                <Bell size={20} strokeWidth={1.5} />
              {:else}
                <Blocks size={20} strokeWidth={1.5} />
              {/if}
            </div>

            <!-- Info & Metadata -->
            <div class="plugin-info">
              <div class="plugin-head-line">
                <h2 class="plugin-name">{plugin.name}</h2>
                <span class="plugin-version">v{plugin.version}</span>
                <span class="meta-sep" aria-hidden="true">·</span>
                <span class="plugin-author">{plugin.author}</span>
                <span class="status-inline" class:on={plugin.is_enabled}>
                  <span class="status-dot"></span>
                  <span>{plugin.is_enabled ? 'Активен' : 'Выкл'}</span>
                </span>
              </div>

              <p class="plugin-desc">{plugin.description}</p>

              {#if plugin.crashed_reason}
                <div class="crash-notice">
                  Watchdog: {plugin.crashed_reason}
                </div>
              {/if}

              <!-- Clean Meta Line (no pill clutter) -->
              <div class="plugin-meta-bar">
                <span class="meta-mono">{plugin.id}</span>
                {#if plugin.has_custom_page && plugin.is_enabled && onNavigate}
                  <span class="meta-sep" aria-hidden="true">·</span>
                  <button
                    type="button"
                    class="inline-link-btn"
                    onclick={() => openCustomPage(plugin)}
                  >
                    <span>Страница «{plugin.sidebar_label || plugin.name}»</span>
                    <ArrowUpRight size={12} strokeWidth={1.5} />
                  </button>
                {/if}
                {#if totalPerms > 0}
                  <span class="meta-sep" aria-hidden="true">·</span>
                  <button
                    type="button"
                    class="inline-disclosure"
                    class:open={isExpanded}
                    onclick={() => togglePermDetails(plugin.id)}
                  >
                    <span>{summarizePermissions(plugin)} ({totalPerms})</span>
                    <ChevronDown size={13} strokeWidth={1.5} />
                  </button>
                {:else}
                  <span class="meta-sep" aria-hidden="true">·</span>
                  <span class="meta-muted">Без системных разрешений</span>
                {/if}
              </div>

              <!-- Expandable Permission Matrix -->
              {#if isExpanded && totalPerms > 0}
                <div class="perm-drawer">
                  {#each plugin.permissions as perm (perm)}
                    <div class="perm-row">
                      <span class="perm-row-title">{getPermissionLabel(perm)}</span>
                      <code class="perm-row-code">{perm}</code>
                      <span class="perm-row-reason">
                        {plugin.permission_reasons[perm] || 'Доступ предоставлен при установке'}
                      </span>
                    </div>
                  {/each}
                  {#each plugin.network || [] as net (net)}
                    <div class="perm-row">
                      <span class="perm-row-title net">
                        <Globe size={12} strokeWidth={1.5} />
                        <span>{net.replace(/^https?:\/\//, '')}</span>
                      </span>
                      <code class="perm-row-code">network</code>
                      <span class="perm-row-reason">
                        {plugin.permission_reasons[`network:${net}`] || 'Разрешённый внешний HTTPS-домен'}
                      </span>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>

            <!-- Right Aligned Actions -->
            <div class="plugin-actions">
              <div class="toggle-slot">
                <Toggle
                  checked={plugin.is_enabled}
                  onchange={() => pluginsStore.togglePlugin(plugin.id)}
                />
              </div>

              <div class="action-group">
                <button
                  type="button"
                  class="ctrl-btn"
                  onclick={() => openSettings(plugin)}
                  title="Настройки плагина"
                >
                  <Settings size={13} strokeWidth={1.5} />
                  <span>Настройки</span>
                </button>
                <button
                  type="button"
                  class="ctrl-icon-btn"
                  onclick={() => openDevTools(plugin)}
                  title="Консоль DevTools и Hot Reload"
                  aria-label="DevTools"
                >
                  <Terminal size={13} strokeWidth={1.5} />
                </button>
                <button
                  type="button"
                  class="ctrl-icon-btn danger"
                  onclick={() => handleUninstall(plugin)}
                  title="Удалить плагин"
                  aria-label="Удалить плагин"
                >
                  <Trash2 size={13} strokeWidth={1.5} />
                </button>
              </div>
            </div>
          </div>
        </article>
      {:else}
        <div class="empty-state">
          <Blocks size={24} strokeWidth={1.5} class="empty-icon" />
          <span>Плагины не найдены</span>
        </div>
      {/each}
    </div>

    <!-- Security Notice -->
    <div class="security-banner">
      <Shield size={16} strokeWidth={1.5} class="sec-icon" />
      <div class="security-text">
        <span class="sec-title">Изоляция QuickJS и Zero-Trust прокси</span>
        <span class="sec-desc">
          Каждый плагин работает в отдельном потоке с квотами памяти (64 МБ) и CPU Watchdog (500 мс). Прямой доступ к DOM Noctilun, файлам и cookie <code>golden_key</code> заблокирован на уровне хоста.
        </span>
      </div>
    </div>
  </div>
</div>

<PluginSettingsModal bind:open={settingsModalOpen} plugin={selectedPlugin} />
<PluginDevToolsModal bind:open={devToolsOpen} plugin={devToolsPlugin} />
<PluginInstallModal
  bind:open={installModalOpen}
  inspection={pendingInspection}
  {isInstalling}
  onApprove={handleApproveInstall}
/>

<style>
  .plugins-scroll {
    width: 100%;
    height: 100%;
    overflow-y: auto;
    background-color: transparent !important;
  }

  .plugins-container {
    max-width: 960px;
    margin: 0 auto;
    padding: 24px 32px 40px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .plugins-header {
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

  .title-row {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }

  .page-title {
    margin: 0;
    font-size: 24px;
    font-weight: 600;
    letter-spacing: -0.025em;
    color: var(--text-primary);
    line-height: 1.2;
  }

  .active-summary {
    font-size: 12px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
  }

  .header-subtitle {
    margin: 0;
    font-size: 13px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .header-right {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .search-wrap {
    width: 184px;
  }

  .action-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 12px;
    border-radius: 8px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    color: var(--text-primary);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    transition: background-color 140ms ease, border-color 140ms ease;
  }

  .action-btn:hover {
    background: var(--bg-elevated);
    border-color: var(--border-hover);
  }

  .icon-btn {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    color: var(--text-secondary);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color 140ms ease, color 140ms ease, border-color 140ms ease;
  }

  .icon-btn:hover {
    background: var(--bg-elevated);
    color: var(--text-primary);
    border-color: var(--border-hover);
  }

  /* Apple Settings Style Grouped List */
  .plugins-list {
    display: flex;
    flex-direction: column;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 12px;
    overflow: hidden;
  }

  .plugin-row {
    border-bottom: 1px solid var(--border-divider);
    transition: background-color 140ms ease, opacity 140ms ease;
  }

  .plugin-row:last-child {
    border-bottom: none;
  }

  .plugin-row:hover {
    background-color: var(--bg-hover);
  }

  .plugin-row.disabled {
    opacity: 0.7;
  }

  .row-main {
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) auto;
    align-items: start;
    gap: 16px;
    padding: 16px 20px;
  }

  .plugin-icon-wrap {
    width: 44px;
    height: 44px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    color: var(--text-secondary);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .plugin-icon-wrap.active {
    color: var(--text-primary);
    border-color: var(--border-hover);
  }

  .plugin-svg-icon :global(svg) {
    width: 20px;
    height: 20px;
    display: block;
  }

  .plugin-info {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .plugin-head-line {
    display: flex;
    align-items: baseline;
    gap: 8px;
    flex-wrap: wrap;
  }

  .plugin-name {
    margin: 0;
    font-size: 14.5px;
    font-weight: 600;
    color: var(--text-primary);
    letter-spacing: -0.015em;
  }

  .plugin-version {
    font-size: 11.5px;
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
  }

  .meta-sep {
    color: var(--text-muted);
    font-size: 11px;
    opacity: 0.6;
  }

  .plugin-author {
    font-size: 12px;
    color: var(--text-muted);
  }

  .status-inline {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    margin-left: 4px;
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-muted);
  }

  .status-inline.on {
    color: var(--color-success);
  }

  .status-dot {
    width: 6px;
    height: 6px;
    border-radius: 999px;
    background: var(--text-muted);
  }

  .status-inline.on .status-dot {
    background: var(--color-success);
  }

  .plugin-desc {
    margin: 0;
    font-size: 13px;
    color: var(--text-secondary);
    line-height: 1.45;
  }

  .plugin-meta-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    margin-top: 4px;
    font-size: 12px;
  }

  .meta-mono {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-muted);
  }

  .meta-muted {
    color: var(--text-muted);
  }

  .inline-link-btn,
  .inline-disclosure {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 0;
    border: none;
    background: transparent;
    font-size: 12px;
    color: var(--text-secondary);
    cursor: pointer;
    transition: color 140ms ease;
  }

  .inline-link-btn {
    color: var(--color-accent-text);
    font-weight: 500;
  }

  .inline-link-btn:hover,
  .inline-disclosure:hover {
    color: var(--text-primary);
  }

  .inline-disclosure :global(svg) {
    transition: transform 140ms ease;
  }

  .inline-disclosure.open :global(svg) {
    transform: rotate(180deg);
  }

  .perm-drawer {
    margin-top: 8px;
    padding: 8px 12px;
    border-radius: 8px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .perm-row {
    display: grid;
    grid-template-columns: 160px 110px minmax(0, 1fr);
    align-items: baseline;
    gap: 12px;
    font-size: 12px;
    padding: 2px 0;
  }

  .perm-row-title {
    font-weight: 500;
    color: var(--text-primary);
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .perm-row-code {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-muted);
  }

  .perm-row-reason {
    color: var(--text-secondary);
    line-height: 1.35;
  }

  .crash-notice {
    margin-top: 4px;
    font-size: 12px;
    padding: 6px 10px;
    border-radius: 6px;
    border: 1px solid rgba(229, 72, 77, 0.35);
    color: var(--color-danger);
    width: fit-content;
  }

  .plugin-actions {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 12px;
  }

  .toggle-slot {
    height: 22px;
    display: flex;
    align-items: center;
  }

  .action-group {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .ctrl-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    border-radius: 6px;
    color: var(--text-primary);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    transition: background-color 140ms ease, border-color 140ms ease;
  }

  .ctrl-btn:hover {
    background: var(--bg-elevated);
    border-color: var(--border-hover);
  }

  .ctrl-icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    border-radius: 6px;
    color: var(--text-secondary);
    cursor: pointer;
    transition: background-color 140ms ease, color 140ms ease, border-color 140ms ease;
  }

  .ctrl-icon-btn:hover {
    background: var(--bg-elevated);
    border-color: var(--border-hover);
    color: var(--text-primary);
  }

  .ctrl-icon-btn.danger:hover {
    color: var(--color-danger);
    border-color: rgba(229, 72, 77, 0.35);
  }

  .empty-state {
    padding: 48px 24px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    color: var(--text-muted);
    font-size: 13px;
  }

  :global(.empty-icon) {
    color: var(--text-muted);
    opacity: 0.6;
  }

  .security-banner {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 12px 16px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 12px;
  }

  :global(.sec-icon) {
    color: var(--text-secondary);
    flex-shrink: 0;
    margin-top: 2px;
  }

  .security-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .sec-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .sec-desc {
    font-size: 12px;
    color: var(--text-muted);
    line-height: 1.45;
  }

  .sec-desc code {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-secondary);
  }

  @media (max-width: 720px) {
    .row-main {
      grid-template-columns: 40px minmax(0, 1fr);
    }
    .plugin-actions {
      grid-column: 1 / -1;
      flex-direction: row;
      justify-content: space-between;
      align-items: center;
      width: 100%;
    }
    .perm-row {
      grid-template-columns: 1fr;
      gap: 2px;
    }
  }
</style>
