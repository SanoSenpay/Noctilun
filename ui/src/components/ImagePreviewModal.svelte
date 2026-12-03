<script lang="ts">
  import { X, ZoomIn, ZoomOut, RotateCcw, Pencil, Download } from '@lucide/svelte';

  interface Props {
    isOpen: boolean;
    imageUrl: string;
    imageName: string;
    onClose: () => void;
    onOpenEditor?: () => void;
  }

  let { isOpen, imageUrl, imageName, onClose, onOpenEditor }: Props = $props();

  let zoomLevel = $state(1);

  function zoomIn() {
    zoomLevel = Math.min(zoomLevel + 0.25, 3.5);
  }

  function zoomOut() {
    zoomLevel = Math.max(zoomLevel - 0.25, 0.4);
  }

  function resetZoom() {
    zoomLevel = 1;
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && isOpen) {
      onClose();
    }
  }

  $effect(() => {
    if (isOpen) {
      zoomLevel = 1;
      window.addEventListener('keydown', handleKeydown);
      return () => window.removeEventListener('keydown', handleKeydown);
    }
  });
</script>

{#if isOpen}
  <div class="preview-backdrop" onclick={onClose} role="dialog" aria-modal="true" tabindex="-1">
    <div class="preview-modal-card" onclick={(e) => e.stopPropagation()} role="document">
      <!-- Header -->
      <div class="preview-header">
        <div class="header-left">
          <span class="preview-title">{imageName || 'Предпросмотр изображения'}</span>
          <span class="preview-zoom-tag">{Math.round(zoomLevel * 100)}%</span>
        </div>

        <div class="header-controls">
          <div class="zoom-pill">
            <button type="button" class="zoom-btn" onclick={zoomOut} title="Уменьшить">
              <ZoomOut size={15} />
            </button>
            <button type="button" class="zoom-btn" onclick={resetZoom} title="Сбросить масштаб (100%)">
              <RotateCcw size={13} />
            </button>
            <button type="button" class="zoom-btn" onclick={zoomIn} title="Увеличить">
              <ZoomIn size={15} />
            </button>
          </div>

          {#if onOpenEditor}
            <button
              type="button"
              class="action-btn editor-btn"
              onclick={() => {
                onClose();
                onOpenEditor?.();
              }}
              title="Открыть в редакторе"
            >
              <Pencil size={14} />
              <span>Редактировать</span>
            </button>
          {/if}

          <a
            href={imageUrl}
            download={imageName || 'screenshot.png'}
            class="action-btn icon-only"
            title="Скачать изображение"
          >
            <Download size={15} />
          </a>

          <button type="button" class="action-btn icon-only close-btn" onclick={onClose} title="Закрыть (Esc)">
            <X size={16} />
          </button>
        </div>
      </div>

      <!-- Image Area -->
      <div class="preview-body">
        <div class="image-viewport">
          <img
            src={imageUrl}
            alt={imageName}
            class="preview-img"
            style:transform={`scale(${zoomLevel})`}
          />
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .preview-backdrop {
    position: fixed;
    inset: 0;
    z-index: 1200;
    background: var(--bg-backdrop);
    backdrop-filter: blur(16px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
    animation: fadeIn 0.18s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes fadeIn {
    from {
      opacity: 0;
      transform: scale(0.98);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }

  .preview-modal-card {
    display: flex;
    flex-direction: column;
    width: 100%;
    max-width: 920px;
    height: 82vh;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 20px;
    box-shadow: var(--shadow-popup);
    overflow: hidden;
  }

  .preview-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 18px;
    border-bottom: 1px solid var(--border-divider);
    background: var(--bg-surface);
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .preview-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 320px;
  }

  .preview-zoom-tag {
    font-size: 11px;
    padding: 2px 7px;
    border-radius: 8px;
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    color: var(--text-muted);
  }

  .header-controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .zoom-pill {
    display: flex;
    align-items: center;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 20px;
    padding: 2px;
  }

  .zoom-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 26px;
    border: none;
    background: transparent;
    color: var(--text-secondary);
    border-radius: 14px;
    cursor: pointer;
    transition: background-color 0.15s, color 0.15s;
  }

  .zoom-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .action-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 12px;
    border-radius: 10px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    color: var(--text-primary);
    font-size: 12.5px;
    font-weight: 500;
    cursor: pointer;
    text-decoration: none;
    transition: all 0.15s ease;
  }

  .action-btn:hover {
    background: var(--bg-elevated);
    border-color: var(--border-hover);
  }

  .action-btn.icon-only {
    width: 32px;
    padding: 0;
    justify-content: center;
  }

  .editor-btn {
    background: var(--color-accent-subtle);
    border-color: var(--color-accent-border);
    color: var(--color-accent-text);
  }

  .editor-btn:hover {
    background: var(--color-accent);
    color: #ffffff;
  }

  .close-btn:hover {
    background: var(--color-danger-subtle);
    color: var(--color-danger);
    border-color: color-mix(in srgb, var(--color-danger) 30%, transparent);
  }

  .preview-body {
    flex: 1;
    min-height: 0;
    background: var(--bg-window);
    position: relative;
    overflow: auto;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }

  .image-viewport {
    display: flex;
    align-items: center;
    justify-content: center;
    transition: transform 0.12s ease-out;
  }

  .preview-img {
    max-width: 100%;
    max-height: 70vh;
    object-fit: contain;
    border-radius: 8px;
    box-shadow: 0 10px 35px rgba(0, 0, 0, 0.5);
    transform-origin: center center;
    transition: transform 0.1s ease-out;
    user-select: none;
  }
</style>
