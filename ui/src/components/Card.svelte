<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    children,
    header,
    padding = true,
    class: customClass = '',
  }: {
    children: Snippet;
    header?: Snippet;
    padding?: boolean;
    class?: string;
  } = $props();
</script>

<div class="card {customClass}" class:padded={padding}>
  {#if header}
    <div class="card-header">
      {@render header()}
    </div>
  {/if}
  <div class="card-content">
    {@render children()}
  </div>
</div>

<style>
  .card {
    background-color: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-card);
    overflow: hidden;
    position: relative;
    transition: background-color var(--duration-fast) var(--anim-ease),
                border-color var(--duration-fast) var(--anim-ease),
                box-shadow var(--duration-fast) var(--anim-ease),
                filter 120ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .card:hover {
    border-color: var(--border-hover);
    box-shadow: var(--shadow-card-hover);
  }

  .padded {
    padding: var(--space-5);
  }

  .card-header {
    margin-bottom: var(--space-4);
    padding-bottom: var(--space-3);
    border-bottom: 1px solid var(--border-divider);
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .card-content {
    position: relative;
  }
</style>
