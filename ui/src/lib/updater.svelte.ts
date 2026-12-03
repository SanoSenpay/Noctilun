import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { toastStore } from './toast.svelte';

export type UpdaterStatus = 'idle' | 'checking' | 'available' | 'downloading' | 'ready' | 'error';

class UpdaterStore {
  status = $state<UpdaterStatus>('idle');
  availableVersion = $state<string | null>(null);
  releaseNotes = $state<string | null>(null);
  downloadProgress = $state(0);
  errorMessage = $state<string | null>(null);
  isBannerDismissed = $state(false);

  private pendingUpdate: Update | null = null;
  private contentLength = 0;
  private downloadedBytes = 0;

  async checkForUpdates(silent = true): Promise<boolean> {
    if (this.status === 'checking' || this.status === 'downloading') {
      return false;
    }

    this.status = 'checking';
    this.errorMessage = null;

    try {
      const update = await check();
      if (update) {
        this.pendingUpdate = update;
        this.availableVersion = update.version;
        this.releaseNotes = update.body ?? null;
        this.isBannerDismissed = false;
        this.status = 'available';
        return true;
      }

      this.pendingUpdate = null;
      this.availableVersion = null;
      this.status = 'idle';
      if (!silent) {
        toastStore.success('У вас установлена актуальная версия Noctilun.', 'Обновлений нет');
      }
      return false;
    } catch (err) {
      this.status = silent ? 'idle' : 'error';
      const msg = String(err);
      this.errorMessage = msg;
      if (!silent) {
        toastStore.error('Не удалось проверить обновления: ' + msg, 'Ошибка обновления');
      }
      return false;
    }
  }

  async installUpdate() {
    if (!this.pendingUpdate || this.status === 'downloading') return;

    this.status = 'downloading';
    this.downloadProgress = 0;
    this.contentLength = 0;
    this.downloadedBytes = 0;
    this.errorMessage = null;

    try {
      await this.pendingUpdate.downloadAndInstall((event) => {
        if (event.event === 'Started') {
          this.contentLength = event.data.contentLength ?? 0;
          this.downloadedBytes = 0;
          this.downloadProgress = 0;
        } else if (event.event === 'Progress') {
          this.downloadedBytes += event.data.chunkLength;
          if (this.contentLength > 0) {
            this.downloadProgress = Math.min(
              100,
              Math.round((this.downloadedBytes / this.contentLength) * 100)
            );
          }
        } else if (event.event === 'Finished') {
          this.downloadProgress = 100;
        }
      });

      this.status = 'ready';
      await relaunch();
    } catch (err) {
      this.status = 'error';
      this.errorMessage = String(err);
      toastStore.error('Ошибка при установке обновления: ' + String(err), 'Обновление');
    }
  }

  dismissBanner() {
    this.isBannerDismissed = true;
  }
}

export const updaterStore = new UpdaterStore();
