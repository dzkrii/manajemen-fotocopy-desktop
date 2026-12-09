export type ToastKind = "success" | "error" | "info";

export interface ToastMessage {
  id: number;
  kind: ToastKind;
  title: string;
  detail?: string;
}

let nextId = 1;

interface TimerEntry {
  timerId: number | null;
  remainingMs: number;
  startedAt: number;
}

class ToastStore {
  items = $state<ToastMessage[]>([]);
  private timers = new Map<number, TimerEntry>();

  push(kind: ToastKind, title: string, detail?: string, durationMs = 6000): number {
    for (const entry of this.timers.values()) {
      if (entry.timerId !== null && typeof window !== "undefined") {
        window.clearTimeout(entry.timerId);
      }
    }
    this.timers.clear();

    const id = nextId++;
    this.items = [{ id, kind, title, detail }];
    if (durationMs > 0 && typeof window !== "undefined") {
      const timerId = window.setTimeout(() => this.dismiss(id), durationMs);
      this.timers.set(id, {
        timerId,
        remainingMs: durationMs,
        startedAt: Date.now(),
      });
    }
    return id;
  }

  success(title: string, detail?: string) {
    return this.push("success", title, detail, 6000);
  }

  error(title: string, detail?: string) {
    // Keep errors visible until explicitly dismissed
    return this.push("error", title, detail, 0);
  }

  info(title: string, detail?: string) {
    return this.push("info", title, detail, 6000);
  }

  pause(id: number) {
    const entry = this.timers.get(id);
    if (!entry || entry.timerId === null || typeof window === "undefined") return;
    window.clearTimeout(entry.timerId);
    entry.remainingMs = Math.max(0, entry.remainingMs - (Date.now() - entry.startedAt));
    entry.timerId = null;
  }

  resume(id: number) {
    const entry = this.timers.get(id);
    if (!entry || entry.timerId !== null || entry.remainingMs <= 0 || typeof window === "undefined") {
      return;
    }
    entry.startedAt = Date.now();
    entry.timerId = window.setTimeout(() => this.dismiss(id), entry.remainingMs);
  }

  dismiss(id: number) {
    const entry = this.timers.get(id);
    if (entry?.timerId !== null && entry?.timerId !== undefined && typeof window !== "undefined") {
      window.clearTimeout(entry.timerId);
    }
    this.timers.delete(id);
    this.items = this.items.filter((t) => t.id !== id);
  }
}

export const toast = new ToastStore();
