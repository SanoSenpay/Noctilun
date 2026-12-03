<script lang="ts">
  import { uiMode } from '../lib/ui-mode.svelte';
  import WindowControls from './WindowControls.svelte';

  let { title = 'Noctilun' }: { title?: string } = $props();
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <div class="logo-dot" class:active={uiMode.isActive} data-tauri-drag-region></div>
    <span class="title" data-tauri-drag-region>{title}</span>
    <span class="mode-badge" class:lite={uiMode.isLite} data-tauri-drag-region>
      {uiMode.mode}
    </span>
  </div>

  <WindowControls />
</header>

<style>
  .titlebar {
    height: 36px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-left: var(--space-4);
    padding-right: var(--space-4);
    background: transparent;
    border-bottom: 1px solid var(--border-divider);
    user-select: none;
    -webkit-app-region: drag;
    flex-shrink: 0;
    position: relative;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .logo-dot {
    width: 8px;
    height: 8px;
    border-radius: var(--radius-full);
    background-color: var(--color-warning);
    transition: background-color var(--anim-duration-quick) var(--anim-ease);
  }

  .logo-dot.active {
    background-color: var(--color-success);
  }

  .title {
    font-size: var(--font-size-sm);
    font-weight: 500;
    color: var(--text-primary);
  }

  .mode-badge {
    font-size: 10px;
    font-weight: 500;
    padding: 2px 6px;
    border-radius: var(--radius-xs);
    background: var(--color-accent-surface);
    color: var(--color-accent-text);
    font-variant-numeric: tabular-nums;
  }

  .mode-badge.lite {
    background: rgba(255, 159, 10, 0.15);
    color: var(--color-warning);
  }
</style>
