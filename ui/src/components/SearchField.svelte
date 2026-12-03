<script lang="ts">
  import { Search, X } from '@lucide/svelte';

  let {
    value = $bindable(''),
    placeholder = 'Поиск...',
    showKeycap = false,
  }: {
    value?: string;
    placeholder?: string;
    showKeycap?: boolean;
  } = $props();

  function clear() {
    value = '';
  }
</script>

<div class="search-field">
  <Search size={16} strokeWidth={1.5} class="search-icon" />
  <input
    type="text"
    bind:value
    {placeholder}
    class="search-input"
    spellcheck="false"
  />
  {#if value}
    <button type="button" class="clear-btn" onclick={clear} aria-label="Очистить">
      <X size={14} strokeWidth={1.5} />
    </button>
  {:else if showKeycap}
    <kbd class="keycap">Ctrl K</kbd>
  {/if}
</div>

<style>
  .search-field {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    height: 32px;
    background-color: var(--bg-input);
    border: 1px solid var(--border-divider);
    border-radius: var(--radius-sm);
    transition: border-color var(--duration-fast) var(--anim-ease),
                box-shadow var(--duration-fast) var(--anim-ease),
                background-color var(--duration-fast) var(--anim-ease);
  }

  .search-field:focus-within {
    border-color: var(--color-accent);
    box-shadow: var(--shadow-focus);
    background-color: var(--bg-card);
  }

  :global(.search-icon) {
    color: var(--text-tertiary);
    flex-shrink: 0;
  }

  .search-input {
    border: none;
    background: transparent;
    outline: none;
    width: 100%;
    font-size: var(--font-size-sm);
    color: var(--text-primary);
  }

  .search-input::placeholder {
    color: var(--text-tertiary);
    font-size: var(--font-size-sm);
  }

  .clear-btn {
    border: none;
    background: transparent;
    color: var(--text-tertiary);
    display: flex;
    align-items: center;
    cursor: pointer;
    padding: 2px;
    border-radius: var(--radius-xs);
    transition: color var(--duration-fast);
  }

  .clear-btn:hover {
    color: var(--text-primary);
  }

  .keycap {
    font-size: 10px;
    font-family: var(--font-mono);
    color: var(--text-muted);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-xs);
    padding: 2px 6px;
    letter-spacing: 0;
    user-select: none;
    font-variant-numeric: tabular-nums;
  }
</style>
