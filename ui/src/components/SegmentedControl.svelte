<script lang="ts" generics="T extends string">
  let {
    options,
    value = $bindable(),
    size = 'md',
    onchange,
  }: {
    options: { label: string; value: T }[];
    value: T;
    size?: 'sm' | 'md';
    onchange?: (val: T) => void;
  } = $props();

  function select(val: T) {
    value = val;
    onchange?.(val);
  }
</script>

<div class="segmented-control {size}" role="tablist">
  {#each options as opt}
    <button
      type="button"
      role="tab"
      aria-selected={value === opt.value}
      class="segment-btn"
      class:active={value === opt.value}
      onclick={() => select(opt.value)}
    >
      {opt.label}
    </button>
  {/each}
</div>

<style>
  .segmented-control {
    display: inline-flex;
    background-color: var(--bg-surface);
    border: 1px solid var(--border-divider);
    border-radius: var(--radius-sm);
    padding: 3px;
    gap: 3px;
    user-select: none;
    transition: background-color var(--duration-fast) var(--anim-ease);
  }

  .segmented-control.sm {
    padding: 2px;
    gap: 2px;
  }

  .segment-btn {
    border: 1px solid transparent;
    background: transparent;
    padding: 4px 12px;
    font-size: var(--font-size-xs);
    font-weight: 500;
    color: var(--text-secondary);
    border-radius: calc(var(--radius-sm) - 3px);
    cursor: pointer;
    white-space: nowrap;
    transition: background-color var(--duration-fast) var(--anim-ease),
                border-color var(--duration-fast) var(--anim-ease),
                color var(--duration-fast) var(--anim-ease),
                box-shadow var(--duration-fast);
  }

  .segmented-control.sm .segment-btn {
    padding: 2px 8px;
    font-size: 11px;
  }

  .segment-btn:hover:not(.active) {
    color: var(--text-primary);
  }

  .segment-btn.active {
    background-color: var(--bg-card);
    color: var(--text-primary);
    border-color: var(--border-subtle);
    box-shadow: var(--shadow-sm);
  }
</style>
