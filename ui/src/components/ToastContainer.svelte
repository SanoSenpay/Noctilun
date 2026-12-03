<script lang="ts">
  import { tick } from 'svelte';
  import { toastStore, type ToastMessage } from '../lib/toast.svelte';
  import {
    AlertCircle,
    CheckCircle2,
    Info,
    AlertTriangle,
    X,
    Copy,
    Check,
    ChevronDown,
  } from '@lucide/svelte';

  let containerEl = $state<HTMLDivElement | null>(null);
  let copiedId = $state<string | null>(null);
  let expandedDetails = $state<Record<string, boolean>>({});
  const supportsPopover =
    typeof HTMLElement !== 'undefined' && Object.hasOwn(HTMLElement.prototype, 'popover');

  $effect(() => {
    const hasToasts = toastStore.toasts.length > 0;
    if (!containerEl || !supportsPopover) return;
    try {
      const isOpen = containerEl.matches(':popover-open');
      if (hasToasts && !isOpen) {
        containerEl.showPopover();
      } else if (!hasToasts && isOpen) {
        containerEl.hidePopover();
      }
    } catch {}
  });

  function formatCopyText(toast: ToastMessage): string {
    const header = toast.title ? `${toast.title}: ${toast.message}` : toast.message;
    return toast.details ? `${header}\n\n${toast.details}` : header;
  }

  async function copyToast(toast: ToastMessage) {
    try {
      await navigator.clipboard.writeText(formatCopyText(toast));
      copiedId = toast.id;
      window.setTimeout(() => {
        if (copiedId === toast.id) copiedId = null;
      }, 1500);
    } catch {}
  }

  function toggleDetails(id: string) {
    const next = !expandedDetails[id];
    expandedDetails[id] = next;
    if (next) {
      toastStore.pause(id);
    } else {
      toastStore.resume(id);
    }
  }

  function handleMouseLeave(id: string) {
    if (!expandedDetails[id]) {
      toastStore.resume(id);
    }
  }

  function handleFocusOut(e: FocusEvent, id: string) {
    const current = e.currentTarget as HTMLElement | null;
    const related = e.relatedTarget as Node | null;
    if (current && related && current.contains(related)) return;
    if (!expandedDetails[id]) {
      toastStore.resume(id);
    }
  }

  async function dismissToast(id: string, e: MouseEvent) {
    const btn = e.currentTarget as HTMLElement | null;
    const wasFocused = btn && document.activeElement === btn;
    const currentIndex = toastStore.toasts.findIndex((t) => t.id === id);

    delete expandedDetails[id];
    toastStore.dismiss(id);

    if (wasFocused && toastStore.toasts.length > 0) {
      await tick();
      const nextIndex = Math.min(currentIndex, toastStore.toasts.length - 1);
      const nextCloseBtn = containerEl?.querySelectorAll<HTMLButtonElement>('.toast-close-btn')[nextIndex];
      nextCloseBtn?.focus();
    }
  }
</script>

<div
  bind:this={containerEl}
  class="toast-stack-container"
  popover={supportsPopover ? 'manual' : undefined}
  role="region"
  aria-label="Уведомления"
  aria-live="polite"
  aria-atomic="false"
>
  {#each toastStore.toasts as toast (toast.id)}
    {@const isExpanded = Boolean(expandedDetails[toast.id])}
    <div
      class="toast-pill {toast.type}"
      role={toast.type === 'error' || toast.type === 'warning' ? 'alert' : 'status'}
      onmouseenter={() => toastStore.pause(toast.id)}
      onmouseleave={() => handleMouseLeave(toast.id)}
      onfocusin={() => toastStore.pause(toast.id)}
      onfocusout={(e) => handleFocusOut(e, toast.id)}
    >
      <div class="toast-main-row">
        <div class="toast-icon-side">
          {#if toast.type === 'error'}
            <div class="icon-bubble error">
              <AlertCircle size={16} strokeWidth={1.5} />
            </div>
          {:else if toast.type === 'success'}
            <div class="icon-bubble success">
              <CheckCircle2 size={16} strokeWidth={1.5} />
            </div>
          {:else if toast.type === 'warning'}
            <div class="icon-bubble warning">
              <AlertTriangle size={16} strokeWidth={1.5} />
            </div>
          {:else}
            <div class="icon-bubble info">
              <Info size={16} strokeWidth={1.5} />
            </div>
          {/if}
        </div>

        <div class="toast-content-col">
          <div class="toast-title-row">
            {#if toast.title}
              <span class="toast-title">{toast.title}</span>
            {/if}
            {#if toast.count && toast.count > 1}
              <span class="toast-count" aria-label={`Повторов: ${toast.count}`}>×{toast.count}</span>
            {/if}
          </div>
          <p class="toast-message">{toast.message}</p>

          {#if toast.details}
            <button
              type="button"
              class="toast-details-toggle"
              aria-expanded={isExpanded}
              onclick={() => toggleDetails(toast.id)}
            >
              <span>{isExpanded ? 'Скрыть подробности' : 'Подробности'}</span>
              <span class="toggle-chevron" class:open={isExpanded}>
                <ChevronDown size={12} strokeWidth={1.75} />
              </span>
            </button>
          {/if}
        </div>

        <div class="toast-actions">
          {#if toast.type === 'error' || toast.details}
            <button
              type="button"
              class="toast-mini-btn"
              onclick={() => copyToast(toast)}
              title="Скопировать текст ошибки"
              aria-label="Скопировать текст ошибки"
            >
              {#if copiedId === toast.id}
                <Check size={12} strokeWidth={1.5} class="green-copy" />
              {:else}
                <Copy size={12} strokeWidth={1.5} />
              {/if}
            </button>
          {/if}

          <button
            type="button"
            class="toast-close-btn"
            onclick={(e) => dismissToast(toast.id, e)}
            title="Закрыть"
            aria-label="Закрыть уведомление"
          >
            <X size={14} strokeWidth={1.5} />
          </button>
        </div>
      </div>

      {#if toast.details && isExpanded}
        <pre class="toast-details-box">{toast.details}</pre>
      {/if}
    </div>
  {/each}
</div>

<style>
  .toast-stack-container {
    position: fixed;
    inset: auto 24px 24px auto;
    z-index: 10000;
    margin: 0;
    padding: 0;
    border: none;
    background: transparent;
    overflow: visible;
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-width: min(460px, calc(100vw - 32px));
    width: auto;
    pointer-events: none;
  }

  .toast-stack-container[popover]:not(:popover-open) {
    display: none;
  }

  .toast-pill {
    pointer-events: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--bg-card) 94%, transparent);
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
    border: 1px solid var(--border-divider);
    box-shadow: var(--shadow-popup);
    animation: toastEnter var(--duration-normal) var(--anim-ease) forwards;
    transition: transform var(--duration-fast) var(--anim-ease),
                opacity var(--duration-fast) var(--anim-ease);
    transition-behavior: allow-discrete;
  }

  @keyframes toastEnter {
    from {
      opacity: 0;
      transform: translate3d(0, 12px, 0) scale(0.97);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0) scale(1);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .toast-pill {
      animation: none;
      transition: none;
    }
  }

  .toast-pill.error {
    border-color: color-mix(in srgb, var(--color-danger) 38%, var(--border-divider));
    background: color-mix(in srgb, var(--color-danger) 8%, var(--bg-card));
  }

  .toast-pill.success {
    border-color: color-mix(in srgb, var(--color-success) 38%, var(--border-divider));
    background: color-mix(in srgb, var(--color-success) 7%, var(--bg-card));
  }

  .toast-pill.warning {
    border-color: color-mix(in srgb, var(--color-warning) 38%, var(--border-divider));
    background: color-mix(in srgb, var(--color-warning) 7%, var(--bg-card));
  }

  .toast-main-row {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }

  .toast-icon-side {
    flex-shrink: 0;
    margin-top: 1px;
  }

  .icon-bubble {
    width: 24px;
    height: 24px;
    border-radius: var(--radius-full);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .icon-bubble.error {
    background: var(--color-danger-subtle);
    color: var(--color-danger);
  }

  .icon-bubble.success {
    background: var(--color-success-subtle);
    color: var(--color-success);
  }

  .icon-bubble.warning {
    background: var(--color-warning-subtle);
    color: var(--color-warning);
  }

  .icon-bubble.info {
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
  }

  .toast-content-col {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .toast-title-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .toast-title {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-primary);
    letter-spacing: 0;
  }

  .toast-count {
    font-size: 10px;
    font-weight: 600;
    line-height: 1;
    padding: 2px 5px;
    border-radius: var(--radius-full);
    background: var(--bg-surface);
    color: var(--text-secondary);
    border: 1px solid var(--border-divider);
  }

  .toast-message {
    font-size: 12px;
    line-height: 1.45;
    color: var(--text-secondary);
    margin: 0;
    word-break: break-word;
    user-select: text;
    -webkit-user-select: text;
  }

  .toast-details-toggle {
    align-self: flex-start;
    margin-top: 2px;
    padding: 2px 0;
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-size: 11px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
    transition: color var(--duration-fast) var(--anim-ease);
  }

  .toast-details-toggle:hover {
    color: var(--text-primary);
  }

  .toggle-chevron {
    display: inline-flex;
    transition: transform var(--duration-fast) var(--anim-ease);
  }

  .toggle-chevron.open {
    transform: rotate(180deg);
  }

  .toast-details-box {
    margin: 0;
    padding: 8px 10px;
    border-radius: var(--radius-xs);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
    font-family: var(--font-mono);
    font-size: 11px;
    line-height: 1.45;
    max-height: 180px;
    overflow: auto;
    white-space: pre-wrap;
    word-break: break-word;
    user-select: text;
    -webkit-user-select: text;
  }

  .toast-actions {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-top: 1px;
    flex-shrink: 0;
  }

  .toast-mini-btn,
  .toast-close-btn {
    width: 22px;
    height: 22px;
    border-radius: var(--radius-xs);
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: background-color var(--duration-fast) var(--anim-ease),
                color var(--duration-fast) var(--anim-ease);
  }

  .toast-mini-btn:hover,
  .toast-close-btn:hover {
    background: var(--bg-surface);
    color: var(--text-primary);
  }

  :global(.green-copy) {
    color: var(--color-success);
  }
</style>
