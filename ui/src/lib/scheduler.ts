import { uiMode } from './ui-mode.svelte';

type TaskCallback = () => void;

interface ScheduledTask {
  id: number;
  callback: TaskCallback;
  intervalMs: number;
  lastRun: number;
  timerHandle?: number;
}

interface RafTask {
  id: number;
  callback: (time: DOMHighResTimeStamp) => void;
  rafHandle?: number;
}

let nextTaskId = 1;
const intervalTasks = new Map<number, ScheduledTask>();
const rafTasks = new Map<number, RafTask>();

/**
 * Unified scheduler that automatically pauses all recurring timers
 * and animation frame loops when the UI is not in Active mode.
 */
export const scheduler = {
  /**
   * Schedule a recurring interval that halts completely when UI mode is Lite or Hidden.
   */
  setInterval(callback: TaskCallback, intervalMs: number): number {
    const id = nextTaskId++;
    const task: ScheduledTask = {
      id,
      callback,
      intervalMs,
      lastRun: Date.now(),
    };

    const run = () => {
      if (uiMode.isActive) {
        task.lastRun = Date.now();
        task.callback();
      }
      task.timerHandle = window.setTimeout(run, task.intervalMs);
    };

    task.timerHandle = window.setTimeout(run, intervalMs);
    intervalTasks.set(id, task);
    return id;
  },

  clearInterval(id: number) {
    const task = intervalTasks.get(id);
    if (task) {
      if (task.timerHandle) clearTimeout(task.timerHandle);
      intervalTasks.delete(id);
    }
  },

  /**
   * Request animation frame loop that pauses when UI is not Active.
   */
  requestAnimationFrame(callback: (time: DOMHighResTimeStamp) => void): number {
    const id = nextTaskId++;
    const task: RafTask = { id, callback };

    const loop = (time: DOMHighResTimeStamp) => {
      if (!rafTasks.has(id)) return;

      if (uiMode.isActive) {
        task.callback(time);
      }
      task.rafHandle = window.requestAnimationFrame(loop);
    };

    task.rafHandle = window.requestAnimationFrame(loop);
    rafTasks.set(id, task);
    return id;
  },

  cancelAnimationFrame(id: number) {
    const task = rafTasks.get(id);
    if (task) {
      if (task.rafHandle) window.cancelAnimationFrame(task.rafHandle);
      rafTasks.delete(id);
    }
  },
};
