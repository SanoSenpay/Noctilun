<!-- ui/src/components/FoxenNickname.svelte -->
<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import {
    foxenEffects,
    FOXEN_EFFECT_RENDERERS,
    type FoxenUserRecord,
  } from '../lib/foxenEffects.svelte';
  import foxenLogoLocal from '../assets/foxenlogo.png';

  interface Props {
    name: string;
    userId?: string | number | null;
    class?: string;
    style?: string;
    showBadge?: boolean;
    animate?: boolean;
    effectId?: string;
    effectColor?: string;
    effectGradient?: string[];
  }

  let {
    name,
    userId = null,
    class: className = '',
    style = '',
    showBadge = true,
    animate = true,
    effectId = undefined,
    effectColor = undefined,
    effectGradient = undefined,
  }: Props = $props();

  let wrapEl = $state<HTMLElement | null>(null);
  let measurerEl = $state<HTMLElement | null>(null);
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let ctx = $state<CanvasRenderingContext2D | null>(null);
  let isMeasured = $state(false);
  let isVisible = $state(true);

  let cleanName = $derived(
    (name || '')
      .trim()
      .replace(/\s+\d{1,4}[./\-:\s].*$/i, '')
      .replace(/\s+\d{1,2}\s+(янв|фев|мар|апр|май|мая|июн|июл|авг|сен|окт|ноя|дек).*$/i, '')
      .replace(/\s+\d{1,2}:\d{2}(:\d{2})?.*$/i, '')
      .trim()
  );

  let existingUserRec = $derived(
    (userId ? foxenEffects.getEffect(userId) : null) ||
    (cleanName ? foxenEffects.getEffect(cleanName) : null) ||
    (name ? foxenEffects.getEffect(name) : null)
  );

  let record = $derived<FoxenUserRecord | null>(
    effectId === 'none'
      ? null
      : effectId
      ? {
          is_premium: true,
          emoji: showBadge
            ? (existingUserRec?.emoji || 'https://cdn.foxen.site/preview/image/foxenlogo.png')
            : undefined,
          effect: {
            id: effectId,
            colors: {
              single: effectColor || existingUserRec?.effect?.colors?.single || '#ff0f15',
              gradient:
                effectGradient ||
                existingUserRec?.effect?.colors?.gradient ||
                ['#f97316', '#cd8857', '#ffc9a2'],
            },
          },
        }
      : existingUserRec
  );

  const fallbackStyle = $derived.by(() => {
    if (!record?.effect?.colors?.single) return '';
    return `color: ${record.effect.colors.single}; font-weight: 700;`;
  });

  let unregisterLoop: (() => void) | null = null;
  const fxState: Record<string, unknown> = {};
  let currentFont = '';
  let canvasW = 0;
  let canvasH = 0;
  const padX = 24;
  const padY = 14;

  function isImageEmoji(val?: string): boolean {
    if (!val) return false;
    return (
      val.startsWith('http://') ||
      val.startsWith('https://') ||
      val.startsWith('/') ||
      val.includes('foxen') ||
      val.endsWith('.png') ||
      val.endsWith('.webp') ||
      val.endsWith('.svg')
    );
  }

  function measure() {
    if (!measurerEl || !canvasEl || !record?.effect) return;

    const rect = measurerEl.getBoundingClientRect();
    const computed = window.getComputedStyle(measurerEl);

    const fontSize = parseFloat(computed.fontSize) || 15;
    const fontWeight = computed.fontWeight || '700';
    const fontFamily =
      computed.fontFamily ||
      'Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif';

    const dpr = Math.min(window.devicePixelRatio || 1, 1.5);

    const textW = Math.max(12, Math.round(rect.width || (name.length * fontSize * 0.65)));
    const textH = Math.max(12, Math.round(rect.height || (fontSize * 1.35)));

    canvasW = textW + padX * 2;
    canvasH = textH + padY * 2;

    currentFont = `${fontWeight} ${Math.round(fontSize)}px ${fontFamily}`;

    canvasEl.width = Math.round(canvasW * dpr);
    canvasEl.height = Math.round(canvasH * dpr);
    canvasEl.style.width = `${canvasW}px`;
    canvasEl.style.height = `${canvasH}px`;
    canvasEl.style.position = 'absolute';
    canvasEl.style.top = `-${padY}px`;
    canvasEl.style.left = `-${padX}px`;

    ctx = canvasEl.getContext('2d', { alpha: true });
    if (ctx) {
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      isMeasured = true;
    }
  }

  function tick(timestamp: number) {
    if (!ctx || !record?.effect || !name || canvasW <= 0 || canvasH <= 0) return;

    const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const renderer = FOXEN_EFFECT_RENDERERS[record.effect.id];
    if (renderer) {
      renderer(
        ctx,
        canvasW,
        canvasH,
        timestamp,
        fxState,
        name,
        record.effect.colors,
        currentFont
      );
    }
  }

  $effect(() => {
    const el = wrapEl;
    if (!el || typeof IntersectionObserver === 'undefined') {
      isVisible = true;
      return;
    }
    const obs = new IntersectionObserver(
      (entries) => {
        if (entries.length > 0) {
          isVisible = entries.some((entry) => entry.isIntersecting);
        }
      },
      { rootMargin: '80px', threshold: 0 }
    );
    obs.observe(el);
    return () => obs.disconnect();
  });

  $effect(() => {
    // Re-measure when effect, name, or element changes; only tick animation while visible & animate=true
    const eff = record?.effect;
    const mEl = measurerEl;
    const cEl = canvasEl;
    const visible = isVisible;
    const shouldRunAnim = animate && visible;
    const _nick = name;

    if (eff && mEl && cEl) {
      const staticTs = 1800;
      measure();
      tick(shouldRunAnim ? performance.now() : staticTs);
      requestAnimationFrame(() => {
        if (measurerEl && canvasEl && record?.effect) {
          measure();
          tick(shouldRunAnim ? performance.now() : staticTs);
        }
      });

      if (shouldRunAnim && !unregisterLoop) {
        unregisterLoop = foxenEffects.registerCanvas(tick);
      } else if (!shouldRunAnim && unregisterLoop) {
        unregisterLoop();
        unregisterLoop = null;
      }

      let ro: ResizeObserver | null = null;
      if (typeof ResizeObserver !== 'undefined') {
        ro = new ResizeObserver(() => {
          measure();
          tick(shouldRunAnim ? performance.now() : staticTs);
        });
        ro.observe(mEl);
      }

      return () => {
        if (ro) ro.disconnect();
      };
    } else {
      isMeasured = false;
      if (unregisterLoop) {
        unregisterLoop();
        unregisterLoop = null;
      }
    }
  });

  onMount(() => {
    if (record?.effect && canvasEl && measurerEl) {
      measure();
      if (animate && isVisible && !unregisterLoop) {
        unregisterLoop = foxenEffects.registerCanvas(tick);
      }
      tick(animate ? performance.now() : 1800);
    }
  });

  onDestroy(() => {
    if (unregisterLoop) {
      unregisterLoop();
      unregisterLoop = null;
    }
  });
</script>

{#if !record || !record.effect}
  <span bind:this={wrapEl} class="plain-nickname {className}" {style}>
    {name}
    {#if showBadge && record?.emoji}
      {#if isImageEmoji(record.emoji)}
        <img
          src={foxenLogoLocal}
          alt="Foxen"
          class="foxen-badge-img"
          title="Foxen Premium"
        />
      {:else}
        <span class="foxen-badge-emoji" title="Foxen Premium">{record.emoji}</span>
      {/if}
    {/if}
  </span>
{:else}
  <span bind:this={wrapEl} class="foxen-nick-wrap {className}" {style}>
    <span class="foxen-text-host">
      <span
        class="foxen-text-measurer"
        class:is-hidden={isMeasured}
        bind:this={measurerEl}
        style={fallbackStyle}
      >
        {name}
      </span>
      <canvas bind:this={canvasEl} class="foxen-overlay-canvas"></canvas>
    </span>

    {#if showBadge && record.emoji}
      {#if isImageEmoji(record.emoji)}
        <img
          src={foxenLogoLocal}
          alt="Foxen"
          class="foxen-badge-img"
          title="Foxen Premium"
        />
      {:else}
        <span class="foxen-badge-emoji" title="Foxen Premium">{record.emoji}</span>
      {/if}
    {/if}
  </span>
{/if}

<style>
  .plain-nickname {
    display: inline-flex;
    align-items: center;
    vertical-align: baseline;
    font-weight: inherit;
    line-height: inherit;
    color: inherit;
  }

  .foxen-nick-wrap {
    display: inline-flex;
    align-items: center;
    position: relative;
    vertical-align: baseline;
    font-weight: inherit;
    line-height: inherit;
  }

  .foxen-text-host {
    position: relative;
    display: inline-block;
    vertical-align: baseline;
    line-height: inherit;
  }

  .foxen-text-measurer {
    display: inline-block;
    vertical-align: baseline;
    color: inherit;
    user-select: text;
    pointer-events: auto;
    line-height: inherit;
    font-weight: inherit;
  }

  .foxen-text-measurer.is-hidden {
    opacity: 0 !important;
    visibility: hidden !important;
  }

  .foxen-overlay-canvas {
    position: absolute;
    top: 0;
    left: 0;
    pointer-events: none;
    z-index: 2;
  }

  .foxen-badge-img {
    display: inline-block;
    width: 1.45em;
    height: 1.45em;
    min-width: 1.45em;
    min-height: 1.45em;
    vertical-align: middle;
    position: relative;
    top: -2px;
    margin-left: 6px;
    margin-right: 3px;
    object-fit: contain;
    border-radius: 4px;
    filter: drop-shadow(0 2px 5px rgba(0, 0, 0, 0.5));
    transition: transform 0.2s cubic-bezier(0.34, 1.56, 0.64, 1);
    cursor: pointer;
    flex-shrink: 0;
  }

  .foxen-badge-img:hover {
    transform: scale(1.25) rotate(5deg);
  }

  .foxen-badge-emoji {
    display: inline-block;
    font-size: 1.35em;
    line-height: 1;
    vertical-align: middle;
    position: relative;
    top: -2px;
    margin-left: 6px;
    margin-right: 3px;
    filter: drop-shadow(0 2px 5px rgba(0, 0, 0, 0.5));
    transition: transform 0.2s cubic-bezier(0.34, 1.56, 0.64, 1);
    cursor: pointer;
    flex-shrink: 0;
  }

  .foxen-badge-emoji:hover {
    transform: scale(1.25) rotate(5deg);
  }
</style>
