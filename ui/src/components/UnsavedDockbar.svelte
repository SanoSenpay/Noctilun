<script lang="ts">
  import { unsavedGuard } from '../lib/unsaved.svelte';
  import { Check, RotateCcw, Sparkles, Loader2 } from '@lucide/svelte';
</script>

{#if unsavedGuard.isDirty}
  {#key unsavedGuard.nudgeCount}
    <div
      class="unsaved-dock-wrap"
      class:is-nudged={unsavedGuard.nudgeCount > 0}
      role="region"
      aria-label="Несохранённые изменения профиля"
    >
      <div class="unsaved-dock-pill">
        <div class="unsaved-dock-info">
          <span class="unsaved-dot" aria-hidden="true"></span>
          <Sparkles size={15} class="unsaved-icon" />
          <div class="unsaved-text-col">
            <span class="unsaved-title">Режим примерки — не сохранено</span>
            {#if unsavedGuard.summary}
              <span class="unsaved-sub">{unsavedGuard.summary}</span>
            {/if}
          </div>
        </div>

        <div class="unsaved-dock-actions">
          <button
            type="button"
            class="dock-btn dock-btn-discard"
            disabled={unsavedGuard.isSaving}
            onclick={() => unsavedGuard.triggerDiscard()}
          >
            <RotateCcw size={14} />
            <span>Отменить</span>
          </button>

          <button
            type="button"
            class="dock-btn dock-btn-save"
            disabled={unsavedGuard.isSaving}
            onclick={() => unsavedGuard.triggerSave()}
          >
            {#if unsavedGuard.isSaving}
              <Loader2 size={14} class="spin-icon" />
              <span>Сохранение...</span>
            {:else}
              <Check size={14} />
              <span>Сохранить</span>
            {/if}
          </button>
        </div>
      </div>
    </div>
  {/key}
{/if}

<style>
  .unsaved-dock-wrap {
    position: fixed;
    left: 50%;
    bottom: 22px;
    transform: translate3d(-50%, 0, 0);
    z-index: 1200;
    pointer-events: none;
    max-width: calc(100vw - 48px);
    animation: dockSlideIn 0.28s cubic-bezier(0.22, 1, 0.36, 1) forwards;
  }

  .unsaved-dock-wrap.is-nudged {
    animation: dockNudge 0.44s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .unsaved-dock-pill {
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 10px 12px 10px 16px;
    border-radius: 16px;
    background: var(--bg-modal, rgba(22, 24, 30, 0.88));
    backdrop-filter: blur(26px) saturate(160%);
    -webkit-backdrop-filter: blur(26px) saturate(160%);
    border: 1px solid rgba(255, 255, 255, 0.16);
    box-shadow:
      0 18px 46px rgba(0, 0, 0, 0.45),
      0 0 0 1px rgba(255, 255, 255, 0.05) inset;
  }

  :global(:root[data-theme="glass"]) .unsaved-dock-pill {
    background: rgba(255, 255, 255, 0.10);
    border-color: rgba(255, 255, 255, 0.22);
    box-shadow:
      0 20px 50px rgba(0, 0, 0, 0.42),
      inset 0 1px 0 rgba(255, 255, 255, 0.18);
  }

  :global(:root[data-theme="light"]) .unsaved-dock-pill {
    background: rgba(255, 255, 255, 0.92);
    border-color: rgba(15, 23, 42, 0.14);
    box-shadow: 0 16px 40px rgba(15, 23, 42, 0.16);
  }

  .unsaved-dock-info {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .unsaved-dot {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: #f59e0b;
    box-shadow: 0 0 10px rgba(245, 158, 11, 0.7);
    flex-shrink: 0;
  }

  :global(.unsaved-icon) {
    color: var(--color-accent, #ef4444);
    flex-shrink: 0;
  }

  .unsaved-text-col {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .unsaved-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
    line-height: 1.2;
    white-space: nowrap;
  }

  .unsaved-sub {
    font-size: 11px;
    color: var(--text-muted);
    line-height: 1.25;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 280px;
  }

  .unsaved-dock-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .dock-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 34px;
    padding: 0 14px;
    border-radius: 10px;
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    border: 1px solid transparent;
    transition: transform 0.14s ease, background 0.16s ease, opacity 0.16s ease;
  }

  .dock-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .dock-btn:not(:disabled):active {
    transform: translate3d(0, 1px, 0) scale(0.98);
  }

  .dock-btn-discard {
    background: rgba(255, 255, 255, 0.08);
    border-color: rgba(255, 255, 255, 0.14);
    color: var(--text-primary);
  }

  .dock-btn-discard:not(:disabled):hover {
    background: rgba(255, 255, 255, 0.14);
  }

  :global(:root[data-theme="light"]) .dock-btn-discard {
    background: rgba(15, 23, 42, 0.06);
    border-color: rgba(15, 23, 42, 0.12);
  }

  .dock-btn-save {
    background: var(--color-accent, #ef4444);
    color: #fff;
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.25);
  }

  .dock-btn-save:not(:disabled):hover {
    background: var(--color-accent-hover, var(--color-accent));
  }

  :global(.spin-icon) {
    animation: spinRotate 0.9s linear infinite;
  }

  @keyframes spinRotate {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }

  @keyframes dockSlideIn {
    from {
      opacity: 0;
      transform: translate3d(-50%, 14px, 0) scale(0.97);
    }
    to {
      opacity: 1;
      transform: translate3d(-50%, 0, 0) scale(1);
    }
  }

  @keyframes dockNudge {
    0%, 100% {
      transform: translate3d(-50%, 0, 0) scale(1);
    }
    20% {
      transform: translate3d(calc(-50% - 7px), -2px, 0) scale(1.02);
    }
    45% {
      transform: translate3d(calc(-50% + 7px), -2px, 0) scale(1.02);
    }
    70% {
      transform: translate3d(calc(-50% - 4px), 0, 0) scale(1.01);
    }
  }
</style>
