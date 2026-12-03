import './design/tokens.css';
import './design/modes.css';
import { mount } from 'svelte';
import App from './App.svelte';

function start() {
  try {
    const target = document.getElementById('app') || document.body;
    const mounted = mount(App, { target });
    (window as any).__NOCTILUN_MOUNTED__ = true;
    return mounted;
  } catch (err: any) {
    console.error('Fatal mount error:', err);
    const showBootError = (window as any).__NOCTILUN_SHOW_BOOT_ERROR__;
    const msg = err?.message ? String(err.message) : String(err);
    const stack = err?.stack ? String(err.stack) : '';
    if (typeof showBootError === 'function') {
      showBootError('Ошибка запуска интерфейса Noctilun', msg, stack);
    }
    throw err;
  }
}

let app: any;
if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', () => {
    app = start();
  });
} else {
  app = start();
}

export default app;
