// ui/src/lib/theme.svelte.ts
// Unified Themes, Accent Colors & Custom Background Engine for Noctilun

export interface FoxenThemeItem {
  id: string;
  name: string;
  desc: string;
  author: string;
  category: 'dark' | 'art' | 'nature' | 'minimal';
  fileUrl: string;
  previewUrl: string;
  colors: {
    bgColor1?: string;
    bgColor2?: string;
    containerBgColor?: string;
    textColor?: string;
    linkColor?: string;
  };
}

export interface AccentPreset {
  id: string;
  name: string;
  hex: string;
}

export type ThemeMode = 'light' | 'dark' | 'glass';

export interface BlockColorPreset {
  id: string;
  name: string;
  hex: string;
}

export const BLOCK_COLOR_PRESETS: BlockColorPreset[] = [
  { id: 'crimson', name: 'Красный', hex: '#dc2626' },
  { id: 'scarlet', name: 'Алый', hex: '#ef4444' },
  { id: 'burgundy', name: 'Бордовый', hex: '#991b1b' },
  { id: 'terracotta', name: 'Терракота', hex: '#c2410c' },
  { id: 'emerald', name: 'Изумрудный', hex: '#15803d' },
  { id: 'cobalt', name: 'Глубокий синий', hex: '#1d4ed8' },
  { id: 'indigo', name: 'Индиго', hex: '#4f46e5' },
  { id: 'violet', name: 'Фиолетовый', hex: '#7e22ce' },
  { id: 'graphite', name: 'Графит', hex: '#27272a' },
  { id: 'soft-rose', name: 'Нежно-розовый', hex: '#ffe4e6' },
  { id: 'soft-ice', name: 'Нежно-голубой', hex: '#e0f2fe' },
];

export const ACCENT_COLOR_PRESETS: AccentPreset[] = [
  { id: 'arctic', name: 'Arctic Blue', hex: '#0071e3' },
  { id: 'apple-blue', name: 'Apple Blue', hex: '#007aff' },
  { id: 'glacier', name: 'Ледник', hex: '#0ea5e9' },
  { id: 'ice', name: 'Морозный', hex: '#38bdf8' },
  { id: 'cobalt', name: 'Кобальт', hex: '#2563eb' },
  { id: 'sapphire', name: 'Сапфир', hex: '#3b82f6' },
  { id: 'teal', name: 'Бирюза', hex: '#06b6d4' },
  { id: 'emerald', name: 'Изумруд', hex: '#10b981' },
  { id: 'indigo', name: 'Индиго', hex: '#6366f1' },
  { id: 'amethyst', name: 'Аметист', hex: '#8b5cf6' },
  { id: 'crimson', name: 'Багряный', hex: '#ef4444' },
  { id: 'graphite', name: 'Графит', hex: '#64748b' },
];

const R2_THEMES_BASE = 'https://cdn.foxen.site/download/Catalog/Themes/';

export const FOXEN_CURATED_THEMES: FoxenThemeItem[] = [
  {
    id: 'FXNT-99375',
    name: 'Crimson Mist',
    desc: 'Таинственный багровый лес в тумане, сквозь который пробиваются лучи солнца.',
    author: 'FoxenTeam',
    category: 'dark',
    fileUrl: R2_THEMES_BASE + 'crimson_mist.fptheme',
    previewUrl: R2_THEMES_BASE + 'previews/crimson_mist_preview.png',
    colors: {
      bgColor1: '#202020',
      bgColor2: '#640808',
      containerBgColor: '#2D0808',
      textColor: '#FFFFFF',
      linkColor: '#ff3b30',
    },
  },
  {
    id: 'FXNT-37890',
    name: 'Scarlet Bamboo',
    desc: 'Черно-белая бамбуковая чаща с контрастными ветвями алого клена.',
    author: 'FoxenTeam',
    category: 'dark',
    fileUrl: R2_THEMES_BASE + 'scarlet_bamboo.fptheme',
    previewUrl: R2_THEMES_BASE + 'previews/scarlet_bamboo_preview.png',
    colors: {
      bgColor1: '#202020',
      bgColor2: '#640808',
      containerBgColor: '#383737',
      textColor: '#FFFFFF',
      linkColor: '#ff453a',
    },
  },
  {
    id: 'FXNT-36956',
    name: 'Azure Horizon',
    desc: 'Бескрайняя безмятежная гладь океана под чистым лазурным небом.',
    author: 'FoxenTeam',
    category: 'nature',
    fileUrl: R2_THEMES_BASE + 'azure_horizon.fptheme',
    previewUrl: R2_THEMES_BASE + 'previews/azure_horizon_preview.png',
    colors: {
      bgColor1: '#0D8BDF',
      bgColor2: '#009AB5',
      containerBgColor: '#106F9E',
      textColor: '#FFFFFF',
      linkColor: '#38bdf8',
    },
  },
  {
    id: 'FXNT-57528',
    name: 'Enchanted Grove',
    desc: 'Уютная лесная тропа среди вековых замшелых деревьев и мягкого света.',
    author: 'FoxenTeam',
    category: 'nature',
    fileUrl: R2_THEMES_BASE + 'enchanted_grove.fptheme',
    previewUrl: R2_THEMES_BASE + 'previews/enchanted_grove_preview.png',
    colors: {
      bgColor1: '#404020',
      bgColor2: '#5D5D20',
      containerBgColor: '#202000',
      textColor: '#FFFFFF',
      linkColor: '#4ade80',
    },
  },
  {
    id: 'FXNT-92463',
    name: 'Autumn Serenity',
    desc: 'Одинокий алый клен над безмолвной зеркальной гладью ночного озера.',
    author: 'FoxenTeam',
    category: 'nature',
    fileUrl: R2_THEMES_BASE + 'autumn_serenity.fptheme',
    previewUrl: R2_THEMES_BASE + 'previews/autumn_serenity_preview.png',
    colors: {
      bgColor1: '#000000',
      bgColor2: '#404040',
      containerBgColor: '#202020',
      textColor: '#FFFFFF',
      linkColor: '#f97316',
    },
  },
  {
    id: 'FXNT-89734',
    name: 'Crimson River',
    desc: 'Плывущие багряные листья по темному лесному ручью в лучах света.',
    author: 'FoxenTeam',
    category: 'dark',
    fileUrl: R2_THEMES_BASE + 'crimson_river.fptheme',
    previewUrl: R2_THEMES_BASE + 'previews/crimson_river_preview.png',
    colors: {
      bgColor1: '#000000',
      bgColor2: '#404040',
      containerBgColor: '#202020',
      textColor: '#FFFFFF',
      linkColor: '#ef4444',
    },
  },
  {
    id: 'FXNT-99913',
    name: 'Stairway of Fate',
    desc: 'Старинная каменная лестница, ведущая сквозь чащу к скрытой святыне.',
    author: 'FoxenTeam',
    category: 'art',
    fileUrl: R2_THEMES_BASE + 'stairway_of_fate.fptheme',
    previewUrl: R2_THEMES_BASE + 'previews/stairway_of_fate_preview.png',
    colors: {
      bgColor1: '#000000',
      bgColor2: '#761616',
      containerBgColor: '#202020',
      textColor: '#FFFFFF',
      linkColor: '#e11d48',
    },
  },
  {
    id: 'FXNT-19067',
    name: 'Higanbana Bloom',
    desc: 'Призрачный туманный лес, усыпанный алыми цветами паучьей лилии.',
    author: 'FoxenTeam',
    category: 'art',
    fileUrl: R2_THEMES_BASE + 'higanbana_bloom.fptheme',
    previewUrl: R2_THEMES_BASE + 'previews/higanbana_bloom_preview.png',
    colors: {
      bgColor1: '#000000',
      bgColor2: '#761616',
      containerBgColor: '#202020',
      textColor: '#FFFFFF',
      linkColor: '#f43f5e',
    },
  },
  {
    id: 'FXNT-96538',
    name: 'Ashen Moon',
    desc: 'Безмолвная каменистая равнина далекой планеты под тусклым светилом.',
    author: 'FoxenTeam',
    category: 'minimal',
    fileUrl: R2_THEMES_BASE + 'ashen_moon.fptheme',
    previewUrl: R2_THEMES_BASE + 'previews/ashen_moon_preview.png',
    colors: {
      bgColor1: '#404040',
      bgColor2: '#202020',
      containerBgColor: '#808080',
      textColor: '#FFFFFF',
      linkColor: '#94a3b8',
    },
  },
  {
    id: 'FXNT-29497',
    name: 'Bamboo Sanctuary',
    desc: 'Таинственная тропа сквозь вечнозеленую бамбуковую рощу в дымке.',
    author: 'FoxenTeam',
    category: 'nature',
    fileUrl: R2_THEMES_BASE + 'bamboo_sanctuary.fptheme',
    previewUrl: R2_THEMES_BASE + 'previews/bamboo_sanctuary_preview.png',
    colors: {
      bgColor1: '#404020',
      bgColor2: '#39422A',
      containerBgColor: '#202020',
      textColor: '#FFFFFF',
      linkColor: '#22c55e',
    },
  },
];

// IndexedDB Helper for high-res base64 theme backgrounds
const THEME_DB_NAME = 'noctilun_themes_cache_v2';
const THEME_STORE_NAME = 'theme_files';

function openThemeDb(): Promise<IDBDatabase | null> {
  if (typeof window === 'undefined' || !window.indexedDB) return Promise.resolve(null);
  return new Promise((resolve) => {
    try {
      const req = indexedDB.open(THEME_DB_NAME, 1);
      req.onupgradeneeded = () => {
        const db = req.result;
        if (!db.objectStoreNames.contains(THEME_STORE_NAME)) {
          db.createObjectStore(THEME_STORE_NAME, { keyPath: 'id' });
        }
      };
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => resolve(null);
    } catch {
      resolve(null);
    }
  });
}

async function getCachedThemeData(id: string): Promise<any | null> {
  const db = await openThemeDb();
  if (!db) return null;
  return new Promise((resolve) => {
    try {
      const tx = db.transaction(THEME_STORE_NAME, 'readonly');
      const store = tx.objectStore(THEME_STORE_NAME);
      const req = store.get(id);
      req.onsuccess = () => resolve(req.result || null);
      req.onerror = () => resolve(null);
    } catch {
      resolve(null);
    }
  });
}

async function setCachedThemeData(id: string, data: any): Promise<void> {
  const db = await openThemeDb();
  if (!db) return;
  return new Promise((resolve) => {
    try {
      const tx = db.transaction(THEME_STORE_NAME, 'readwrite');
      const store = tx.objectStore(THEME_STORE_NAME);
      store.put({ id, ...data });
      tx.oncomplete = () => resolve();
      tx.onerror = () => resolve();
    } catch {
      resolve();
    }
  });
}

interface RgbColor {
  r: number;
  g: number;
  b: number;
}

function normalizeHexColor(hex: string, fallback: string = '#0071e3'): string {
  let clean = (hex || fallback).trim().replace('#', '');
  if (clean.length === 3) {
    clean = clean
      .split('')
      .map((c) => c + c)
      .join('');
  }
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) {
    return fallback;
  }
  return `#${clean.toLowerCase()}`;
}

function parseHexRgb(hex: string, fallback: RgbColor = { r: 0, g: 113, b: 227 }): RgbColor {
  const norm = normalizeHexColor(hex, '');
  if (!norm) return fallback;
  const raw = norm.slice(1);
  return {
    r: parseInt(raw.substring(0, 2), 16),
    g: parseInt(raw.substring(2, 4), 16),
    b: parseInt(raw.substring(4, 6), 16),
  };
}

function rgbToHex({ r, g, b }: RgbColor): string {
  const clamp = (v: number) => Math.max(0, Math.min(255, Math.round(v)));
  return `#${clamp(r).toString(16).padStart(2, '0')}${clamp(g).toString(16).padStart(2, '0')}${clamp(b).toString(16).padStart(2, '0')}`;
}

function rgbToRgba({ r, g, b }: RgbColor, alpha: number): string {
  const clamp = (v: number) => Math.max(0, Math.min(255, Math.round(v)));
  return `rgba(${clamp(r)}, ${clamp(g)}, ${clamp(b)}, ${Number(alpha.toFixed(3))})`;
}

function srgbToLinear(c: number): number {
  const x = c / 255;
  return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4);
}

function linearToSrgb(c: number): number {
  const clamped = Math.max(0, Math.min(1, c));
  const v = clamped <= 0.0031308 ? 12.92 * clamped : 1.055 * Math.pow(clamped, 1 / 2.4) - 0.055;
  return Math.round(v * 255);
}

function relativeLuminance(rgb: RgbColor): number {
  return (
    0.2126 * srgbToLinear(rgb.r) +
    0.7152 * srgbToLinear(rgb.g) +
    0.0722 * srgbToLinear(rgb.b)
  );
}

function mixLinearRgb(a: RgbColor, b: RgbColor, t: number): RgbColor {
  const k = Math.max(0, Math.min(1, t));
  const lr = srgbToLinear(a.r) * (1 - k) + srgbToLinear(b.r) * k;
  const lg = srgbToLinear(a.g) * (1 - k) + srgbToLinear(b.g) * k;
  const lb = srgbToLinear(a.b) * (1 - k) + srgbToLinear(b.b) * k;
  return { r: linearToSrgb(lr), g: linearToSrgb(lg), b: linearToSrgb(lb) };
}

function scaleLinearLuminance(rgb: RgbColor, factor: number): RgbColor {
  const k = Math.max(0, factor);
  return {
    r: linearToSrgb(srgbToLinear(rgb.r) * k),
    g: linearToSrgb(srgbToLinear(rgb.g) * k),
    b: linearToSrgb(srgbToLinear(rgb.b) * k),
  };
}

function shadeDarker(rgb: RgbColor, amount: number): RgbColor {
  return mixLinearRgb(rgb, { r: 0, g: 0, b: 0 }, amount);
}

export interface ComputedBlockTokens {
  isDarkSurface: boolean;
  vars: Record<string, string>;
}

const BLOCK_COLOR_CSS_KEYS = [
  '--bg-window',
  '--bg-card',
  '--bg-surface',
  '--bg-elevated',
  '--bg-input',
  '--bg-sidebar',
  '--bg-sidebar-solid',
  '--bg-hover',
  '--bg-backdrop',
  '--bg-glass-sidebar',
  '--bg-glass-card',
  '--bg-glass-surface',
  '--bg-glass-header',
  '--bg-glass-capsule',
  '--bg-glass-viewport',
  '--bg-code',
  '--border-code',
  '--text-code',
  '--btn-solid-bg',
  '--btn-solid-bg-hover',
  '--btn-solid-text',
  '--bubble-incoming-bg',
  '--bubble-incoming-border',
  '--text-primary',
  '--text-secondary',
  '--text-muted',
  '--text-tertiary',
  '--border-divider',
  '--border-hover',
  '--border-subtle',
  '--scrollbar-thumb',
  '--scrollbar-thumb-hover',
] as const;

/**
 * Computes a complete tonal ramp of block surfaces, darker structural layers
 * (canvas, sidebar, nested wells, inputs), borders, and WCAG-compliant text
 * from a single chosen block base color.
 */
export function computeBlockColorTokens(hex: string, isDarkTheme: boolean = false): ComputedBlockTokens {
  const baseRgb = parseHexRgb(hex, { r: 220, g: 38, b: 38 });
  const lum = relativeLuminance(baseRgb);
  const isLightBlock = lum >= 0.42;

  if (isLightBlock) {
    const cardRgb = baseRgb;
    const surfaceRgb = shadeDarker(baseRgb, 0.08);
    const inputRgb = shadeDarker(baseRgb, 0.11);
    const windowRgb = shadeDarker(baseRgb, 0.14);
    const elevatedRgb = shadeDarker(baseRgb, 0.18);
    const sidebarRgb = shadeDarker(baseRgb, 0.22);
    const codeRgb = shadeDarker(baseRgb, 0.17);

    const textPrimaryRgb = shadeDarker(baseRgb, 0.90);
    const textSecondaryRgb = mixLinearRgb(textPrimaryRgb, baseRgb, 0.34);
    const textMutedRgb = mixLinearRgb(textPrimaryRgb, baseRgb, 0.54);
    const textPrimary = rgbToHex(textPrimaryRgb);

    return {
      isDarkSurface: false,
      vars: {
        '--bg-window': rgbToHex(windowRgb),
        '--bg-card': rgbToHex(cardRgb),
        '--bg-surface': rgbToHex(surfaceRgb),
        '--bg-elevated': rgbToHex(elevatedRgb),
        '--bg-input': rgbToHex(inputRgb),
        '--bg-sidebar': rgbToHex(sidebarRgb),
        '--bg-sidebar-solid': rgbToHex(sidebarRgb),
        '--bg-hover': rgbToRgba(textPrimaryRgb, 0.06),
        '--bg-backdrop': rgbToRgba(shadeDarker(baseRgb, 0.92), 0.38),
        '--bg-glass-sidebar': rgbToRgba(sidebarRgb, 0.80),
        '--bg-glass-card': rgbToRgba(cardRgb, 0.84),
        '--bg-glass-surface': rgbToRgba(surfaceRgb, 0.78),
        '--bg-glass-header': rgbToRgba(windowRgb, 0.74),
        '--bg-glass-capsule': rgbToRgba(cardRgb, 0.92),
        '--bg-glass-viewport': rgbToRgba(windowRgb, 0.62),
        '--bg-code': rgbToHex(codeRgb),
        '--border-code': rgbToRgba(textPrimaryRgb, 0.12),
        '--text-code': textPrimary,
        '--btn-solid-bg': textPrimary,
        '--btn-solid-bg-hover': rgbToHex(shadeDarker(textPrimaryRgb, 0.25)),
        '--btn-solid-text': '#ffffff',
        '--bubble-incoming-bg': rgbToHex(cardRgb),
        '--bubble-incoming-border': rgbToRgba(textPrimaryRgb, 0.10),
        '--text-primary': textPrimary,
        '--text-secondary': rgbToHex(textSecondaryRgb),
        '--text-muted': rgbToHex(textMutedRgb),
        '--text-tertiary': rgbToHex(textMutedRgb),
        '--border-divider': rgbToRgba(textPrimaryRgb, 0.13),
        '--border-hover': rgbToRgba(textPrimaryRgb, 0.24),
        '--border-subtle': rgbToRgba(textPrimaryRgb, 0.08),
        '--scrollbar-thumb': rgbToRgba(textPrimaryRgb, 0.20),
        '--scrollbar-thumb-hover': rgbToRgba(textPrimaryRgb, 0.35),
      },
    };
  }

  // Dark / vivid colored blocks: keep >= 4.5:1 white text contrast on cards and
  // derive progressively darker shades for secondary blocks, inputs, canvas, and sidebar.
  const cardRgb = lum > 0.172 ? scaleLinearLuminance(baseRgb, 0.172 / lum) : baseRgb;
  const elevatedRgb = mixLinearRgb(cardRgb, { r: 255, g: 255, b: 255 }, 0.09);
  const surfaceRgb = shadeDarker(cardRgb, 0.28);
  const inputRgb = shadeDarker(cardRgb, 0.44);
  const windowRgb = shadeDarker(cardRgb, isDarkTheme ? 0.78 : 0.64);
  const sidebarRgb = shadeDarker(cardRgb, isDarkTheme ? 0.87 : 0.75);
  const codeRgb = shadeDarker(cardRgb, 0.85);

  const secondaryHex = rgbToHex(mixLinearRgb(baseRgb, { r: 255, g: 255, b: 255 }, 0.84));
  const codeTextHex = rgbToHex(mixLinearRgb(baseRgb, { r: 255, g: 255, b: 255 }, 0.88));

  return {
    isDarkSurface: true,
    vars: {
      '--bg-window': rgbToHex(windowRgb),
      '--bg-card': rgbToHex(cardRgb),
      '--bg-surface': rgbToHex(surfaceRgb),
      '--bg-elevated': rgbToHex(elevatedRgb),
      '--bg-input': rgbToHex(inputRgb),
      '--bg-sidebar': rgbToHex(sidebarRgb),
      '--bg-sidebar-solid': rgbToHex(sidebarRgb),
      '--bg-hover': 'rgba(255, 255, 255, 0.10)',
      '--bg-backdrop': rgbToRgba(shadeDarker(cardRgb, 0.92), 0.70),
      '--bg-glass-sidebar': rgbToRgba(sidebarRgb, 0.80),
      '--bg-glass-card': rgbToRgba(cardRgb, 0.80),
      '--bg-glass-surface': rgbToRgba(surfaceRgb, 0.76),
      '--bg-glass-header': rgbToRgba(windowRgb, 0.72),
      '--bg-glass-capsule': rgbToRgba(cardRgb, 0.88),
      '--bg-glass-viewport': rgbToRgba(windowRgb, 0.56),
      '--bg-code': rgbToHex(codeRgb),
      '--border-code': 'rgba(255, 255, 255, 0.14)',
      '--text-code': codeTextHex,
      '--btn-solid-bg': '#ffffff',
      '--btn-solid-bg-hover': '#f4f4f5',
      '--btn-solid-text': rgbToHex(sidebarRgb),
      '--bubble-incoming-bg': rgbToHex(surfaceRgb),
      '--bubble-incoming-border': 'rgba(255, 255, 255, 0.14)',
      '--text-primary': '#ffffff',
      '--text-secondary': secondaryHex,
      '--text-muted': 'rgba(255, 255, 255, 0.64)',
      '--text-tertiary': 'rgba(255, 255, 255, 0.64)',
      '--border-divider': 'rgba(255, 255, 255, 0.16)',
      '--border-hover': 'rgba(255, 255, 255, 0.30)',
      '--border-subtle': 'rgba(255, 255, 255, 0.10)',
      '--scrollbar-thumb': 'rgba(255, 255, 255, 0.24)',
      '--scrollbar-thumb-hover': 'rgba(255, 255, 255, 0.40)',
    },
  };
}

export function computeAccentTokens(hex: string, isDark: boolean = false) {
  const { r, g, b } = parseHexRgb(hex, { r: 0, g: 113, b: 227 });
  const clean = normalizeHexColor(hex, '#0071e3').slice(1);

  // Relative luminance
  const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;

  // Lift accent fill slightly in dark mode for crisp Apple Dark contrast
  let fillHex = `#${clean}`;
  if (isDark && clean === '0071e3') {
    fillHex = '#0a84ff';
  }

  // Text color: on dark surfaces lift contrast; on light surfaces darken bright ice hues (>= 4.5:1)
  let textHex = `#${clean}`;
  if (isDark && lum < 0.48) {
    const factor = 0.58 / Math.max(lum, 0.08);
    const tr = Math.min(255, Math.max(90, Math.round(r * factor + (255 - r) * 0.36)));
    const tg = Math.min(255, Math.max(165, Math.round(g * factor + (255 - g) * 0.38)));
    const tb = Math.min(255, Math.max(230, Math.round(b * factor + (255 - b) * 0.40)));
    textHex = `#${tr.toString(16).padStart(2, '0')}${tg.toString(16).padStart(2, '0')}${tb.toString(16).padStart(2, '0')}`;
  } else if (!isDark && lum > 0.45) {
    const tr = Math.max(0, Math.round(r * 0.62));
    const tg = Math.max(0, Math.round(g * 0.62));
    const tb = Math.max(0, Math.round(b * 0.65));
    textHex = `#${tr.toString(16).padStart(2, '0')}${tg.toString(16).padStart(2, '0')}${tb.toString(16).padStart(2, '0')}`;
  } else if (!isDark && clean === '0071e3') {
    textHex = '#005ec4';
  }

  // Hover variant
  const hr = isDark ? Math.min(255, Math.round(r * 1.18 + 18)) : Math.max(0, Math.round(r * 0.86));
  const hg = isDark ? Math.min(255, Math.round(g * 1.16 + 18)) : Math.max(0, Math.round(g * 0.86));
  const hb = isDark ? Math.min(255, Math.round(b * 1.12 + 16)) : Math.max(0, Math.round(b * 0.86));
  const hoverHex = `#${hr.toString(16).padStart(2, '0')}${hg.toString(16).padStart(2, '0')}${hb.toString(16).padStart(2, '0')}`;

  return {
    accent: fillHex,
    hover: hoverHex,
    text: textHex,
    border: `rgba(${r}, ${g}, ${b}, ${isDark ? 0.34 : 0.28})`,
    subtle: `rgba(${r}, ${g}, ${b}, ${isDark ? 0.18 : 0.11})`,
    surface: `rgba(${r}, ${g}, ${b}, ${isDark ? 0.10 : 0.065})`,
  };
}

class ThemeStore {
  current = $state<ThemeMode>('light');
  accentColor = $state<string>('#0071e3');
  blockColor = $state<string | null>(null);
  syncAccentWithTheme = $state<boolean>(true);
  activeThemeId = $state<string | null>(null);
  activeThemeBgData = $state<string | null>(null); // Real base64 high-res image
  customBgUrl = $state<string | null>(null);
  bgDim = $state<number>(75);         // 0% - 100% overlay darkness
  bgBlur = $state<number>(4);         // 0px - 25px background blur
  bgBrightness = $state<number>(85);  // 40% - 150% brightness
  glassCards = $state<boolean>(true); // Enable translucent glass blocks & glassmorphism

  themesCatalog = $state<FoxenThemeItem[]>(FOXEN_CURATED_THEMES);
  isCatalogLoading = $state<boolean>(false);
  downloadingThemeId = $state<string | null>(null);

  constructor() {
    this.loadFromStorage();
    if (typeof window !== 'undefined') {
      this.applyToDom();
      // Restore cached theme background from IndexedDB
      if (this.activeThemeId) {
        getCachedThemeData(this.activeThemeId).then((cached) => {
          if (cached?.bgImage) {
            this.activeThemeBgData = cached.bgImage;
          }
        });
      }
      try {
        window.addEventListener('storage', (e) => {
          if (e.key === 'noctilun_theme_config') {
            this.loadFromStorage();
            this.applyToDom();
          }
        });
      } catch {}

      // Asynchronously fetch online catalog with 50+ curated Foxen themes
      setTimeout(() => this.loadOnlineCatalog(), 300);
    }
  }

  private normalizeMode(val: unknown): ThemeMode {
    if (val === 'dark' || val === 'glass' || val === 'light') {
      return val;
    }
    return 'light';
  }

  private loadFromStorage() {
    if (typeof window === 'undefined' || !window.localStorage) return;
    try {
      const raw = localStorage.getItem('noctilun_theme_config');
      if (raw) {
        const parsed = JSON.parse(raw);
        if (parsed.current !== undefined) this.current = this.normalizeMode(parsed.current);
        if (parsed.accentColor !== undefined) this.accentColor = parsed.accentColor;
        if (parsed.blockColor !== undefined) {
          this.blockColor = typeof parsed.blockColor === 'string' && parsed.blockColor.trim()
            ? normalizeHexColor(parsed.blockColor, '') || null
            : null;
        }
        if (parsed.syncAccentWithTheme !== undefined) this.syncAccentWithTheme = Boolean(parsed.syncAccentWithTheme);
        if (parsed.activeThemeId !== undefined) this.activeThemeId = parsed.activeThemeId;
        if (parsed.customBgUrl !== undefined) this.customBgUrl = parsed.customBgUrl;
        if (parsed.bgDim !== undefined) this.bgDim = Number(parsed.bgDim);
        if (parsed.bgBlur !== undefined) this.bgBlur = Number(parsed.bgBlur);
        if (parsed.bgBrightness !== undefined) this.bgBrightness = Number(parsed.bgBrightness);
        if (parsed.glassCards !== undefined) this.glassCards = Boolean(parsed.glassCards);
      }
    } catch (e) {
      console.debug('[ThemeStore] Failed to parse local config:', e);
    }
  }

  saveToStorage() {
    if (typeof window === 'undefined' || !window.localStorage) return;
    try {
      const config = {
        current: this.current,
        accentColor: this.accentColor,
        blockColor: this.blockColor,
        syncAccentWithTheme: this.syncAccentWithTheme,
        activeThemeId: this.activeThemeId,
        customBgUrl: this.customBgUrl,
        bgDim: this.bgDim,
        bgBlur: this.bgBlur,
        bgBrightness: this.bgBrightness,
        glassCards: this.glassCards,
      };
      localStorage.setItem('noctilun_theme_config', JSON.stringify(config));
      localStorage.setItem('noctilun-color-scheme', this.current);
    } catch (e) {
      console.debug('[ThemeStore] Failed to save config to local storage:', e);
    }
    this.applyToDom();
  }

  applyToDom() {
    if (typeof document === 'undefined') return;
    const effective = this.normalizeMode(this.current);
    const root = document.documentElement;
    root.setAttribute('data-theme', effective);

    // Apply custom block color ramp for light/dark themes; glass always stays colorless.
    const blockTokens =
      this.blockColor && effective !== 'glass'
        ? computeBlockColorTokens(this.blockColor, effective === 'dark')
        : null;

    if (blockTokens) {
      for (const [key, val] of Object.entries(blockTokens.vars)) {
        root.style.setProperty(key, val);
      }
    } else {
      for (const key of BLOCK_COLOR_CSS_KEYS) {
        root.style.removeProperty(key);
      }
    }

    const isDarkSurface =
      effective === 'dark' || effective === 'glass' || Boolean(blockTokens?.isDarkSurface);
    const schemeValue = isDarkSurface ? 'dark' : 'light';
    root.style.colorScheme = schemeValue;

    const meta = document.querySelector('meta[name="color-scheme"]');
    if (meta) {
      meta.setAttribute('content', schemeValue);
    }

    // Apply computed accent color tokens directly to CSS root
    const tokens = computeAccentTokens(this.accentColor, isDarkSurface);
    root.style.setProperty('--color-accent', tokens.accent);
    root.style.setProperty('--color-accent-hover', tokens.hover);
    root.style.setProperty('--color-accent-text', tokens.text);
    root.style.setProperty('--color-accent-border', tokens.border);
    root.style.setProperty('--color-accent-subtle', tokens.subtle);
    root.style.setProperty('--color-accent-surface', tokens.surface);
    root.style.setProperty('--chart-series-accent', tokens.accent);

    // Apply data-glass if glassCards is enabled OR glass theme is chosen OR custom background is present
    const isGlassActive = this.glassCards || effective === 'glass' || this.hasBackground;
    if (isGlassActive) {
      root.setAttribute('data-glass', 'true');
    } else {
      root.removeAttribute('data-glass');
    }
  }

  get activeTheme(): FoxenThemeItem | null {
    if (!this.activeThemeId) return null;
    return this.themesCatalog.find((t) => t.id === this.activeThemeId) || null;
  }

  get effectiveBgUrl(): string | null {
    if (this.customBgUrl) return this.customBgUrl;
    if (this.activeThemeBgData) return this.activeThemeBgData;
    if (this.activeTheme) return this.activeTheme.previewUrl;
    return null;
  }

  get hasBackground(): boolean {
    return this.effectiveBgUrl !== null;
  }

  setTheme(themeId: string) {
    if (themeId === 'system' || themeId === 'light' || themeId === 'dark' || themeId === 'glass') {
      this.current = this.normalizeMode(themeId);
      this.saveToStorage();
      return;
    }
    const theme = this.themesCatalog.find((t) => t.id === themeId);
    if (theme) {
      this.selectFoxenTheme(theme);
    } else {
      this.activeThemeId = themeId;
      this.customBgUrl = null;
      this.saveToStorage();
    }
  }

  setBlockColor(hex: string | null) {
    if (!hex || !hex.trim()) {
      this.blockColor = null;
      this.saveToStorage();
      return;
    }
    const norm = normalizeHexColor(hex, '');
    if (!norm) return;
    this.blockColor = norm;
    this.saveToStorage();
  }

  setAccentColor(hex: string, manual: boolean = false) {
    if (!hex || !hex.trim()) return;
    this.accentColor = hex.trim();
    if (manual) {
      this.syncAccentWithTheme = false;
    }
    this.saveToStorage();
  }

  setSyncAccentWithTheme(enabled: boolean) {
    this.syncAccentWithTheme = enabled;
    if (enabled && this.activeTheme?.colors?.linkColor) {
      this.setAccentColor(this.activeTheme.colors.linkColor, false);
    }
    this.saveToStorage();
  }

  async selectFoxenTheme(theme: FoxenThemeItem) {
    this.activeThemeId = theme.id;
    this.customBgUrl = null;

    // 1. Sync accent color if enabled
    if (this.syncAccentWithTheme && theme.colors?.linkColor) {
      this.accentColor = theme.colors.linkColor;
    }

    // 2. Check IndexedDB cache for real base64 background image
    const cached = await getCachedThemeData(theme.id);
    if (cached?.bgImage) {
      this.activeThemeBgData = cached.bgImage;
      if (this.syncAccentWithTheme && (cached.linkColor || cached.accentColor)) {
        this.accentColor = cached.linkColor || cached.accentColor;
      }
      this.saveToStorage();
      return;
    }

    // 3. Fallback preview while downloading full .fptheme file
    this.activeThemeBgData = theme.previewUrl;
    this.downloadingThemeId = theme.id;
    this.saveToStorage();

    // 4. Download and extract full-resolution base64 background from .fptheme
    try {
      let fileUrl = theme.fileUrl;
      if (!fileUrl && theme.id) {
        fileUrl = R2_THEMES_BASE + theme.id.toLowerCase() + '.fptheme';
      }
      if (fileUrl) {
        const resp = await fetch(fileUrl);
        if (resp.ok) {
          const themeObj = await resp.json();
          if (themeObj.bgImage) {
            this.activeThemeBgData = themeObj.bgImage; // High-res base64 string
          }
          await setCachedThemeData(theme.id, themeObj);
          if (this.syncAccentWithTheme && (themeObj.linkColor || themeObj.accentColor)) {
            this.accentColor = themeObj.linkColor || themeObj.accentColor;
          }
        }
      }
    } catch (err) {
      console.warn('[ThemeStore] Error fetching .fptheme file:', err);
    } finally {
      if (this.downloadingThemeId === theme.id) {
        this.downloadingThemeId = null;
      }
      this.saveToStorage();
    }
  }

  async importFpthemeFile(file: File): Promise<string> {
    const text = await file.text();
    const data = JSON.parse(text);
    const id = data.id || data.foxen_id || data.slug || 'custom_' + Date.now();
    const name = data.name || data.title || file.name.replace(/\.[^/.]+$/, '');
    const bgImage = data.bgImage || null;
    const linkColor = data.linkColor || data.accentColor || '#3b82f6';

    const themeItem: FoxenThemeItem = {
      id,
      name,
      desc: data.desc || data.description || 'Пользовательская тема Foxen',
      author: data.author || 'Пользователь',
      category: 'art',
      fileUrl: '',
      previewUrl: bgImage || '',
      colors: {
        bgColor1: data.bgColor1,
        bgColor2: data.bgColor2,
        containerBgColor: data.containerBgColor,
        textColor: data.textColor,
        linkColor,
      },
    };

    await setCachedThemeData(id, { ...data, id, name, bgImage });

    if (!this.themesCatalog.find((t) => t.id === id)) {
      this.themesCatalog = [themeItem, ...this.themesCatalog];
    }

    this.activeThemeId = id;
    this.customBgUrl = null;
    this.activeThemeBgData = bgImage;
    if (this.syncAccentWithTheme && linkColor) {
      this.accentColor = linkColor;
    }
    this.saveToStorage();
    return name;
  }

  async loadOnlineCatalog() {
    if (this.isCatalogLoading) return;
    this.isCatalogLoading = true;
    try {
      const resp = await fetch('https://cdn.foxen.site/download/Catalog/Themes/index.json');
      if (resp.ok) {
        const data = await resp.json();
        const list = Array.isArray(data) ? data : Array.isArray(data.themes) ? data.themes : [];
        if (list.length > 0) {
          const mapped: FoxenThemeItem[] = list.map((t: any) => {
            let fileUrl = t.file || '';
            if (!/^https?:\/\//i.test(fileUrl)) {
              const clean = String(fileUrl).replace(/^\/+/, '').replace(/^themes\//i, '');
              fileUrl = R2_THEMES_BASE + clean;
            }
            let previewUrl = t.preview || '';
            if (!/^https?:\/\//i.test(previewUrl)) {
              const cleanPrev = String(previewUrl).replace(/^\/+/, '');
              previewUrl = cleanPrev.startsWith('previews/')
                ? R2_THEMES_BASE + cleanPrev
                : R2_THEMES_BASE + 'previews/' + cleanPrev;
            }

            let category: 'dark' | 'art' | 'nature' | 'minimal' = 'dark';
            const text = `${t.name} ${t.desc || ''}`.toLowerCase();
            if (/neon|cyber|bloom|liquid|purple|stairway|higanbana/i.test(text)) category = 'art';
            else if (/grove|horizon|river|bamboo|lake|forest|nature|океан|лес|тропа|serenity/i.test(text))
              category = 'nature';
            else if (/moon|ashen|minimal|тихий/i.test(text)) category = 'minimal';

            return {
              id: t.id || t.canonicalId || t.slug || t.name,
              name: t.name || 'Без названия',
              desc: t.desc || t.description || 'Стильная тема оформления Foxen.',
              author: t.author || 'FoxenTeam',
              category,
              fileUrl,
              previewUrl,
              colors: t.colors || {
                bgColor1: '#0c0a09',
                bgColor2: '#27272a',
                containerBgColor: '#09090b',
                textColor: '#f4f4f5',
                linkColor: '#38bdf8',
              },
            };
          });

          // Merge with any custom imported items
          const existingIds = new Set(mapped.map((m) => m.id));
          const customThemes = this.themesCatalog.filter((t) => !existingIds.has(t.id) && !t.fileUrl);
          this.themesCatalog = [...customThemes, ...mapped];
        }
      }
    } catch (e) {
      console.debug('[ThemeStore] Online catalog fetch fallback to built-in:', e);
    } finally {
      this.isCatalogLoading = false;
    }
  }

  setCustomBg(dataUrl: string) {
    this.customBgUrl = dataUrl;
    this.activeThemeId = null;
    this.activeThemeBgData = null;
    this.saveToStorage();
  }

  resetTheme() {
    this.activeThemeId = null;
    this.activeThemeBgData = null;
    this.customBgUrl = null;
    this.bgDim = 75;
    this.bgBlur = 4;
    this.bgBrightness = 85;
    this.saveToStorage();
  }

  setGlassCards(enabled: boolean) {
    this.glassCards = enabled;
    this.saveToStorage();
  }

  updateFilter(dim: number, blur: number, brightness: number) {
    this.bgDim = Math.min(100, Math.max(0, dim));
    this.bgBlur = Math.min(30, Math.max(0, blur));
    this.bgBrightness = Math.min(150, Math.max(30, brightness));
    this.saveToStorage();
  }
}

export const themeStore = new ThemeStore();
