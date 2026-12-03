<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    children,
    variant = 'accent',
    dot = false,
  }: {
    children: Snippet;
    variant?: 'accent' | 'success' | 'warning' | 'danger' | 'neutral';
    dot?: boolean;
  } = $props();
</script>

<span class="badge {variant}">
  {#if dot}
    <span class="badge-dot"></span>
  {/if}
  {@render children()}
</span>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 8px;
    font-size: 11px;
    font-weight: 500;
    border-radius: var(--radius-xs);
    line-height: 1.25;
    letter-spacing: 0;
    font-variant-numeric: tabular-nums;
    user-select: none;
    border: 1px solid transparent;
    transition: background-color var(--duration-fast) var(--anim-ease),
                color var(--duration-fast) var(--anim-ease);
  }

  .badge-dot {
    width: 6px;
    height: 6px;
    border-radius: var(--radius-full);
    background-color: currentColor;
  }

  .accent {
    background-color: var(--color-accent-subtle);
    color: var(--color-accent-text);
    border-color: var(--color-accent-border);
  }

  .success {
    background-color: var(--color-success-subtle);
    color: var(--color-success);
    border-color: color-mix(in srgb, var(--color-success) 24%, transparent);
  }

  .warning {
    background-color: var(--color-warning-subtle);
    color: var(--color-warning);
    border-color: color-mix(in srgb, var(--color-warning) 24%, transparent);
  }

  .danger {
    background-color: var(--color-danger-subtle);
    color: var(--color-danger);
    border-color: color-mix(in srgb, var(--color-danger) 24%, transparent);
  }

  .neutral {
    background-color: var(--bg-surface);
    color: var(--text-secondary);
    border-color: var(--border-subtle);
  }
</style>
