<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    children,
    disabled = false,
    loading = false,
    variant = 'solid',
    size = 'md',
    onclick,
  }: {
    children: Snippet;
    disabled?: boolean;
    loading?: boolean;
    variant?: 'solid' | 'accent';
    size?: 'sm' | 'md' | 'lg';
    onclick?: (e: MouseEvent) => void;
  } = $props();
</script>

<button
  class="btn-primary {variant} {size}"
  {disabled}
  class:loading
  {onclick}
>
  {@render children()}
</button>

<style>
  .btn-primary {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    font-weight: 500;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    cursor: pointer;
    user-select: none;
    white-space: nowrap;
    position: relative;
    transition: background-color var(--duration-fast) var(--anim-ease),
                border-color var(--duration-fast) var(--anim-ease),
                color var(--duration-fast) var(--anim-ease),
                transform var(--duration-instant) var(--anim-ease),
                box-shadow var(--duration-fast) var(--anim-ease);
  }

  .btn-primary.sm {
    padding: 4px 12px;
    font-size: var(--font-size-xs);
    height: 28px;
  }

  .btn-primary.md {
    padding: 6px 16px;
    font-size: var(--font-size-sm);
    height: 32px;
  }

  .btn-primary.lg {
    padding: 8px 16px;
    font-size: var(--font-size-base);
    height: 40px;
  }

  /* Solid High-Contrast Apple Ink Button (adaptive light/dark) */
  .btn-primary.solid {
    background-color: var(--btn-solid-bg);
    color: var(--btn-solid-text);
    border-color: var(--border-divider);
    box-shadow: var(--shadow-sm);
  }

  .btn-primary.solid:hover:not(:disabled) {
    background-color: var(--btn-solid-bg-hover);
    box-shadow: var(--shadow-card);
  }

  /* Accent Arctic Blue (WCAG AA >= 4.5:1 compliant) */
  .btn-primary.accent {
    background-color: var(--color-accent);
    color: #ffffff;
    border-color: transparent;
    box-shadow: var(--shadow-sm), inset 0 1px 0 rgba(255, 255, 255, 0.22);
  }

  .btn-primary.accent:hover:not(:disabled) {
    background-color: var(--color-accent-hover);
    box-shadow: var(--shadow-card), inset 0 1px 0 rgba(255, 255, 255, 0.24);
  }

  .btn-primary:active:not(:disabled) {
    transform: scale(0.975);
  }

  .btn-primary:disabled {
    opacity: 0.4;
    cursor: not-allowed;
    transform: none;
    box-shadow: none;
  }

  .loading {
    pointer-events: none;
    opacity: 0.7;
  }
</style>
