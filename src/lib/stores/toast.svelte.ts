export type ToastKind = "success" | "error" | "info";

export interface ToastMessage {
  id: number;
  kind: ToastKind;
  title: string;
  detail?: string;
}

let nextId = 1;

class ToastStore {
  items = $state<ToastMessage[]>([]);

  push(kind: ToastKind, title: string, detail?: string, durationMs = 4200): number {
    const id = nextId++;
    this.items = [...this.items, { id, kind, title, detail }];
    if (durationMs > 0 && typeof window !== "undefined") {
      window.setTimeout(() => this.dismiss(id), durationMs);
    }
    return id;
  }

  success(title: string, detail?: string) {
    return this.push("success", title, detail);
  }

  error(title: string, detail?: string) {
    return this.push("error", title, detail, 6000);
  }

  info(title: string, detail?: string) {
    return this.push("info", title, detail);
  }

  dismiss(id: number) {
    this.items = this.items.filter((t) => t.id !== id);
  }
}

export const toast = new ToastStore();
