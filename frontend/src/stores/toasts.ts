import { create } from "zustand";

export type ToastTone = "success" | "error" | "info";

export interface ToastNotice {
  id: string;
  tone: ToastTone;
  title: string;
  description?: string;
}

interface ToastState {
  toasts: ToastNotice[];
  push: (toast: Omit<ToastNotice, "id">) => string;
  dismiss: (id: string) => void;
}

let sequence = 0;

/** 轻量全局提示；只用于操作后的非阻塞反馈，错误详情仍应留在页面内。 */
export const toast = {
  success(title: string, description?: string) {
    return useToastStore.getState().push({ tone: "success", title, description });
  },
  error(title: string, description?: string) {
    return useToastStore.getState().push({ tone: "error", title, description });
  },
  info(title: string, description?: string) {
    return useToastStore.getState().push({ tone: "info", title, description });
  },
};

export const useToastStore = create<ToastState>((set) => ({
  toasts: [],
  push: (notice) => {
    sequence += 1;
    const id = `toast-${Date.now()}-${sequence}`;
    set((state) => ({
      toasts: [...state.toasts.slice(-3), { ...notice, id }],
    }));
    window.setTimeout(
      () => useToastStore.getState().dismiss(id),
      notice.tone === "error" ? 6000 : 4200,
    );
    return id;
  },
  dismiss: (id) =>
    set((state) => ({ toasts: state.toasts.filter((item) => item.id !== id) })),
}));
