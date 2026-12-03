<script lang="ts">
  import type { PluginPackageInspection, PermissionDescriptor } from '../lib/plugins.svelte';
  import PrimaryButton from './PrimaryButton.svelte';
  import {
    Shield,
    ShieldAlert,
    AlertTriangle,
    CheckCircle2,
    X,
    FileArchive,
    Lock,
    Globe,
    ArrowUpCircle,
  } from '@lucide/svelte';

  let {
    open = $bindable(false),
    inspection = null,
    isInstalling = false,
    onApprove,
  }: {
    open: boolean;
    inspection: PluginPackageInspection | null;
    isInstalling?: boolean;
    onApprove: (grantedPermissions: string[]) => Promise<void> | void;
  } = $props();

  let dialogEl = $state<HTMLDialogElement | null>(null);
  let optionalGrants = $state<Record<string, boolean>>({});

  $effect(() => {
    if (!dialogEl) return;
    if (open && inspection) {
      // Pre-initialize optional permission checkboxes (unchecked by default for least privilege)
      const next: Record<string, boolean> = {};
      for (const p of inspection.permissions) {
        if (p.optional) {
          next[p.code] = false;
        }
      }
      optionalGrants = next;

      if (!dialogEl.open) {
        dialogEl.showModal();
      }
    } else if (!open && dialogEl.open) {
      dialogEl.close();
    }
  });

  function handleDialogClose() {
    if (dialogEl) {
      dialogEl.returnValue = '';
    }
    open = false;
  }

  function cancelInstall() {
    if (dialogEl?.open) {
      dialogEl.close('cancel');
    } else {
      open = false;
    }
  }

  async function confirmInstall() {
    if (!inspection || isInstalling) return;
    const granted: string[] = [];
    for (const p of inspection.permissions) {
      if (!p.optional || optionalGrants[p.code]) {
        granted.push(p.code);
      }
    }
    await onApprove(granted);
  }

  const requiredPerms = $derived(
    inspection ? inspection.permissions.filter((p) => !p.optional) : []
  );

  const optionalPerms = $derived(
    inspection ? inspection.permissions.filter((p) => p.optional) : []
  );

  function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} Б`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} КБ`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} МБ`;
  }

  function riskBadgeLabel(risk: PermissionDescriptor['risk']): string {
    switch (risk) {
      case 'high':
        return 'Высокий риск';
      case 'medium':
        return 'Средний риск';
      default:
        return 'Безопасно';
    }
  }
</script>

<!-- Native top-layer modal dialog (per modern-web-guidance dialog specification) -->
<dialog
  bind:this={dialogEl}
  class="amo-install-dialog"
  aria-labelledby="plugin-install-title"
  onclose={handleDialogClose}
>
  {#if inspection}
    {@const m = inspection.manifest}
    <div class="dialog-shell">
      <!-- Header -->
      <header class="dialog-head">
        <div class="head-left">
          <div class="pkg-icon">
            <FileArchive size={18} strokeWidth={1.5} />
          </div>
          <div class="head-titles">
            <h1 id="plugin-install-title" class="modal-h1">
              {inspection.upgrade_from_version ? 'Обновление плагина' : 'Установка плагина'}: {m.name}
            </h1>
            <div class="meta-line">
              <span class="meta-chip">v{m.version}</span>
              <span class="meta-dot" aria-hidden="true">·</span>
              <span>{m.author}</span>
              <span class="meta-dot" aria-hidden="true">·</span>
              <span class="mono-id">{m.id}</span>
            </div>
          </div>
        </div>

        <button
          type="button"
          class="close-x"
          onclick={cancelInstall}
          aria-label="Закрыть окно установки"
        >
          <X size={16} strokeWidth={1.5} />
        </button>
      </header>

      <!-- Scrollable Body -->
      <div class="dialog-body">
        <p class="pkg-desc">{m.description}</p>

        <!-- Integrity & Signature Bar -->
        <div class="integrity-row">
          <span class="meta-pill" class:signed={inspection.is_signed}>
            {#if inspection.is_signed}
              <CheckCircle2 size={13} strokeWidth={1.5} />
              <span>Подписан Ed25519</span>
            {:else}
              <AlertTriangle size={13} strokeWidth={1.5} />
              <span>Без подписи</span>
            {/if}
          </span>
          <span class="meta-pill mono" title={`SHA-256: ${inspection.sha256}`}>
            SHA-256: {inspection.sha256.slice(0, 12)}…
          </span>
          <span class="meta-pill mono">
            {inspection.file_count} файл. · {formatBytes(inspection.uncompressed_bytes)}
          </span>
        </div>

        <!-- Upgrade Permission Diff Banner -->
        {#if inspection.upgrade_from_version && inspection.upgrade_diff}
          <div class="upgrade-banner" class:warning={inspection.upgrade_diff.requires_reapproval}>
            <ArrowUpCircle size={15} strokeWidth={1.5} />
            <div class="upgrade-text">
              <strong>Обновление v{inspection.upgrade_from_version} → v{m.version}</strong>
              {#if inspection.upgrade_diff.requires_reapproval}
                <span>
                  Плагин запрашивает {inspection.upgrade_diff.added_required.length} новых обязательных прав. Требуется подтверждение.
                </span>
              {:else}
                <span>Новых обязательных разрешений не добавлено.</span>
              {/if}
            </div>
          </div>
        {/if}

        <!-- Required & Network Permissions -->
        <section class="perm-section">
          <h2 class="section-heading">Запрашиваемые разрешения ({requiredPerms.length})</h2>

          {#if requiredPerms.length === 0}
            <div class="no-perms-box">
              <CheckCircle2 size={15} strokeWidth={1.5} />
              <span>Этот плагин не требует специальных разрешений.</span>
            </div>
          {:else}
            <ul class="perm-list">
              {#each requiredPerms as perm (perm.code)}
                <li class="perm-item risk-{perm.risk}">
                  <div class="perm-icon">
                    {#if perm.code.startsWith('network:')}
                      <Globe size={15} strokeWidth={1.5} />
                    {:else if perm.risk === 'high'}
                      <ShieldAlert size={15} strokeWidth={1.5} />
                    {:else if perm.risk === 'medium'}
                      <AlertTriangle size={15} strokeWidth={1.5} />
                    {:else}
                      <CheckCircle2 size={15} strokeWidth={1.5} />
                    {/if}
                  </div>
                  <div class="perm-info">
                    <div class="perm-top">
                      <span class="perm-title">{perm.title}</span>
                      <span class="risk-tag risk-{perm.risk}">{riskBadgeLabel(perm.risk)}</span>
                    </div>
                    <p class="perm-summary">{perm.summary}</p>
                    {#if perm.reason}
                      <p class="perm-reason">Причина от автора: {perm.reason}</p>
                    {/if}
                  </div>
                </li>
              {/each}
            </ul>
          {/if}
        </section>

        <!-- Optional Permissions -->
        {#if optionalPerms.length > 0}
          <section class="perm-section">
            <h2 class="section-heading">Дополнительные права</h2>
            <ul class="perm-list">
              {#each optionalPerms as perm (perm.code)}
                <li class="perm-item optional">
                  <label class="optional-label">
                    <input
                      type="checkbox"
                      bind:checked={optionalGrants[perm.code]}
                    />
                    <div class="perm-info">
                      <div class="perm-top">
                        <span class="perm-title">{perm.title}</span>
                        <span class="risk-tag risk-{perm.risk}">Опционально</span>
                      </div>
                      <p class="perm-summary">{perm.summary}</p>
                      {#if perm.reason}
                        <p class="perm-reason">Причина от автора: {perm.reason}</p>
                      {/if}
                    </div>
                  </label>
                </li>
              {/each}
            </ul>
          </section>
        {/if}

        <!-- Zero-Trust Guarantee -->
        <div class="zero-trust-note">
          <Lock size={14} strokeWidth={1.5} />
          <span>
            Изолировано в QuickJS: плагин не получает доступ к вашему <code>golden_key</code>, cookies FunPay и локальным файлам.
          </span>
        </div>
      </div>

      <!-- Footer -->
      <footer class="dialog-foot">
        <button type="button" class="cancel-btn" onclick={cancelInstall} autofocus>
          Отмена
        </button>
        <PrimaryButton onclick={confirmInstall} disabled={isInstalling}>
          <Shield size={14} strokeWidth={1.5} />
          <span>{isInstalling ? 'Установка...' : 'Установить и разрешить'}</span>
        </PrimaryButton>
      </footer>
    </div>
  {/if}
</dialog>

<style>
  /* Native top-layer modal dialog styling */
  .amo-install-dialog {
    margin: auto;
    padding: 0;
    border: none;
    background: transparent;
    max-width: 560px;
    width: calc(100% - 32px);
    color: var(--text-primary);
  }

  .amo-install-dialog:modal {
    overscroll-behavior: contain;
  }

  .amo-install-dialog::backdrop {
    background: var(--bg-backdrop);
    backdrop-filter: blur(8px);
    -webkit-backdrop-filter: blur(8px);
    overflow: hidden;
    overscroll-behavior: contain;
  }

  .dialog-shell {
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 16px;
    box-shadow: var(--shadow-popup);
    display: flex;
    flex-direction: column;
    max-height: 86vh;
    overflow: hidden;
  }

  .dialog-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 16px 20px;
    border-bottom: 1px solid var(--border-divider);
  }

  .head-left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .pkg-icon {
    width: 36px;
    height: 36px;
    border-radius: 8px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    color: var(--text-primary);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .head-titles {
    min-width: 0;
  }

  .modal-h1 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.015em;
    color: var(--text-primary);
    line-height: 1.3;
  }

  .meta-line {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    font-size: 12px;
    color: var(--text-muted);
    margin-top: 2px;
  }

  .meta-chip {
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    font-size: 11px;
    color: var(--text-secondary);
  }

  .mono-id {
    font-family: var(--font-mono);
    font-size: 11px;
  }

  .close-x {
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-muted);
    width: 28px;
    height: 28px;
    border-radius: 6px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
    transition: background-color 140ms ease, color 140ms ease;
  }

  .close-x:hover {
    background: var(--bg-surface);
    color: var(--text-primary);
  }

  .dialog-body {
    padding: 16px 20px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .pkg-desc {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-secondary);
  }

  .integrity-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 11px;
  }

  .meta-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    border-radius: 6px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    color: var(--text-secondary);
    font-weight: 500;
  }

  .meta-pill.signed :global(svg) {
    color: var(--color-success);
  }

  .meta-pill:not(.signed) :global(svg) {
    color: var(--color-warning);
  }

  .meta-pill.mono {
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
    font-weight: 400;
  }

  .upgrade-banner {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    color: var(--text-primary);
    font-size: 12px;
  }

  .upgrade-banner.warning {
    border-color: rgba(245, 158, 11, 0.35);
  }

  .upgrade-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .perm-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .section-heading {
    margin: 0;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-secondary);
  }

  .no-perms-box {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    color: var(--text-secondary);
    font-size: 12px;
  }

  .no-perms-box :global(svg) {
    color: var(--color-success);
  }

  .perm-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    border-radius: 10px;
    overflow: hidden;
  }

  .perm-item {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 12px;
    border-bottom: 1px solid var(--border-divider);
  }

  .perm-item:last-child {
    border-bottom: none;
  }

  .perm-icon {
    margin-top: 2px;
    flex-shrink: 0;
    color: var(--text-secondary);
  }

  .risk-high .perm-icon {
    color: var(--color-danger);
  }

  .risk-medium .perm-icon {
    color: var(--color-warning);
  }

  .risk-low .perm-icon {
    color: var(--color-success);
  }

  .perm-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .perm-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .perm-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .risk-tag {
    font-size: 11px;
    font-weight: 500;
    padding: 2px 8px;
    border-radius: 6px;
    border: 1px solid var(--border-divider);
    background: var(--bg-card);
    flex-shrink: 0;
  }

  .risk-tag.risk-high {
    color: var(--color-danger);
  }

  .risk-tag.risk-medium {
    color: var(--color-warning);
  }

  .risk-tag.risk-low {
    color: var(--text-secondary);
  }

  .perm-summary {
    margin: 0;
    font-size: 12px;
    line-height: 1.45;
    color: var(--text-secondary);
  }

  .perm-reason {
    margin: 2px 0 0;
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .optional-label {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    width: 100%;
    cursor: pointer;
  }

  .optional-label input[type='checkbox'] {
    margin-top: 3px;
    accent-color: var(--color-accent);
    width: 15px;
    height: 15px;
    flex-shrink: 0;
  }

  .zero-trust-note {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.45;
  }

  .zero-trust-note :global(svg) {
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .zero-trust-note code {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-primary);
  }

  .dialog-foot {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 20px;
    border-top: 1px solid var(--border-divider);
    background: var(--bg-surface);
  }

  .cancel-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0 16px;
    height: 32px;
    background-color: var(--bg-card);
    color: var(--text-primary);
    border: 1px solid var(--border-divider);
    font-size: 12px;
    font-weight: 500;
    border-radius: 8px;
    cursor: pointer;
    transition: background-color 140ms ease, border-color 140ms ease;
  }

  .cancel-btn:hover {
    background-color: var(--bg-elevated);
    border-color: var(--border-hover);
  }
</style>
