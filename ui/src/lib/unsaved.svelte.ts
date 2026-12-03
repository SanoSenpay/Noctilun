import { toastStore } from './toast.svelte';

export interface UnsavedRegistration {
  summary: string;
  onSave: () => Promise<void>;
  onDiscard: () => void;
}

class UnsavedGuardStore {
  isDirty = $state(false);
  isSaving = $state(false);
  summary = $state('');
  nudgeCount = $state(0);

  private registration: UnsavedRegistration | null = null;
  private lastToastAt = 0;

  public register(reg: UnsavedRegistration) {
    this.registration = reg;
    this.summary = reg.summary;
    this.isDirty = true;
  }

  public clear() {
    this.registration = null;
    this.summary = '';
    this.isDirty = false;
    this.isSaving = false;
  }

  public nudge(reason?: string) {
    this.nudgeCount += 1;
    const now = Date.now();
    if (now - this.lastToastAt > 1800) {
      this.lastToastAt = now;
      toastStore.warning(
        reason ||
          'Сохраните или отмените несохранённые изменения на нижней панели перед переходом.',
        'Есть несохранённые изменения'
      );
    }
  }

  public blockIfDirty(reason?: string): boolean {
    if (!this.isDirty) return false;
    this.nudge(reason);
    return true;
  }

  public async triggerSave() {
    if (!this.registration || this.isSaving) return;
    this.isSaving = true;
    try {
      await this.registration.onSave();
    } finally {
      this.isSaving = false;
    }
  }

  public triggerDiscard() {
    if (!this.registration || this.isSaving) return;
    const discardFn = this.registration.onDiscard;
    this.clear();
    discardFn();
  }
}

export const unsavedGuard = new UnsavedGuardStore();
