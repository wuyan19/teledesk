import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { useEventStore } from "../stores/events";
import type { EventEnvelope } from "../types/api";
import { isTauriRuntime } from "./tauri";

/** 与后端 events 模块保持一致的事件通道（架构 7.2）。 */
const CHANNELS = [
  "telegram://authorization",
  "telegram://connection",
  "message://new",
  "message://updated",
  "forward://started",
  "forward://completed",
  "forward://failed",
  "automation://triggered",
  "automation://failed",
  "automation://task-failed",
  "system://status",
  "system://error",
] as const;

/** 存活订阅计数：React StrictMode 会挂载两次，不能简单地用布尔值切换连接状态。 */
let activeSubscriptions = 0;

/**
 * 订阅后端事件并写入前端事件缓存。返回取消订阅函数。
 * 浏览器预览环境中直接返回空函数。
 */
export async function subscribeToEvents(): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }

  activeSubscriptions += 1;
  useEventStore.getState().setConnected(true);

  let unlisteners: UnlistenFn[];
  try {
    unlisteners = await Promise.all(
      CHANNELS.map((channel) =>
        listen<EventEnvelope>(channel, (event) => {
          useEventStore.getState().push(event.payload);
        }),
      ),
    );
  } catch (error) {
    activeSubscriptions = Math.max(0, activeSubscriptions - 1);
    if (activeSubscriptions === 0) {
      useEventStore.getState().setConnected(false);
    }
    throw error;
  }

  let disposed = false;
  return () => {
    if (disposed) {
      return;
    }
    disposed = true;
    for (const unlisten of unlisteners) {
      unlisten();
    }
    activeSubscriptions = Math.max(0, activeSubscriptions - 1);
    if (activeSubscriptions === 0) {
      useEventStore.getState().setConnected(false);
    }
  };
}
