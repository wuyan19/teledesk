import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";

import { isTauriRuntime } from "./tauri";

/** 更新检查结果。 */
export interface UpdateInfo {
  /** 可升级到的版本。 */
  version: string;
  /** 当前运行版本。 */
  currentVersion: string;
  /** 发布说明。 */
  notes: string;
  /** 发布时间（RFC 3339）；服务端未提供时为空。 */
  date: string | null;
}

/** 下载安装进度。 */
export interface UpdateProgress {
  /** 已下载字节数。 */
  downloaded: number;
  /** 总字节数；服务端未提供时为 null。 */
  total: number | null;
}

/** 后端持有的待安装更新；检查后存在，安装完成后清空。 */
let pending: Update | null = null;

/** 当前环境是否支持应用内更新（浏览器预览不支持）。 */
export function updaterSupported(): boolean {
  return isTauriRuntime();
}

/**
 * 检查更新。返回 null 表示已是最新版本。
 * 连续检查会释放上一次的更新句柄。
 */
export async function checkForUpdate(): Promise<UpdateInfo | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  await discardPending();

  const update = await check({ timeout: 20_000 });
  if (!update) {
    return null;
  }
  pending = update;
  return {
    version: update.version,
    currentVersion: update.currentVersion,
    notes: update.body ?? "",
    date: update.date ?? null,
  };
}

/**
 * 下载并安装待安装的更新。
 *
 * Windows 上安装开始后应用会被安装器退出，Promise 可能不会返回；
 * 其他平台安装完成后需要调用 {@link relaunchApp}。
 */
export async function installUpdate(
  onProgress: (progress: UpdateProgress) => void,
): Promise<void> {
  const update = pending;
  if (!update) {
    throw new Error("没有待安装的更新，请先检查更新");
  }

  let downloaded = 0;
  let total: number | null = null;
  await update.downloadAndInstall((event) => {
    switch (event.event) {
      case "Started":
        total = event.data.contentLength ?? null;
        onProgress({ downloaded: 0, total });
        break;
      case "Progress":
        downloaded += event.data.chunkLength;
        onProgress({ downloaded, total });
        break;
      case "Finished":
        onProgress({ downloaded: total ?? downloaded, total });
        break;
    }
  });
  pending = null;
}

/** 重启应用以运行新版本。 */
export async function relaunchApp(): Promise<void> {
  await relaunch();
}

async function discardPending(): Promise<void> {
  if (!pending) {
    return;
  }
  try {
    await pending.close();
  } catch {
    // 句柄可能已被后端释放，忽略。
  }
  pending = null;
}
