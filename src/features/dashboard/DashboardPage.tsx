import { useQuery } from "@tanstack/react-query";
import { Database, Gauge, RefreshCw, Users, Wifi } from "lucide-react";
import { useEffect } from "react";

import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { PageHeader } from "../../components/common/PageHeader";
import { api } from "../../lib/api";
import { subscribeToEvents } from "../../lib/events";
import { useEventStore } from "../../stores/events";
import { EventFeed } from "./components/EventFeed";
import { MetricTile } from "./components/MetricTile";
import { PhaseCard } from "./components/PhaseCard";
import { SignalRail } from "./components/SignalRail";

export function DashboardPage() {
  const statusQuery = useQuery({
    queryKey: ["system-status"],
    queryFn: api.systemStatus,
  });
  const accountsQuery = useQuery({
    queryKey: ["accounts"],
    queryFn: api.listAccounts,
  });
  const events = useEventStore((state) => state.events);
  const connected = useEventStore((state) => state.connected);

  useEffect(() => {
    let active = true;
    let unsubscribe: (() => void) | undefined;
    subscribeToEvents().then((dispose) => {
      if (active) {
        unsubscribe = dispose;
      } else {
        dispose();
      }
    });
    return () => {
      active = false;
      unsubscribe?.();
    };
  }, []);

  const status = statusQuery.data;

  const refresh = () => {
    void statusQuery.refetch();
    void accountsQuery.refetch();
  };

  return (
    <div className="mx-auto max-w-6xl space-y-5">
      <PageHeader
        eyebrow="Overview"
        title="运行概览"
        description="账号、消息与任务的整体状态；后台服务独立于窗口生命周期运行。"
        actions={
          <>
            <Badge tone={statusQuery.isError ? "err" : "ok"}>
              {statusQuery.isError ? "后端未连接" : "运行中"}
            </Badge>
            <Button
              variant="outline"
              size="sm"
              onClick={refresh}
              disabled={statusQuery.isFetching}
            >
              <RefreshCw
                className={
                  statusQuery.isFetching
                    ? "h-3.5 w-3.5 animate-spin"
                    : "h-3.5 w-3.5"
                }
              />
              刷新状态
            </Button>
          </>
        }
      />

      {statusQuery.isError ? (
        <div className="rounded-lg border border-err/30 bg-err/5 px-4 py-3 text-[12px] text-err">
          无法读取后端状态：
          {statusQuery.error instanceof Error
            ? statusQuery.error.message
            : "未知错误"}
        </div>
      ) : null}

      <SignalRail accounts={accountsQuery.data ?? []} />

      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <MetricTile
          icon={Users}
          label="账号"
          value={status ? String(status.accounts) : "—"}
          hint="已登记 Telegram 账号"
        />
        <MetricTile
          icon={Wifi}
          label="在线客户端"
          value={status ? String(status.connectedClients) : "—"}
          hint="独立 TDLib 连接"
        />
        <MetricTile
          icon={Gauge}
          label="事件队列"
          value={status ? String(status.eventCapacity) : "—"}
          hint="有界广播容量"
        />
        <MetricTile
          icon={Database}
          label="TDLib"
          value={status?.tdlibVersion ?? "—"}
          hint="随应用分发的原生库"
        />
      </div>

      <p className="font-mono text-[10px] text-muted">
        数据目录 · {status?.dataDir ?? "—"}
      </p>

      <div className="grid gap-4 xl:grid-cols-[1.55fr_1fr]">
        <EventFeed events={events} connected={connected} />
        <PhaseCard />
      </div>
    </div>
  );
}
