import { ArrowUpCircle, RefreshCw, RotateCw } from "lucide-react";
import { useState } from "react";

import { Alert } from "../../../components/common/Alert";
import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { Card } from "../../../components/common/Card";
import { errorMessage, formatBytes, formatDateTime } from "../../../lib/format";
import {
  checkForUpdate,
  installUpdate,
  relaunchApp,
  updaterSupported,
  type UpdateInfo,
  type UpdateProgress,
} from "../../../lib/updater";

type Phase =
  | "idle"
  | "checking"
  | "latest"
  | "available"
  | "installing"
  | "installed";

const phaseBadge: Record<
  Phase,
  { label: string; tone: "offline" | "info" | "success" | "warning" }
> = {
  idle: { label: "未检查", tone: "offline" },
  checking: { label: "检查中", tone: "info" },
  latest: { label: "已是最新", tone: "success" },
  available: { label: "有新版本", tone: "warning" },
  installing: { label: "安装中", tone: "info" },
  installed: { label: "已安装", tone: "success" },
};

const phaseText: Record<Phase, string> = {
  idle: "从 GitHub Release 检查是否有新版本；更新包经签名校验后才会安装。",
  checking: "正在检查更新…",
  latest: "当前已是最新版本。",
  available: "发现新版本，可以先查看发布说明再安装。",
  installing: "正在下载并安装更新，请勿关闭应用。",
  installed: "更新已安装。Windows 安装器会自动重启应用；若没有重启，请手动重新启动。",
};

interface UpdateCardProps {
  /** 当前运行版本。 */
  version: string;
}

/** 应用内更新：检查新版本、下载安装与重启。 */
export function UpdateCard({ version }: UpdateCardProps) {
  const supported = updaterSupported();
  const [phase, setPhase] = useState<Phase>("idle");
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [progress, setProgress] = useState<UpdateProgress | null>(null);
  const [error, setError] = useState<string | null>(null);

  const busy = phase === "checking" || phase === "installing";
  const badge = phaseBadge[phase];

  const handleCheck = async () => {
    setPhase("checking");
    setError(null);
    setUpdate(null);
    setProgress(null);
    try {
      const found = await checkForUpdate();
      setUpdate(found);
      setPhase(found ? "available" : "latest");
    } catch (cause) {
      setError(errorMessage(cause));
      setPhase("idle");
    }
  };

  const handleInstall = async () => {
    setPhase("installing");
    setError(null);
    setProgress({ downloaded: 0, total: null });
    try {
      await installUpdate(setProgress);
      setPhase("installed");
    } catch (cause) {
      setError(errorMessage(cause));
      setPhase("available");
    }
  };

  const handleRelaunch = async () => {
    try {
      await relaunchApp();
    } catch (cause) {
      setError(errorMessage(cause));
    }
  };

  const percent =
    progress && progress.total && progress.total > 0
      ? Math.min(100, Math.round((progress.downloaded / progress.total) * 100))
      : null;

  return (
    <Card aria-busy={busy}>
      <header className="flex items-center justify-between gap-3 border-b border-border px-5 py-4">
        <div className="flex min-w-0 items-center gap-3">
          <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-control bg-surface-secondary text-secondary">
            <ArrowUpCircle
              className="h-4 w-4"
              strokeWidth={1.75}
              aria-hidden="true"
            />
          </span>
          <div className="min-w-0">
            <h2 className="text-[14px] font-medium text-ink">版本与更新</h2>
            <p className="mt-0.5 text-[12px] text-secondary">
              检查、下载并安装新版本
            </p>
          </div>
        </div>
        <Badge tone={badge.tone}>{badge.label}</Badge>
      </header>

      <div className="space-y-3 px-5 py-4">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <span className="text-[12px] text-secondary">当前版本</span>
          <span className="font-mono text-[12px] text-ink">v{version}</span>
        </div>

        {update ? (
          <div className="space-y-2 rounded-control border border-border bg-surface-secondary px-3.5 py-3">
            <div className="flex flex-wrap items-baseline justify-between gap-2">
              <span className="text-[13px] font-medium text-ink">
                新版本 v{update.version}
              </span>
              {update.date ? (
                <span className="font-mono text-[11px] text-secondary">
                  {formatDateTime(update.date)}
                </span>
              ) : null}
            </div>
            {update.notes ? (
              <pre className="max-h-40 overflow-y-auto font-sans text-[12px] leading-5 whitespace-pre-wrap text-secondary">
                {update.notes}
              </pre>
            ) : null}
          </div>
        ) : null}

        <p className="text-[12px] leading-5 text-secondary" aria-live="polite">
          {phaseText[phase]}
        </p>

        {progress && phase === "installing" ? (
          <div className="space-y-1.5">
            <div
              className="h-1.5 w-full overflow-hidden rounded-full bg-border"
              role="progressbar"
              aria-label="更新下载进度"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={percent ?? undefined}
            >
              <div
                className="h-full rounded-full bg-primary transition-[width] duration-300"
                style={{ width: `${percent ?? 5}%` }}
              />
            </div>
            <div className="flex items-center justify-between font-mono text-[11px] text-secondary">
              <span>{percent === null ? "下载中…" : `${percent}%`}</span>
              <span>
                {formatBytes(progress.downloaded)}
                {progress.total ? ` / ${formatBytes(progress.total)}` : ""}
              </span>
            </div>
          </div>
        ) : null}

        {error ? (
          <Alert tone="error" title="更新失败">
            {error}
          </Alert>
        ) : null}

        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="outline"
            size="sm"
            onClick={() => void handleCheck()}
            disabled={!supported || busy}
            aria-busy={phase === "checking"}
          >
            <RefreshCw
              className={
                phase === "checking"
                  ? "h-3.5 w-3.5 animate-spin"
                  : "h-3.5 w-3.5"
              }
              strokeWidth={1.75}
            />
            检查更新
          </Button>
          {update && phase !== "installed" ? (
            <Button
              size="sm"
              onClick={() => void handleInstall()}
              disabled={busy}
              aria-busy={phase === "installing"}
            >
              <ArrowUpCircle className="h-3.5 w-3.5" strokeWidth={1.75} />
              安装 v{update.version}
            </Button>
          ) : null}
          {phase === "installed" ? (
            <Button size="sm" onClick={() => void handleRelaunch()}>
              <RotateCw className="h-3.5 w-3.5" strokeWidth={1.75} />
              重新启动
            </Button>
          ) : null}
        </div>

        {supported ? null : (
          <p className="text-[11px] leading-5 text-secondary">
            浏览器预览不支持应用内更新，请在桌面应用中操作。
          </p>
        )}
      </div>
    </Card>
  );
}
