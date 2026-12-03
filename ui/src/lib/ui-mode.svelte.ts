import { listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';

export type UiMode = 'active' | 'lite' | 'hidden';

class UiModeStore {
  mode = $state<UiMode>('active');

  constructor() {
    if (typeof window !== 'undefined') {
      this.init();
    }
  }

  private async init() {
    try {
      // Query initial mode from Rust
      const current = await invoke<UiMode>('get_ui_mode');
      this.set(current);
    } catch {
      this.set('active');
    }

    try {
      // Listen to real-time mode changes from ModeController
      await listen<UiMode>('ui://mode', (event) => {
        this.set(event.payload);
      });
    } catch (e) {
      console.warn('Tauri event listen unavailable (running in web browser preview):', e);
    }
  }

  set(newMode: UiMode) {
    this.mode = newMode;
    if (typeof document !== 'undefined') {
      document.documentElement.setAttribute('data-ui-mode', newMode);
    }
  }

  async force(mode: UiMode) {
    this.set(mode);
    try {
      await invoke('set_ui_mode', { mode });
    } catch (e) {
      console.warn('Failed to invoke set_ui_mode:', e);
    }
  }

  get isActive() {
    return this.mode === 'active';
  }

  get isLite() {
    return this.mode === 'lite';
  }

  get isHidden() {
    return this.mode === 'hidden';
  }
}

export const uiMode = new UiModeStore();
