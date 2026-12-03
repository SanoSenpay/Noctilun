<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    children,
    disabled = false,
    danger = false,
    onclick,
  }: {
    children: Snippet;
    disabled?: boolean;
    danger?: boolean;
    onclick?: (e: MouseEvent) => void;
  } = $props();
</script>

<button
  class="btn-text"
  class:danger
  {disabled}
  {onclick}
>
  {@render children()}
</button>

<style>
  .btn-text {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 4px 8px;
    background: transparent;
    border: none;
    color: var(--text-secondary);
    font-size: var(--font-size-sm);
    font-weight: 500;
    cursor: pointer;
    border-radius: var(--radius-xs);
    user-select: none;
    transition: background-color var(--duration-fast) var(--anim-ease),
                color var(--duration-fast) var(--anim-ease);
  }

  .btn-text:hover:not(:disabled) {
    background-color: var(--bg-surface);
    color: var(--text-primary);
  }

  .btn-text.danger {
    color: var(--color-danger);
  }

  .btn-text.danger:hover:not(:disabled) {
    background-color: var(--color-danger-subtle);
    color: var(--color-danger-hover);
  }

  .btn-text:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
</style>
