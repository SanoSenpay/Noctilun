<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';

  async function handleClose() {
    try {
      await getCurrentWindow().close();
    } catch (e) {
      console.warn('Close error:', e);
    }
  }

  async function handleMinimize() {
    try {
      await getCurrentWindow().minimize();
    } catch (e) {
      console.warn('Minimize error:', e);
    }
  }

  async function handleMaximize() {
    try {
      await getCurrentWindow().toggleMaximize();
    } catch (e) {
      console.warn('Maximize error:', e);
    }
  }
</script>

<div class="window-traffic-lights" role="toolbar" aria-label="Управление окном">
  <!-- Traffic Light buttons: Yellow (minimize), Green (maximize), Red (close) -->
  <button
    type="button"
    class="traffic-dot dot-minimize"
    onclick={handleMinimize}
    aria-label="Свернуть окно"
    title="Свернуть"
  >
    <span class="dot-symbol">−</span>
  </button>

  <button
    type="button"
    class="traffic-dot dot-maximize"
    onclick={handleMaximize}
    aria-label="Развернуть окно"
    title="Развернуть"
  >
    <span class="dot-symbol">+</span>
  </button>

  <button
    type="button"
    class="traffic-dot dot-close"
    onclick={handleClose}
    aria-label="Закрыть окно"
    title="Закрыть"
  >
    <span class="dot-symbol">✕</span>
  </button>
</div>

<style>
  .window-traffic-lights {
    position: fixed;
    top: 10px;
    right: 14px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    z-index: 9999;
    user-select: none;
    -webkit-user-select: none;
    -webkit-app-region: no-drag;
    background: transparent;
    padding: 0;
  }

  .traffic-dot {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    border: none;
    padding: 0;
    margin: 0;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    position: relative;
    transition: transform 0.12s ease, filter 0.12s ease;
    outline: none;
    -webkit-app-region: no-drag;
  }

  .traffic-dot:hover {
    transform: scale(1.15);
  }

  .traffic-dot:active {
    transform: scale(0.92);
  }

  .dot-symbol {
    opacity: 0;
    font-size: 8px;
    line-height: 1;
    font-weight: 700;
    color: rgba(0, 0, 0, 0.65);
    transition: opacity 0.12s ease;
    pointer-events: none;
  }

  .window-traffic-lights:hover .dot-symbol {
    opacity: 1;
  }

  .dot-minimize {
    background-color: #f59e0b;
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.15);
  }

  .dot-minimize:hover {
    background-color: #fbbf24;
  }

  .dot-maximize {
    background-color: #10b981;
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.15);
  }

  .dot-maximize:hover {
    background-color: #34d399;
  }

  .dot-close {
    background-color: #ef4444;
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.15);
  }

  .dot-close:hover {
    background-color: #f87171;
  }
</style>
