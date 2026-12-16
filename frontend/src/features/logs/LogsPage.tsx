import { useMutation, useQuery } from "@tanstack/react-query";
import { Download, RefreshCw, ScrollText, Search } from "lucide-react";
import { useState, type FormEvent } from "react";

import { Alert } from "../../components/common/Alert";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { PageHeader } from "../../components/common/PageHeader";
import { EmptyState, LoadingState } from "../../components/common/StateViews";
import { api } from "../../lib/api";
import { errorMessage, formatDateTimeSeconds } from "../../lib/format";
import { useManualRefresh } from "../../lib/useManualRefresh";
import type { LogLevel, LogQuery } from "../../types/api";

const levels: { value: "" | LogLevel; label: string }[] = [
  { value: "", label: "全部级别" },
  { value: "error", label: "Error 及以上" },
  { value: "warn", label: "Warn 及以上" },
  { value: "info", label: "Info 及以上" },
  { value: "debug", label: "Debug 及以上" },
  { value: "trace", label: "Trace 及以上" },
];

const ranges: { value: string; label: string; hours: number | null }[] = [
  { value: "1h", label: "最近 1 小时", hours: 1 },
  { value: "24h", label: "最近 24 小时", hours: 24 },
  { value: "7d", label: "最近 7 天", hours: 24 * 7 },
  { value: "all", label: "全部时间", hours: null },
];

function sinceFor(range: string): string | null {
  const hours = ranges.find((item) => item.value === range)?.hours;
  if (!hours) {
    return null;
  }
  return new Date(Date.now() - hours * 60 * 60 * 1000).toISOString();
}

function levelTone(level: string): "danger" | "warning" | "info" | "neutral" {
  switch (level.toUpperCase()) {
    case "ERROR":
      return "danger";
    case "WARN":
      return "warning";
    case "INFO":
      return "info";
    default:
      return "neutral";
  }
}

interface Notice {
  tone: "success" | "error";
  text: string;
}

export function LogsPage() {
  const [level, setLevel] = useState<"" | LogLevel>("");
  const [range, setRange] = useState("24h");
  const [keywordDraft, setKeywordDraft] = useState("");
  const [keyword, setKeyword] = useState("");
  const [notice, setNotice] = useState<Notice | null>(null);

  const buildQuery = (): LogQuery => ({
    level: level || null,
    keyword: keyword || null,
    since: sinceFor(range),
    until: null,
    limit: 300,
  });

  const logsQuery = useQuery({
    queryKey: ["logs", level, range, keyword],
    queryFn: () => api.listLogs(buildQuery()),
    refetchInterval: 5000,
  });
  const logs = logsQuery.data ?? [];
  const { refreshing, refresh } = useManualRefresh();
  const hasFilters = level !== "" || range !== "24h" || Boolean(keyword);

  const exportMutation = useMutation({
    mutationFn: () => api.exportLogs({ ...buildQuery(), limit: 3000 }),
    onSuccess: (result) =>
      setNotice({
        tone: "success",
        text: `已导出 ${result.lines} 行到：${result.path}`,
      }),
    onError: (error) =>
      setNotice({
        tone: "error",
        text: `导出失败：${errorMessage(error)}`,
      }),
  });

  const submitSearch = (event: FormEvent) => {
    event.preventDefault();
    setKeyword(keywordDraft.trim());
    setNotice(null);
  };

  const clearFilters = () => {
    setLevel("");
    setRange("24h");
    setKeywordDraft("");
    setKeyword("");
    setNotice(null);
  };

  return (
    <div className="mx-auto w-full max-w-[1240px]">
      <PageHeader
        title="日志管理"
        description="按级别、时间与关键词检索运行日志；导出文件内容与界面筛选条件一致。"
        actions={
          <>
            <Badge tone={logsQuery.isError ? "danger" : "neutral"}>
              {logs.length} 条
            </Badge>
            <Button
              variant="outline"
              size="sm"
              onClick={() => void refresh(() => logsQuery.refetch())}
              disabled={refreshing}
              aria-busy={refreshing}
            >
              <RefreshCw
                className={
                  refreshing
                    ? "h-3.5 w-3.5 animate-spin"
                    : "h-3.5 w-3.5"
                }
                strokeWidth={1.75}
              />
              刷新
            </Button>
            <Button
              size="sm"
              onClick={() => exportMutation.mutate()}
              disabled={exportMutation.isPending || logs.length === 0}
              aria-busy={exportMutation.isPending}
            >
              <Download className="h-3.5 w-3.5" strokeWidth={1.75} />
              导出
            </Button>
          </>
        }
      />

      <Card className="mt-6 p-4">
        <div className="grid gap-3 md:grid-cols-[minmax(150px,0.7fr)_1fr_minmax(220px,1.6fr)]">
          <label className="block" htmlFor="log-level">
            <span className="field-label">最低级别</span>
            <select
              id="log-level"
              value={level}
              onChange={(event) =>
                setLevel(event.target.value as "" | LogLevel)
              }
              className="field mt-2"
            >
              {levels.map((item) => (
                <option key={item.value} value={item.value}>
                  {item.label}
                </option>
              ))}
            </select>
          </label>

          <label className="block" htmlFor="log-range">
            <span className="field-label">时间范围</span>
            <select
              id="log-range"
              value={range}
              onChange={(event) => setRange(event.target.value)}
              className="field mt-2"
            >
              {ranges.map((item) => (
                <option key={item.value} value={item.value}>
                  {item.label}
                </option>
              ))}
            </select>
          </label>

          <form onSubmit={submitSearch} className="block">
            <label htmlFor="log-keyword" className="field-label">
              关键词
            </label>
            <div className="mt-2 flex gap-2">
              <div className="relative min-w-0 flex-1">
                <Search
                  className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-muted"
                  strokeWidth={1.75}
                  aria-hidden="true"
                />
                <input
                  id="log-keyword"
                  value={keywordDraft}
                  onChange={(event) => setKeywordDraft(event.target.value)}
                  placeholder="消息、目标模块或原始行"
                  className="field pr-2 pl-8"
                />
              </div>
              <Button type="submit" variant="outline" size="sm" className="h-9">
                搜索
              </Button>
            </div>
          </form>
        </div>

        <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
          <p className="text-[11px] text-secondary">
            {keyword ? (
              <>
                当前关键词：
                <span className="font-mono text-secondary">{keyword}</span>
              </>
            ) : (
              "筛选条件变化后自动刷新；界面最多显示最近 300 条。"
            )}
          </p>
          {hasFilters ? (
            <Button variant="ghost" size="sm" onClick={clearFilters}>
              清除筛选
            </Button>
          ) : null}
        </div>

        {notice ? (
          <Alert
            tone={notice.tone}
            className="mt-3"
            onDismiss={() => setNotice(null)}
          >
            <span className="break-all">{notice.text}</span>
          </Alert>
        ) : null}
      </Card>

      <Card className="mt-4 overflow-hidden">
        {logsQuery.isPending ? (
          <LoadingState label="正在读取日志…" />
        ) : logsQuery.isError ? (
          <div className="p-4">
            <Alert tone="error" title="无法读取日志">
              {errorMessage(logsQuery.error)}
            </Alert>
          </div>
        ) : logs.length === 0 ? (
          <EmptyState
            icon={ScrollText}
            title="没有匹配的日志"
            description={
              hasFilters
                ? "当前筛选条件下没有日志，可以扩大时间范围或清除筛选。"
                : "运行中的日志按天写入日志目录，新写入的内容会在刷新后出现。"
            }
            action={
              hasFilters ? (
                <Button variant="outline" size="sm" onClick={clearFilters}>
                  清除筛选
                </Button>
              ) : null
            }
            className="py-14"
          />
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[900px] table-fixed text-left">
              <thead>
                <tr className="border-b border-border micro-label">
                  <th scope="col" className="w-[150px] px-5 py-2.5 font-medium">
                    时间
                  </th>
                  <th scope="col" className="w-[84px] px-3 py-2.5 font-medium">
                    级别
                  </th>
                  <th scope="col" className="w-[150px] px-3 py-2.5 font-medium">
                    目标
                  </th>
                  <th scope="col" className="px-3 py-2.5 font-medium">
                    消息
                  </th>
                  <th scope="col" className="w-[160px] px-5 py-2.5 font-medium">
                    文件
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {logs.map((log, index) => (
                  <tr
                    key={`${log.file}-${log.timestamp}-${index}-${log.raw.slice(0, 24)}`}
                    className="align-top transition-colors hover:bg-surface-hover"
                  >
                    <td className="px-5 py-2.5 font-mono text-[11px] text-secondary">
                      {formatDateTimeSeconds(log.timestamp)}
                    </td>
                    <td className="px-3 py-2.5">
                      <Badge tone={levelTone(log.level)}>{log.level}</Badge>
                    </td>
                    <td
                      className="truncate px-3 py-2.5 font-mono text-[11px] text-secondary"
                      title={log.target ?? undefined}
                    >
                      {log.target ?? "—"}
                    </td>
                    <td className="px-3 py-2.5 text-[12px] leading-relaxed text-ink">
                      <details className="group">
                        <summary className="cursor-pointer list-none break-words whitespace-pre-wrap focus-visible:outline-primary [&::-webkit-details-marker]:hidden">
                          {log.message || "（空消息）"}
                        </summary>
                        <pre className="mt-2 max-h-56 overflow-auto rounded-control border border-border bg-surface-secondary p-2 font-mono text-[11px] leading-relaxed text-secondary whitespace-pre-wrap break-all">
                          {log.raw}
                        </pre>
                      </details>
                    </td>
                    <td
                      className="truncate px-5 py-2.5 font-mono text-[11px] text-secondary"
                      title={log.file}
                    >
                      {log.file}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>
    </div>
  );
}
