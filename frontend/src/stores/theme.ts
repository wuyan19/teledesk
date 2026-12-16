import { getCurrentWindow } from "@tauri-apps/api/window";
import { create } from "zustand";

import { isTauriRuntime } from "../lib/tauri";

export type ThemeMode = "light" | "dark" | "system";
export type ResolvedTheme = "light" | "dark";

const STORAGE_KEY = "teledesk-theme";

function systemPrefersDark(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-color-scheme: dark)").matches
  );
}

function resolveTheme(mode: ThemeMode): ResolvedTheme {
  if (mode === "system") {
    return systemPrefersDark() ? "dark" : "light";
  }
  return mode;
}

function readStoredMode(): ThemeMode {
  if (typeof window === "undefined") {
    return "system";
  }
  try {
    const stored = window.localStorage.getItem(STORAGE_KEY);
    return stored === "light" || stored === "dark" ? stored : "system";
  } catch {
    return "system";
  }
}

function applyTheme(resolved: ResolvedTheme) {
  if (typeof document === "undefined") {
    return;
  }
  const root = document.documentElement;
  root.dataset.theme = resolved;
  root.style.colorScheme = resolved;
  // 与 index.css 的 Background Token 保持一致，用于主题切换后的 meta theme-color 与根节点底色。
  root.style.backgroundColor = resolved === "dark" ? "#17212b" : "#ffffff";
  const themeColor = document.querySelector('meta[name="theme-color"]');
  themeColor?.setAttribute(
    "content",
    resolved === "dark" ? "#17212b" : "#ffffff",
  );
  if (isTauriRuntime()) {
    void getCurrentWindow().setTheme(resolved).catch(() => {
      // 旧版或受限环境可能没有窗口主题权限，页面主题仍已生效。
    });
  }
}

interface ThemeState {
  mode: ThemeMode;
  resolved: ResolvedTheme;
  setMode: (mode: ThemeMode) => void;
  syncSystem: () => void;
}

const initialMode = readStoredMode();

export const useThemeStore = create<ThemeState>((set, get) => ({
  mode: initialMode,
  resolved: resolveTheme(initialMode),
  setMode: (mode) => {
    const resolved = resolveTheme(mode);
    set({ mode, resolved });
    applyTheme(resolved);
    try {
      if (mode === "system") {
        window.localStorage.removeItem(STORAGE_KEY);
      } else {
        window.localStorage.setItem(STORAGE_KEY, mode);
      }
    } catch {
      // 本地存储不可用时仍然在当前会话内切换主题。
    }
  },
  syncSystem: () => {
    if (get().mode !== "system") {
      return;
    }
    const resolved = resolveTheme("system");
    if (resolved === get().resolved) {
      return;
    }
    set({ resolved });
    applyTheme(resolved);
  },
}));

/** 在 React 首次渲染前同步文档主题，避免明显闪烁。 */
export function initializeTheme() {
  const resolved = resolveTheme(useThemeStore.getState().mode);
  useThemeStore.setState({ resolved });
  applyTheme(resolved);
}
