export interface ToastMessage {
  id: string;
  type: 'error' | 'success' | 'info' | 'warning';
  title?: string;
  message: string;
  details?: string;
  count?: number;
  timestamp: number;
  duration: number;
}

export interface ToastOptions {
  title?: string;
  duration?: number;
  details?: string;
}

class ToastStore {
  toasts = $state<ToastMessage[]>([]);
  private timers = new Map<string, number>();
  private paused = new Set<string>();

  private scheduleDismiss(id: string, duration: number) {
    this.clearTimer(id);
    if (duration <= 0 || typeof window === 'undefined' || this.paused.has(id)) {
      return;
    }
    const timerId = window.setTimeout(() => {
      this.timers.delete(id);
      if (!this.paused.has(id)) {
        this.dismiss(id);
      }
    }, duration);
    this.timers.set(id, timerId);
  }

  private clearTimer(id: string) {
    const existing = this.timers.get(id);
    if (existing !== undefined) {
      window.clearTimeout(existing);
      this.timers.delete(id);
    }
  }

  show(
    message: string,
    type: 'error' | 'success' | 'info' | 'warning' = 'info',
    options?: ToastOptions
  ) {
    const duration = options?.duration ?? (type === 'error' ? 12000 : 4000);
    const title = options?.title;
    const details = options?.details?.trim() || undefined;

    // Deduplicate identical active toasts instead of flooding the stack
    const duplicate = this.toasts.find(
      (t) => t.type === type && t.title === title && t.message === message
    );
    if (duplicate) {
      duplicate.count = (duplicate.count ?? 1) + 1;
      duplicate.timestamp = Date.now();
      if (details && !duplicate.details) {
        duplicate.details = details;
      }
      this.scheduleDismiss(duplicate.id, duplicate.duration);
      return duplicate.id;
    }

    const id = `toast_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;
    const toast: ToastMessage = {
      id,
      type,
      title,
      message,
      details,
      count: 1,
      timestamp: Date.now(),
      duration,
    };

    // Keep at most 4 toasts visible simultaneously
    if (this.toasts.length >= 4) {
      const removed = this.toasts.shift();
      if (removed) {
        this.clearTimer(removed.id);
        this.paused.delete(removed.id);
      }
    }
    this.toasts.push(toast);
    this.scheduleDismiss(id, duration);

    return id;
  }

  error(message: string, title: string = 'Ошибка', options?: Omit<ToastOptions, 'title'>) {
    return this.show(message, 'error', {
      title,
      duration: options?.duration ?? 12000,
      details: options?.details,
    });
  }

  success(message: string, title?: string) {
    return this.show(message, 'success', { title, duration: 3800 });
  }

  info(message: string, title?: string) {
    return this.show(message, 'info', { title, duration: 4000 });
  }

  warning(message: string, title: string = 'Внимание') {
    return this.show(message, 'warning', { title, duration: 5000 });
  }

  pause(id: string) {
    this.paused.add(id);
    this.clearTimer(id);
  }

  resume(id: string) {
    this.paused.delete(id);
    const toast = this.toasts.find((t) => t.id === id);
    if (toast && toast.duration > 0) {
      this.scheduleDismiss(id, toast.duration);
    }
  }

  dismiss(id: string) {
    this.clearTimer(id);
    this.paused.delete(id);
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  clearAll() {
    for (const id of this.timers.keys()) {
      this.clearTimer(id);
    }
    this.paused.clear();
    this.toasts = [];
  }
}

export const toastStore = new ToastStore();
