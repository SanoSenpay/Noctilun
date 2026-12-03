<script lang="ts">
  import type { Snippet } from 'svelte';
  import { ChevronRight } from '@lucide/svelte';

  let {
    leading,
    trailing,
    title,
    subtitle,
    clickable = false,
    showChevron = false,
    onclick,
  }: {
    leading?: Snippet;
    trailing?: Snippet;
    title: string;
    subtitle?: string;
    clickable?: boolean;
    showChevron?: boolean;
    onclick?: () => void;
  } = $props();
</script>

{#if clickable}
  <button
    type="button"
    class="list-row clickable"
    {onclick}
  >
    {#if leading}
      <div class="leading">
        {@render leading()}
      </div>
    {/if}

    <div class="content">
      <span class="title">{title}</span>
      {#if subtitle}
        <span class="subtitle">{subtitle}</span>
      {/if}
    </div>

    <div class="trailing">
      {#if trailing}
        {@render trailing()}
      {/if}
      {#if showChevron}
        <ChevronRight size={16} strokeWidth={1.5} class="chevron" />
      {/if}
    </div>
  </button>
{:else}
  <div class="list-row">
    {#if leading}
      <div class="leading">
        {@render leading()}
      </div>
    {/if}

    <div class="content">
      <span class="title">{title}</span>
      {#if subtitle}
        <span class="subtitle">{subtitle}</span>
      {/if}
    </div>

    <div class="trailing">
      {#if trailing}
        {@render trailing()}
      {/if}
      {#if showChevron}
        <ChevronRight size={16} strokeWidth={1.5} class="chevron" />
      {/if}
    </div>
  </div>
{/if}

<style>
  .list-row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--border-divider);
    background-color: var(--bg-card);
    transition: background-color var(--anim-duration-quick) var(--anim-ease);
  }

  .list-row:last-child {
    border-bottom: none;
  }

  .clickable {
    cursor: pointer;
  }

  .clickable:hover {
    background-color: var(--bg-input);
  }

  .leading {
    display: flex;
    align-items: center;
    flex-shrink: 0;
  }

  .content {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .title {
    font-size: var(--font-size-base);
    font-weight: 500;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .subtitle {
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .trailing {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-shrink: 0;
  }

  :global(.chevron) {
    color: var(--text-secondary);
    opacity: 0.6;
  }
</style>
