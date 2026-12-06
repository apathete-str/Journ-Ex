export interface ToastItem {
  id: number;
  kind: 'error' | 'success' | 'info';
  message: string;
}

class ToastStore {
  items = $state<ToastItem[]>([]);
  private nextId = 1;

  push(kind: ToastItem['kind'], message: string, durationMs: number = 4500) {
    const id = this.nextId++;
    this.items = [...this.items, { id, kind, message }];
    if (durationMs > 0) {
      setTimeout(() => {
        this.dismiss(id);
      }, durationMs);
    }
  }

  error(message: string) {
    this.push('error', message, 6000);
  }

  success(message: string) {
    this.push('success', message, 3500);
  }

  info(message: string) {
    this.push('info', message, 4000);
  }

  dismiss(id: number) {
    this.items = this.items.filter((t) => t.id !== id);
  }
}

export const toast = new ToastStore();
