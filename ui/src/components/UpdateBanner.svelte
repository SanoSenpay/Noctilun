<script lang="ts">
  import { Download, Sparkles, X } from '@lucide/svelte';
  import { updaterStore } from '../lib/updater.svelte';

  const visible = $derived(
    !updaterStore.isBannerDismissed &&
      (updaterStore.status === 'available' ||
        updaterStore.status === 'downloading' ||
        updaterStore.status === 'ready')
  );
</script>

{#if visible}
  <div class="update-toast-card" role="status" aria-live="polite">
    <div class="update-header">
      <div class="update-badge">
        <Sparkles size={12} />
        <span>Доступно обновление v{updaterStore.availableVersion}</span>
      </div>
      {#if updaterStore.status === 'available'}
        <button
          type="button"
          class="update-close-btn"
          onclick={() => updaterStore.dismissBanner()}
          title="Скрыть"
          aria-label="Скрыть уведомление об обновлении"
        >
          <X size={13} />
        </button>
      {/if}
    </div>

    {#if updaterStore.releaseNotes}
      <p class="update-notes">{updaterStore.releaseNotes}</p>
    {:else}
      <p class="update-notes">
        Новая версия Noctilun готова к загрузке и автоматической установке.
      </p>
    {/if}

    {#if updaterStore.status === 'downloading' || updaterStore.status === 'ready'}
      <div class="update-progress-wrap">
        <div class="update-progress-track">
          <div
            class="update-progress-fill"
            style="width: {updaterStore.downloadProgress}%;"
          ></div>
        </div>
        <span class="update-progress-label">
          {updaterStore.status === 'ready'
            ? 'Перезапуск приложения...'
            : `Загрузка ${updaterStore.downloadProgress}%`}
        </span>
      </div>
    {:else}
      <div class="update-actions">
        <button
          type="button"
          class="update-later-btn"
          onclick={() => updaterStore.dismissBanner()}
        >
          Позже
        </button>
        <button
          type="button"
          class="update-install-btn"
          onclick={() => updaterStore.installUpdate()}
        >
          <Download size={14} />
          <span>Обновить и перезапустить</span>
        </button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .update-toast-card {
    position: fixed;
    right: 20px;
    bottom: 20px;
    z-index: 9995;
    width: 340px;
    padding: 14px 16px;
    border-radius: 16px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    box-shadow: var(--shadow-popup);
    display: flex;
    flex-direction: column;
    gap: 10px;
    animation: slideUpIn 240ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  @keyframes slideUpIn {
    from {
      opacity: 0;
      transform: translate3d(0, 12px, 0) scale(0.98);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0) scale(1);
    }
  }

  .update-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .update-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 9px;
    border-radius: 999px;
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
    font-size: 11.5px;
    font-weight: 600;
  }

  .update-close-btn {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-muted);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background 0.16s ease, color 0.16s ease;
  }

  .update-close-btn:hover {
    background: var(--bg-elevated);
    color: var(--text-primary);
  }

  .update-notes {
    margin: 0;
    font-size: 12px;
    line-height: 1.42;
    color: var(--text-secondary);
    max-height: 76px;
    overflow-y: auto;
    white-space: pre-line;
  }

  .update-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
  }

  .update-later-btn {
    height: 32px;
    padding: 0 11px;
    border-radius: 9px;
    background: transparent;
    border: 1px solid var(--border-divider);
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.16s ease, color 0.16s ease;
  }

  .update-later-btn:hover {
    background: var(--bg-surface);
    color: var(--text-primary);
  }

  .update-install-btn {
    height: 32px;
    padding: 0 13px;
    border-radius: 9px;
    background: var(--color-accent);
    color: #ffffff;
    border: none;
    font-size: 12px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    transition: background 0.16s ease, transform 0.14s ease;
  }

  .update-install-btn:hover {
    background: var(--color-accent-hover);
    transform: translateY(-1px);
  }

  .update-progress-wrap {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .update-progress-track {
    width: 100%;
    height: 5px;
    border-radius: 999px;
    background: var(--border-divider);
    overflow: hidden;
  }

  .update-progress-fill {
    height: 100%;
    background: var(--color-accent);
    transition: width 180ms ease;
  }

  .update-progress-label {
    font-size: 11px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
</style>
