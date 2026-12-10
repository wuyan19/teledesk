import { invoke } from "@tauri-apps/api/core";

/** 是否运行在 Tauri 桌面容器内（浏览器预览时为 false）。 */
export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** 调用后端 Tauri Command。 */
export function invokeCommand<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  return invoke<T>(command, args);
}
