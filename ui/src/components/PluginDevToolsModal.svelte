<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { pluginsStore, type PluginInfo, type PluginLogEntry } from '../lib/plugins.svelte';
  import { toastStore } from '../lib/toast.svelte';
  import { X, Terminal, RefreshCw, Trash2, AlertTriangle } from '@lucide/svelte';

  let {
    open = $bindable(false),
    plugin = null,
  }: {
    open: boolean;
    plugin: PluginInfo | null;
  } = $props();

  let logs = $state<PluginLogEntry[]>([]);
  let levelFilter = $state<'all' | 'info' | 'error'>('all');
  let isReloading = $state(false);

  $effect(() => {
    if (!open || !plugin) return;
    const pid = plugin.id;
    let cancelled = false;

    pluginsStore.getPluginLogs(pid).then((list) => {
      if (!cancelled) logs = list;
    });

    let unlisten: (() => void) | null = null;
    listen('plugin://log', (ev: any) => {
      const p = ev?.payload;
      if (!p || p.plugin_id !== pid) return;
      logs = [
        ...logs.slice(-199),
        {
          timestamp_ms: Number(p.timestamp_ms || Date.now()),
          level: String(p.level || 'info'),
          message: String(p.message || ''),
        },
      ];
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  });

  const filteredLogs = $derived(
    logs.filter((entry) => levelFilter === 'all' || entry.level === levelFilter)
  );

  function formatTime(ms: number): string {
    try {
      const d = new Date(ms);
      return d.toLocaleTimeString('ru-RU', { hour12: false });
    } catch {
      return '--:--:--';
    }
  }

  async function handleHotReload() {
    if (!plugin) return;
    isReloading = true;
    try {
      await pluginsStore.reloadPlugin(plugin.id);
      const fresh = await pluginsStore.getPluginLogs(plugin.id);
      logs = fresh;
      toastStore.success(`Плагин «${plugin.name}» перезагружен`, 'Hot Reload');
    } catch (err: any) {
      toastStore.error(String(err), 'Ошибка перезагрузки');
    } finally {
      isReloading = false;
    }
  }
</script>

{#if open && plugin}
  <div class="dev-backdrop" onclick={() => (open = false)} role="presentation">
    <div
      class="dev-window"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.key === 'Escape' && (open = false)}
      role="dialog"
      aria-modal="true"
      tabindex="-1"
    >
      <header class="dev-header">
        <div class="dev-title-row">
          <div class="dev-icon">
            <Terminal size={18} strokeWidth={1.5} />
          </div>
          <div>
            <h2>DevTools · {plugin.name}</h2>
            <p class="dev-sub">{plugin.id} · v{plugin.version}</p>
          </div>
        </div>
        <div class="dev-actions">
          <button
            type="button"
            class="reload-btn"
            onclick={handleHotReload}
            disabled={isReloading}
          >
            <RefreshCw size={13} strokeWidth={1.5} />
            <span>{isReloading ? 'Перезагрузка...' : 'Hot Reload'}</span>
          </button>
          <button type="button" class="close-btn" onclick={() => (open = false)} aria-label="Закрыть">
            <X size={16} strokeWidth={1.5} />
          </button>
        </div>
      </header>

      {#if plugin.crashed_reason}
        <div class="crash-banner">
          <AlertTriangle size={15} strokeWidth={1.5} />
          <span>{plugin.crashed_reason}</span>
        </div>
      {/if}

      <div class="dev-toolbar">
        <div class="filter-pills">
          <button
            type="button"
            class="pill"
            class:active={levelFilter === 'all'}
            onclick={() => (levelFilter = 'all')}
          >
            Все ({logs.length})
          </button>
          <button
            type="button"
            class="pill"
            class:active={levelFilter === 'info'}
            onclick={() => (levelFilter = 'info')}
          >
            Info
          </button>
          <button
            type="button"
            class="pill"
            class:active={levelFilter === 'error'}
            onclick={() => (levelFilter = 'error')}
          >
            Errors
          </button>
        </div>
        <button type="button" class="clear-btn" onclick={() => (logs = [])}>
          <Trash2 size={12} />
          <span>Очистить</span>
        </button>
      </div>

      <div class="console-body">
        {#each filteredLogs as entry, idx (idx)}
          <div class="log-line" class:is-error={entry.level === 'error'}>
            <span class="log-time">{formatTime(entry.timestamp_ms)}</span>
            <span class="log-lvl">{entry.level.toUpperCase()}</span>
            <span class="log-msg">{entry.message}</span>
          </div>
        {:else}
          <div class="console-empty">
            Логи пока отсутствуют. Используйте <code>noc.log(...)</code> или <code>noc.error(...)</code> внутри плагина.
          </div>
        {/each}
      </div>
    </div>
  </div>
{/if}

<style>
  .dev-backdrop {
    position: fixed;
    inset: 0;
    background: var(--bg-backdrop);
    backdrop-filter: blur(8px);
    -webkit-backdrop-filter: blur(8px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1050;
    padding: 20px;
  }

  .dev-window {
    width: 100%;
    max-width: 780px;
    height: 76vh;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 16px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    box-shadow: var(--shadow-popup);
  }

  .dev-header {
    padding: 16px 20px;
    border-bottom: 1px solid var(--border-divider);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .dev-title-row {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .dev-icon {
    width: 36px;
    height: 36px;
    border-radius: 8px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    color: var(--text-primary);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .dev-title-row h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.015em;
    color: var(--text-primary);
  }

  .dev-sub {
    margin: 2px 0 0;
    font-size: 11.5px;
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
  }

  .dev-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .reload-btn {
    height: 28px;
    padding: 0 12px;
    border-radius: 6px;
    border: 1px solid var(--border-divider);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 12px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    transition: background-color 140ms ease, border-color 140ms ease;
  }

  .reload-btn:hover:not(:disabled) {
    background: var(--bg-elevated);
    border-color: var(--border-hover);
  }

  .reload-btn:disabled {
    opacity: 0.6;
    cursor: wait;
  }

  .close-btn {
    width: 28px;
    height: 28px;
    border-radius: 6px;
    border: none;
    background: transparent;
    color: var(--text-muted);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color 140ms ease, color 140ms ease;
  }

  .close-btn:hover {
    background: var(--bg-surface);
    color: var(--text-primary);
  }

  .crash-banner {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 20px;
    background: var(--bg-surface);
    color: var(--color-danger);
    font-size: 12px;
    font-family: var(--font-mono);
    border-bottom: 1px solid var(--border-divider);
  }

  .dev-toolbar {
    padding: 8px 20px;
    border-bottom: 1px solid var(--border-divider);
    background: var(--bg-surface);
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .filter-pills {
    display: flex;
    gap: 4px;
  }

  .pill {
    height: 28px;
    padding: 0 10px;
    border-radius: 6px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    cursor: pointer;
    transition: background-color 140ms ease, color 140ms ease, border-color 140ms ease;
  }

  .pill.active {
    background: var(--bg-card);
    border-color: var(--border-divider);
    color: var(--text-primary);
  }

  .clear-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    border-radius: 6px;
    border: 1px solid var(--border-divider);
    background: var(--bg-card);
    color: var(--text-secondary);
    font-size: 12px;
    cursor: pointer;
    transition: background-color 140ms ease, color 140ms ease;
  }

  .clear-btn:hover {
    color: var(--text-primary);
    border-color: var(--border-hover);
  }

  .console-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 12px 20px;
    background: var(--bg-window);
    font-family: var(--font-mono);
    font-size: 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .log-line {
    display: grid;
    grid-template-columns: 72px 56px 1fr;
    gap: 12px;
    padding: 4px 8px;
    border-radius: 6px;
    color: var(--text-primary);
    word-break: break-word;
    font-variant-numeric: tabular-nums;
  }

  .log-line.is-error {
    background: rgba(239, 68, 68, 0.08);
    color: var(--color-danger);
  }

  .log-time {
    color: var(--text-muted);
  }

  .log-lvl {
    font-weight: 600;
    color: var(--text-secondary);
  }

  .log-line.is-error .log-lvl {
    color: var(--color-danger);
  }

  .console-empty {
    margin: auto;
    color: var(--text-muted);
    text-align: center;
  }
</style>
