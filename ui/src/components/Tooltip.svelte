<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    text,
    children,
  }: {
    text: string;
    children: Snippet;
  } = $props();

  let visible = $state(false);
</script>

<div
  class="tooltip-container"
  role="tooltip"
  onmouseenter={() => (visible = true)}
  onmouseleave={() => (visible = false)}
>
  {@render children()}
  {#if visible}
    <div class="tooltip-bubble">
      {text}
    </div>
  {/if}
</div>

<style>
  .tooltip-container {
    position: relative;
    display: inline-flex;
  }

  .tooltip-bubble {
    position: absolute;
    bottom: calc(100% + 4px);
    left: 50%;
    transform: translateX(-50%);
    background-color: var(--bg-card);
    border: 1px solid var(--border-divider);
    color: var(--text-primary);
    padding: 4px 8px;
    font-size: 11px;
    font-weight: 500;
    border-radius: var(--radius-xs);
    white-space: nowrap;
    pointer-events: none;
    box-shadow: var(--shadow-sm);
    z-index: 1000;
    animation: tooltipFade var(--duration-fast) var(--anim-ease);
  }

  @keyframes tooltipFade {
    from {
      opacity: 0;
      transform: translate(-50%, 2px);
    }
    to {
      opacity: 1;
      transform: translate(-50%, 0);
    }
  }
</style>
