<script lang="ts">
  import { uiMode, type UiMode } from '../lib/ui-mode.svelte';
  import { themeStore } from '../lib/theme.svelte';
  import { settingsStore } from '../lib/settings.svelte';
  import { i18n } from '../lib/i18n.svelte';
  import { scheduler } from '../lib/scheduler';
  import Card from './Card.svelte';
  import PrimaryButton from './PrimaryButton.svelte';
  import SecondaryButton from './SecondaryButton.svelte';
  import TextButton from './TextButton.svelte';
  import SegmentedControl from './SegmentedControl.svelte';
  import Badge from './Badge.svelte';
  import { Activity, ShieldAlert } from '@lucide/svelte';
  import { onDestroy, onMount } from 'svelte';

  let tickCount = $state(0);
  let schedulerTimerId: number | undefined;

  onMount(() => {
    // This timer uses the custom scheduler. It will PAUSE automatically in Lite/Hidden!
    schedulerTimerId = scheduler.setInterval(() => {
      tickCount++;
    }, 1000);
  });

  onDestroy(() => {
    if (schedulerTimerId) {
      scheduler.clearInterval(schedulerTimerId);
    }
  });

  function setMode(m: UiMode) {
    uiMode.force(m);
  }

  const themeOptions = [
    { label: 'Светлая', value: 'light' as const },
    { label: 'Тёмная', value: 'dark' as const },
    { label: 'Стеклянная', value: 'glass' as const },
  ];
</script>

<Card>
  {#snippet header()}
    <div class="panel-header">
      <div class="header-title">
        <Activity size={18} strokeWidth={1.5} class="icon-accent" />
        <span>{i18n.t('dev_panel_title')}</span>
      </div>
      <Badge variant={uiMode.isActive ? 'success' : uiMode.isLite ? 'warning' : 'danger'}>
        {uiMode.mode}
      </Badge>
    </div>
  {/snippet}

  <div class="panel-body">
    <p class="panel-desc">{i18n.t('dev_mode_desc')}</p>

    <div class="metrics-grid">
      <div class="metric-card">
        <span class="metric-label">Текущий режим</span>
        <span class="metric-value">{uiMode.mode}</span>
      </div>
      <div class="metric-card">
        <span class="metric-label">Планировщик (Scheduler)</span>
        <span class="metric-value" class:paused={!uiMode.isActive}>
          {uiMode.isActive ? `Тик #${tickCount}` : 'Приостановлен (0% CPU)'}
        </span>
      </div>
      <div class="metric-card">
        <span class="metric-label">Mica / Акрил</span>
        <span class="metric-value">{uiMode.isActive ? 'Включен' : 'Отключен'}</span>
      </div>
      <div class="metric-card">
        <span class="metric-label">Стили и анимации</span>
        <span class="metric-value">{uiMode.isActive ? 'Полные (GPU)' : 'Сплошные (0 анимаций)'}</span>
      </div>
    </div>

    <div class="actions-row">
      <PrimaryButton onclick={() => setMode('active')}>
        {i18n.t('btn_force_active')}
      </PrimaryButton>
      <SecondaryButton onclick={() => setMode('lite')}>
        {i18n.t('btn_force_lite')}
      </SecondaryButton>
      <TextButton danger onclick={() => setMode('hidden')}>
        <ShieldAlert size={14} />
        {i18n.t('btn_force_hidden')}
      </TextButton>
    </div>

    <div class="theme-row">
      <span class="theme-label">Тема оформления:</span>
      <SegmentedControl
        options={themeOptions}
        bind:value={themeStore.current}
        onchange={(val) => {
          themeStore.setTheme(val);
          settingsStore.save({ theme: val });
        }}
      />
    </div>
  </div>
</Card>

<style>
  .panel-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
  }

  .header-title {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  :global(.icon-accent) {
    color: var(--color-accent);
  }

  .panel-body {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .panel-desc {
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
  }

  .metrics-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: var(--space-2);
  }

  .metric-card {
    background-color: var(--bg-input);
    border: 1px solid var(--border-divider);
    border-radius: var(--radius-sm);
    padding: var(--space-2) var(--space-3);
    display: flex;
    flex-direction: column;
    gap: 2px;
    transition: background-color var(--anim-duration-quick) var(--anim-ease);
  }

  .metric-label {
    font-size: 11px;
    color: var(--text-secondary);
  }

  .metric-value {
    font-size: var(--font-size-sm);
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: var(--text-primary);
  }

  .metric-value.paused {
    color: var(--color-warning);
  }

  .actions-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
    padding-top: var(--space-1);
  }

  .theme-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-top: var(--space-2);
    border-top: 1px solid var(--border-divider);
  }

  .theme-label {
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
  }
</style>
