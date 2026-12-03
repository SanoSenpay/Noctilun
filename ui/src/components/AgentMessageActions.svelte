<script lang="ts">
  import {
    Copy,
    Check,
    RotateCcw,
    FileCode,
    Trash2,
  } from '@lucide/svelte';

  let {
    content = '',
    onCopy,
    onRegenerate,
    onExportPlugin,
    onDelete,
  }: {
    content: string;
    onCopy?: () => void;
    onRegenerate?: () => void;
    onExportPlugin?: () => void;
    onDelete?: () => void;
  } = $props();

  let isCopied = $state(false);

  async function handleCopy() {
    try {
      await navigator.clipboard.writeText(content);
      isCopied = true;
      if (onCopy) onCopy();
      setTimeout(() => {
        isCopied = false;
      }, 1500);
    } catch {}
  }

  function handleRegenerate() {
    if (onRegenerate) onRegenerate();
  }

  function handleExport() {
    if (onExportPlugin) onExportPlugin();
  }

  function handleDelete() {
    if (onDelete) onDelete();
  }
</script>

<div class="message-actions-inline" role="toolbar" aria-label="Действия с сообщением">
  <!-- Copy Icon Button -->
  <button
    type="button"
    class="action-icon-btn"
    class:is-success={isCopied}
    onclick={handleCopy}
    title={isCopied ? 'Скопировано в буфер обмена' : 'Копировать ответ'}
    aria-label="Копировать ответ"
  >
    {#if isCopied}
      <Check size={14} strokeWidth={1.5} class="icon-check" />
    {:else}
      <Copy size={14} strokeWidth={1.5} />
    {/if}
  </button>

  <!-- Regenerate Icon Button -->
  {#if onRegenerate}
    <button
      type="button"
      class="action-icon-btn"
      onclick={handleRegenerate}
      title="Перегенерировать ответ"
      aria-label="Перегенерировать ответ"
    >
      <RotateCcw size={14} strokeWidth={1.5} />
    </button>
  {/if}

  <!-- Export Plugin Icon Button -->
  {#if onExportPlugin}
    <button
      type="button"
      class="action-icon-btn"
      onclick={handleExport}
      title="Экспорт в плагин QuickJS"
      aria-label="Экспорт в плагин QuickJS"
    >
      <FileCode size={14} strokeWidth={1.5} />
    </button>
  {/if}

  <!-- Delete Message Button -->
  {#if onDelete}
    <button
      type="button"
      class="action-icon-btn btn-danger-hover"
      onclick={handleDelete}
      title="Удалить сообщение"
      aria-label="Удалить сообщение"
    >
      <Trash2 size={14} strokeWidth={1.5} />
    </button>
  {/if}
</div>

<style>
  .message-actions-inline {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-top: 8px;
    opacity: 0.72;
    transition: opacity var(--duration-fast) var(--anim-ease);
  }

  .message-actions-inline:hover {
    opacity: 1;
  }

  .action-icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border-radius: var(--radius-xs);
    background: transparent;
    border: none;
    color: var(--text-secondary);
    cursor: pointer;
    padding: 0;
    transition: background-color var(--duration-fast) var(--anim-ease),
                color var(--duration-fast) var(--anim-ease);
  }

  .action-icon-btn:hover {
    background: var(--bg-surface);
    color: var(--text-primary);
  }

  .action-icon-btn:active {
    background: var(--bg-elevated);
  }

  .action-icon-btn.is-success {
    color: var(--color-success);
  }

  :global(.icon-check) {
    color: var(--color-success);
  }

  .btn-danger-hover:hover {
    color: var(--color-danger);
    background: var(--color-danger-subtle);
  }
</style>
