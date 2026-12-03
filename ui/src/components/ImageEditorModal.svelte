<script lang="ts">
  import {
    Crop,
    Pencil,
    ArrowUpRight,
    Square,
    EyeOff,
    Type,
    Undo2,
    Redo2,
    RotateCcw,
    Check,
    X,
    Palette
  } from '@lucide/svelte';

  interface Props {
    isOpen: boolean;
    imageUrl: string;
    imageName: string;
    onSave: (result: { dataUrl: string; bytes: Uint8Array; name: string }) => void;
    onClose: () => void;
  }

  let { isOpen, imageUrl, imageName, onSave, onClose }: Props = $props();

  type Tool = 'brush' | 'arrow' | 'rect' | 'blur' | 'text' | 'crop';

  let currentTool = $state<Tool>('brush');
  let strokeColor = $state('#ef4444');
  let strokeWidth = $state(4);
  let fontSize = $state(20);
  let textInput = $state('');
  let isAddingText = $state(false);
  let textPosition = $state<{ x: number; y: number } | null>(null);

  let canvasRef = $state<HTMLCanvasElement | null>(null);
  let isDrawing = $state(false);
  let startX = $state(0);
  let startY = $state(0);

  // Undo/Redo history of ImageData
  let historyStack = $state<ImageData[]>([]);
  let redoStack = $state<ImageData[]>([]);

  // Crop Box state
  let isCropping = $state(false);
  let cropStart = $state<{ x: number; y: number } | null>(null);
  let cropEnd = $state<{ x: number; y: number } | null>(null);

  const colors = [
    '#ef4444', // Red
    '#f59e0b', // Amber/Yellow
    '#10b981', // Green
    '#3b82f6', // Blue
    '#8b5cf6', // Violet
    '#ffffff', // White
    '#0f172a', // Dark
  ];

  const strokeWidths = [2, 4, 8, 14];

  let originalImage = $state<HTMLImageElement | null>(null);

  function pushHistory() {
    if (!canvasRef) return;
    const ctx = canvasRef.getContext('2d');
    if (!ctx) return;
    const snapshot = ctx.getImageData(0, 0, canvasRef.width, canvasRef.height);
    historyStack.push(snapshot);
    if (historyStack.length > 25) {
      historyStack.shift();
    }
    redoStack = [];
  }

  function handleUndo() {
    if (historyStack.length === 0 || !canvasRef) return;
    const ctx = canvasRef.getContext('2d');
    if (!ctx) return;

    const currentSnapshot = ctx.getImageData(0, 0, canvasRef.width, canvasRef.height);
    redoStack.push(currentSnapshot);

    const prevSnapshot = historyStack.pop()!;
    canvasRef.width = prevSnapshot.width;
    canvasRef.height = prevSnapshot.height;
    ctx.putImageData(prevSnapshot, 0, 0);
  }

  function handleRedo() {
    if (redoStack.length === 0 || !canvasRef) return;
    const ctx = canvasRef.getContext('2d');
    if (!ctx) return;

    const currentSnapshot = ctx.getImageData(0, 0, canvasRef.width, canvasRef.height);
    historyStack.push(currentSnapshot);

    const nextSnapshot = redoStack.pop()!;
    canvasRef.width = nextSnapshot.width;
    canvasRef.height = nextSnapshot.height;
    ctx.putImageData(nextSnapshot, 0, 0);
  }

  function handleReset() {
    if (!originalImage || !canvasRef) return;
    const ctx = canvasRef.getContext('2d');
    if (!ctx) return;

    pushHistory();
    canvasRef.width = originalImage.naturalWidth;
    canvasRef.height = originalImage.naturalHeight;
    ctx.drawImage(originalImage, 0, 0);
    isCropping = false;
    cropStart = null;
    cropEnd = null;
  }

  function initCanvas() {
    if (!imageUrl || !canvasRef) return;
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.onload = () => {
      originalImage = img;
      if (!canvasRef) return;
      canvasRef.width = img.naturalWidth;
      canvasRef.height = img.naturalHeight;
      const ctx = canvasRef.getContext('2d', { willReadFrequently: true });
      if (ctx) {
        ctx.drawImage(img, 0, 0);
        historyStack = [];
        redoStack = [];
      }
    };
    img.src = imageUrl;
  }

  $effect(() => {
    if (isOpen && imageUrl) {
      setTimeout(initCanvas, 50);
    }
  });

  function getCanvasCoords(e: MouseEvent): { x: number; y: number } {
    if (!canvasRef) return { x: 0, y: 0 };
    const rect = canvasRef.getBoundingClientRect();
    const scaleX = canvasRef.width / rect.width;
    const scaleY = canvasRef.height / rect.height;
    return {
      x: (e.clientX - rect.left) * scaleX,
      y: (e.clientY - rect.top) * scaleY,
    };
  }

  let dragSnapshot: ImageData | null = null;

  function onMouseDown(e: MouseEvent) {
    if (!canvasRef) return;
    const ctx = canvasRef.getContext('2d');
    if (!ctx) return;

    const coords = getCanvasCoords(e);
    startX = coords.x;
    startY = coords.y;

    if (currentTool === 'text') {
      textPosition = { x: coords.x, y: coords.y };
      isAddingText = true;
      return;
    }

    if (currentTool === 'crop') {
      isCropping = true;
      cropStart = { x: coords.x, y: coords.y };
      cropEnd = { x: coords.x, y: coords.y };
      return;
    }

    pushHistory();
    isDrawing = true;
    dragSnapshot = ctx.getImageData(0, 0, canvasRef.width, canvasRef.height);

    if (currentTool === 'brush') {
      ctx.beginPath();
      ctx.moveTo(startX, startY);
      ctx.strokeStyle = strokeColor;
      ctx.lineWidth = strokeWidth;
      ctx.lineCap = 'round';
      ctx.lineJoin = 'round';
    }
  }

  function onMouseMove(e: MouseEvent) {
    if (!canvasRef) return;
    const ctx = canvasRef.getContext('2d');
    if (!ctx) return;

    const coords = getCanvasCoords(e);

    if (isCropping && currentTool === 'crop') {
      cropEnd = { x: coords.x, y: coords.y };
      return;
    }

    if (!isDrawing) return;

    if (currentTool === 'brush') {
      ctx.lineTo(coords.x, coords.y);
      ctx.stroke();
    } else if (dragSnapshot) {
      // Restore before previewing shape
      ctx.putImageData(dragSnapshot, 0, 0);

      if (currentTool === 'rect') {
        ctx.strokeStyle = strokeColor;
        ctx.lineWidth = strokeWidth;
        const w = coords.x - startX;
        const h = coords.y - startY;
        ctx.strokeRect(startX, startY, w, h);
      } else if (currentTool === 'arrow') {
        drawArrow(ctx, startX, startY, coords.x, coords.y, strokeColor, strokeWidth);
      } else if (currentTool === 'blur') {
        drawBlurPreview(ctx, startX, startY, coords.x - startX, coords.y - startY);
      }
    }
  }

  function onMouseUp(e: MouseEvent) {
    if (isCropping && currentTool === 'crop') {
      const coords = getCanvasCoords(e);
      cropEnd = { x: coords.x, y: coords.y };
      return;
    }

    if (!isDrawing || !canvasRef) return;
    const ctx = canvasRef.getContext('2d');
    if (!ctx) return;

    const coords = getCanvasCoords(e);

    if (currentTool === 'blur') {
      if (dragSnapshot) ctx.putImageData(dragSnapshot, 0, 0);
      applyBlurRedaction(ctx, startX, startY, coords.x - startX, coords.y - startY);
    } else if (currentTool === 'arrow' && dragSnapshot) {
      ctx.putImageData(dragSnapshot, 0, 0);
      drawArrow(ctx, startX, startY, coords.x, coords.y, strokeColor, strokeWidth);
    } else if (currentTool === 'rect' && dragSnapshot) {
      ctx.putImageData(dragSnapshot, 0, 0);
      ctx.strokeStyle = strokeColor;
      ctx.lineWidth = strokeWidth;
      ctx.strokeRect(startX, startY, coords.x - startX, coords.y - startY);
    }

    isDrawing = false;
    dragSnapshot = null;
  }

  function drawArrow(
    ctx: CanvasRenderingContext2D,
    fromX: number,
    fromY: number,
    toX: number,
    toY: number,
    color: string,
    width: number
  ) {
    const headLen = Math.max(width * 3.5, 12);
    const angle = Math.atan2(toY - fromY, toX - fromX);

    ctx.save();
    ctx.strokeStyle = color;
    ctx.fillStyle = color;
    ctx.lineWidth = width;
    ctx.lineCap = 'round';

    // Main line
    ctx.beginPath();
    ctx.moveTo(fromX, fromY);
    ctx.lineTo(toX, toY);
    ctx.stroke();

    // Arrowhead
    ctx.beginPath();
    ctx.moveTo(toX, toY);
    ctx.lineTo(
      toX - headLen * Math.cos(angle - Math.PI / 6),
      toY - headLen * Math.sin(angle - Math.PI / 6)
    );
    ctx.lineTo(
      toX - headLen * Math.cos(angle + Math.PI / 6),
      toY - headLen * Math.sin(angle + Math.PI / 6)
    );
    ctx.closePath();
    ctx.fill();
    ctx.restore();
  }

  function drawBlurPreview(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number) {
    ctx.save();
    ctx.fillStyle = 'rgba(0, 0, 0, 0.45)';
    ctx.fillRect(x, y, w, h);
    ctx.strokeStyle = '#38bdf8';
    ctx.lineWidth = 1.5;
    ctx.setLineDash([4, 4]);
    ctx.strokeRect(x, y, w, h);
    ctx.restore();
  }

  function applyBlurRedaction(
    ctx: CanvasRenderingContext2D,
    rawX: number,
    rawY: number,
    rawW: number,
    rawH: number
  ) {
    if (!canvasRef) return;
    const x = Math.max(0, Math.floor(Math.min(rawX, rawX + rawW)));
    const y = Math.max(0, Math.floor(Math.min(rawY, rawY + rawH)));
    const w = Math.min(canvasRef.width - x, Math.abs(Math.floor(rawW)));
    const h = Math.min(canvasRef.height - y, Math.abs(Math.floor(rawH)));

    if (w < 4 || h < 4) return;

    // Pixelate redaction effect (frost/mosaic block filter)
    const blockSize = Math.max(6, Math.floor(Math.min(w, h) / 10));
    const imgData = ctx.getImageData(x, y, w, h);
    const data = imgData.data;

    for (let py = 0; py < h; py += blockSize) {
      for (let px = 0; px < w; px += blockSize) {
        let r = 0, g = 0, b = 0, count = 0;
        for (let dy = 0; dy < blockSize && py + dy < h; dy++) {
          for (let dx = 0; dx < blockSize && px + dx < w; dx++) {
            const idx = ((py + dy) * w + (px + dx)) * 4;
            r += data[idx];
            g += data[idx + 1];
            b += data[idx + 2];
            count++;
          }
        }
        r = Math.floor(r / count);
        g = Math.floor(g / count);
        b = Math.floor(b / count);

        for (let dy = 0; dy < blockSize && py + dy < h; dy++) {
          for (let dx = 0; dx < blockSize && px + dx < w; dx++) {
            const idx = ((py + dy) * w + (px + dx)) * 4;
            data[idx] = r;
            data[idx + 1] = g;
            data[idx + 2] = b;
          }
        }
      }
    }
    ctx.putImageData(imgData, x, y);
  }

  function applyText() {
    if (!canvasRef || !textPosition || !textInput.trim()) {
      isAddingText = false;
      textInput = '';
      return;
    }
    const ctx = canvasRef.getContext('2d');
    if (!ctx) return;

    pushHistory();
    ctx.save();
    ctx.font = `bold ${fontSize}px sans-serif`;
    ctx.fillStyle = strokeColor;
    ctx.shadowColor = 'rgba(0, 0, 0, 0.85)';
    ctx.shadowBlur = 4;
    ctx.fillText(textInput.trim(), textPosition.x, textPosition.y);
    ctx.restore();

    isAddingText = false;
    textInput = '';
    textPosition = null;
  }

  function applyCrop() {
    if (!canvasRef || !cropStart || !cropEnd) return;
    const ctx = canvasRef.getContext('2d');
    if (!ctx) return;

    const x = Math.max(0, Math.floor(Math.min(cropStart.x, cropEnd.x)));
    const y = Math.max(0, Math.floor(Math.min(cropStart.y, cropEnd.y)));
    const w = Math.min(canvasRef.width - x, Math.abs(Math.floor(cropEnd.x - cropStart.x)));
    const h = Math.min(canvasRef.height - y, Math.abs(Math.floor(cropEnd.y - cropStart.y)));

    if (w < 10 || h < 10) {
      isCropping = false;
      return;
    }

    pushHistory();
    const croppedData = ctx.getImageData(x, y, w, h);
    canvasRef.width = w;
    canvasRef.height = h;
    ctx.putImageData(croppedData, 0, 0);

    isCropping = false;
    cropStart = null;
    cropEnd = null;
    currentTool = 'brush';
  }

  function cancelCrop() {
    isCropping = false;
    cropStart = null;
    cropEnd = null;
  }

  async function handleSave() {
    if (!canvasRef) return;
    const dataUrl = canvasRef.toDataURL('image/png');

    // Convert dataURL to Uint8Array
    const base64 = dataUrl.split(',')[1];
    const binary = atob(base64);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) {
      bytes[i] = binary.charCodeAt(i);
    }

    onSave({
      dataUrl,
      bytes,
      name: imageName || 'edited_screenshot.png',
    });
    onClose();
  }

  function handleKeydown(e: KeyboardEvent) {
    if (!isOpen) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey) {
        handleRedo();
      } else {
        handleUndo();
      }
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'y') {
      e.preventDefault();
      handleRedo();
    } else if (e.key === 'Escape') {
      onClose();
    }
  }

  $effect(() => {
    if (isOpen) {
      window.addEventListener('keydown', handleKeydown);
      return () => window.removeEventListener('keydown', handleKeydown);
    }
  });
</script>

{#if isOpen}
  <div class="editor-backdrop" role="dialog" aria-modal="true" tabindex="-1">
    <div class="editor-window" onclick={(e) => e.stopPropagation()} role="document">
      <!-- Top Toolbar -->
      <header class="editor-header">
        <div class="header-tools-group">
          <!-- Tool Selection -->
          <div class="tools-segmented">
            <button
              type="button"
              class="tool-btn"
              class:active={currentTool === 'brush'}
              onclick={() => (currentTool = 'brush')}
              title="Карандаш (Рисование)"
            >
              <Pencil size={15} />
              <span>Карандаш</span>
            </button>

            <button
              type="button"
              class="tool-btn"
              class:active={currentTool === 'arrow'}
              onclick={() => (currentTool = 'arrow')}
              title="Стрелка (Указатель)"
            >
              <ArrowUpRight size={16} />
              <span>Стрелка</span>
            </button>

            <button
              type="button"
              class="tool-btn"
              class:active={currentTool === 'rect'}
              onclick={() => (currentTool = 'rect')}
              title="Прямоугольник (Выделение рамкой)"
            >
              <Square size={15} />
              <span>Рамка</span>
            </button>

            <button
              type="button"
              class="tool-btn"
              class:active={currentTool === 'blur'}
              onclick={() => (currentTool = 'blur')}
              title="Замазывание / Цензура (Скрыть пароли, ключи, данные)"
            >
              <EyeOff size={15} />
              <span>Блюр</span>
            </button>

            <button
              type="button"
              class="tool-btn"
              class:active={currentTool === 'text'}
              onclick={() => (currentTool = 'text')}
              title="Текст (Надпись)"
            >
              <Type size={15} />
              <span>Текст</span>
            </button>

            <button
              type="button"
              class="tool-btn"
              class:active={currentTool === 'crop'}
              onclick={() => {
                currentTool = 'crop';
                isCropping = true;
              }}
              title="Кадрирование (Обрезать часть скриншота)"
            >
              <Crop size={15} />
              <span>Обрезать</span>
            </button>
          </div>

          <div class="header-divider"></div>

          <!-- Color Swatches (for drawing tools) -->
          {#if currentTool !== 'blur' && currentTool !== 'crop'}
            <div class="color-swatches">
              {#each colors as c}
                <button
                  type="button"
                  class="color-dot"
                  class:active={strokeColor === c}
                  style:background={c}
                  onclick={() => (strokeColor = c)}
                  title={`Выбрать цвет ${c}`}
                ></button>
              {/each}
            </div>

            <!-- Stroke width selector -->
            <div class="stroke-pills">
              {#each strokeWidths as w}
                <button
                  type="button"
                  class="width-btn"
                  class:active={strokeWidth === w}
                  onclick={() => (strokeWidth = w)}
                  title={`Толщина: ${w}px`}
                >
                  <span class="width-indicator" style:height={`${w}px`}></span>
                </button>
              {/each}
            </div>
          {/if}

          <!-- Crop Action Bar -->
          {#if currentTool === 'crop' && cropStart && cropEnd}
            <div class="crop-apply-bar">
              <button type="button" class="action-btn success-btn" onclick={applyCrop}>
                <Check size={14} />
                <span>Применить обрезку</span>
              </button>
              <button type="button" class="action-btn" onclick={cancelCrop}>
                <X size={14} />
                <span>Сброс</span>
              </button>
            </div>
          {/if}
        </div>

        <!-- History & Save Actions -->
        <div class="header-right-actions">
          <div class="history-controls">
            <button
              type="button"
              class="icon-action-btn"
              onclick={handleUndo}
              disabled={historyStack.length === 0}
              title="Отменить действие (Ctrl+Z)"
            >
              <Undo2 size={16} />
            </button>

            <button
              type="button"
              class="icon-action-btn"
              onclick={handleRedo}
              disabled={redoStack.length === 0}
              title="Повторить действие (Ctrl+Y)"
            >
              <Redo2 size={16} />
            </button>

            <button
              type="button"
              class="icon-action-btn"
              onclick={handleReset}
              title="Сбросить все правки к оригиналу"
            >
              <RotateCcw size={15} />
            </button>
          </div>

          <div class="header-divider"></div>

          <button type="button" class="action-btn cancel-btn" onclick={onClose}>
            Отмена
          </button>

          <button type="button" class="action-btn primary-save-btn" onclick={handleSave}>
            <Check size={15} />
            <span>Сохранить</span>
          </button>
        </div>
      </header>

      <!-- Main Canvas Viewport -->
      <div class="editor-viewport">
        <div class="canvas-container">
          <canvas
            bind:this={canvasRef}
            onmousedown={onMouseDown}
            onmousemove={onMouseMove}
            onmouseup={onMouseUp}
            class="editor-canvas"
            class:cursor-crosshair={currentTool !== 'brush'}
            class:cursor-pen={currentTool === 'brush'}
          ></canvas>

          <!-- Text Input Overlay Dialog -->
          {#if isAddingText && textPosition}
            <div
              class="text-input-popover"
              style:left={`${textPosition.x}px`}
              style:top={`${textPosition.y}px`}
            >
              <input
                type="text"
                bind:value={textInput}
                placeholder="Введите текст надписи..."
                class="text-popover-input"
                autofocus
                onkeydown={(e) => {
                  if (e.key === 'Enter') applyText();
                  if (e.key === 'Escape') isAddingText = false;
                }}
              />
              <div class="text-popover-actions">
                <button type="button" class="popover-btn apply" onclick={applyText}>ОК</button>
                <button type="button" class="popover-btn cancel" onclick={() => (isAddingText = false)}>✕</button>
              </div>
            </div>
          {/if}
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .editor-backdrop {
    position: fixed;
    inset: 0;
    z-index: 1300;
    background: var(--bg-backdrop);
    backdrop-filter: blur(20px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
    animation: fadeIn 0.18s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes fadeIn {
    from {
      opacity: 0;
      transform: scale(0.98);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }

  .editor-window {
    display: flex;
    flex-direction: column;
    width: 96vw;
    height: 92vh;
    max-width: 1400px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 20px;
    box-shadow: var(--shadow-popup);
    overflow: hidden;
  }

  .editor-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 18px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border-divider);
    gap: 16px;
    flex-wrap: wrap;
  }

  .header-tools-group {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }

  .tools-segmented {
    display: flex;
    align-items: center;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 14px;
    padding: 3px;
    gap: 2px;
  }

  .tool-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 10px;
    border-radius: 10px;
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12.5px;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .tool-btn:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }

  .tool-btn.active {
    background: var(--color-accent);
    color: #ffffff;
    box-shadow: var(--shadow-sm);
  }

  .header-divider {
    width: 1px;
    height: 22px;
    background: var(--border-divider);
  }

  .color-swatches {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .color-dot {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    border: 2px solid var(--border-divider);
    cursor: pointer;
    transition: transform 0.12s, border-color 0.12s;
  }

  .color-dot:hover {
    transform: scale(1.18);
  }

  .color-dot.active {
    border-color: var(--bg-card);
    box-shadow: 0 0 0 2px var(--color-accent);
    transform: scale(1.15);
  }

  .stroke-pills {
    display: flex;
    align-items: center;
    gap: 4px;
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 10px;
    padding: 2px 6px;
  }

  .width-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border: none;
    background: transparent;
    border-radius: 6px;
    cursor: pointer;
  }

  .width-btn.active {
    background: var(--color-accent-subtle);
  }

  .width-indicator {
    width: 14px;
    background: var(--text-primary);
    border-radius: 2px;
  }

  .crop-apply-bar {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .header-right-actions {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .history-controls {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .icon-action-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: 10px;
    border: 1px solid var(--border-divider);
    background: var(--bg-card);
    color: var(--text-secondary);
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .icon-action-btn:hover:not(:disabled) {
    background: var(--bg-elevated);
    color: var(--text-primary);
  }

  .icon-action-btn:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }

  .action-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 14px;
    border-radius: 10px;
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .cancel-btn {
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    color: var(--text-secondary);
  }

  .cancel-btn:hover {
    background: var(--bg-elevated);
    color: var(--text-primary);
  }

  .primary-save-btn {
    background: var(--color-accent);
    border: 1px solid transparent;
    color: #ffffff;
    box-shadow: var(--shadow-sm);
  }

  .primary-save-btn:hover {
    background: var(--color-accent-hover);
  }

  .success-btn {
    background: var(--color-success-subtle);
    border: 1px solid color-mix(in srgb, var(--color-success) 35%, transparent);
    color: var(--color-success);
  }

  .success-btn:hover {
    filter: brightness(1.05);
  }

  .editor-viewport {
    flex: 1;
    min-height: 0;
    background: var(--bg-window);
    position: relative;
    overflow: auto;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
  }

  .canvas-container {
    position: relative;
    display: inline-block;
    box-shadow: var(--shadow-popup);
  }

  .editor-canvas {
    display: block;
    max-width: 90vw;
    max-height: 76vh;
    object-fit: contain;
    border-radius: 6px;
  }

  .cursor-pen {
    cursor: crosshair;
  }

  .cursor-crosshair {
    cursor: crosshair;
  }

  .text-input-popover {
    position: absolute;
    transform: translate(-10%, -120%);
    background: var(--bg-card);
    border: 1px solid var(--border-divider);
    border-radius: 12px;
    padding: 8px 10px;
    display: flex;
    align-items: center;
    gap: 8px;
    box-shadow: var(--shadow-popup);
    z-index: 50;
  }

  .text-popover-input {
    background: var(--bg-input);
    border: 1px solid var(--border-divider);
    border-radius: 8px;
    padding: 6px 10px;
    color: var(--text-primary);
    font-size: 13px;
    outline: none;
    min-width: 180px;
  }

  .text-popover-input:focus {
    border-color: var(--color-accent);
  }

  .text-popover-actions {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .popover-btn {
    height: 28px;
    padding: 0 8px;
    border-radius: 6px;
    border: none;
    font-size: 12px;
    cursor: pointer;
  }

  .popover-btn.apply {
    background: var(--color-accent);
    color: #ffffff;
  }

  .popover-btn.cancel {
    background: transparent;
    color: var(--text-muted);
  }
</style>
