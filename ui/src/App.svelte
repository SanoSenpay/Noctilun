<script lang="ts">
  import Sidebar from './components/Sidebar.svelte';
  import WindowControls from './components/WindowControls.svelte';
  import Demo from './routes/Demo.svelte';
  import Profile from './routes/Profile.svelte';
  import Chats from './routes/Chats.svelte';
  import Plugins from './routes/Plugins.svelte';
  import Stats from './routes/Stats.svelte';
  import Dev from './routes/Dev.svelte';
  import Settings from './routes/Settings.svelte';
  import ToastContainer from './components/ToastContainer.svelte';
  import OnboardingModal from './components/OnboardingModal.svelte';
  import OnboardingTour from './components/OnboardingTour.svelte';
  import UpdateBanner from './components/UpdateBanner.svelte';
  import AppearanceModal from './components/AppearanceModal.svelte';
  import UnsavedDockbar from './components/UnsavedDockbar.svelte';
  import { unsavedGuard } from './lib/unsaved.svelte';
  import PluginCustomPage from './components/PluginCustomPage.svelte';
  import PluginOverlay from './components/PluginOverlay.svelte';
  import { toastStore } from './lib/toast.svelte';
  import { uiMode } from './lib/ui-mode.svelte';
  import { chatsStore } from './lib/chats.svelte';
  import { themeStore } from './lib/theme.svelte';
  import { pluginsStore } from './lib/plugins.svelte';
  import { settingsStore } from './lib/settings.svelte';
  import { initSmoothWheelScroll } from './lib/smoothScroll';
  import { updaterStore } from './lib/updater.svelte';

  let activeRoute = $state('chats');

  $effect(() => {
    if (activeRoute === 'dev' && !settingsStore.settings.developer_mode) {
      activeRoute = 'settings';
    }
  });
  let showOnboarding = $state(false);
  let showTour = $state(false);
  let showAppearanceModal = $state(false);
  let appliedPluginThemeKeys: string[] = [];

  const activeCustomPlugin = $derived(
    activeRoute.startsWith('plugin:')
      ? pluginsStore.plugins.find((p) => p.id === activeRoute.slice(7) && p.is_enabled && p.is_running) ?? null
      : null
  );

  const activeOverlays = $derived(
    pluginsStore.plugins
      .filter((p) => p.is_enabled && p.is_running && p.overlay?.visible)
      .map((p) => p.overlay!)
  );

  $effect(() => {
    const merged: Record<string, string> = {};
    for (const plug of pluginsStore.plugins) {
      if (plug.is_enabled && plug.is_running && plug.theme_tokens) {
        Object.assign(merged, plug.theme_tokens);
      }
    }

    const rootStyle = document.documentElement.style;
    for (const prevKey of appliedPluginThemeKeys) {
      if (!(prevKey in merged)) {
        rootStyle.removeProperty(prevKey);
      }
    }
    const nextKeys: string[] = [];
    for (const [k, v] of Object.entries(merged)) {
      rootStyle.setProperty(k, v);
      nextKeys.push(k);
    }
    appliedPluginThemeKeys = nextKeys;
  });

  $effect(() => {
    try {
      const completed = localStorage.getItem('noctilun_onboarding_completed');
      if (completed !== 'true') {
        showOnboarding = true;
      }
    } catch {}
  });

  $effect(() => {
    const win = window as any;

    function formatErrorDetails(err: unknown, fallbackLocation?: string): string | undefined {
      const parts: string[] = [];
      if (err instanceof Error && err.stack) {
        parts.push(err.stack);
      } else if (err && typeof err === 'object' && 'stack' in err && (err as any).stack) {
        parts.push(String((err as any).stack));
      }
      if (fallbackLocation && !parts.some((p) => p.includes(fallbackLocation))) {
        parts.push(fallbackLocation);
      }
      return parts.length > 0 ? parts.join('\n') : undefined;
    }

    function reportRuntimeError(title: string, message: string, details?: string) {
      toastStore.error(message || 'Произошла непредвиденная ошибка', title, { details });
    }

    function handleUnhandledRejection(e: PromiseRejectionEvent) {
      e.preventDefault();
      const raw = e.reason;
      let msg = 'Произошла непредвиденная ошибка';
      if (typeof raw === 'string') {
        msg = raw;
      } else if (raw instanceof Error) {
        msg = raw.message || raw.name;
      } else if (raw && typeof raw === 'object' && 'message' in raw) {
        msg = String((raw as any).message);
      }
      const details = formatErrorDetails(raw);
      console.error('[UnhandledRejection]', raw);
      reportRuntimeError('Ошибка выполнения', msg, details);
    }

    function handleWindowError(e: ErrorEvent) {
      if (!e.message || e.message.includes('ResizeObserver')) return;
      e.preventDefault();
      const loc = e.filename ? `${e.filename}:${e.lineno}:${e.colno}` : undefined;
      const details = formatErrorDetails(e.error, loc);
      console.error('[WindowError]', e.error || e.message);
      reportRuntimeError('Ошибка интерфейса', e.message, details);
    }

    win.__NOCTILUN_REPORT_ERROR__ = reportRuntimeError;

    // Remove pre-mount error card if app successfully mounted, and replay buffered errors into toasts
    const bootBox = document.getElementById('fatal-error-box');
    if (bootBox) bootBox.remove();
    if (Array.isArray(win.__NOCTILUN_EARLY_ERRORS__) && win.__NOCTILUN_EARLY_ERRORS__.length > 0) {
      const early = win.__NOCTILUN_EARLY_ERRORS__.splice(0);
      for (const item of early) {
        reportRuntimeError(item.title || 'Ошибка запуска', item.message, item.details);
      }
    }

    window.addEventListener('unhandledrejection', handleUnhandledRejection);
    window.addEventListener('error', handleWindowError);

    function handleContextMenu(e: MouseEvent) {
      if (settingsStore.settings.developer_mode) return;
      e.preventDefault();
    }

    function handleRestrictedKeys(e: KeyboardEvent) {
      if (settingsStore.settings.developer_mode) return;
      const key = e.key.toLowerCase();
      const ctrlOrMeta = e.ctrlKey || e.metaKey;
      const blockDevShortcut =
        e.key === 'F12' ||
        e.key === 'F5' ||
        e.key === 'F3' ||
        e.key === 'F7' ||
        (ctrlOrMeta && e.shiftKey && (key === 'i' || key === 'j' || key === 'c' || key === 'k')) ||
        (ctrlOrMeta && (key === 'u' || key === 'p' || key === 's' || key === 'r')) ||
        (e.altKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight'));

      if (blockDevShortcut) {
        e.preventDefault();
        e.stopPropagation();
      }
    }

    window.addEventListener('contextmenu', handleContextMenu);
    window.addEventListener('keydown', handleRestrictedKeys, true);
    const cleanupSmoothScroll = initSmoothWheelScroll();
    const updateCheckTimer = window.setTimeout(() => {
      updaterStore.checkForUpdates(true);
    }, 4500);

    return () => {
      window.clearTimeout(updateCheckTimer);
      cleanupSmoothScroll();
      if (win.__NOCTILUN_REPORT_ERROR__ === reportRuntimeError) {
        delete win.__NOCTILUN_REPORT_ERROR__;
      }
      window.removeEventListener('unhandledrejection', handleUnhandledRejection);
      window.removeEventListener('error', handleWindowError);
      window.removeEventListener('contextmenu', handleContextMenu);
      window.removeEventListener('keydown', handleRestrictedKeys, true);
    };
  });

  const routeTitles: Record<string, string> = {
    demo: 'ИИ-Ассистент',
    chats: 'Чаты',
    profile: 'Профиль',
    stats: 'Статистика',
    plugins: 'Плагины',
    dev: 'Для разработчиков',
    settings: 'Настройки',
  };
</script>

<div class="app-layout" class:has-custom-bg={themeStore.hasBackground}>
  {#if themeStore.hasBackground && themeStore.effectiveBgUrl}
    <div
      class="app-ambient-wallpaper"
      style:background-image="url('{themeStore.effectiveBgUrl}')"
      style:filter="blur({themeStore.bgBlur}px) brightness({themeStore.bgBrightness}%)"
    ></div>
    <div
      class="app-ambient-overlay"
      style:--ambient-dim={themeStore.bgDim}
    ></div>
  {/if}

  <!-- Movable Window Interaction Panel with Traffic Lights and Corner Drag Handle -->
  <WindowControls />

  <!-- Minimalist Left Sidebar -->
  <Sidebar
    bind:activeRoute
    unreadCount={chatsStore.unreadCount}
    onOpenAppearance={() => {
      if (unsavedGuard.blockIfDirty('Сначала сохраните или отмените примерку баннера / ника.')) return;
      showAppearanceModal = true;
    }}
  />

  <!-- Main viewport area -->
  <div class="viewport-area">
    {#if activeRoute !== 'chats'}
      <!-- Top drag header strip for non-chat pages -->
      <header class="top-drag-strip" data-tauri-drag-region>
        <div class="header-breadcrumbs" data-tauri-drag-region>
          <span class="app-tag" data-tauri-drag-region>Noctilun</span>
          <span class="crumb-separator" data-tauri-drag-region>/</span>
          <span class="active-crumb" data-tauri-drag-region>
            {activeCustomPlugin ? (activeCustomPlugin.sidebar_label || activeCustomPlugin.name) : (routeTitles[activeRoute] ?? activeRoute)}
          </span>
        </div>
      </header>
    {/if}

    <!-- Main scrollable view with route transition -->
    <main class="content-scroll" class:is-chat-route={activeRoute === 'chats'}>
      {#key activeRoute}
        <div class="route-view">
          {#if activeCustomPlugin}
            <PluginCustomPage plugin={activeCustomPlugin} />
          {:else if activeRoute === 'demo'}
            <Demo onNavigate={(r) => (activeRoute = r)} />
          {:else if activeRoute === 'chats'}
            <Chats />
          {:else if activeRoute === 'profile'}
            <Profile />
          {:else if activeRoute === 'stats'}
            <Stats />
          {:else if activeRoute === 'plugins'}
            <Plugins onNavigate={(r) => (activeRoute = r)} />
          {:else if activeRoute === 'dev'}
            <Dev onNavigate={(r) => (activeRoute = r)} />
          {:else}
            <Settings />
          {/if}
        </div>
      {/key}
    </main>
  </div>

  <!-- Floating Plugin Overlays (e.g. mini-player / PiP) -->
  {#each activeOverlays as ov (ov.plugin_id)}
    <PluginOverlay overlay={ov} />
  {/each}

  <!-- Custom Floating Toast Notifications -->
  <UnsavedDockbar />
  <ToastContainer />
  <UpdateBanner />

  <!-- First Launch Onboarding Wizard -->
  <OnboardingModal bind:isOpen={showOnboarding} onStartTour={() => (showTour = true)} />

  <!-- Interactive Guided Tour -->
  <OnboardingTour bind:isOpen={showTour} bind:activeRoute />

  <!-- Interface & Appearance Settings Modal (triggered by Sidebar Brand Logo) -->
  <AppearanceModal bind:isOpen={showAppearanceModal} />
</div>

<style>
  .app-layout {
    width: 100vw;
    height: 100vh;
    display: flex;
    flex-direction: row;
    overflow: hidden;
    background-color: var(--bg-window);
    position: relative;
  }

  .app-ambient-wallpaper {
    position: fixed;
    inset: -24px;
    background-size: cover;
    background-position: center;
    background-repeat: no-repeat;
    z-index: 0;
    pointer-events: none;
    transform: translate3d(0, 0, 0);
    backface-visibility: hidden;
    contain: strict;
    transition: filter 0.25s ease;
  }

  .app-ambient-overlay {
    position: fixed;
    inset: 0;
    z-index: 0;
    pointer-events: none;
    background: radial-gradient(
      ellipse at center,
      rgba(244, 248, 252, calc(var(--ambient-dim, 75) * 0.0065)) 0%,
      rgba(232, 241, 250, calc(var(--ambient-dim, 75) * 0.0085)) 100%
    );
    transition: background 0.25s ease;
  }

  :global(:root[data-theme="dark"]) .app-ambient-overlay {
    background: radial-gradient(
      ellipse at center,
      rgba(9, 17, 28, calc(var(--ambient-dim, 75) * 0.0075)) 0%,
      rgba(6, 12, 22, calc(var(--ambient-dim, 75) * 0.0095)) 100%
    );
  }

  :global(:root[data-theme="glass"]) .app-ambient-overlay {
    background: radial-gradient(
      ellipse at center,
      rgba(0, 0, 0, calc(var(--ambient-dim, 75) * 0.0038)) 0%,
      rgba(0, 0, 0, calc(var(--ambient-dim, 75) * 0.0055)) 100%
    );
  }

  .app-layout.has-custom-bg,
  :root[data-theme="glass"] .app-layout {
    background-color: transparent !important;
  }

  .app-layout.has-custom-bg :global(.left-sidebar),
  :root[data-glass="true"] :global(.left-sidebar),
  :root[data-theme="glass"] :global(.left-sidebar) {
    background-color: var(--bg-glass-sidebar) !important;
    backdrop-filter: blur(24px) saturate(160%) !important;
    -webkit-backdrop-filter: blur(24px) saturate(160%) !important;
    border-right: 1px solid var(--border-divider) !important;
  }

  .app-layout.has-custom-bg .viewport-area,
  :root[data-glass="true"] .viewport-area,
  :root[data-theme="glass"] .viewport-area {
    background-color: transparent !important;
  }

  .app-layout.has-custom-bg .top-drag-strip,
  :root[data-glass="true"] .top-drag-strip,
  :root[data-theme="glass"] .top-drag-strip {
    background: var(--bg-glass-header) !important;
    backdrop-filter: blur(18px) saturate(150%) !important;
    -webkit-backdrop-filter: blur(18px) saturate(150%) !important;
    border-bottom: 1px solid var(--border-subtle) !important;
  }

  .viewport-area {
    flex: 1;
    min-width: 0;
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    position: relative;
    background-color: transparent !important;
  }

  .top-drag-strip {
    height: 40px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-left: 20px;
    padding-right: 20px;
    background: transparent;
    border-bottom: 1px solid var(--border-subtle);
    user-select: none;
    -webkit-app-region: drag;
    flex-shrink: 0;
  }

  .header-breadcrumbs {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
  }

  .app-tag {
    font-weight: 500;
    color: var(--text-primary);
    letter-spacing: -0.01em;
  }

  .crumb-separator {
    color: var(--text-muted);
    opacity: 0.6;
    font-size: 12px;
  }

  .active-crumb {
    color: var(--text-secondary);
    font-weight: 400;
  }

  .mode-pill {
    margin-left: 6px;
    font-size: 10px;
    font-weight: 500;
    padding: 2px 6px;
    border-radius: var(--radius-xs);
    background: var(--color-accent-surface);
    color: var(--color-accent-text);
    border: 1px solid var(--color-accent-subtle);
    font-variant-numeric: tabular-nums;
  }

  .mode-pill.lite {
    background: rgba(245, 158, 11, 0.12);
    color: var(--color-warning);
    border-color: rgba(245, 158, 11, 0.2);
  }

  .content-scroll {
    flex: 1;
    min-height: 0;
    overflow: hidden;
    position: relative;
    display: flex;
    flex-direction: column;
  }

  .content-scroll.is-chat-route {
    height: 100%;
  }

  .route-view {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
  }

  /* Animate leaf cards/headers instead of .route-view so ancestors never create a
     Chromium backdrop-root that delays backdrop-filter blur on route changes. */
  @keyframes pageBlockEnter {
    0% {
      opacity: 0;
      transform: translate3d(0, 8px, 0);
    }
    100% {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }

  .route-view :global(:is(
    .stats-header,
    .settings-header,
    .plugins-header,
    .dev-header,
    .dev-tabs,
    .profile-hero-banner,
    .profile-nav-tabs-card,
    .card,
    .clean-card,
    .kpi-card,
    .plugins-list,
    .security-banner,
    .wizard-step-card,
    .diag-card,
    .settings-card,
    .plugin-card-item,
    .stat-card,
    .tab-panel-box,
    .profile-collapsible-block,
    .empty-state-card,
    .workspace-card,
    .thread-container,
    .list-header,
    .chats-scroll-list,
    .empty-conversation-state,
    .conversation-header,
    .chat-input-banner
  )) {
    animation: pageBlockEnter 190ms cubic-bezier(0.22, 1, 0.36, 1) backwards;
  }

  .route-view :global(.kpi-card:nth-child(2)) {
    animation-delay: 24ms;
  }

  .route-view :global(.kpi-card:nth-child(3)) {
    animation-delay: 48ms;
  }

  .route-view :global(.kpi-card:nth-child(4)) {
    animation-delay: 72ms;
  }
</style>
