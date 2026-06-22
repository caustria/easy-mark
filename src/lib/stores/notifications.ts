import { writable } from "svelte/store";

export type Notification = {
  id: string;
  level: "info" | "warning" | "error";
  message: string;
};

function createNotificationStore() {
  const { subscribe, update } = writable<Notification[]>([]);

  return {
    subscribe,
    push(level: Notification["level"], message: string) {
      const id = `${Date.now()}-${Math.random().toString(16).slice(2)}`;
      update((items) => [...items, { id, level, message }]);
      return id;
    },
    dismiss(id: string) {
      update((items) => items.filter((item) => item.id !== id));
    },
  };
}

export const notifications = createNotificationStore();
