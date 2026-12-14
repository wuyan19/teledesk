import { useQuery } from "@tanstack/react-query";

import { Badge } from "../../components/common/Badge";
import { Card } from "../../components/common/Card";
import { PageHeader } from "../../components/common/PageHeader";
import { api } from "../../lib/api";
import { UpdateCard } from "./components/UpdateCard";

function SettingRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex flex-wrap items-baseline justify-between gap-2 px-5 py-3">
      <dt className="text-[12px] text-muted">{label}</dt>
      <dd className="max-w-[70%] truncate font-mono text-[11px] text-ink">
        {value}
      </dd>
    </div>
  );
}

export function SettingsPage() {
  const settingsQuery = useQuery({
    queryKey: ["app-settings"],
    queryFn: api.appSettings,
  });
  const settings = settingsQuery.data;

  return (
    <div className="mx-auto max-w-3xl space-y-5">
      <PageHeader
        eyebrow="System"
        title="系统设置"
        description="运行路径、只读配置与应用更新；发布版内置 Telegram 凭据，代理与安全选项后续接入。"
        actions={
          <Badge tone={settings?.telegramConfigured ? "ok" : "warn"}>
            Telegram {settings?.telegramConfigured ? "已配置" : "未配置"}
          </Badge>
        }
      />

      <Card>
        <header className="border-b border-line px-5 py-4">
          <p className="font-mono text-[9px] uppercase tracking-[0.2em] text-muted">
            运行信息
          </p>
        </header>
        <dl className="divide-y divide-line">
          <SettingRow label="应用版本" value={settings?.version ?? "—"} />
          <SettingRow label="TDLib 版本" value={settings?.tdlibVersion ?? "—"} />
          <SettingRow label="TDLib 原生库" value={settings?.tdlibLibrary ?? "—"} />
          <SettingRow
            label="代理"
            value={settings?.proxy ?? "直连（未检测到代理）"}
          />
        </dl>
      </Card>

      <UpdateCard version={settings?.version ?? "—"} />

      <Card>
        <header className="border-b border-line px-5 py-4">
          <p className="font-mono text-[9px] uppercase tracking-[0.2em] text-muted">
            存储路径
          </p>
        </header>
        <dl className="divide-y divide-line">
          <SettingRow label="业务数据库" value={settings?.databasePath ?? "—"} />
          <SettingRow label="数据目录" value={settings?.dataDir ?? "—"} />
          <SettingRow label="日志目录" value={settings?.logDir ?? "—"} />
        </dl>
      </Card>

      <Card>
        <header className="border-b border-line px-5 py-4">
          <p className="font-mono text-[9px] uppercase tracking-[0.2em] text-muted">
            Telegram API
          </p>
        </header>
        <div className="px-5 py-4 text-[12px] leading-relaxed text-muted">
          发布版在构建时内置 API ID 与 API Hash（仓库不保存凭据）；本地开发可用配置文件的{" "}
          <code className="font-mono text-[11px] text-ink">telegram.apiId</code> /{" "}
          <code className="font-mono text-[11px] text-ink">telegram.apiHash</code>{" "}
          覆盖。二步验证密码与 TDLib 数据库密钥将在阶段 2 迁移到 Windows
          Credential Manager / DPAPI。
        </div>
      </Card>
    </div>
  );
}
