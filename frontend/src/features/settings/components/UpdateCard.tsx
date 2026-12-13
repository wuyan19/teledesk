import { ArrowUpCircle, RefreshCw, RotateCw } from "lucide-react";
import { useState } from "react";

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
  { label: string; tone: "neutral" | "ok" | "warn" | "signal" | "err" }
> = {
  idle: { label: "未检查", tone: "neutral" },
  checking: { label: "检查中", tone: "neutral" },
  latest: { label: "已是最新", tone: "ok" },
  available: { label: "有新版本", tone: "warn" },
  installing: { label: "安装中", tone: "signal" },
  installed: { label: "已安装", tone: "ok" },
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
    <Card>
      <header className="flex items-center justify-between border-b border-line px-5 py-4">
        <p className="font-mono text-[9px] uppercase tracking-[0.2em] text-muted">
          版本与更新
        </p>
        <Badge tone={badge.tone}>{badge.label}</Badge>
      </header>

      <div className="space-y-3 px-5 py-4">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <span className="text-[12px] text-muted">当前版本</span>
          <span className="font-mono text-[11px] text-ink">v{version}</span>
        </div>

        {update ? (
          <div className="space-y-2 rounded-md border border-line bg-paper/40 px-3 py-2.5">
            <div className="flex flex-wrap items-baseline justify-between gap-2">
              <span className="text-[12px] text-ink">
                新版本 v{update.version}
              </span>
              {update.date ? (
                <span className="font-mono text-[10px] text-muted">
                  {formatDateTime(update.date)}
                </span>
              ) : null}
            </div>
            {update.notes ? (
              <pre className="max-h-40 overflow-y-auto whitespace-pre-wrap font-sans text-[11px] leading-relaxed text-muted">
                {update.notes}
              </pre>
            ) : null}
          </div>
        ) : null}

        <p className="text-[11px] leading-relaxed text-muted">
          {phaseText[phase]}
        </p>

        {progress && phase === "installing" ? (
          <div className="space-y-1.5">
            <div className="h-1.5 w-full overflow-hidden rounded-full bg-line">
              <div
                className="h-full rounded-full bg-signal transition-[width] duration-300"
                style={{ width: `${percent ?? 5}%` }}
              />
            </div>
            <div className="flex items-center justify-between font-mono text-[10px] text-muted">
              <span>{percent === null ? "下载中…" : `${percent}%`}</span>
              <span>
                {formatBytes(progress.downloaded)}
                {progress.total ? ` / ${formatBytes(progress.total)}` : ""}
              </span>
            </div>
          </div>
        ) : null}

        {error ? (
          <p className="text-[11px] leading-relaxed text-err">{error}</p>
        ) : null}

        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="outline"
            size="sm"
            onClick={() => void handleCheck()}
            disabled={!supported || busy}
          >
            <RefreshCw
              className={phase === "checking" ? "h-3.5 w-3.5 animate-spin" : "h-3.5 w-3.5"}
            />
            检查更新
          </Button>
          {update && phase !== "installed" ? (
            <Button
              size="sm"
              onClick={() => void handleInstall()}
              disabled={busy}
            >
              <ArrowUpCircle className="h-3.5 w-3.5" />
              安装 v{update.version}
            </Button>
          ) : null}
          {phase === "installed" ? (
            <Button size="sm" onClick={() => void handleRelaunch()}>
              <RotateCw className="h-3.5 w-3.5" />
              重新启动
            </Button>
          ) : null}
        </div>

        {supported ? null : (
          <p className="text-[10px] leading-relaxed text-muted">
            浏览器预览不支持应用内更新，请在桌面应用中操作。
          </p>
        )}
      </div>
    </Card>
  );
}
