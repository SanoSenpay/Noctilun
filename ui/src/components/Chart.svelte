<script lang="ts">
  import { uiMode } from '../lib/ui-mode.svelte';

  export interface DataPoint {
    label: string;
    value: number;
    orders?: number;
  }

  let {
    data = [
      { label: 'Пн', value: 18400, orders: 12 },
      { label: 'Вт', value: 34200, orders: 24 },
      { label: 'Ср', value: 28900, orders: 18 },
      { label: 'Чт', value: 49500, orders: 36 },
      { label: 'Пт', value: 78100, orders: 52 },
      { label: 'Сб', value: 112400, orders: 74 },
      { label: 'Вс', value: 124860, orders: 89 },
    ],
    height = 200,
    showHarmonics = false,
    showGrid = true,
  }: {
    data?: DataPoint[];
    height?: number;
    showHarmonics?: boolean;
    showGrid?: boolean;
  } = $props();

  let containerWidth = $state(640);
  const width = $derived(containerWidth > 100 ? containerWidth : 640);
  const paddingX = 40;
  const paddingTop = 20;
  const paddingBottom = 28;

  const validData = $derived(
    data.length > 0
      ? data
      : [
          { label: 'Пн', value: 0 },
          { label: 'Вт', value: 0 },
        ]
  );

  const rawMax = $derived(Math.max(...validData.map((d) => d.value), 0));
  const isAllZero = $derived(rawMax === 0);
  const maxValue = $derived(isAllZero ? 100 : rawMax);
  const effectiveMax = $derived(Math.ceil(maxValue * 1.15));

  // Compute smooth spline coordinates
  function getPoints(multiplier = 1.0, offsetRatio = 0) {
    const chartHeight = height - paddingTop - paddingBottom;
    return validData.map((d, i) => {
      const x = paddingX + (i / Math.max(validData.length - 1, 1)) * (width - paddingX * 2);
      const scaledVal = d.value * multiplier;
      const y = isAllZero
        ? height - paddingBottom
        : height - paddingBottom - (scaledVal / effectiveMax) * chartHeight + offsetRatio * 20;
      return { x, y: Math.max(paddingTop, Math.min(height - paddingBottom, y)), ...d };
    });
  }

  // Smooth Catmull-Rom to Cubic Bezier curve algorithm
  function generateSmoothPath(pts: { x: number; y: number }[]): string {
    if (pts.length === 0) return '';
    if (pts.length === 1) return `M ${pts[0].x} ${pts[0].y}`;

    let path = `M ${pts[0].x} ${pts[0].y}`;

    for (let i = 0; i < pts.length - 1; i++) {
      const p0 = pts[Math.max(i - 1, 0)];
      const p1 = pts[i];
      const p2 = pts[i + 1];
      const p3 = pts[Math.min(i + 2, pts.length - 1)];

      const cp1x = p1.x + (p2.x - p0.x) / 6;
      const cp1y = p1.y + (p2.y - p0.y) / 6;

      const cp2x = p2.x - (p3.x - p1.x) / 6;
      const cp2y = p2.y - (p3.y - p1.y) / 6;

      path += ` C ${cp1x} ${cp1y}, ${cp2x} ${cp2y}, ${p2.x} ${p2.y}`;
    }

    return path;
  }

  // Single Genuine Series (macOS Accent)
  const primaryPoints = $derived(getPoints(1.0));
  const primaryPath = $derived(generateSmoothPath(primaryPoints));

  // Area under primary series
  const primaryArea = $derived(
    primaryPoints.length === 0
      ? ''
      : `${primaryPath} L ${primaryPoints[primaryPoints.length - 1].x} ${height - paddingBottom} L ${primaryPoints[0].x} ${height - paddingBottom} Z`
  );

  // Interactive Hover
  let hoveredIndex = $state<number | null>(null);

  const activePoint = $derived(
    hoveredIndex !== null && primaryPoints[hoveredIndex]
      ? primaryPoints[hoveredIndex]
      : null
  );

  function handleMouseMove(e: MouseEvent) {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const relativeX = ((e.clientX - rect.left) / rect.width) * width;

    let closestIdx = 0;
    let minDiff = Infinity;

    primaryPoints.forEach((p, idx) => {
      const diff = Math.abs(p.x - relativeX);
      if (diff < minDiff) {
        minDiff = diff;
        closestIdx = idx;
      }
    });

    hoveredIndex = closestIdx;
  }

  function handleMouseLeave() {
    hoveredIndex = null;
  }

  function formatK(val: number): string {
    if (val >= 1000000) return `${(val / 1000000).toFixed(1)}M`;
    if (val >= 1000) return `${Math.round(val / 1000)}k`;
    return String(val);
  }
</script>

<div
  class="chart-wrapper"
  style="height: {height}px;"
  bind:clientWidth={containerWidth}
  onmousemove={handleMouseMove}
  onmouseleave={handleMouseLeave}
  role="region"
  aria-label="График динамики продаж"
>
  <svg
    viewBox="0 0 {width} {height}"
    class="chart-svg"
  >
    <defs>
      <linearGradient id="seriesAreaGrad" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="var(--color-accent)" stop-opacity="0.12" />
        <stop offset="100%" stop-color="var(--color-accent)" stop-opacity="0" />
      </linearGradient>
    </defs>

    {#if showGrid}
      {#if !isAllZero}
        <!-- Horizontal subtle grid hairlines -->
        {#each [0.25, 0.5, 0.75, 1.0] as ratio}
          {@const y = height - paddingBottom - ratio * (height - paddingTop - paddingBottom)}
          <line
            x1={paddingX}
            y1={y}
            x2={width - paddingX}
            y2={y}
            class="grid-hairline"
          />
          <!-- Y-axis scale value -->
          <text
            x={paddingX - 8}
            y={y + 3.5}
            class="axis-label-y"
            text-anchor="end"
          >
            {formatK(effectiveMax * ratio)}
          </text>
        {/each}
      {/if}

      <!-- Baseline 0 -->
      <line
        x1={paddingX}
        y1={height - paddingBottom}
        x2={width - paddingX}
        y2={height - paddingBottom}
        class="grid-baseline"
      />
      <text
        x={paddingX - 8}
        y={height - paddingBottom + 3.5}
        class="axis-label-y"
        text-anchor="end"
      >
        0
      </text>
    {/if}

    <!-- Primary Series Area Fill (Active only) -->
    {#if uiMode.isActive}
      <path d={primaryArea} fill="url(#seriesAreaGrad)" />
    {/if}

    <!-- Primary Series Clean Stroke -->
    <path
      d={primaryPath}
      fill="none"
      stroke="var(--color-accent)"
      stroke-width="2"
      stroke-linecap="round"
      stroke-linejoin="round"
    />

    <!-- X-axis Labels -->
    {#each primaryPoints as p}
      <text
        x={p.x}
        y={height - 10}
        class="axis-label-x"
        text-anchor="middle"
      >
        {p.label}
      </text>
    {/each}

    <!-- Hover Crosshair and Dot -->
    {#if activePoint}
      <!-- Vertical hairline -->
      <line
        x1={activePoint.x}
        y1={paddingTop}
        x2={activePoint.x}
        y2={height - paddingBottom}
        class="crosshair-line"
      />

      <!-- Calm double dot (no looping pulseRing or colored halo) -->
      <circle
        cx={activePoint.x}
        cy={activePoint.y}
        r="5"
        fill="var(--color-accent)"
        opacity="0.3"
      />
      <circle
        cx={activePoint.x}
        cy={activePoint.y}
        r="3"
        fill="var(--bg-window)"
        stroke="var(--color-accent)"
        stroke-width="2"
      />
    {/if}
  </svg>

  <!-- Interactive Floating Tooltip -->
  {#if activePoint}
    <div
      class="chart-tooltip"
      style="left: {(activePoint.x / width) * 100}%; top: {Math.max(10, activePoint.y - 42)}px;"
    >
      <div class="tooltip-header">
        <span class="tooltip-day">{activePoint.label}</span>
        {#if activePoint.orders !== undefined}
          <span class="tooltip-orders">{activePoint.orders} заказ.</span>
        {/if}
      </div>
      <div class="tooltip-val">
        {activePoint.value.toLocaleString('ru-RU')} ₽
      </div>
    </div>
  {/if}

  {#if isAllZero}
    <div class="empty-chart-notice">
      <span>Нет продаж за выбранный период</span>
    </div>
  {/if}
</div>

<style>
  .empty-chart-notice {
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -60%);
    font-size: 13px;
    font-weight: 500;
    color: var(--text-muted);
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    padding: 6px 14px;
    border-radius: 8px;
    pointer-events: none;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.08);
  }

  .chart-wrapper {
    width: 100%;
    position: relative;
    user-select: none;
    cursor: crosshair;
  }

  .chart-svg {
    width: 100%;
    height: 100%;
    overflow: visible;
  }

  .grid-hairline {
    stroke: var(--border-subtle);
    stroke-width: 1;
    stroke-dasharray: 2 4;
  }

  .grid-baseline {
    stroke: var(--border-divider);
    stroke-width: 1;
  }

  .axis-label-y {
    fill: var(--text-tertiary);
    font-size: 10px;
    font-family: var(--font-mono);
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }

  .axis-label-x {
    fill: var(--text-secondary);
    font-size: 11px;
    font-weight: 500;
  }

  .crosshair-line {
    stroke: var(--color-accent);
    stroke-width: 1;
    stroke-dasharray: 2 4;
    opacity: 0.4;
    pointer-events: none;
  }

  .chart-tooltip {
    position: absolute;
    transform: translate(-50%, -100%);
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    box-shadow: var(--shadow-popup);
    padding: 8px 12px;
    border-radius: var(--radius-sm);
    pointer-events: none;
    z-index: 20;
    white-space: nowrap;
    display: flex;
    flex-direction: column;
    gap: 2px;
    animation: tooltipFade var(--duration-fast) var(--anim-ease);
  }

  @keyframes tooltipFade {
    from {
      opacity: 0;
      transform: translate(-50%, -90%);
    }
    to {
      opacity: 1;
      transform: translate(-50%, -100%);
    }
  }

  .tooltip-header {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
  }

  .tooltip-day {
    color: var(--text-secondary);
    font-weight: 500;
  }

  .tooltip-orders {
    color: var(--text-tertiary);
    font-variant-numeric: tabular-nums;
  }

  .tooltip-val {
    font-size: 13px;
    font-weight: 500;
    color: var(--color-accent-text);
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
  }
</style>
