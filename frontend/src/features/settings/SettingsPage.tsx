import { useQuery } from "@tanstack/react-query";
import {
  Copy,
  Cpu,
  HardDrive,
  KeyRound,
  Monitor,
  Moon,
  Palette,
  Sun,
  type LucideIcon,
} from "lucide-react";
import type { ReactNode } from "react";

import { Alert } from "../../components/common/Alert";
import { Badge } from "../../components/common/Badge";
import { Card } from "../../components/common/Card";
import { IconButton } from "../../components/common/IconButton";
import { PageHeader } from "../../components/common/PageHeader";
import { LoadingState } from "../../components/common/StateViews";
import { api } from "../../lib/api";
import { errorMessage } from "../../lib/format";
import { cn } from "../../lib/utils";
import { toast } from "../../stores/toasts";
import { useThemeStore, type ThemeMode } from "../../stores/theme";
import { UpdateCard } from "./components/UpdateCard";

const themeOptions: { value: ThemeMode; label: string; icon: LucideIcon }[] = [
  { value: "light", label: "浅色", icon: Sun },
  { value: "dark", label: "深色", icon: Moon },
  { value: "system", label: "跟随系统", icon: Monitor },
];

async function copyValue(label: string, value: string) {
  if (!value || value === "—") {
    return;
  }
  try {
    await navigator.clipboard.writeText(value);
    toast.success("已复制到剪贴板", label);
  } catch {
    toast.error("复制失败", "请手动选择并复制这段文本");
  }
}

function SettingRow({
  label,
  value,
  copyable = false,
}: {
  label: string;
  value: string;
  copyable?: boolean;
}) {
  return (
    <div className="flex items-start justify-between gap-4 px-5 py-3">
      <dt className="shrink-0 text-[12px] text-secondary">{label}</dt>
      <dd className="flex min-w-0 items-start justify-end gap-1.5 text-right">
        <span
          className="font-mono text-[12px] leading-5 break-all text-ink"
          title={value}
        >
          {value}
        </span>
        {copyable ? (
          <IconButton
            label={`复制${label}`}
            size="sm"
            className="-mt-0.5 shrink-0"
            disabled={!value || value === "—"}
            onClick={() => void copyValue(label, value)}
          >
            <Copy className="h-3.5 w-3.5" strokeWidth={1.75} />
          </IconButton>
        ) : null}
      </dd>
    </div>
  );
}

function SettingsSection({
  icon: Icon,
  title,
  description,
  children,
}: {
  icon: LucideIcon;
  title: string;
  description: string;
  children: ReactNode;
}) {
  return (
    <Card className="overflow-hidden">
      <header className="flex items-start gap-3 border-b border-border px-5 py-4">
        <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-control bg-surface-secondary text-secondary">
          <Icon className="h-4 w-4" strokeWidth={1.75} aria-hidden="true" />
        </span>
        <div className="min-w-0">
          <h2 className="text-[14px] font-medium text-ink">{title}</h2>
          <p className="mt-0.5 text-[12px] leading-5 text-secondary">
            {description}
          </p>
        </div>
      </header>
      {children}
    </Card>
  );
}

export function SettingsPage() {
  const settingsQuery = useQuery({
    queryKey: ["app-settings"],
    queryFn: api.appSettings,
  });
  const settings = settingsQuery.data;
  const themeMode = useThemeStore((state) => state.mode);
  const setThemeMode = useThemeStore((state) => state.setMode);

  return (
    <div className="mx-auto w-full max-w-4xl space-y-5">
      <PageHeader
        title="系统设置"
        description="外观、运行路径、代理、事件保留与应用更新；发布版内置 Telegram 凭据。"
        actions={
          <Badge
            tone={
              settingsQuery.isError
                ? "danger"
                : settingsQuery.isPending
                  ? "info"
                  : settings?.telegramConfigured
                    ? "success"
                    : "warning"
            }
          >
            {settingsQuery.isError
              ? "读取失败"
              : settingsQuery.isPending
                ? "正在读取"
                : `Telegram ${settings?.telegramConfigured ? "已配置" : "未配置"}`}
          </Badge>
        }
      />

      {settingsQuery.isPending ? (
        <Card>
          <LoadingState label="正在读取应用信息…" />
        </Card>
      ) : settingsQuery.isError ? (
        <Alert tone="error" title="无法读取系统设置">
          {errorMessage(settingsQuery.error)}
        </Alert>
      ) : (
        <>
          <SettingsSection
            icon={Palette}
            title="外观"
            description="浅色、深色，或跟随系统主题。切换后立即生效。"
          >
            <div
              className="flex flex-wrap items-center gap-2 px-5 py-4"
              role="group"
              aria-label="主题模式"
            >
              {themeOptions.map((option) => {
                const Icon = option.icon;
                const active = themeMode === option.value;
                return (
                  <button
                    key={option.value}
                    type="button"
                    aria-pressed={active}
                    onClick={() => setThemeMode(option.value)}
                    className={cn(
                      "inline-flex h-9 items-center gap-2 rounded-control border px-3 text-[12px] font-medium transition-colors focus-visible:outline-primary",
                      active
                        ? "border-primary bg-primary text-on-primary"
                        : "border-border bg-surface-secondary text-secondary hover:border-border-strong hover:text-ink",
                    )}
                  >
                    <Icon
                      className="h-3.5 w-3.5"
                      strokeWidth={1.75}
                      aria-hidden="true"
                    />
                    {option.label}
                  </button>
                );
              })}
            </div>
          </SettingsSection>

          <SettingsSection
            icon={Cpu}
            title="运行信息"
            description="应用版本、TDLib 与当前网络出口。"
          >
            <dl className="divide-y divide-border">
              <SettingRow label="应用版本" value={settings?.version ?? "—"} />
              <SettingRow
                label="TDLib 版本"
                value={settings?.tdlibVersion ?? "—"}
              />
              <SettingRow
                label="TDLib 原生库"
                value={settings?.tdlibLibrary ?? "—"}
              />
              <SettingRow
                label="代理"
                value={settings?.proxy ?? "直连（未检测到代理）"}
              />
            </dl>
          </SettingsSection>

          <UpdateCard version={settings?.version ?? "—"} />

          <SettingsSection
            icon={HardDrive}
            title="存储路径"
            description="业务数据、日志与事件保留策略都保存在本机。"
          >
            <dl className="divide-y divide-border">
              <SettingRow
                label="业务数据库"
                value={settings?.databasePath ?? "—"}
                copyable
              />
              <SettingRow
                label="数据目录"
                value={settings?.dataDir ?? "—"}
                copyable
              />
              <SettingRow
                label="日志目录"
                value={settings?.logDir ?? "—"}
                copyable
              />
              <SettingRow
                label="事件保留"
                value={settings ? `${settings.eventRetentionDays} 天` : "—"}
              />
            </dl>
          </SettingsSection>

          <SettingsSection
            icon={KeyRound}
            title="Telegram API"
            description="凭据来源与登录信息的保存边界。"
          >
            <div className="space-y-3 px-5 py-4 text-[13px] leading-6 text-secondary">
              <p>
                发布版在构建时内置 API ID 与 API Hash（仓库不保存凭据）；本地开发可用配置文件的{" "}
                <code className="rounded bg-surface-secondary px-1 py-0.5 font-mono text-[12px] text-ink">
                  telegram.apiId
                </code>{" "}
                /{" "}
                <code className="rounded bg-surface-secondary px-1 py-0.5 font-mono text-[12px] text-ink">
                  telegram.apiHash
                </code>{" "}
                覆盖。
              </p>
              <p>
                二步验证密码不会写入配置文件；登录过程中的验证码与密码不进入日志。
              </p>
            </div>
          </SettingsSection>
        </>
      )}
    </div>
  );
}
