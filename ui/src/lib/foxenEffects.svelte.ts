// ui/src/lib/foxenEffects.svelte.ts
// Foxen Custom Nickname Effects & Badge Registry for Noctilun

import { invoke } from '@tauri-apps/api/core';
import rawProfiles from './public_profiles.json';

export interface FoxenEffectColor {
  single?: string;
  gradient?: string[];
}

export interface FoxenEffectConfig {
  id: string;
  colors?: FoxenEffectColor;
  updated_at?: string;
}

export interface FoxenUserRecord {
  is_premium: boolean;
  is_foxen_user?: boolean;
  emoji?: string;
  effect?: FoxenEffectConfig;
  username?: string;
  fp_user_id?: number | string;
  foxen_id?: string;
}

interface Particle {
  x: number;
  y: number;
  r: number;
  phase: number;
  vx: number;
  vy: number;
}

interface EffectState {
  p?: Particle[];
  x?: number;
  y?: number;
  off?: HTMLCanvasElement;
  cachedText?: string;
  cachedFont?: string;
  textY?: number;
  [key: string]: unknown;
}

// Helper: Hex to RGB
function hexToRgb(hex?: string): { r: number; g: number; b: number } {
  let clean = (hex || '#ffffff').replace('#', '');
  if (clean.length === 3) clean = clean.split('').map((c) => c + c).join('');
  const num = parseInt(clean, 16) || 0;
  return {
    r: (num >> 16) & 255,
    g: (num >> 8) & 255,
    b: num & 255,
  };
}

const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

function drawTextSolid(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  text: string,
  color: string | CanvasGradient | CanvasPattern,
  font?: string
) {
  ctx.fillStyle = color;
  if (font) ctx.font = font;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(text, w / 2, h / 2);
}

function initParticles(
  state: EffectState,
  key: string,
  count: number,
  w: number,
  h: number,
  cfg: { rMin: number; rMax: number; speed: number; rise?: number }
): Particle[] {
  if (state[key]) return state[key] as Particle[];
  const arr: Particle[] = [];
  for (let i = 0; i < count; i++) {
    arr.push({
      x: Math.random() * w,
      y: Math.random() * h,
      r: cfg.rMin + Math.random() * (cfg.rMax - cfg.rMin),
      phase: Math.random() * Math.PI * 2,
      vx: (Math.random() - 0.5) * cfg.speed,
      vy: (Math.random() - 0.5) * cfg.speed - (cfg.rise || 0),
    });
  }
  state[key] = arr;
  return arr;
}

// 17 Foxen Mathematical Effect Renderers
export const FOXEN_EFFECT_RENDERERS: Record<
  string,
  (
    ctx: CanvasRenderingContext2D,
    w: number,
    h: number,
    t: number,
    state: EffectState,
    text: string,
    colors?: FoxenEffectColor,
    customFont?: string
  ) => void
> = {
  // 1: Жидкое золото
  liquidGold(ctx, w, h, t, _state, text, _colors, font) {
    ctx.clearRect(0, 0, w, h);
    drawTextSolid(ctx, w, h, text, '#0a0a0c', font);
    ctx.globalCompositeOperation = 'source-atop';
    const blobs = [
      { x: 0.32, y: 0.5, r: 0.65, c: '#ecd08a' },
      { x: 0.62, y: 0.42, r: 0.55, c: '#c9a24b' },
      { x: 0.5, y: 0.66, r: 0.48, c: '#8a6a2c' },
    ];
    blobs.forEach((b, i) => {
      const bx = w * (b.x + 0.16 * Math.sin(t * 0.0005 + i * 2.1));
      const by = h * (b.y + 0.22 * Math.cos(t * 0.0006 + i * 1.4));
      const r = h * b.r;
      const g = ctx.createRadialGradient(bx, by, 0, bx, by, r);
      g.addColorStop(0, b.c);
      g.addColorStop(0.8, '#c9a24b');
      g.addColorStop(1, '#0a0a0c');
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(bx, by, r, 0, Math.PI * 2);
      ctx.fill();
    });
    ctx.globalCompositeOperation = 'source-over';
  },

  // 2: Дымная вуаль
  smokeVeil(ctx, w, h, t, _state, text, _colors, font) {
    ctx.clearRect(0, 0, w, h);
    drawTextSolid(ctx, w, h, text, '#0a0a0e', font);
    ctx.globalCompositeOperation = 'source-atop';
    for (let i = 0; i < 5; i++) {
      const x = w * (0.15 + 0.7 * (0.5 + 0.5 * Math.sin(t * 0.00025 + i * 1.7)));
      const y = h * (0.2 + 0.6 * (0.5 + 0.5 * Math.cos(t * 0.0003 + i * 2.3)));
      const r = h * (0.55 + 0.25 * Math.sin(t * 0.00035 + i));
      const g = ctx.createRadialGradient(x, y, 0, x, y, r);
      g.addColorStop(0, 'rgba(240,240,248,0.95)');
      g.addColorStop(0.5, 'rgba(160,165,180,0.6)');
      g.addColorStop(1, 'rgba(10,10,14,0)');
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.globalCompositeOperation = 'source-over';
  },

  // 3: Плазменные нити
  plasmaThreads(ctx, w, h, t, _state, text, _colors, font) {
    ctx.clearRect(0, 0, w, h);
    drawTextSolid(ctx, w, h, text, '#ffffff', font);
    ctx.globalCompositeOperation = 'source-atop';
    for (let i = 0; i < 5; i++) {
      const p0 = { x: 0, y: h * Math.abs(Math.sin(i * 1.3)) };
      const p1 = { x: w * 0.33, y: h * (0.5 + 0.45 * Math.sin(t * 0.002 + i)) };
      const p2 = { x: w * 0.66, y: h * (0.5 + 0.45 * Math.cos(t * 0.0025 + i * 1.6)) };
      const p3 = { x: w, y: h * Math.abs(Math.cos(i * 1.1)) };
      ctx.beginPath();
      ctx.moveTo(p0.x, p0.y);
      ctx.bezierCurveTo(p1.x, p1.y, p2.x, p2.y, p3.x, p3.y);
      ctx.strokeStyle = i % 2 === 0 ? '#050508' : '#1a1a24';
      ctx.lineWidth = 2.4;
      ctx.stroke();
    }
    ctx.globalCompositeOperation = 'source-over';
  },

  // 4: Северное сияние
  auroraFlow(ctx, w, h, t, _state, text, _colors, font) {
    ctx.clearRect(0, 0, w, h);
    drawTextSolid(ctx, w, h, text, '#080d12', font);
    ctx.globalCompositeOperation = 'source-atop';
    const bands = [
      { c: 'rgba(63,180,130,0.9)', sp: 0.0016, amp: 0.18, off: 0 },
      { c: 'rgba(90,160,230,0.85)', sp: 0.0021, amp: 0.22, off: 2 },
      { c: 'rgba(230,180,80,0.85)', sp: 0.0013, amp: 0.14, off: 4 },
    ];
    bands.forEach((b) => {
      ctx.beginPath();
      ctx.moveTo(0, h);
      for (let x = 0; x <= w; x += 6) {
        const y = h * 0.5 + Math.sin(x * 0.03 + t * b.sp + b.off) * h * b.amp;
        ctx.lineTo(x, y);
      }
      ctx.lineTo(w, h);
      ctx.closePath();
      ctx.fillStyle = b.c;
      ctx.fill();
    });
    ctx.globalCompositeOperation = 'source-over';
  },

  // 5: Водная рябь
  rippleReflection(ctx, w, h, t, state, text, _colors, font) {
    if (!state.off || state.cachedText !== text || state.cachedFont !== font) {
      const off = document.createElement('canvas');
      off.width = w;
      off.height = h;
      const octx = off.getContext('2d');
      if (octx) {
        octx.fillStyle = '#ecd08a';
        if (font) octx.font = font;
        octx.textAlign = 'center';
        octx.textBaseline = 'middle';
        octx.fillText(text, w / 2, h * 0.42);
      }
      state.off = off;
      state.textY = h * 0.42;
      state.cachedText = text;
      state.cachedFont = font;
    }
    ctx.clearRect(0, 0, w, h);
    if (state.off) {
      ctx.drawImage(state.off, 0, 0);
      const textY = state.textY || h * 0.42;
      const reflectTop = textY + 6;
      const reflectH = h - reflectTop;
      for (let y = 0; y < reflectH; y += 2) {
        const srcY = textY - y;
        if (srcY < 0) break;
        const offsetX = Math.sin(t * 0.0032 + y * 0.2) * 2.5;
        const alpha = Math.max(0, 0.45 * (1 - y / reflectH));
        ctx.globalAlpha = alpha;
        ctx.drawImage(state.off, 0, srcY, w, 2, offsetX, reflectTop + y, w, 2);
      }
      ctx.globalAlpha = 1;
    }
  },

  // 6: Золотые листья
  fallingLeaves(ctx, w, h, t, state, text, _colors, font) {
    const p = initParticles(state, 'p', 8, w, h, { rMin: 1.5, rMax: 2.5, speed: 0 });
    ctx.clearRect(0, 0, w, h);
    drawTextSolid(ctx, w, h, text, '#ece7da', font);
    p.forEach((pt, i) => {
      pt.y = (pt.y + 0.15 + (i % 2) * 0.03) % (h * 0.85);
      const sway = Math.sin(t * 0.0016 + pt.phase) * 5;
      const x = pt.x + sway;
      ctx.save();
      ctx.translate(x, pt.y);
      ctx.rotate(t * 0.001 + pt.phase);
      ctx.fillStyle = 'rgba(201,162,75,0.92)';
      ctx.beginPath();
      ctx.moveTo(0, -pt.r * 1.6);
      ctx.lineTo(pt.r, 0);
      ctx.lineTo(0, pt.r * 1.6);
      ctx.lineTo(-pt.r, 0);
      ctx.closePath();
      ctx.fill();
      ctx.restore();
    });
  },

  // 7: Магнитный блик (SanoSenpai)
  magneticSheen(ctx, w, h, t, _state, text, colors, font) {
    ctx.clearRect(0, 0, w, h);
    const userColor = colors?.single || '#ff0f15';
    const rgb = hexToRgb(userColor);
    drawTextSolid(ctx, w, h, text, `rgba(${rgb.r},${rgb.g},${rgb.b},0.85)`, font);
    const mx = w / 2 + Math.sin(t * 0.001) * w * 0.32;
    const my = h / 2 + Math.cos(t * 0.0012) * h * 0.25;
    ctx.globalCompositeOperation = 'source-atop';
    const g = ctx.createRadialGradient(mx, my, 0, mx, my, w * 0.35);
    g.addColorStop(0, '#ffffff');
    g.addColorStop(0.4, `rgba(${rgb.r},${rgb.g},${rgb.b},0.85)`);
    g.addColorStop(1, '#08080a');
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, w, h);
    ctx.globalCompositeOperation = 'source-over';
  },

  // 8: Ртутный металл
  silverMercury(ctx, w, h, t, _state, text, _colors, font) {
    ctx.clearRect(0, 0, w, h);
    drawTextSolid(ctx, w, h, text, '#0a0b0e', font);
    ctx.globalCompositeOperation = 'source-atop';
    for (let i = 0; i < 3; i++) {
      const bx = w * (0.3 + 0.4 * (0.5 + 0.5 * Math.sin(t * 0.0008 + i * 2.1)));
      const by = h * (0.3 + 0.4 * (0.5 + 0.5 * Math.cos(t * 0.001 + i * 1.4)));
      const r = h * 0.8;
      const g = ctx.createRadialGradient(bx, by, 0, bx, by, r);
      g.addColorStop(0, '#ffffff');
      g.addColorStop(0.4, '#d8dce6');
      g.addColorStop(0.8, '#64748b');
      g.addColorStop(1, '#0a0b0e');
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(bx, by, r, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.globalCompositeOperation = 'source-over';
  },

  // 9: Кольцо гало
  haloRing(ctx, w, h, t, _state, text, _colors, font) {
    ctx.clearRect(0, 0, w, h);
    drawTextSolid(ctx, w, h, text, '#ece7da', font);
    ctx.globalCompositeOperation = 'lighter';
    const cx = w / 2;
    const cy = h / 2;
    const rx = Math.max(w * 0.26 + 12, h * 0.75);
    const ry = rx * 0.42;
    const a = t * 0.0014;
    const g = ctx.createLinearGradient(
      cx + Math.cos(a) * rx,
      cy + Math.sin(a) * ry,
      cx + Math.cos(a + 2.2) * rx,
      cy + Math.sin(a + 2.2) * ry
    );
    g.addColorStop(0, 'rgba(236,208,138,0)');
    g.addColorStop(0.5, 'rgba(236,208,138,0.95)');
    g.addColorStop(1, 'rgba(236,208,138,0)');
    ctx.strokeStyle = g;
    ctx.lineWidth = 1.9;
    ctx.beginPath();
    ctx.ellipse(cx, cy, rx, ry, 0, 0, Math.PI * 2);
    ctx.stroke();
    ctx.globalCompositeOperation = 'source-over';
  },

  // 10: Шёлковая лента (VireonShop)
  auroraRibbon(ctx, w, h, t, _state, text, _colors, font) {
    ctx.clearRect(0, 0, w, h);
    drawTextSolid(ctx, w, h, text, '#ffffff', font);
    ctx.globalCompositeOperation = 'source-atop';
    const ribbonColors = ['rgba(240,240,245,0.85)', 'rgba(140,140,150,0.7)', '#0a0a0e'];
    for (let k = 0; k < 3; k++) {
      ctx.beginPath();
      for (let x = 0; x <= w; x += 6) {
        const y =
          h / 2 +
          Math.sin(x * 0.05 + t * 0.0025 + k * 1.4) * h * 0.28 * (1 - k * 0.2);
        if (x === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.strokeStyle = ribbonColors[k];
      ctx.lineWidth = 5.5 - k * 1.2;
      ctx.stroke();
    }
    ctx.globalCompositeOperation = 'source-over';
  },

  // 11: Ртутная капля
  mercuryChase(ctx, w, h, t, state, text, _colors, font) {
    if (!state.x) {
      state.x = w / 2;
      state.y = h / 2;
    }
    const tx = w / 2 + Math.sin(t * 0.001) * w * 0.32;
    const ty = h / 2 + Math.cos(t * 0.0012) * h * 0.22;
    state.x = lerp(state.x, tx, 0.08);
    state.y = lerp(state.y as number, ty, 0.08);
    ctx.clearRect(0, 0, w, h);
    drawTextSolid(ctx, w, h, text, '#0a0b0e', font);
    ctx.globalCompositeOperation = 'source-atop';
    const g = ctx.createRadialGradient(state.x, state.y, 0, state.x, state.y, w * 0.32);
    g.addColorStop(0, '#ffffff');
    g.addColorStop(0.4, '#cbd5e1');
    g.addColorStop(0.7, '#475569');
    g.addColorStop(1, '#0a0b0e');
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, w, h);
    ctx.globalCompositeOperation = 'source-over';
  },

  // 12: Гравитационные вихри
  gravityWells(ctx, w, h, t, state, text, _colors, font) {
    const p = initParticles(state, 'p', 18, w, h, { rMin: 0.8, rMax: 1.5, speed: 0 });
    const c1 = {
      x: w * (0.35 + 0.1 * Math.sin(t * 0.0006)),
      y: h * (0.5 + 0.15 * Math.cos(t * 0.0008)),
    };
    const c2 = {
      x: w * (0.65 + 0.1 * Math.cos(t * 0.0007)),
      y: h * (0.5 + 0.15 * Math.sin(t * 0.0009)),
    };
    ctx.clearRect(0, 0, w, h);
    drawTextSolid(ctx, w, h, text, '#ece7da', font);
    ctx.globalCompositeOperation = 'lighter';
    p.forEach((pt, i) => {
      const target = i % 2 === 0 ? c1 : c2;
      const dx = target.x - pt.x;
      const dy = target.y - pt.y;
      pt.x += dx * 0.01 + dy * 0.01;
      pt.y += dy * 0.01 - dx * 0.01;
      ctx.fillStyle = '#ecd08a';
      ctx.beginPath();
      ctx.arc(pt.x, pt.y, pt.r, 0, Math.PI * 2);
      ctx.fill();
    });
    ctx.globalCompositeOperation = 'source-over';
  },

  // 13: Интерференция волн
  waveInterference(ctx, w, h, t, _state, text, colors, font) {
    ctx.clearRect(0, 0, w, h);
    const userColor = colors?.single || '#c9a24b';
    const rgb = hexToRgb(userColor);
    drawTextSolid(ctx, w, h, text, '#0a0a0c', font);
    ctx.globalCompositeOperation = 'source-atop';
    const g = ctx.createLinearGradient(0, 0, w, 0);
    const shift = (t * 0.0015) % 1;
    for (let i = 0; i <= 6; i++) {
      const pos = (i / 6 + shift) % 1;
      g.addColorStop(pos, i % 2 === 0 ? `rgba(${rgb.r},${rgb.g},${rgb.b},1)` : '#0a0a0c');
    }
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, w, h);
    ctx.globalCompositeOperation = 'source-over';
  },

  // 14: Хромовый блик
  chromeSweep(ctx, w, h, t, _state, text, _colors, font) {
    ctx.clearRect(0, 0, w, h);
    const g = ctx.createLinearGradient(0, 0, 0, h);
    g.addColorStop(0, '#8f8f95');
    g.addColorStop(0.5, '#e7e7ea');
    g.addColorStop(1, '#5a5a60');
    drawTextSolid(ctx, w, h, text, g, font);
    ctx.globalCompositeOperation = 'source-atop';
    const cycle = 2600;
    const bx = -w * 0.4 + w * 1.8 * ((t % cycle) / cycle);
    ctx.save();
    ctx.translate(bx, 0);
    ctx.rotate(-0.35);
    const bg = ctx.createLinearGradient(-14, 0, 14, 0);
    bg.addColorStop(0, 'rgba(255,255,255,0)');
    bg.addColorStop(0.5, 'rgba(255,255,255,0.98)');
    bg.addColorStop(1, 'rgba(255,255,255,0)');
    ctx.fillStyle = bg;
    ctx.fillRect(-14, -h * 2, 28, h * 5);
    ctx.restore();
    ctx.globalCompositeOperation = 'source-over';
  },

  // 15: Бегущая искра
  typewriterCaret(ctx, w, h, t, _state, text, _colors, font) {
    ctx.clearRect(0, 0, w, h);
    drawTextSolid(ctx, w, h, text, '#0a0a0e', font);
    ctx.globalCompositeOperation = 'source-atop';
    const cycle = 2200;
    const x = w * ((t % cycle) / cycle);
    const g = ctx.createLinearGradient(x - 14, 0, x + 14, 0);
    g.addColorStop(0, 'rgba(236,208,138,0)');
    g.addColorStop(0.5, '#ffffff');
    g.addColorStop(1, 'rgba(236,208,138,0)');
    ctx.fillStyle = g;
    ctx.fillRect(x - 14, 0, 28, h);
    ctx.globalCompositeOperation = 'source-over';
  },

  // 16: Орбитальные кольца
  orbitRings(ctx, w, h, t, _state, text, _colors, font) {
    ctx.clearRect(0, 0, w, h);
    drawTextSolid(ctx, w, h, text, '#ece7da', font);
    ctx.globalCompositeOperation = 'lighter';
    const cx = w / 2;
    const cy = h / 2;
    const baseR = Math.max(w * 0.45, h * 0.65);

    [0, 1, 2].forEach((i) => {
      const rx = baseR * (0.85 + i * 0.22);
      const ry = baseR * 0.38 * (0.85 + i * 0.2);
      const rot = t * 0.0007 * (i % 2 === 0 ? 1 : -1) + i * 0.9;

      ctx.save();
      ctx.translate(cx, cy);
      ctx.rotate(rot);

      ctx.strokeStyle = `rgba(236,208,138,${0.6 - i * 0.12})`;
      ctx.lineWidth = 1.3;
      ctx.beginPath();
      ctx.ellipse(0, 0, rx, ry, 0, 0, Math.PI * 2);
      ctx.stroke();

      const ea = t * 0.0022 + i * 2.1;
      const px = Math.cos(ea) * rx;
      const py = Math.sin(ea) * ry;

      ctx.fillStyle = '#ffffff';
      ctx.shadowColor = 'rgba(255,255,255,0.9)';
      ctx.shadowBlur = 4;
      ctx.beginPath();
      ctx.arc(px, py, 2.2, 0, Math.PI * 2);
      ctx.fill();
      ctx.shadowBlur = 0;

      ctx.restore();
    });
    ctx.globalCompositeOperation = 'source-over';
  },

  // 17: Масляная плёнка
  oilSlick(ctx, w, h, t, _state, text, colors, font) {
    ctx.clearRect(0, 0, w, h);
    const cx = w / 2;
    const cy = h / 2;
    const cols = colors?.gradient || ['#38bdf8', '#c084fc', '#f59e0b'];
    drawTextSolid(ctx, w, h, text, '#0a0a0c', font);
    ctx.globalCompositeOperation = 'source-atop';
    cols.forEach((hex, i) => {
      const rgb = hexToRgb(hex);
      const a = t * 0.0006 + i * 2.1;
      const x = cx + Math.cos(a) * w * 0.28;
      const y = cy + Math.sin(a) * h * 0.28;
      const g = ctx.createRadialGradient(x, y, 0, x, y, h * 0.85);
      g.addColorStop(0, `rgba(${rgb.r},${rgb.g},${rgb.b},0.95)`);
      g.addColorStop(0.7, `rgba(${rgb.r},${rgb.g},${rgb.b},0.4)`);
      g.addColorStop(1, '#0a0a0c');
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(x, y, h * 0.85, 0, Math.PI * 2);
      ctx.fill();
    });
    ctx.globalCompositeOperation = 'source-over';
  },
};

// Bundled Registry Fallback
const BUNDLED_REGISTRY: Record<string, FoxenUserRecord> = {
  '13781813': {
    foxen_id: 'FX-000000',
    is_premium: true,
    emoji: '/foxenlogo.png',
    effect: {
      id: 'magneticSheen',
      colors: {
        gradient: ['#f97316', '#cd8857', '#ffc9a2'],
        single: '#ff0f15',
      },
      updated_at: '2026-09-03T18:52:57.152Z',
    },
    fp_user_id: 13781813,
    username: 'SanoSenpai',
  },
  sanosenpai: {
    foxen_id: 'FX-000000',
    is_premium: true,
    emoji: '/foxenlogo.png',
    effect: {
      id: 'magneticSheen',
      colors: {
        gradient: ['#f97316', '#cd8857', '#ffc9a2'],
        single: '#ff0f15',
      },
      updated_at: '2026-09-03T18:52:57.152Z',
    },
    fp_user_id: 13781813,
    username: 'SanoSenpai',
  },
  '15508026': {
    foxen_id: 'FX-000001',
    is_premium: true,
    emoji: '/foxenlogo.png',
    effect: {
      id: 'auroraRibbon',
      colors: {
        gradient: ['#38bdf8', '#c084fc', '#f59e0b'],
        single: '#ecd08a',
      },
      updated_at: '2026-10-24T18:02:54.589Z',
    },
    fp_user_id: 15508026,
    username: 'VireonShop',
  },
  vireonshop: {
    foxen_id: 'FX-000001',
    is_premium: true,
    emoji: '/foxenlogo.png',
    effect: {
      id: 'auroraRibbon',
      colors: {
        gradient: ['#38bdf8', '#c084fc', '#f59e0b'],
        single: '#ecd08a',
      },
      updated_at: '2026-10-24T18:02:54.589Z',
    },
    fp_user_id: 15508026,
    username: 'VireonShop',
  },
  foxenteam: {
    foxen_id: 'FX-000000',
    is_premium: true,
    emoji: '/foxenlogo.png',
    effect: {
      id: 'magneticSheen',
      colors: {
        gradient: ['#f97316', '#cd8857', '#ffc9a2'],
        single: '#ff0f15',
      },
      updated_at: '2026-09-03T18:52:57.152Z',
    },
    username: 'FoxenTeam',
  },
};

const GITHUB_REGISTRY_URLS = [
  'https://raw.githubusercontent.com/SanoSenpay/Foxen/data/effects.json',
  'https://cdn.jsdelivr.net/gh/SanoSenpay/Foxen@data/effects.json',
  'https://raw.githubusercontent.com/SanoSenpay/Foxen/main/effects.json',
  'https://cdn.jsdelivr.net/gh/SanoSenpay/Foxen@main/effects.json',
];

const GITHUB_PUBLIC_PROFILES_URLS = [
  'https://raw.githubusercontent.com/SanoSenpay/Foxen/main/public_profiles.json',
  'https://cdn.jsdelivr.net/gh/SanoSenpay/Foxen@main/public_profiles.json',
  'https://raw.githubusercontent.com/SanoSenpay/Foxen/data/public_profiles.json',
  'https://cdn.jsdelivr.net/gh/SanoSenpay/Foxen@data/public_profiles.json',
];

const UPSTASH_URL = 'https://quality-fox-175189.upstash.io';
const UPSTASH_READ_TOKEN = 'gQAAAAAAAqxVAAIgcDE2OWQzZDAzMzcyZDQ0ZTY4ODZhNmJhN2IzM2VhZTFlZQ';

// Data-importance cache TTLs (anti-spam tiers):
// - Global GitHub effects registry changes infrequently -> 60 minutes
// - Per-user nickname effect (api.foxen.site + GitHub) changes rarely -> 60 minutes
// - Upstash Redis Premium subscription check (`sub:fp:{id}`) -> 45 minutes (strictly read-only)
const REGISTRY_TTL_MS = 60 * 60 * 1000;
const USER_EFFECT_TTL_MS = 60 * 60 * 1000;
const PREMIUM_REDIS_TTL_MS = 45 * 60 * 1000;

const LS_REGISTRY_KEY = 'noctilun_foxen_registry_v2';
const LS_REGISTRY_TS_KEY = 'noctilun_foxen_registry_ts_v2';
const LS_USER_EFFECTS_CACHE_KEY = 'noctilun_foxen_user_fx_cache_v2';
const LS_PREMIUM_CACHE_KEY = 'noctilun_foxen_premium_cache_v1';

interface CachedUserEffectEntry {
  effect?: FoxenEffectConfig;
  emoji?: string;
  hasAuthoritativeEffect: boolean;
  isPremiumFromApi?: boolean;
  isFoxenUser?: boolean;
  checkedAt: number;
}

interface CachedPremiumEntry {
  is_premium: boolean;
  checkedAt: number;
}

interface FoxenRemoteProfile {
  banner_url?: string | null;
  nickname_effect?: unknown;
  emoji?: string | null;
  is_premium?: boolean;
  has_foxen_profile?: boolean;
}

class FoxenEffectsService {
  registry = $state<Record<string, FoxenUserRecord>>({ ...BUNDLED_REGISTRY });
  private activeCanvases = new Set<(timestamp: number) => void>();
  private rafId: number | null = null;
  private loopTimerId: number | null = null;
  private isSyncing = false;
  private lastSyncTime = 0;
  private inFlightRegistry: Promise<void> | null = null;
  private inFlightUsers = new Map<string, Promise<FoxenUserRecord | null>>();
  private inFlightPremium = new Map<string, Promise<boolean | null>>();
  private userEffectCache: Record<string, CachedUserEffectEntry> = {};
  private premiumCache: Record<string, CachedPremiumEntry> = {};

  constructor() {
    this.initRegistry();
    if (typeof window !== 'undefined') {
      this.setupActivityListeners();
      this.syncFromRemote(false);
    }
  }

  private setupActivityListeners() {
    const syncPlaybackState = () => {
      if (this.shouldAnimate()) {
        if (this.activeCanvases.size > 0 && !this.rafId && !this.loopTimerId) {
          this.startLoop();
        }
      } else {
        this.stopLoop();
      }
    };
    document.addEventListener('visibilitychange', syncPlaybackState);
    if (typeof MutationObserver !== 'undefined') {
      const obs = new MutationObserver(syncPlaybackState);
      obs.observe(document.documentElement, {
        attributes: true,
        attributeFilter: ['data-ui-mode'],
      });
    }
  }

  private shouldAnimate(): boolean {
    if (typeof document === 'undefined' || document.hidden) return false;
    const mode = document.documentElement.dataset.uiMode;
    if (mode === 'hidden' || mode === 'lite') return false;
    return true;
  }

  private stopLoop() {
    if (this.loopTimerId !== null) {
      clearTimeout(this.loopTimerId);
      this.loopTimerId = null;
    }
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
  }

  private readCacheMap<T>(storageKey: string): Record<string, T> {
    if (typeof window === 'undefined' || !window.localStorage) return {};
    try {
      const raw = window.localStorage.getItem(storageKey);
      if (!raw) return {};
      const parsed = JSON.parse(raw);
      return parsed && typeof parsed === 'object' ? parsed : {};
    } catch {
      return {};
    }
  }

  private writeCacheMap<T>(storageKey: string, map: Record<string, T>) {
    if (typeof window === 'undefined' || !window.localStorage) return;
    try {
      window.localStorage.setItem(storageKey, JSON.stringify(map));
    } catch {}
  }

  private writeRegistryKeys(
    target: Record<string, FoxenUserRecord>,
    record: FoxenUserRecord,
    ...identifiers: Array<string | number | null | undefined>
  ) {
    for (const rawId of identifiers) {
      if (rawId === undefined || rawId === null) continue;
      const candidate = String(rawId).trim();
      if (!candidate) continue;
      const low = candidate.toLowerCase();
      const clean = low.replace(/[\s_\-]+/g, '');
      target[candidate] = record;
      target[low] = record;
      target[clean] = record;
    }
  }

  private mergePublicProfilesIntoRegistry(data: any, target: Record<string, FoxenUserRecord>): number {
    if (!data || typeof data !== 'object') return 0;
    let count = 0;

    const processProfile = (rec: any) => {
      if (!rec || typeof rec !== 'object') return;
      const eff =
        rec.nickname_effect &&
        typeof rec.nickname_effect === 'object' &&
        'id' in rec.nickname_effect &&
        rec.nickname_effect.id
          ? (rec.nickname_effect as FoxenEffectConfig)
          : undefined;
      const emoji =
        typeof rec.custom_emoji === 'string' && rec.custom_emoji.trim()
          ? rec.custom_emoji.trim()
          : undefined;
      const isPrem = Boolean(rec.is_premium);
      if (!eff && !emoji && !isPrem) return;

      const userRec: FoxenUserRecord = {
        foxen_id: rec.foxen_id || undefined,
        fp_user_id: rec.fp_user_id || undefined,
        username: rec.fp_user || undefined,
        is_premium: isPrem,
        is_foxen_user: Boolean(rec.is_fp_verified || rec.is_premium || eff || emoji || rec.banner_url || rec.banner_id),
        ...(emoji ? { emoji } : {}),
        ...(eff ? { effect: eff } : {}),
      };
      this.writeRegistryKeys(target, userRec, rec.fp_user_id, rec.fp_user, rec.foxen_id);
      count++;
    };

    if (Array.isArray(data.profiles)) {
      for (const p of data.profiles) processProfile(p);
    }
    if (data.by_fp_id && typeof data.by_fp_id === 'object') {
      for (const p of Object.values<any>(data.by_fp_id)) processProfile(p);
    }
    if (data.by_username && typeof data.by_username === 'object') {
      for (const p of Object.values<any>(data.by_username)) processProfile(p);
    }
    return count;
  }

  private initRegistry() {
    const reg: Record<string, FoxenUserRecord> = {};
    // 1. Seed from bundled public_profiles.json first, then BUNDLED_REGISTRY overrides
    try {
      this.mergePublicProfilesIntoRegistry(rawProfiles, reg);
    } catch (_) {}
    Object.assign(reg, BUNDLED_REGISTRY);

    if (typeof window !== 'undefined' && window.localStorage) {
      try {
        window.localStorage.removeItem('noctilun_user_custom_effects_v2');
        window.localStorage.removeItem('noctilun_foxen_user_fx_cache_v1');
        window.localStorage.removeItem('noctilun_foxen_registry');
        window.localStorage.removeItem('noctilun_foxen_registry_ts');
        const tsRaw = window.localStorage.getItem(LS_REGISTRY_TS_KEY);
        if (tsRaw) {
          const parsedTs = Number(tsRaw);
          if (Number.isFinite(parsedTs)) this.lastSyncTime = parsedTs;
        }
        const raw = window.localStorage.getItem(LS_REGISTRY_KEY);
        if (raw) {
          const parsed = JSON.parse(raw);
          if (parsed && typeof parsed === 'object') {
            for (const [k, v] of Object.entries<any>(parsed)) {
              if (!v || typeof v !== 'object') continue;
              const prev = reg[k];
              reg[k] = {
                ...(prev || {}),
                ...v,
                effect: v.effect || prev?.effect,
                emoji: v.emoji || prev?.emoji,
              };
            }
          }
        }
        this.userEffectCache = this.readCacheMap<CachedUserEffectEntry>(LS_USER_EFFECTS_CACHE_KEY);
        this.premiumCache = this.readCacheMap<CachedPremiumEntry>(LS_PREMIUM_CACHE_KEY);

        // Hydrate cached per-user effects & premium status immediately for zero-flicker paint
        for (const [key, entry] of Object.entries(this.userEffectCache)) {
          const existing = reg[key];
          const hydrated: FoxenUserRecord = {
            ...(existing || {}),
            is_premium: Boolean(existing?.is_premium || entry.isPremiumFromApi),
            is_foxen_user: Boolean(
              existing?.is_foxen_user || entry.isFoxenUser || entry.isPremiumFromApi || entry.effect
            ),
            emoji: entry.emoji || existing?.emoji,
            ...(entry.effect
              ? { effect: entry.effect }
              : existing?.effect
              ? { effect: existing.effect }
              : {}),
          };
          reg[key] = hydrated;
        }

        for (const [idKey, pEntry] of Object.entries(this.premiumCache)) {
          const existing = reg[idKey];
          reg[idKey] = {
            ...(existing || {}),
            fp_user_id: existing?.fp_user_id || idKey,
            is_premium: pEntry.is_premium,
          };
        }
      } catch (_) {}
    }
    this.registry = reg;
  }

  public async syncFromRemote(force = false): Promise<void> {
    if (this.inFlightRegistry) return this.inFlightRegistry;
    const now = Date.now();
    if (!force && this.lastSyncTime && now - this.lastSyncTime < REGISTRY_TTL_MS) return;

    this.inFlightRegistry = (async () => {
      this.isSyncing = true;
      const nextReg: Record<string, FoxenUserRecord> = { ...this.registry };
      let updatedAny = false;

      // 1) Sync public_profiles.json (main + data) for effects & emojis
      let loadedMainProf = false;
      let loadedDataProf = false;
      for (const url of GITHUB_PUBLIC_PROFILES_URLS) {
        const isMain = url.includes('/main/') || url.includes('@main/');
        const isData = url.includes('/data/') || url.includes('@data/');
        if (isMain && loadedMainProf) continue;
        if (isData && loadedDataProf) continue;
        try {
          const fetchUrl = url.includes('raw.githubusercontent.com') ? `${url}?t=${now}` : url;
          const res = await fetch(fetchUrl, { cache: 'no-cache' });
          if (res.ok) {
            const data = await res.json();
            if (this.mergePublicProfilesIntoRegistry(data, nextReg) > 0) {
              updatedAny = true;
            }
            if (isMain) loadedMainProf = true;
            if (isData) loadedDataProf = true;
          }
        } catch (err) {
          console.debug('[FoxenEffects] Public profiles sync failed from', url, err);
        }
      }

      // 2) Sync effects.json (skip empty registries such as _count: 0 so fallback URLs run)
      for (const url of GITHUB_REGISTRY_URLS) {
        try {
          const fetchUrl = url.includes('raw.githubusercontent.com') ? `${url}?t=${now}` : url;
          const res = await fetch(fetchUrl, { cache: 'no-cache' });
          if (res.ok) {
            const data = await res.json();
            const reg = data.registry || data.users;
            if (reg && typeof reg === 'object' && Object.keys(reg).length > 0) {
              Object.entries(reg).forEach(([k, item]) => {
                const rec = item as FoxenUserRecord;
                if (rec && (rec.effect || rec.emoji || typeof rec.is_premium === 'boolean')) {
                  this.writeRegistryKeys(nextReg, rec, k, rec.username, rec.fp_user_id);
                }
              });
              updatedAny = true;
              break;
            }
          }
        } catch (err) {
          console.debug('[FoxenEffects] Sync failed from', url, err);
        }
      }

      if (updatedAny) {
        // Ensure BUNDLED_REGISTRY entries keep their effect if remote lacked them
        for (const [k, rec] of Object.entries(BUNDLED_REGISTRY)) {
          const cur = nextReg[k];
          nextReg[k] = {
            ...rec,
            ...(cur || {}),
            effect: cur?.effect || rec.effect,
            emoji: cur?.emoji || rec.emoji,
          };
        }
        this.registry = nextReg;
        this.lastSyncTime = Date.now();

        if (typeof window !== 'undefined' && window.localStorage) {
          try {
            window.localStorage.setItem(LS_REGISTRY_KEY, JSON.stringify(nextReg));
            window.localStorage.setItem(LS_REGISTRY_TS_KEY, String(this.lastSyncTime));
          } catch (_) {}
        }
      }
      this.isSyncing = false;
      this.inFlightRegistry = null;
    })();

    return this.inFlightRegistry;
  }

  public getEffect(identifier?: string | number | null): FoxenUserRecord | null {
    if (!identifier) return null;
    const raw = String(identifier).trim();
    if (!raw) return null;
    const low = raw.toLowerCase();
    const clean = low.replace(/[\s_\-]+/g, '');
    const strippedDate = low
      .replace(/\s+\d{1,4}[./\-:\s].*$/i, '')
      .replace(/\s+\d{1,2}\s+(янв|фев|мар|апр|май|мая|июн|июл|авг|сен|окт|ноя|дек).*$/i, '')
      .replace(/\s+\d{1,2}:\d{2}(:\d{2})?.*$/i, '')
      .trim();
    const cleanStripped = strippedDate.replace(/[\s_\-]+/g, '');
    const firstWord = low.split(/[\s,]+/)[0].replace(/[\s_\-]+/g, '');

    return (
      this.registry[clean] ||
      this.registry[cleanStripped] ||
      this.registry[low] ||
      this.registry[strippedDate] ||
      this.registry[firstWord] ||
      this.registry[raw] ||
      null
    );
  }

  public isPremium(identifier?: string | number | null): boolean {
    if (!identifier) return false;
    const raw = String(identifier).trim();
    const cachedPrem = this.premiumCache[raw.toLowerCase()] || this.premiumCache[raw];
    if (cachedPrem && Date.now() - cachedPrem.checkedAt < PREMIUM_REDIS_TTL_MS) {
      if (cachedPrem.is_premium) return true;
    }
    const rec = this.getEffect(identifier);
    return rec?.is_premium === true;
  }

  /**
   * Reads ONLY Premium subscription status from Upstash Redis (`sub:fp:{id}`).
   * Cached for 45 minutes (`PREMIUM_REDIS_TTL_MS`). Never writes to Redis.
   */
  private async checkPremiumFromRedis(userId: string, force = false): Promise<boolean | null> {
    const idClean = userId.trim();
    if (!idClean) return null;

    const cached = this.premiumCache[idClean];
    if (!force && cached && Date.now() - cached.checkedAt < PREMIUM_REDIS_TTL_MS) {
      return cached.is_premium;
    }

    const existingPromise = this.inFlightPremium.get(idClean);
    if (existingPromise) return existingPromise;

    const promise = (async (): Promise<boolean | null> => {
      try {
        const res = await fetch(`${UPSTASH_URL}/get/sub:fp:${encodeURIComponent(idClean)}`, {
          headers: { Authorization: `Bearer ${UPSTASH_READ_TOKEN}` },
          cache: 'no-store',
        });
        if (!res.ok) return cached ? cached.is_premium : null;
        const data = await res.json();
        let active = false;
        if (data?.result) {
          const parsed = typeof data.result === 'string' ? JSON.parse(data.result) : data.result;
          if (parsed?.is_lifetime === true) {
            active = true;
          } else if (parsed?.is_active || parsed?.is_premium) {
            const exp = parsed?.expires_at ? Date.parse(String(parsed.expires_at)) : NaN;
            active = Number.isNaN(exp) || exp > Date.now();
          }
        }
        this.premiumCache[idClean] = { is_premium: active, checkedAt: Date.now() };
        this.writeCacheMap(LS_PREMIUM_CACHE_KEY, this.premiumCache);
        return active;
      } catch (err) {
        console.debug('[FoxenEffects] Redis premium read failed:', err);
        return cached ? cached.is_premium : null;
      } finally {
        this.inFlightPremium.delete(idClean);
      }
    })();

    this.inFlightPremium.set(idClean, promise);
    return promise;
  }

  public async syncUserFromRemote(
    userId?: string | number | null,
    username?: string | null,
    force = false
  ): Promise<FoxenUserRecord | null> {
    const idRaw = userId ? String(userId).trim() : '';
    const nameRaw = username ? String(username).trim() : '';
    const cacheKey = (idRaw || nameRaw).toLowerCase();
    if (!cacheKey) return null;

    const now = Date.now();
    const cachedFx = this.userEffectCache[cacheKey] || (nameRaw ? this.userEffectCache[nameRaw.toLowerCase()] : undefined);
    const fxFresh = !force && cachedFx && now - cachedFx.checkedAt < USER_EFFECT_TTL_MS;

    const cachedPrem = idRaw ? this.premiumCache[idRaw] : undefined;
    const premFresh = !idRaw || (!force && cachedPrem && now - cachedPrem.checkedAt < PREMIUM_REDIS_TTL_MS);

    if (fxFresh && premFresh) {
      return this.getEffect(idRaw) || this.getEffect(nameRaw);
    }

    const inFlight = this.inFlightUsers.get(cacheKey);
    if (inFlight) return inFlight;

    const promise = (async (): Promise<FoxenUserRecord | null> => {
      try {
        let resolvedEffect: FoxenEffectConfig | undefined = cachedFx?.effect;
        let hasAuthoritativeApiEffect = Boolean(cachedFx?.hasAuthoritativeEffect);
        let resolvedEmoji: string | undefined = cachedFx?.emoji;
        let apiPremium = Boolean(cachedFx?.isPremiumFromApi);
        let hasFoxenProfile = Boolean(cachedFx?.isFoxenUser);

        // 1) CORS-free fetch of live nickname effect from api.foxen.site via Tauri Rust backend (60 min cache)
        const fetchEffectPromise = !fxFresh
          ? invoke<FoxenRemoteProfile>('foxen_fetch_user_profile', {
              userId: idRaw,
              username: nameRaw || null,
            })
              .then((prof) => {
                if (!prof) return;
                if (prof.is_premium) apiPremium = true;
                if (prof.emoji) resolvedEmoji = prof.emoji;
                if (prof.has_foxen_profile) hasFoxenProfile = true;
                if (
                  prof.nickname_effect &&
                  typeof prof.nickname_effect === 'object' &&
                  'id' in (prof.nickname_effect as Record<string, unknown>) &&
                  (prof.nickname_effect as Record<string, unknown>).id
                ) {
                  hasAuthoritativeApiEffect = true;
                  resolvedEffect = prof.nickname_effect as FoxenEffectConfig;
                }
                const entry: CachedUserEffectEntry = {
                  effect: resolvedEffect,
                  emoji: resolvedEmoji,
                  hasAuthoritativeEffect: hasAuthoritativeApiEffect,
                  isPremiumFromApi: apiPremium,
                  isFoxenUser: Boolean(hasFoxenProfile || apiPremium || resolvedEffect || resolvedEmoji),
                  checkedAt: Date.now(),
                };
                this.userEffectCache[cacheKey] = entry;
                if (idRaw) this.userEffectCache[idRaw.toLowerCase()] = entry;
                if (nameRaw) this.userEffectCache[nameRaw.toLowerCase()] = entry;
                this.writeCacheMap(LS_USER_EFFECTS_CACHE_KEY, this.userEffectCache);
              })
              .catch((err) => {
                console.debug('[FoxenEffects] Tauri foxen_fetch_user_profile failed:', err);
              })
          : Promise.resolve();

        // 2) Upstash Redis sub:fp:{id} STRICTLY read-only for Premium status (45 min cache)
        const fetchPremiumPromise = idRaw
          ? this.checkPremiumFromRedis(idRaw, force)
          : Promise.resolve<boolean | null>(null);

        const [, redisPremium] = await Promise.all([fetchEffectPromise, fetchPremiumPromise]);

        const existing = this.getEffect(idRaw) || this.getEffect(nameRaw);
        const resolvedPremium =
          redisPremium !== null
            ? Boolean(redisPremium || apiPremium)
            : Boolean(apiPremium || existing?.is_premium);
        const isFoxenUser = Boolean(
          hasFoxenProfile ||
            resolvedPremium ||
            resolvedEffect ||
            resolvedEmoji ||
            existing?.is_foxen_user ||
            existing?.effect ||
            existing?.is_premium
        );

        const merged: FoxenUserRecord = {
          ...(existing || {}),
          fp_user_id: idRaw || existing?.fp_user_id,
          username: nameRaw || existing?.username,
          is_premium: resolvedPremium,
          is_foxen_user: isFoxenUser,
          emoji:
            resolvedEmoji ||
            existing?.emoji ||
            (isFoxenUser ? 'https://cdn.foxen.site/preview/image/foxenlogo.png' : undefined),
          ...(resolvedEffect
            ? { effect: resolvedEffect }
            : existing?.effect
            ? { effect: existing.effect }
            : {}),
        };

        const nextReg = { ...this.registry };
        this.writeRegistryKeys(nextReg, merged, idRaw, nameRaw);
        this.registry = nextReg;
        return merged;
      } finally {
        this.inFlightUsers.delete(cacheKey);
      }
    })();

    this.inFlightUsers.set(cacheKey, promise);
    return promise;
  }

  public setEffectForUser(
    identifier: string | number,
    effectId: string,
    singleColor?: string,
    gradient?: string[],
    username?: string | null
  ) {
    const raw = String(identifier).trim();
    const low = raw.toLowerCase();
    const current = this.getEffect(low) || (username ? this.getEffect(username) : null);
    const nextEffect: FoxenEffectConfig = {
      id: effectId,
      colors: {
        single: singleColor || current?.effect?.colors?.single || '#ff0f15',
        gradient: gradient || current?.effect?.colors?.gradient || ['#f97316', '#cd8857', '#ffc9a2'],
      },
      updated_at: new Date().toISOString(),
    };
    const updated: FoxenUserRecord = {
      ...(current || {}),
      fp_user_id: current?.fp_user_id || raw,
      username: username || current?.username || raw,
      is_premium: Boolean(current?.is_premium),
      emoji: current?.emoji || 'https://cdn.foxen.site/preview/image/foxenlogo.png',
      effect: nextEffect,
    };
    const nextReg = { ...this.registry };
    this.writeRegistryKeys(nextReg, updated, raw, username);
    this.registry = nextReg;

    const entry: CachedUserEffectEntry = {
      effect: nextEffect,
      emoji: updated.emoji,
      hasAuthoritativeEffect: true,
      isPremiumFromApi: updated.is_premium,
      checkedAt: Date.now(),
    };
    if (low) this.userEffectCache[low] = entry;
    if (username?.trim()) this.userEffectCache[username.trim().toLowerCase()] = entry;
    this.writeCacheMap(LS_USER_EFFECTS_CACHE_KEY, this.userEffectCache);
  }

  public clearEffectForUser(identifier: string | number, username?: string | null) {
    const nextReg = { ...this.registry };
    const candidates = [String(identifier || '').trim(), username ? String(username).trim() : ''];
    for (const candidate of candidates) {
      if (!candidate) continue;
      const low = candidate.toLowerCase();
      const clean = low.replace(/[\s_\-]+/g, '');
      for (const k of [candidate, low, clean]) {
        const cur = nextReg[k];
        if (cur) {
          const { effect: _removed, ...rest } = cur;
          nextReg[k] = rest;
        }
      }
      const existing = this.userEffectCache[low];
      this.userEffectCache[low] = {
        emoji: existing?.emoji,
        hasAuthoritativeEffect: true,
        isPremiumFromApi: existing?.isPremiumFromApi,
        checkedAt: Date.now(),
      };
    }
    this.registry = nextReg;
    this.writeCacheMap(LS_USER_EFFECTS_CACHE_KEY, this.userEffectCache);
  }

  /**
   * Saves user's nickname effect to api.foxen.site via CORS-free Rust command.
   * Never writes anything to Redis (Redis is strictly read-only for Premium status).
   */
  public async saveNicknameEffect(
    identifier: string | number,
    username: string,
    effectConfig?: FoxenEffectConfig | null
  ): Promise<{ ok: boolean; error?: string }> {
    try {
      const rawId = String(identifier).trim();
      if (!rawId) return { ok: false, error: 'Не указан ID пользователя' };

      await invoke('foxen_save_nickname_effect', {
        fpUserId: rawId,
        username,
        effect: effectConfig ?? null,
      });

      console.log('[FoxenEffects] Nickname effect synchronized via Foxen API for', rawId);
      return { ok: true };
    } catch (err: any) {
      console.debug('[FoxenEffects] Nickname effect save error:', err);
      return {
        ok: false,
        error: String(err?.message || err || 'Не удалось подключиться к серверу сохранения Foxen'),
      };
    }
  }

  public registerCanvas(tickFn: (timestamp: number) => void): () => void {
    this.activeCanvases.add(tickFn);
    if (this.activeCanvases.size >= 1 && !this.rafId && !this.loopTimerId && this.shouldAnimate()) {
      this.startLoop();
    }
    return () => {
      this.activeCanvases.delete(tickFn);
      if (this.activeCanvases.size === 0) {
        this.stopLoop();
      }
    };
  }

  private startLoop() {
    if (this.rafId !== null) return;
    const FRAME_INTERVAL_MS = 45;
    let lastFrameTs = 0;

    const masterLoop = (timestamp: number) => {
      if (this.activeCanvases.size === 0 || !this.shouldAnimate()) {
        this.rafId = null;
        return;
      }
      if (lastFrameTs === 0 || timestamp - lastFrameTs >= FRAME_INTERVAL_MS) {
        lastFrameTs = timestamp;
        this.activeCanvases.forEach((tick) => {
          try {
            tick(timestamp);
          } catch (e) {
            console.error('[FoxenEffects] Canvas tick error:', e);
          }
        });
      }
      this.rafId = requestAnimationFrame(masterLoop);
    };

    this.rafId = requestAnimationFrame(masterLoop);
  }
}

export const foxenEffects = new FoxenEffectsService();
