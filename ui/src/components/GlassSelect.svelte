<script lang="ts">
  import { tick } from 'svelte';
  import { Check, ChevronDown, Search } from '@lucide/svelte';

  export interface SelectOption {
    value: string;
    label: string;
  }

  let {
    id,
    value = $bindable(''),
    options = [],
    placeholder = 'Выберите вариант...',
    disabled = false,
    searchable = false,
    onchange,
  }: {
    id?: string;
    value?: string;
    options?: SelectOption[];
    placeholder?: string;
    disabled?: boolean;
    searchable?: boolean;
    onchange?: (value: string) => void;
  } = $props();

  let isOpen = $state(false);
  let searchQuery = $state('');
  let highlightedIndex = $state(-1);
  let triggerEl = $state<HTMLButtonElement | null>(null);
  let menuEl = $state<HTMLDivElement | null>(null);
  let searchEl = $state<HTMLInputElement | null>(null);

  let menuStyle = $state('');

  const selectedOption = $derived(
    options.find((opt) => opt.value === value) ?? null
  );

  const showSearch = $derived(searchable || options.length >= 10);

  const filteredOptions = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return options;
    return options.filter((opt) => opt.label.toLowerCase().includes(q));
  });

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  function updatePosition() {
    if (!triggerEl) return;
    const rect = triggerEl.getBoundingClientRect();
    const viewportH = window.innerHeight;
    const viewportW = window.innerWidth;

    if (rect.width === 0 && rect.height === 0) {
      closeMenu();
      return;
    }

    const gap = 6;
    const spaceBelow = viewportH - rect.bottom - 12;
    const spaceAbove = rect.top - 12;
    const openUpward = spaceBelow < 170 && spaceAbove > spaceBelow;
    const maxHeight = Math.round(
      Math.max(120, Math.min(280, openUpward ? spaceAbove - gap : spaceBelow - gap))
    );
    const width = Math.round(Math.max(rect.width, 160));
    const left = Math.round(
      Math.min(Math.max(8, rect.left), Math.max(8, viewportW - width - 8))
    );

    if (openUpward) {
      const bottom = Math.round(viewportH - rect.top + gap);
      menuStyle = `left: ${left}px; bottom: ${bottom}px; width: ${width}px; max-height: ${maxHeight}px;`;
    } else {
      const top = Math.round(rect.bottom + gap);
      menuStyle = `left: ${left}px; top: ${top}px; width: ${width}px; max-height: ${maxHeight}px;`;
    }
  }

  async function openMenu() {
    if (disabled || isOpen) return;
    searchQuery = '';
    updatePosition();
    isOpen = true;
    const activeIdx = options.findIndex((o) => o.value === value);
    highlightedIndex = activeIdx >= 0 ? activeIdx : 0;
    await tick();
    updatePosition();
    if (showSearch) {
      searchEl?.focus();
    } else {
      const selectedItem = menuEl?.querySelector<HTMLElement>('[aria-selected="true"]');
      selectedItem?.scrollIntoView({ block: 'nearest' });
    }
  }

  function closeMenu() {
    if (!isOpen) return;
    isOpen = false;
    searchQuery = '';
    highlightedIndex = -1;
  }

  function toggleMenu() {
    if (isOpen) {
      closeMenu();
    } else {
      void openMenu();
    }
  }

  function selectOption(opt: SelectOption) {
    value = opt.value;
    onchange?.(opt.value);
    closeMenu();
    triggerEl?.focus();
  }

  function handleTriggerKeydown(e: KeyboardEvent) {
    if (disabled) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp' || e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      if (!isOpen) {
        void openMenu();
      } else if (e.key === 'ArrowDown') {
        moveHighlight(1);
      } else if (e.key === 'ArrowUp') {
        moveHighlight(-1);
      } else if ((e.key === 'Enter' || e.key === ' ') && highlightedIndex >= 0) {
        const opt = filteredOptions[highlightedIndex];
        if (opt) selectOption(opt);
      }
    } else if (e.key === 'Escape' && isOpen) {
      e.preventDefault();
      e.stopPropagation();
      closeMenu();
    }
  }

  function handleMenuKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      closeMenu();
      triggerEl?.focus();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      moveHighlight(1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      moveHighlight(-1);
    } else if (e.key === 'Home') {
      e.preventDefault();
      highlightedIndex = filteredOptions.length > 0 ? 0 : -1;
    } else if (e.key === 'End') {
      e.preventDefault();
      highlightedIndex = filteredOptions.length > 0 ? filteredOptions.length - 1 : -1;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const opt = filteredOptions[highlightedIndex];
      if (opt) selectOption(opt);
    } else if (e.key === 'Tab') {
      closeMenu();
    }
  }

  function moveHighlight(delta: number) {
    if (filteredOptions.length === 0) {
      highlightedIndex = -1;
      return;
    }
    const base = highlightedIndex < 0 ? 0 : highlightedIndex;
    highlightedIndex = (base + delta + filteredOptions.length) % filteredOptions.length;
    void tick().then(() => {
      const target = menuEl?.querySelector<HTMLElement>(`[data-opt-idx="${highlightedIndex}"]`);
      target?.scrollIntoView({ block: 'nearest' });
    });
  }

  $effect(() => {
    if (!isOpen) return;

    const handlePointerDown = (e: PointerEvent) => {
      const target = e.target as Node | null;
      if (!target) return;
      if (triggerEl?.contains(target) || menuEl?.contains(target)) return;
      closeMenu();
    };

    const handleScrollOrResize = (e: Event) => {
      if (menuEl && e.target instanceof Node && menuEl.contains(e.target)) return;
      updatePosition();
    };

    window.addEventListener('pointerdown', handlePointerDown, true);
    window.addEventListener('scroll', handleScrollOrResize, true);
    window.addEventListener('resize', handleScrollOrResize);

    return () => {
      window.removeEventListener('pointerdown', handlePointerDown, true);
      window.removeEventListener('scroll', handleScrollOrResize, true);
      window.removeEventListener('resize', handleScrollOrResize);
    };
  });
</script>

<div class="glass-select-root">
  <button
    bind:this={triggerEl}
    {id}
    type="button"
    class="glass-select-trigger"
    class:is-open={isOpen}
    class:is-placeholder={!selectedOption || selectedOption.value === ''}
    {disabled}
    aria-haspopup="listbox"
    aria-expanded={isOpen}
    onclick={toggleMenu}
    onkeydown={handleTriggerKeydown}
  >
    <span class="trigger-label">
      {selectedOption ? selectedOption.label : placeholder}
    </span>
    <span class="trigger-chevron" class:rotated={isOpen}>
      <ChevronDown size={14} strokeWidth={2} />
    </span>
  </button>

  {#if isOpen}
    <div
      use:portal
      bind:this={menuEl}
      class="glass-select-popover"
      style={menuStyle}
      role="listbox"
      tabindex="-1"
      onkeydown={handleMenuKeydown}
    >
      {#if showSearch}
        <div class="popover-search-wrap">
          <Search size={13} class="popover-search-ico" />
          <input
            bind:this={searchEl}
            type="text"
            class="popover-search-input"
            bind:value={searchQuery}
            placeholder="Поиск по списку..."
            oninput={() => {
              highlightedIndex = filteredOptions.length > 0 ? 0 : -1;
            }}
          />
        </div>
      {/if}

      <div class="popover-options-scroll">
        {#if filteredOptions.length === 0}
          <div class="popover-empty">Ничего не найдено</div>
        {:else}
          {#each filteredOptions as opt, idx (opt.value)}
            {@const isSelected = opt.value === value}
            {@const isHighlighted = idx === highlightedIndex}
            <button
              type="button"
              role="option"
              aria-selected={isSelected}
              data-opt-idx={idx}
              class="popover-option-item"
              class:is-selected={isSelected}
              class:is-highlighted={isHighlighted}
              onmouseenter={() => (highlightedIndex = idx)}
              onclick={() => selectOption(opt)}
            >
              <span class="opt-text">{opt.label}</span>
              {#if isSelected}
                <Check size={14} strokeWidth={2.4} class="opt-check" />
              {/if}
            </button>
          {/each}
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .glass-select-root {
    position: relative;
    width: 100%;
  }

  .glass-select-trigger {
    width: 100%;
    min-height: 36px;
    padding: 7px 10px;
    border-radius: 9px;
    border: 1px solid var(--border-divider);
    background: var(--bg-input, rgba(255, 255, 255, 0.055));
    color: var(--text-primary);
    font-size: 13px;
    font-family: inherit;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    text-align: left;
    cursor: pointer;
    transition: border-color 0.16s ease, background-color 0.16s ease, box-shadow 0.16s ease;
  }

  .glass-select-trigger:hover:not(:disabled) {
    border-color: var(--border-hover);
    background: var(--bg-hover, rgba(255, 255, 255, 0.08));
  }

  .glass-select-trigger:focus-visible,
  .glass-select-trigger.is-open {
    outline: none;
    border-color: var(--color-accent-border, rgba(0, 113, 227, 0.45));
    box-shadow: 0 0 0 3px var(--color-accent-subtle, rgba(0, 113, 227, 0.14));
  }

  .glass-select-trigger:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .glass-select-trigger.is-placeholder .trigger-label {
    color: var(--text-secondary);
  }

  .trigger-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .trigger-chevron {
    flex-shrink: 0;
    display: inline-flex;
    align-items: center;
    color: var(--text-secondary);
    transition: transform 0.18s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .trigger-chevron.rotated {
    transform: rotate(180deg);
    color: var(--text-primary);
  }

  .glass-select-popover {
    position: fixed;
    z-index: 5000;
    display: flex;
    flex-direction: column;
    padding: 5px;
    border-radius: 12px;
    background: var(--bg-card, #121e30);
    border: 1px solid var(--border-hover, rgba(255, 255, 255, 0.16));
    box-shadow: var(--shadow-popup, 0 18px 44px rgba(0, 0, 0, 0.45));
    backdrop-filter: blur(22px) saturate(150%);
    -webkit-backdrop-filter: blur(22px) saturate(150%);
    animation: selectPopIn 0.14s cubic-bezier(0.22, 1, 0.36, 1);
    overflow: hidden;
    box-sizing: border-box;
  }

  :global(:root[data-theme="dark"]) .glass-select-popover {
    background: rgba(16, 26, 42, 0.96);
    border-color: rgba(186, 220, 255, 0.18);
  }

  :global(:root[data-theme="glass"]) .glass-select-popover {
    background: rgba(20, 22, 28, 0.88);
    border-color: rgba(255, 255, 255, 0.20);
    backdrop-filter: blur(28px) saturate(165%);
    -webkit-backdrop-filter: blur(28px) saturate(165%);
    box-shadow: 0 20px 48px rgba(0, 0, 0, 0.52), inset 0 1px 0 rgba(255, 255, 255, 0.14);
  }

  :global(:root[data-theme="light"]) .glass-select-popover {
    background: rgba(255, 255, 255, 0.94);
    border-color: rgba(15, 45, 85, 0.14);
  }

  @keyframes selectPopIn {
    from {
      opacity: 0;
      transform: translate3d(0, -4px, 0) scale(0.98);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0) scale(1);
    }
  }

  .popover-search-wrap {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 8px;
    margin-bottom: 4px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--border-divider);
  }

  :global(:root[data-theme="light"]) .popover-search-wrap {
    background: rgba(15, 45, 85, 0.04);
  }

  :global(.popover-search-ico) {
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .popover-search-input {
    width: 100%;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 12.5px;
    font-family: inherit;
    outline: none;
  }

  .popover-options-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-right: 2px;
  }

  .popover-option-item {
    width: 100%;
    padding: 7px 10px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--text-primary);
    font-size: 13px;
    font-family: inherit;
    text-align: left;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    cursor: pointer;
    transition: background-color 0.12s ease, color 0.12s ease;
  }

  .popover-option-item.is-highlighted {
    background: var(--bg-hover, rgba(255, 255, 255, 0.09));
  }

  .popover-option-item.is-selected {
    background: var(--color-accent-subtle, rgba(0, 113, 227, 0.16));
    color: var(--text-primary);
    font-weight: 600;
  }

  .popover-option-item.is-selected.is-highlighted {
    background: var(--color-accent-subtle, rgba(0, 113, 227, 0.22));
  }

  .opt-text {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  :global(.opt-check) {
    flex-shrink: 0;
    color: var(--color-accent);
  }

  .popover-empty {
    padding: 12px 10px;
    text-align: center;
    font-size: 12px;
    color: var(--text-muted);
  }
</style>
