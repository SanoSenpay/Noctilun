<script lang="ts">
  import type { Snippet } from 'svelte';
  import { X } from '@lucide/svelte';

  let {
    open = $bindable(false),
    title,
    children,
    footer,
  }: {
    open: boolean;
    title: string;
    children: Snippet;
    footer?: Snippet;
  } = $props();

  function close() {
    open = false;
  }
</script>

{#if open}
  <div class="dialog-backdrop" onclick={close} role="presentation">
    <div
      class="dialog-card"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.key === 'Escape' && close()}
      role="dialog"
      aria-modal="true"
      tabindex="-1"
    >
      <div class="dialog-header">
        <h3 class="dialog-title">{title}</h3>
        <button type="button" class="close-btn" onclick={close} aria-label="Закрыть">
          <X size={16} strokeWidth={1.5} />
        </button>
      </div>

      <div class="dialog-body">
        {@render children()}
      </div>

      {#if footer}
        <div class="dialog-footer">
          {@render footer()}
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .dialog-backdrop {
    position: fixed;
    inset: 0;
    background-color: var(--bg-backdrop);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
    backdrop-filter: blur(6px);
    -webkit-backdrop-filter: blur(6px);
    animation: fadeIn var(--duration-fast) var(--anim-ease);
  }

  .dialog-card {
    width: 90%;
    max-width: 440px;
    background-color: var(--bg-card);
    border: 1px solid var(--border-hover);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-popup);
    overflow: hidden;
    animation: popIn var(--duration-normal) var(--anim-ease);
  }

  :global(:root[data-theme="glass"]) .dialog-card {
    background-color: rgba(255, 255, 255, 0.085);
    backdrop-filter: blur(22px) saturate(145%);
    -webkit-backdrop-filter: blur(22px) saturate(145%);
  }

  .dialog-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-4) var(--space-5);
    border-bottom: 1px solid var(--border-divider);
  }

  .dialog-title {
    font-size: var(--font-size-md);
    font-weight: 500;
    color: var(--text-primary);
  }

  .close-btn {
    border: none;
    background: transparent;
    color: var(--text-tertiary);
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border-radius: var(--radius-xs);
    cursor: pointer;
    transition: background-color var(--duration-fast), color var(--duration-fast);
  }

  .close-btn:hover {
    background-color: var(--bg-surface);
    color: var(--text-primary);
  }

  .dialog-body {
    padding: var(--space-5);
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
  }

  .dialog-footer {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-5);
    border-top: 1px solid var(--border-divider);
    background-color: var(--bg-surface);
  }

  @keyframes fadeIn {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  @keyframes popIn {
    from {
      transform: scale(0.96) translateY(8px);
      opacity: 0;
    }
    to {
      transform: scale(1) translateY(0);
      opacity: 1;
    }
  }
</style>
