<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { pluginsStore, type PluginInfo } from '../lib/plugins.svelte';
  import { RefreshCw, ShieldCheck, AlertTriangle, Puzzle } from '@lucide/svelte';

  let { plugin }: { plugin: PluginInfo } = $props();

  let iframeEl = $state<HTMLIFrameElement | null>(null);
  let pageUrl = $state<string | null>(null);
  let loadError = $state<string | null>(null);
  let frameKey = $state(0);

  $effect(() => {
    const pid = plugin.id;
    const rel = plugin.custom_page_path || 'ui/index.html';
    let cancelled = false;
    loadError = null;
    pageUrl = null;

    pluginsStore
      .getCustomPageUrl(pid, rel)
      .then((url) => {
        if (!cancelled) {
          pageUrl = url;
        }
      })
      .catch((err) => {
        if (!cancelled) {
          loadError = String(err);
        }
      });

    return () => {
      cancelled = true;
    };
  });

  // Bridge: host QuickJS -> isolated <iframe>
  $effect(() => {
    const pid = plugin.id;
    let unlisten: (() => void) | null = null;
    let cancelled = false;

    listen('plugin://custom_message', (ev: any) => {
      const data = ev?.payload;
      if (!data || data.plugin_id !== pid) return;
      iframeEl?.contentWindow?.postMessage(
        { __nocHostMessage: true, payload: data.payload },
        '*'
      );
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

  // Bridge: isolated <iframe> -> QuickJS worker
  $effect(() => {
    const pid = plugin.id;

    async function onWindowMessage(ev: MessageEvent) {
      if (!iframeEl || ev.source !== iframeEl.contentWindow) return;
      const msg = ev.data;
      if (!msg || typeof msg !== 'object') return;

      if (msg.__nocRpc) {
        try {
          const result = await pluginsStore.dispatchCustomMessage(pid, msg.payload);
          iframeEl?.contentWindow?.postMessage(
            { __nocRpcReply: true, id: msg.id, ok: true, result },
            '*'
          );
        } catch (err: any) {
          iframeEl?.contentWindow?.postMessage(
            { __nocRpcReply: true, id: msg.id, ok: false, error: String(err) },
            '*'
          );
        }
      } else if (msg.__nocEvent) {
        pluginsStore.dispatchCustomMessage(pid, msg.payload).catch(() => {});
      }
    }

    window.addEventListener('message', onWindowMessage);
    return () => {
      window.removeEventListener('message', onWindowMessage);
    };
  });

  function reloadFrame() {
    frameKey += 1;
  }
</script>

<div class="custom-page-shell">
  <header class="custom-page-bar">
    <div class="bar-left">
      <div class="bar-icon">
        {#if plugin.sidebar_icon_svg}
          <span class="svg-mini">
            <img
              src={`data:image/svg+xml;utf8,${encodeURIComponent(plugin.sidebar_icon_svg)}`}
              alt=""
              style="width:100%;height:100%;object-fit:contain;display:block;"
            />
          </span>
        {:else}
          <Puzzle size={14} strokeWidth={1.5} />
        {/if}
      </div>
      <span class="bar-title">{plugin.sidebar_label || plugin.name}</span>
      <span class="bar-sep" aria-hidden="true">·</span>
      <span class="bar-meta">{plugin.id}</span>
      <span class="bar-ver">v{plugin.version}</span>
    </div>

    <div class="bar-right">
      <span
        class="sandbox-status"
        title="Страница работает в изолированном контейнере noc-plugin:// без доступа к ключам и DOM Noctilun"
      >
        <ShieldCheck size={13} strokeWidth={1.5} />
        <span>Песочница noc-plugin://</span>
      </span>
      <button
        type="button"
        class="bar-btn"
        onclick={reloadFrame}
        title="Перезагрузить страницу"
        aria-label="Перезагрузить страницу"
      >
        <RefreshCw size={13} strokeWidth={1.5} />
      </button>
    </div>
  </header>

  <div class="custom-frame-host">
    {#if loadError}
      <div class="frame-error">
        <AlertTriangle size={20} strokeWidth={1.5} />
        <h3>Не удалось открыть страницу плагина</h3>
        <p>{loadError}</p>
      </div>
    {:else if pageUrl}
      {#key frameKey}
        <iframe
          bind:this={iframeEl}
          src={pageUrl}
          title={plugin.name}
          class="plugin-iframe"
          sandbox="allow-scripts allow-forms allow-popups"
          referrerpolicy="no-referrer"
        ></iframe>
      {/key}
    {:else}
      <div class="frame-loading">Загрузка изолированной страницы...</div>
    {/if}
  </div>
</div>

<style>
  .custom-page-shell {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--bg-window);
  }

  .custom-page-bar {
    height: 40px;
    padding: 0 16px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    border-bottom: 1px solid var(--border-divider);
    background: var(--bg-card);
    flex-shrink: 0;
  }

  .bar-left,
  .bar-right {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .bar-icon {
    width: 24px;
    height: 24px;
    border-radius: 6px;
    border: 1px solid var(--border-divider);
    background: var(--bg-surface);
    color: var(--text-secondary);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .svg-mini :global(svg) {
    width: 14px;
    height: 14px;
    display: block;
  }

  .bar-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
    letter-spacing: -0.01em;
    white-space: nowrap;
  }

  .bar-sep {
    color: var(--text-muted);
    font-size: 12px;
  }

  .bar-meta {
    font-size: 11px;
    font-family: var(--font-mono);
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .bar-ver {
    font-size: 11px;
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    color: var(--text-secondary);
    padding: 2px 6px;
    border-radius: 4px;
    border: 1px solid var(--border-divider);
    background: var(--bg-surface);
    flex-shrink: 0;
  }

  .sandbox-status {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    border-radius: 6px;
    border: 1px solid var(--border-divider);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 11px;
    font-weight: 500;
    white-space: nowrap;
  }

  .sandbox-status :global(svg) {
    color: var(--color-success);
  }

  .bar-btn {
    width: 28px;
    height: 28px;
    border-radius: 6px;
    border: 1px solid var(--border-divider);
    background: var(--bg-surface);
    color: var(--text-secondary);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color 140ms ease, color 140ms ease, border-color 140ms ease;
  }

  .bar-btn:hover {
    background: var(--bg-elevated);
    color: var(--text-primary);
    border-color: var(--border-hover);
  }

  .custom-frame-host {
    flex: 1;
    min-height: 0;
    position: relative;
    background: var(--bg-window);
  }

  .plugin-iframe {
    width: 100%;
    height: 100%;
    border: none;
    display: block;
    background: transparent;
  }

  .frame-error,
  .frame-loading {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--text-secondary);
    padding: 24px;
    text-align: center;
    font-size: 13px;
  }

  .frame-error h3 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .frame-error p {
    margin: 0;
    font-size: 12px;
    color: var(--color-danger);
    font-family: var(--font-mono);
  }
</style>
