<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    children,
    disabled = false,
    size = 'md',
    onclick,
  }: {
    children: Snippet;
    disabled?: boolean;
    size?: 'sm' | 'md' | 'lg';
    onclick?: (e: MouseEvent) => void;
  } = $props();
</script>

<button
  class="btn-secondary {size}"
  {disabled}
  {onclick}
>
  {@render children()}
</button>

<style>
  .btn-secondary {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    background-color: var(--bg-card);
    color: var(--text-primary);
    border: 1px solid var(--border-divider);
    font-weight: 500;
    border-radius: var(--radius-sm);
    cursor: pointer;
    user-select: none;
    white-space: nowrap;
    box-shadow: var(--shadow-sm);
    transition: background-color var(--duration-fast) var(--anim-ease),
                border-color var(--duration-fast) var(--anim-ease),
                color var(--duration-fast) var(--anim-ease),
                transform var(--duration-instant) var(--anim-ease);
  }

  .btn-secondary.sm {
    padding: 4px 12px;
    font-size: var(--font-size-xs);
    height: 28px;
  }

  .btn-secondary.md {
    padding: 6px 16px;
    font-size: var(--font-size-sm);
    height: 32px;
  }

  .btn-secondary.lg {
    padding: 8px 16px;
    font-size: var(--font-size-base);
    height: 40px;
  }

  .btn-secondary:hover:not(:disabled) {
    background-color: var(--bg-surface);
    border-color: var(--border-hover);
    color: var(--text-primary);
  }

  .btn-secondary:active:not(:disabled) {
    transform: scale(0.975);
  }

  .btn-secondary:disabled {
    opacity: 0.4;
    cursor: not-allowed;
    transform: none;
  }
</style>
