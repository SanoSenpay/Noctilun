<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { pluginsStore, type PluginOverlayState } from '../lib/plugins.svelte';
  import { X, Move } from '@lucide/svelte';

  let { overlay }: { overlay: PluginOverlayState } = $props();

  let iframeEl = $state<HTMLIFrameElement | null>(null);
  let resolvedUrl = $state<string | null>(null);
  let posX = $state(24);
  let posY = $state(72);
  let dragging = $state(false);
  let dragOffset = { x: 0, y: 0 };

  $effect(() => {
    const pid = overlay.plugin_id;
    const rel = overlay.page;
    resolvedUrl = null;
    if (!rel) return;

    let cancelled = false;
    pluginsStore
      .getCustomPageUrl(pid, rel)
      .then((u) => {
        if (!cancelled) resolvedUrl = u;
      })
      .catch(() => {});

    return () => {
      cancelled = true;
    };
  });

  $effect(() => {
    const pid = overlay.plugin_id;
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

  $effect(() => {
    const pid = overlay.plugin_id;
    async function onMsg(ev: MessageEvent) {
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
      }
    }
    window.addEventListener('message', onMsg);
    return () => window.removeEventListener('message', onMsg);
  });

  function startDrag(e: PointerEvent) {
    dragging = true;
    dragOffset = { x: window.innerWidth - posX - e.clientX, y: window.innerHeight - posY - e.clientY };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function onDrag(e: PointerEvent) {
    if (!dragging) return;
    posX = Math.max(12, Math.min(window.innerWidth - overlay.width - 12, window.innerWidth - e.clientX - dragOffset.x));
    posY = Math.max(12, Math.min(window.innerHeight - overlay.height - 12, window.innerHeight - e.clientY - dragOffset.y));
  }

  function stopDrag() {
    dragging = false;
  }
</script>

{#if overlay.visible}
  <aside
    class="floating-overlay"
    style:width="{overlay.width}px"
    style:height="{overlay.height}px"
    style:right="{posX}px"
    style:bottom="{posY}px"
    aria-label={overlay.title}
  >
    <div
      class="overlay-head"
      onpointerdown={startDrag}
      onpointermove={onDrag}
      onpointerup={stopDrag}
    >
      <div class="head-title">
        <Move size={13} strokeWidth={1.5} />
        <span>{overlay.title}</span>
      </div>
      <button
        type="button"
        class="overlay-close"
        onclick={() => pluginsStore.closeOverlay(overlay.plugin_id)}
        aria-label="Закрыть мини-окно"
      >
        <X size={13} strokeWidth={1.5} />
      </button>
    </div>

    <div class="overlay-body">
      {#if resolvedUrl}
        <iframe
          bind:this={iframeEl}
          src={resolvedUrl}
          title={overlay.title}
          class="overlay-iframe"
          sandbox="allow-scripts allow-forms allow-popups"
          referrerpolicy="no-referrer"
        ></iframe>
      {:else if overlay.html}
        <iframe
          bind:this={iframeEl}
          srcdoc={overlay.html}
          title={overlay.title}
          class="overlay-iframe"
          sandbox="allow-scripts allow-forms"
          referrerpolicy="no-referrer"
        ></iframe>
      {:else}
        <div class="overlay-empty">Ожидание содержимого...</div>
      {/if}
    </div>
  </aside>
{/if}

<style>
  .floating-overlay {
    position: fixed;
    z-index: 900;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 12px;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.36);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .overlay-head {
    height: 32px;
    padding: 0 12px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border-divider);
    display: flex;
    align-items: center;
    justify-content: space-between;
    cursor: grab;
    user-select: none;
    touch-action: none;
  }

  .overlay-head:active {
    cursor: grabbing;
  }

  .head-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-primary);
    min-width: 0;
  }

  .head-title span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .overlay-close {
    width: 24px;
    height: 24px;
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

  .overlay-close:hover {
    background: var(--bg-elevated);
    color: var(--text-primary);
  }

  .overlay-body {
    flex: 1;
    min-height: 0;
    background: var(--bg-window);
  }

  .overlay-iframe {
    width: 100%;
    height: 100%;
    border: none;
    display: block;
  }

  .overlay-empty {
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    color: var(--text-muted);
  }
</style>
