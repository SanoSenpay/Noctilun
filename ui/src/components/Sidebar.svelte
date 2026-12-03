<script lang="ts">
  import {
    MessageSquare,
    Bot,
    Blocks,
    BarChart3,
    User,
    Settings,
    Puzzle,
    Code2,
  } from '@lucide/svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { pluginsStore } from '../lib/plugins.svelte';
  import { settingsStore } from '../lib/settings.svelte';

  let {
    activeRoute = $bindable('chats'),
    unreadCount = 0,
    onOpenAppearance,
  }: {
    activeRoute: string;
    unreadCount?: number;
    onOpenAppearance?: () => void;
  } = $props();

  async function handleClose() {
    try {
      await getCurrentWindow().close();
    } catch {
      // In web dev fallback
    }
  }

  async function handleMinimize() {
    try {
      await getCurrentWindow().minimize();
    } catch {
      // In web dev fallback
    }
  }

  async function handleMaximize() {
    try {
      await getCurrentWindow().toggleMaximize();
    } catch {
      // In web dev fallback
    }
  }

  const mainNavItems = $derived([
    { id: 'chats', label: 'Чаты', icon: MessageSquare, badge: unreadCount },
    { id: 'demo', label: 'Ассистент', icon: Bot },
    { id: 'plugins', label: 'Плагины', icon: Blocks },
    { id: 'stats', label: 'Статистика', icon: BarChart3 },
    { id: 'profile', label: 'Профиль', icon: User },
  ]);

  const pluginNavItems = $derived(
    pluginsStore.plugins.filter(
      (p) => p.is_enabled && p.is_running && (p.has_custom_page || Boolean(p.sidebar_label))
    )
  );

  import { unsavedGuard } from '../lib/unsaved.svelte';

  function selectRoute(id: string) {
    if (id === activeRoute) return;
    if (unsavedGuard.blockIfDirty('Сначала сохраните или отмените примерку баннера / ника.')) {
      return;
    }
    activeRoute = id;
  }
</script>

<aside class="left-sidebar" data-tauri-drag-region>
  <!-- Top: Noctilun Brand Mark (opens Appearance modal + dynamically tinted with active accent color) -->
  <div class="sidebar-top-brand" data-tauri-drag-region>
    <button
      type="button"
      class="brand-logo-wrap brand-logo-btn"
      onclick={() => {
        if (unsavedGuard.blockIfDirty('Сначала сохраните или отмените примерку баннера / ника.')) return;
        onOpenAppearance?.();
      }}
      title="Интерфейс и оформление"
      aria-label="Интерфейс и оформление"
    >
      <span class="sidebar-brand-logo-accent" aria-hidden="true"></span>
    </button>
  </div>

  <!-- Middle: Navigation Icons -->
  <nav class="sidebar-nav-list" data-tauri-drag-region>
    {#each mainNavItems as { id, label, icon: Icon, badge }}
      <button
        type="button"
        class="nav-icon-btn"
        class:is-active={activeRoute === id}
        onclick={() => selectRoute(id)}
        title={label}
        aria-label={label}
      >
        <div class="icon-wrap">
          <Icon size={20} strokeWidth={1.5} />
          {#if badge && badge > 0}
            <span class="unread-badge">{badge}</span>
          {/if}
        </div>
      </button>
    {/each}

    {#if pluginNavItems.length > 0}
      <div class="plugin-sidebar-sep" aria-hidden="true"></div>
      {#each pluginNavItems as plug (plug.id)}
        {@const routeId = `plugin:${plug.id}`}
        {@const label = plug.sidebar_label || plug.name}
        <button
          type="button"
          class="nav-icon-btn"
          class:is-active={activeRoute === routeId}
          onclick={() => selectRoute(routeId)}
          title={label}
          aria-label={label}
        >
          <div class="icon-wrap">
            {#if plug.sidebar_icon_svg}
              <span class="plugin-svg-slot">
                <img
                  src={`data:image/svg+xml;utf8,${encodeURIComponent(plug.sidebar_icon_svg)}`}
                  alt=""
                  class="plugin-svg-img"
                />
              </span>
            {:else}
              <Puzzle size={20} strokeWidth={1.5} />
            {/if}
            {#if plug.sidebar_badge}
              <span
                class="unread-badge"
                style:background-color={plug.sidebar_badge_color || undefined}
              >
                {plug.sidebar_badge}
              </span>
            {/if}
          </div>
        </button>
      {/each}
    {/if}
  </nav>

  <!-- Bottom: Dev (when enabled) & Settings -->
  <div class="sidebar-bottom-actions">
    {#if settingsStore.settings.developer_mode}
      <button
        type="button"
        class="nav-icon-btn"
        class:is-active={activeRoute === 'dev'}
        onclick={() => selectRoute('dev')}
        title="Раздел для разработчиков (Dev)"
        aria-label="Раздел для разработчиков"
      >
        <div class="icon-wrap">
          <Code2 size={20} strokeWidth={1.5} />
        </div>
      </button>
    {/if}
    <button
      type="button"
      class="nav-icon-btn"
      class:is-active={activeRoute === 'settings'}
      onclick={() => selectRoute('settings')}
      title="Настройки"
      aria-label="Настройки"
    >
      <div class="icon-wrap">
        <Settings size={20} strokeWidth={1.5} />
      </div>
    </button>
  </div>
</aside>

<style>
  .left-sidebar {
    width: 64px;
    height: 100%;
    background-color: var(--bg-sidebar);
    border-right: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 16px 0 20px 0;
    user-select: none;
    -webkit-user-select: none;
    -webkit-app-region: drag;
    flex-shrink: 0;
    z-index: 50;
    transition: background-color 0.25s ease, border-color 0.25s ease;
  }

  :root[data-glass="true"] .left-sidebar,
  :root[data-theme="glass"] .left-sidebar {
    background-color: var(--bg-glass-sidebar) !important;
    backdrop-filter: blur(24px) saturate(160%) !important;
    -webkit-backdrop-filter: blur(24px) saturate(160%) !important;
    border-right: 1px solid var(--border-divider) !important;
  }

  :root[data-glass="true"] .brand-logo-wrap,
  :root[data-theme="glass"] .brand-logo-wrap {
    background: var(--bg-glass-card) !important;
    border: 1px solid var(--border-divider) !important;
    box-shadow: var(--shadow-xs) !important;
  }

  /* Sidebar Top Brand */
  .sidebar-top-brand {
    width: 100%;
    display: flex;
    justify-content: center;
    padding-bottom: 24px;
    -webkit-app-region: drag;
  }

  .brand-logo-wrap {
    width: 34px;
    height: 34px;
    padding: 0;
    border-radius: 10px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    box-shadow: var(--shadow-xs);
    display: flex;
    align-items: center;
    justify-content: center;
    user-select: none;
    cursor: pointer;
    -webkit-app-region: no-drag;
    transition: transform var(--duration-fast) var(--anim-ease),
                border-color var(--duration-fast) var(--anim-ease),
                background-color var(--duration-fast) var(--anim-ease),
                box-shadow var(--duration-fast) var(--anim-ease);
  }

  .brand-logo-btn:hover {
    border-color: var(--color-accent-border);
    background: var(--color-accent-subtle);
    transform: translate3d(0, -1px, 0);
    box-shadow: var(--shadow-sm);
  }

  .brand-logo-btn:active {
    transform: scale(0.95);
  }

  .sidebar-brand-logo-accent {
    width: 20px;
    height: 20px;
    display: block;
    pointer-events: none;
    background-color: var(--color-accent, #007aff);
    -webkit-mask-image: url('/DarkLogo2K.png');
    mask-image: url('/DarkLogo2K.png');
    -webkit-mask-size: contain;
    mask-size: contain;
    -webkit-mask-repeat: no-repeat;
    mask-repeat: no-repeat;
    -webkit-mask-position: center;
    mask-position: center;
    transition: background-color 0.25s ease;
  }

  /* Navigation List */
  .sidebar-nav-list {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    width: 100%;
  }

  .nav-icon-btn {
    width: 42px;
    height: 42px;
    border-radius: 12px;
    background: transparent;
    border: 1px solid transparent;
    color: var(--text-secondary);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    position: relative;
    transition: background-color var(--duration-fast) var(--anim-ease),
                border-color var(--duration-fast) var(--anim-ease),
                color var(--duration-fast) var(--anim-ease),
                transform var(--duration-fast) var(--anim-ease);
    -webkit-app-region: no-drag;
  }

  .nav-icon-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .nav-icon-btn:active {
    transform: scale(0.96);
  }

  .nav-icon-btn.is-active {
    background: var(--color-accent-subtle);
    border-color: var(--color-accent-border);
    color: var(--color-accent-text);
    box-shadow: var(--shadow-xs);
  }

  .icon-wrap {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .unread-badge {
    position: absolute;
    top: -6px;
    right: -8px;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: var(--radius-full);
    background-color: var(--color-accent, #2563eb);
    color: #ffffff;
    font-size: 10px;
    font-weight: 500;
    line-height: 16px;
    text-align: center;
    font-variant-numeric: tabular-nums;
    border: 1.5px solid var(--bg-sidebar);
  }

  .plugin-sidebar-sep {
    width: 24px;
    height: 1px;
    background: var(--border-divider);
    margin: 4px 0;
  }

  .plugin-svg-slot {
    width: 20px;
    height: 20px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .plugin-svg-img {
    width: 20px;
    height: 20px;
    object-fit: contain;
    display: block;
  }

  /* Bottom Actions */
  .sidebar-bottom-actions {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    width: 100%;
  }
</style>
