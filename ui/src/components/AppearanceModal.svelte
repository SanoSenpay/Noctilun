<script lang="ts">
  import Toggle from './Toggle.svelte';
  import SegmentedControl from './SegmentedControl.svelte';
  import {
    settingsStore,
    type ThemeSetting,
    type LanguageSetting,
  } from '../lib/settings.svelte';
  import {
    themeStore,
    ACCENT_COLOR_PRESETS,
    BLOCK_COLOR_PRESETS,
    type FoxenThemeItem,
  } from '../lib/theme.svelte';
  import { i18n } from '../lib/i18n.svelte';
  import { toastStore } from '../lib/toast.svelte';
  import {
    Check,
    Upload,
    RotateCcw,
    Palette,
    Pipette,
    Search,
    FileCode,
    Loader2,
    X,
  } from '@lucide/svelte';

  let {
    isOpen = $bindable(false),
  }: {
    isOpen: boolean;
  } = $props();

  let dialogEl = $state<HTMLDialogElement | null>(null);
  let customBgInputEl = $state<HTMLInputElement | null>(null);
  let importFpthemeInputEl = $state<HTMLInputElement | null>(null);
  let selectedThemeCategory = $state<'all' | 'dark' | 'art' | 'nature' | 'minimal'>('all');
  let searchThemeQuery = $state('');

  const themeOptions = [
    { value: 'light', label: 'Светлая' },
    { value: 'dark', label: 'Тёмная' },
    { value: 'glass', label: 'Стеклянная (Mica)' },
  ];

  const langOptions = [
    { value: 'ru', label: 'Русский' },
    { value: 'en', label: 'English' },
  ];

  let filteredThemes = $derived(
    themeStore.themesCatalog.filter((theme) => {
      const matchesCat =
        selectedThemeCategory === 'all' || theme.category === selectedThemeCategory;
      const q = searchThemeQuery.trim().toLowerCase();
      const matchesQuery =
        !q ||
        theme.name.toLowerCase().includes(q) ||
        theme.desc.toLowerCase().includes(q) ||
        theme.author.toLowerCase().includes(q);
      return matchesCat && matchesQuery;
    })
  );

  $effect(() => {
    const el = dialogEl;
    if (!el) return;
    if (isOpen && !el.open) {
      el.showModal();
    } else if (!isOpen && el.open) {
      el.close();
    }
  });

  function handleDialogClose() {
    if (dialogEl) {
      dialogEl.returnValue = '';
    }
    if (isOpen) {
      isOpen = false;
    }
  }

  function handleLightDismissFallback(event: MouseEvent) {
    const el = dialogEl;
    if (!el || ('closedBy' in HTMLDialogElement.prototype)) return;
    if (event.target !== el) return;
    const rect = el.getBoundingClientRect();
    const inside =
      rect.top <= event.clientY &&
      event.clientY <= rect.top + rect.height &&
      rect.left <= event.clientX &&
      event.clientX <= rect.left + rect.width;
    if (!inside) {
      el.close();
    }
  }

  function handleThemeChange(val: string) {
    const theme = val as ThemeSetting;
    themeStore.setTheme(theme);
    settingsStore.save({ theme });
  }

  function handleLangChange(val: string) {
    const language = val as LanguageSetting;
    i18n.setLang(language);
    settingsStore.save({ language });
  }

  async function handleSelectFoxenTheme(theme: FoxenThemeItem) {
    await themeStore.selectFoxenTheme(theme);
    toastStore.success(`Тема «${theme.name}» применена!`, 'Оформление');
  }

  function handleSelectAccent(hex: string) {
    themeStore.setAccentColor(hex, true);
    toastStore.info('Акцентный цвет обновлен', 'Оформление');
  }

  function handleCustomColorChange(e: Event) {
    const val = (e.currentTarget as HTMLInputElement).value;
    themeStore.setAccentColor(val, true);
  }

  function handleSelectBlockColor(hex: string | null) {
    themeStore.setBlockColor(hex);
    if (hex) {
      toastStore.info('Цвет блоков и производные оттенки обновлены', 'Оформление');
    } else {
      toastStore.info('Стандартные цвета блоков восстановлены', 'Оформление');
    }
  }

  function handleCustomBlockColorChange(e: Event) {
    const val = (e.currentTarget as HTMLInputElement).value;
    themeStore.setBlockColor(val);
  }

  async function handleImportFptheme(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;

    try {
      const name = await themeStore.importFpthemeFile(file);
      toastStore.success(`Файл темы «${name}» успешно загружен и применен!`, 'Импорт темы');
    } catch (err: any) {
      toastStore.error(err?.message || 'Не удалось прочитать файл темы', 'Ошибка импорта');
    } finally {
      input.value = '';
    }
  }

  function handleUploadBg(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;

    if (!file.type.startsWith('image/')) {
      toastStore.error('Пожалуйста, выберите файл изображения (PNG, JPG, WebP, GIF)');
      return;
    }

    const reader = new FileReader();
    reader.onload = () => {
      const result = reader.result as string;
      themeStore.setCustomBg(result);
      toastStore.success('Кастомное фоновое изображение установлено!', 'Оформление');
    };
    reader.readAsDataURL(file);
  }

  function handleResetBackground() {
    themeStore.resetTheme();
    toastStore.info('Фоновое изображение сброшено');
  }
</script>

<!-- Native modal <dialog> provides top layer, inert page, focus management, Esc, and closedby="any" light dismiss -->
<dialog
  bind:this={dialogEl}
  class="appearance-dialog"
  closedby="any"
  aria-labelledby="appearance-modal-title"
  onclose={handleDialogClose}
  onclick={handleLightDismissFallback}
>
  <div class="appearance-shell">
    <header class="appearance-header">
      <div class="appearance-title-group">
        <span class="appearance-icon-badge" aria-hidden="true">
          <Palette size={17} strokeWidth={1.9} />
        </span>
        <div class="appearance-headings">
          <h1 id="appearance-modal-title" class="appearance-title">Интерфейс и оформление</h1>
          <p class="appearance-subtitle">Настройка темы, акцентного цвета, языка и фона клиента</p>
        </div>
      </div>

      <button
        type="button"
        class="appearance-close-btn"
        onclick={() => dialogEl?.close()}
        title="Закрыть"
        aria-label="Закрыть"
        autofocus
      >
        <X size={16} strokeWidth={2} />
      </button>
    </header>

    <div class="appearance-body">
      <div class="settings-list">
        <div class="setting-row">
          <div class="setting-info">
            <span class="setting-name">Тема оформления</span>
            <span class="setting-desc">Arctic Blue (светлая по умолчанию), тёмная и бесцветная стеклянная тема</span>
          </div>
          <div class="setting-control">
            <SegmentedControl
              options={themeOptions}
              value={settingsStore.settings.theme}
              onchange={handleThemeChange}
            />
          </div>
        </div>

        <!-- Dynamic Accent Color Picker -->
        <div class="setting-row">
          <div class="setting-info">
            <span class="setting-name">Акцентный цвет интерфейса</span>
            <span class="setting-desc">Цвет активных элементов, логотипа, кнопок, бейджей и индикаторов</span>
          </div>
          <div class="setting-control">
            <div class="accent-presets-palette">
              {#each ACCENT_COLOR_PRESETS as preset (preset.id)}
                {@const isCurrent = themeStore.accentColor.toLowerCase() === preset.hex.toLowerCase()}
                <button
                  type="button"
                  class="accent-color-circle"
                  class:is-active-accent={isCurrent}
                  style:background={preset.hex}
                  onclick={() => handleSelectAccent(preset.hex)}
                  title={preset.name}
                  aria-label={preset.name}
                >
                  {#if isCurrent}
                    <Check size={12} strokeWidth={3} class="accent-check-icon" />
                  {/if}
                </button>
              {/each}

              <!-- Custom Color Picker -->
              <label class="accent-custom-picker" title="Выбрать свой цвет (HEX)">
                <input
                  type="color"
                  value={themeStore.accentColor}
                  oninput={handleCustomColorChange}
                  class="native-color-input"
                  aria-label="Выбрать свой цвет (HEX)"
                />
                <span class="custom-color-swatch" style:background={themeStore.accentColor}>
                  <Pipette size={12} />
                </span>
              </label>
            </div>
          </div>
        </div>

        <!-- Block Surface Color Picker -->
        <div class="setting-row">
          <div class="setting-info">
            <span class="setting-name">Цвет блоков</span>
            <span class="setting-desc">
              {#if themeStore.current === 'glass'}
                В стеклянной теме блоки всегда бесцветные, чтобы сливаться с фоном
              {:else}
                Основной цвет карточек — более тёмные оттенки для остальных блоков подбираются автоматически
              {/if}
            </span>
          </div>
          <div class="setting-control">
            <div class="accent-presets-palette">
              <button
                type="button"
                class="block-reset-circle"
                class:is-active-accent={themeStore.blockColor === null}
                onclick={() => handleSelectBlockColor(null)}
                title="Стандартные цвета темы"
                aria-label="Стандартные цвета темы"
              >
                <RotateCcw size={12} />
              </button>

              {#each BLOCK_COLOR_PRESETS as preset (preset.id)}
                {@const isCurrentBlock = themeStore.blockColor?.toLowerCase() === preset.hex.toLowerCase()}
                <button
                  type="button"
                  class="accent-color-circle"
                  class:is-active-accent={isCurrentBlock}
                  style:background={preset.hex}
                  onclick={() => handleSelectBlockColor(preset.hex)}
                  title={preset.name}
                  aria-label={preset.name}
                >
                  {#if isCurrentBlock}
                    <Check size={12} strokeWidth={3} class="accent-check-icon" />
                  {/if}
                </button>
              {/each}

              <!-- Custom Block Color Picker -->
              <label class="accent-custom-picker" title="Выбрать свой цвет блоков (HEX)">
                <input
                  type="color"
                  value={themeStore.blockColor ?? '#dc2626'}
                  oninput={handleCustomBlockColorChange}
                  class="native-color-input"
                  aria-label="Выбрать свой цвет блоков (HEX)"
                />
                <span
                  class="custom-color-swatch"
                  style:background={themeStore.blockColor ?? 'var(--bg-surface)'}
                  style:color={themeStore.blockColor ? '#ffffff' : 'var(--text-primary)'}
                >
                  <Pipette size={12} />
                </span>
              </label>
            </div>
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <span class="setting-name">Авто-акцент из темы Foxen</span>
            <span class="setting-desc">Автоматически адаптировать акцентный цвет под выбранную тему</span>
          </div>
          <div class="setting-control">
            <Toggle
              checked={themeStore.syncAccentWithTheme}
              onchange={(checked) => themeStore.setSyncAccentWithTheme(checked)}
            />
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <span class="setting-name">Стеклянные блоки и Glassmorphism</span>
            <span class="setting-desc">Полупрозрачные блоки с эффектом размытия фона и прозрачным сайдбаром</span>
          </div>
          <div class="setting-control">
            <Toggle
              checked={themeStore.glassCards}
              onchange={(checked) => themeStore.setGlassCards(checked)}
            />
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <span class="setting-name">Язык интерфейса</span>
            <span class="setting-desc">Язык диалогов, статусов и системных сообщений</span>
          </div>
          <div class="setting-control">
            <SegmentedControl
              options={langOptions}
              value={settingsStore.settings.language}
              onchange={handleLangChange}
            />
          </div>
        </div>
      </div>

      <!-- Theme Controls Action Bar -->
      <div class="theme-top-actions-bar">
        <input
          type="file"
          accept="image/png,image/jpeg,image/webp,image/gif"
          style="display: none;"
          bind:this={customBgInputEl}
          onchange={handleUploadBg}
        />

        <input
          type="file"
          accept=".fptheme,.json"
          style="display: none;"
          bind:this={importFpthemeInputEl}
          onchange={handleImportFptheme}
        />

        <button
          type="button"
          class="theme-action-btn primary"
          onclick={() => customBgInputEl?.click()}
        >
          <Upload size={14} />
          <span>Загрузить фон</span>
        </button>

        <button
          type="button"
          class="theme-action-btn secondary"
          onclick={() => importFpthemeInputEl?.click()}
          title="Импортировать тему .fptheme или .json"
        >
          <FileCode size={14} />
          <span>Импорт .fptheme</span>
        </button>

        <button
          type="button"
          class="theme-action-btn secondary"
          onclick={handleResetBackground}
          title="Сбросить оформление к стандартному стилю Noctilun"
        >
          <RotateCcw size={13} />
          <span>Сбросить фон</span>
        </button>
      </div>

      <!-- Visual Sliders for Glassmorphism & Readability -->
      <div class="theme-sliders-card">
        <div class="slider-control-group">
          <div class="slider-header-row">
            <span class="slider-title">Затемнение фона</span>
            <span class="slider-value-tag">{themeStore.bgDim}%</span>
          </div>
          <input
            type="range"
            min="20"
            max="95"
            step="1"
            value={themeStore.bgDim}
            oninput={(e) => themeStore.updateFilter(Number((e.target as HTMLInputElement).value), themeStore.bgBlur, themeStore.bgBrightness)}
            class="custom-theme-slider"
          />
        </div>

        <div class="slider-control-group">
          <div class="slider-header-row">
            <span class="slider-title">Размытие фона (Блюр)</span>
            <span class="slider-value-tag">{themeStore.bgBlur} px</span>
          </div>
          <input
            type="range"
            min="0"
            max="20"
            step="1"
            value={themeStore.bgBlur}
            oninput={(e) => themeStore.updateFilter(themeStore.bgDim, Number((e.target as HTMLInputElement).value), themeStore.bgBrightness)}
            class="custom-theme-slider"
          />
        </div>

        <div class="slider-control-group">
          <div class="slider-header-row">
            <span class="slider-title">Яркость фона</span>
            <span class="slider-value-tag">{themeStore.bgBrightness}%</span>
          </div>
          <input
            type="range"
            min="50"
            max="130"
            step="1"
            value={themeStore.bgBrightness}
            oninput={(e) => themeStore.updateFilter(themeStore.bgDim, themeStore.bgBlur, Number((e.target as HTMLInputElement).value))}
            class="custom-theme-slider"
          />
        </div>
      </div>

      <!-- Clean Borderless Search Bar -->
      <div class="theme-search-bar-clean">
        <Search size={15} class="clean-search-icon" />
        <input
          type="text"
          placeholder="Поиск по 50+ темам Foxen..."
          bind:value={searchThemeQuery}
          class="clean-search-field"
        />
        {#if searchThemeQuery}
          <button type="button" class="clear-search-btn" onclick={() => (searchThemeQuery = '')} aria-label="Очистить поиск">✕</button>
        {/if}
      </div>

      <!-- Foxen Themes Scrollable Gallery -->
      <div class="themes-catalog-scroll-container">
        <div class="themes-catalog-grid">
          {#each filteredThemes as theme (theme.id)}
            {@const isSelected = themeStore.activeThemeId === theme.id}
            {@const isDownloading = themeStore.downloadingThemeId === theme.id}
            <div
              class="theme-card-box"
              class:is-active-theme={isSelected}
              onclick={() => handleSelectFoxenTheme(theme)}
              role="button"
              tabindex="0"
              onkeydown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') handleSelectFoxenTheme(theme);
              }}
            >
              <div class="theme-thumbnail-viewport">
                <img src={theme.previewUrl} alt={theme.name} class="theme-thumbnail-img" loading="lazy" />
                {#if isDownloading}
                  <div class="theme-downloading-tag">
                    <Loader2 size={18} class="spin-icon" />
                    <span>Загрузка темы...</span>
                  </div>
                {:else if isSelected}
                  <div class="theme-active-tag">
                    <Check size={12} strokeWidth={3} />
                    <span>Установлена</span>
                  </div>
                {/if}
              </div>

              <div class="theme-card-details">
                <div class="theme-title-row">
                  <span class="theme-card-name">{theme.name}</span>
                  <div class="theme-swatches-dots">
                    {#if theme.colors.bgColor2}
                      <span class="swatch-dot" style:background={theme.colors.bgColor2}></span>
                    {/if}
                    {#if theme.colors.containerBgColor}
                      <span class="swatch-dot" style:background={theme.colors.containerBgColor}></span>
                    {/if}
                    {#if theme.colors.linkColor}
                      <span class="swatch-dot" style:background={theme.colors.linkColor}></span>
                    {/if}
                  </div>
                </div>
                <div class="theme-meta-line">
                  <span class="theme-author-badge">{theme.author}</span>
                  <span class="theme-cat-badge">{theme.category}</span>
                </div>
                <p class="theme-card-desc">{theme.desc}</p>
              </div>
            </div>
          {/each}
        </div>
      </div>
    </div>
  </div>
</dialog>

<style>
  dialog.appearance-dialog {
    margin: auto;
    padding: 0;
    border: 1px solid var(--border-divider);
    border-radius: 20px;
    background: var(--bg-card);
    color: var(--text-primary);
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.36);
    width: min(880px, calc(100vw - 48px));
    max-width: min(880px, calc(100vw - 48px));
    max-height: min(84vh, 780px);
    overflow: hidden;
  }

  :global(:root[data-theme="glass"]) dialog.appearance-dialog {
    background: rgba(255, 255, 255, 0.085);
    backdrop-filter: blur(24px) saturate(150%);
    -webkit-backdrop-filter: blur(24px) saturate(150%);
  }

  dialog.appearance-dialog[open] {
    display: flex;
    flex-direction: column;
    animation: appearanceIn 0.22s cubic-bezier(0.22, 1, 0.36, 1) forwards;
  }

  dialog.appearance-dialog:modal {
    overscroll-behavior: contain;
  }

  dialog.appearance-dialog::backdrop {
    background: rgba(10, 16, 28, 0.52);
    backdrop-filter: blur(8px);
    -webkit-backdrop-filter: blur(8px);
    overflow: hidden;
    overscroll-behavior: contain;
  }

  @keyframes appearanceIn {
    from {
      opacity: 0;
      transform: translate3d(0, 10px, 0) scale(0.985);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0) scale(1);
    }
  }

  .appearance-shell {
    display: flex;
    flex-direction: column;
    min-height: 0;
    max-height: min(84vh, 780px);
    width: 100%;
  }

  .appearance-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 18px 22px;
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .appearance-title-group {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .appearance-icon-badge {
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: var(--color-accent-subtle);
    border: 1px solid var(--color-accent-border);
    color: var(--color-accent-text);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .appearance-headings {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .appearance-title {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
    letter-spacing: -0.015em;
    color: var(--text-primary);
    line-height: 1.25;
  }

  .appearance-subtitle {
    margin: 0;
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.3;
  }

  .appearance-close-btn {
    width: 32px;
    height: 32px;
    border-radius: 10px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
    transition: background-color 0.15s ease, color 0.15s ease, border-color 0.15s ease;
  }

  .appearance-close-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
    border-color: var(--border-divider);
  }

  .appearance-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 18px 22px 22px 22px;
    overscroll-behavior: contain;
  }

  .settings-list {
    display: flex;
    flex-direction: column;
  }

  .setting-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    padding: 12px 0;
    border-bottom: 1px solid var(--border-subtle);
  }

  .setting-row:first-child {
    padding-top: 2px;
  }

  .setting-row:last-child {
    border-bottom: none;
    padding-bottom: 4px;
  }

  .setting-info {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-width: 520px;
  }

  .setting-name {
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .setting-desc {
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .setting-control {
    flex-shrink: 0;
  }

  .accent-presets-palette {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .accent-color-circle {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 2px solid transparent;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: transform 0.15s ease, box-shadow 0.15s ease, border-color 0.15s ease;
    padding: 0;
  }

  .accent-color-circle:hover {
    transform: scale(1.15);
  }

  .accent-color-circle.is-active-accent,
  .block-reset-circle.is-active-accent {
    border-color: var(--bg-card);
    box-shadow: 0 0 0 2px var(--color-accent), var(--shadow-sm);
    transform: scale(1.1);
  }

  .block-reset-circle {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 1.5px solid var(--border-divider);
    background: var(--bg-surface);
    color: var(--text-secondary);
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: transform 0.15s ease, box-shadow 0.15s ease, border-color 0.15s ease, color 0.15s ease;
    padding: 0;
  }

  .block-reset-circle:hover {
    transform: scale(1.15);
    color: var(--text-primary);
    border-color: var(--border-hover);
  }

  :global(.accent-check-icon) {
    color: #ffffff;
    filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.6));
  }

  .accent-custom-picker {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .native-color-input {
    position: absolute;
    opacity: 0;
    width: 0;
    height: 0;
    pointer-events: none;
  }

  .custom-color-swatch {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 1.5px dashed var(--border-divider);
    color: #ffffff;
    transition: transform 0.15s ease, border-color 0.15s ease;
    cursor: pointer;
  }

  .custom-color-swatch:hover {
    transform: scale(1.15);
    border-color: var(--text-primary);
  }

  .theme-top-actions-bar {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    margin: 16px 0;
    width: 100%;
    box-sizing: border-box;
  }

  .theme-action-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 10px 16px;
    border-radius: 10px;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.18s cubic-bezier(0.16, 1, 0.3, 1);
    width: 100%;
    box-sizing: border-box;
  }

  .theme-action-btn.primary {
    background: var(--color-accent);
    color: #fff;
    border: none;
    box-shadow: 0 2px 10px var(--color-accent-subtle);
  }

  .theme-action-btn.primary:hover {
    background: var(--color-accent-hover);
    transform: translateY(-1px);
    box-shadow: 0 4px 14px var(--color-accent-subtle);
  }

  .theme-action-btn.secondary {
    background: var(--bg-surface);
    color: var(--text-primary);
    border: 1px solid var(--border-divider);
  }

  .theme-action-btn.secondary:hover {
    background: var(--bg-elevated);
    border-color: var(--border-hover);
    transform: translateY(-1px);
  }

  .theme-sliders-card {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 18px;
    padding: 14px 18px;
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    border-radius: 14px;
    margin-bottom: 16px;
  }

  .slider-control-group {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .slider-header-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 12px;
  }

  .slider-title {
    color: var(--text-secondary);
    font-weight: 500;
  }

  .slider-value-tag {
    font-size: 11px;
    font-weight: 700;
    color: var(--color-accent-text);
    background: var(--color-accent-subtle);
    padding: 2px 8px;
    border-radius: 6px;
    font-variant-numeric: tabular-nums;
  }

  .custom-theme-slider {
    -webkit-appearance: none;
    appearance: none;
    width: 100%;
    height: 4px;
    border-radius: 4px;
    background: var(--border-divider);
    outline: none;
    cursor: pointer;
    transition: background 0.2s;
  }

  .custom-theme-slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #ffffff;
    border: 3px solid var(--color-accent);
    box-shadow: 0 1px 6px rgba(0, 0, 0, 0.35), 0 0 8px var(--color-accent-subtle);
    cursor: pointer;
    transition: transform 0.15s ease, box-shadow 0.15s ease;
  }

  .custom-theme-slider::-webkit-slider-thumb:hover {
    transform: scale(1.25);
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.4), 0 0 12px var(--color-accent-subtle);
  }

  .theme-search-bar-clean {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 8px;
    border-bottom: 1px solid var(--border-divider);
    margin-bottom: 14px;
    transition: border-color 0.2s ease;
  }

  .theme-search-bar-clean:focus-within {
    border-bottom-color: var(--color-accent);
  }

  :global(.clean-search-icon) {
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .clean-search-field {
    background: transparent !important;
    border: none !important;
    outline: none !important;
    box-shadow: none !important;
    backdrop-filter: none !important;
    -webkit-backdrop-filter: none !important;
    color: var(--text-primary);
    font-size: 13.5px;
    width: 100%;
    padding: 0;
  }

  .clean-search-field::placeholder {
    color: var(--text-muted);
  }

  .clear-search-btn {
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    font-size: 12px;
    padding: 2px 6px;
  }

  .clear-search-btn:hover {
    color: var(--text-primary);
  }

  .themes-catalog-scroll-container {
    max-height: 400px;
    overflow-y: auto;
    overflow-x: hidden;
    padding-right: 6px;
    scrollbar-width: thin;
    scrollbar-color: var(--border-divider) transparent;
  }

  .themes-catalog-scroll-container::-webkit-scrollbar {
    width: 5px;
  }

  .themes-catalog-scroll-container::-webkit-scrollbar-thumb {
    background: var(--border-divider);
    border-radius: 4px;
  }

  .themes-catalog-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 12px;
  }

  .theme-card-box {
    background: var(--bg-surface);
    border: 1px solid var(--border-divider);
    border-radius: 14px;
    overflow: hidden;
    cursor: pointer;
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
    display: flex;
    flex-direction: column;
    box-shadow: var(--shadow-xs);
    outline: none;
  }

  .theme-card-box:hover {
    border-color: var(--color-accent-border);
    transform: translateY(-2px);
    box-shadow: var(--shadow-card-hover);
  }

  .theme-card-box.is-active-theme {
    border-color: var(--color-accent);
    box-shadow: 0 0 0 1px var(--color-accent), 0 8px 24px var(--color-accent-subtle);
  }

  .theme-thumbnail-viewport {
    position: relative;
    width: 100%;
    aspect-ratio: 16 / 9;
    background: var(--bg-card);
    overflow: hidden;
  }

  .theme-thumbnail-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center;
    display: block;
    transition: transform 0.3s ease;
  }

  .theme-card-box:hover .theme-thumbnail-img {
    transform: scale(1.04);
  }

  .theme-downloading-tag {
    position: absolute;
    inset: 0;
    background: rgba(0, 0, 0, 0.72);
    backdrop-filter: blur(4px);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: #ffffff;
    font-size: 11px;
    font-weight: 600;
  }

  @keyframes spin {
    from {
      transform: rotate(0deg);
    }
    to {
      transform: rotate(360deg);
    }
  }

  :global(.spin-icon) {
    animation: spin 1s linear infinite;
  }

  .theme-active-tag {
    position: absolute;
    top: 8px;
    right: 8px;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: var(--color-accent);
    color: #fff;
    padding: 3px 8px;
    border-radius: 12px;
    font-size: 10px;
    font-weight: 700;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.3);
  }

  .theme-card-details {
    padding: 11px 13px;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .theme-title-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .theme-card-name {
    font-size: 13.5px;
    font-weight: 700;
    color: var(--text-primary);
  }

  .theme-meta-line {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .theme-author-badge {
    font-size: 10px;
    color: var(--text-muted);
    font-weight: 500;
  }

  .theme-cat-badge {
    font-size: 9.5px;
    padding: 1px 6px;
    border-radius: 6px;
    background: var(--color-accent-subtle);
    color: var(--color-accent-text);
    font-weight: 600;
    text-transform: capitalize;
  }

  .theme-swatches-dots {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .swatch-dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    border: 1px solid var(--border-divider);
  }

  .theme-card-desc {
    font-size: 11px;
    color: var(--text-secondary);
    line-height: 1.4;
    margin: 0;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
</style>
