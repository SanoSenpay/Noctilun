<script lang="ts" generics="T">
  import type { Snippet } from 'svelte';

  let {
    items,
    itemHeight = 56,
    children,
  }: {
    items: T[];
    itemHeight?: number;
    children: Snippet<[T, number]>;
  } = $props();

  let scrollTop = $state(0);
  let containerHeight = $state(400);

  const totalHeight = $derived(items.length * itemHeight);
  const startIndex = $derived(Math.max(0, Math.floor(scrollTop / itemHeight) - 2));
  const visibleCount = $derived(Math.ceil(containerHeight / itemHeight) + 4);
  const endIndex = $derived(Math.min(items.length, startIndex + visibleCount));
  const visibleItems = $derived(
    items.slice(startIndex, endIndex).map((item, idx) => ({
      item,
      index: startIndex + idx,
      top: (startIndex + idx) * itemHeight,
    }))
  );

  function onScroll(e: Event) {
    const target = e.currentTarget as HTMLElement;
    scrollTop = target.scrollTop;
  }
</script>

<div
  class="virtual-scroller"
  bind:clientHeight={containerHeight}
  onscroll={onScroll}
>
  <div class="virtual-phantom" style="height: {totalHeight}px;">
    {#each visibleItems as { item, index, top } (index)}
      <div
        class="virtual-item"
        style="height: {itemHeight}px; transform: translateY({top}px);"
      >
        {@render children(item, index)}
      </div>
    {/each}
  </div>
</div>

<style>
  .virtual-scroller {
    width: 100%;
    height: 100%;
    overflow-y: auto;
    position: relative;
    contain: strict;
  }

  .virtual-phantom {
    position: relative;
    width: 100%;
  }

  .virtual-item {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    width: 100%;
  }
</style>
