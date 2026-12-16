import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  CalendarClock,
  History,
  Loader2,
  Pause,
  Play,
  Plus,
  RefreshCw,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState, type FormEvent } from "react";

import { Alert } from "../../components/common/Alert";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Card } from "../../components/common/Card";
import { ConfirmDialog } from "../../components/common/ConfirmDialog";
import { IconButton } from "../../components/common/IconButton";
import { LinkButton } from "../../components/common/LinkButton";
import { PageHeader } from "../../components/common/PageHeader";
import { EmptyState, LoadingState } from "../../components/common/StateViews";
import { UnsavedChangesGuard } from "../../components/common/UnsavedChangesGuard";
import { api } from "../../lib/api";
import { errorMessage, formatDateTime, formatDateTimeSeconds } from "../../lib/format";
import { useManualRefresh } from "../../lib/useManualRefresh";
import { cn } from "../../lib/utils";
import { toast } from "../../stores/toasts";
import type {
  Account,
  TaskExecution,
  TaskOverview,
  TaskSchedule,
  TaskStatus,
} from "../../types/api";

const taskStatusMeta: Record<
  TaskStatus,
  { label: string; tone: "info" | "warning" | "success" | "danger" }
> = {
  enabled: { label: "启用", tone: "info" },
  paused: { label: "暂停", tone: "warning" },
  completed: { label: "已完成", tone: "success" },
  failed: { label: "失败", tone: "danger" },
};

const executionStatusMeta: Record<
  TaskExecution["status"],
  { label: string; tone: "success" | "info" | "danger" | "offline" }
> = {
  succeeded: { label: "成功", tone: "success" },
  failed: { label: "失败", tone: "danger" },
  running: { label: "执行中", tone: "info" },
  cancelled: { label: "已取消", tone: "offline" },
};

function scheduleLabel(schedule: TaskSchedule): string {
  return schedule.kind === "every"
    ? `每 ${schedule.seconds} 秒`
    : `一次性 · ${formatDateTime(schedule.at)}`;
}

function defaultOnceValue(): string {
  const date = new Date(Date.now() + 60 * 60 * 1000);
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(
    date.getHours(),
  )}:${pad(date.getMinutes())}`;
}

function durationLabel(start: string, end: string | null): string {
  if (!end) {
    return "—";
  }
  const millis = new Date(end).getTime() - new Date(start).getTime();
  if (!Number.isFinite(millis) || millis < 0) {
    return "—";
  }
  return millis < 1000 ? `${millis} ms` : `${(millis / 1000).toFixed(1)} s`;
}

function accountLabel(accounts: Account[], accountId: string | null): string {
  if (!accountId) {
    return "—";
  }
  const account = accounts.find((item) => item.id === accountId);
  return account?.displayName || account?.phone || `#${accountId.slice(0, 8)}`;
}

export function SchedulerPage() {
  const queryClient = useQueryClient();
  const accountsQuery = useQuery({
    queryKey: ["accounts"],
    queryFn: api.listAccounts,
  });
  const accounts = accountsQuery.data ?? [];

  const tasksQuery = useQuery({
    queryKey: ["tasks"],
    queryFn: api.listTaskOverview,
    refetchInterval: 3000,
  });
  const tasks = tasksQuery.data ?? [];
  const { refreshing: tasksRefreshing, refresh: refreshTasksManually } =
    useManualRefresh();

  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [formOpen, setFormOpen] = useState(false);
  const [formAccountId, setFormAccountId] = useState<string | null>(null);
  const [ruleId, setRuleId] = useState("");
  const [name, setName] = useState("");
  const [scheduleKind, setScheduleKind] = useState<"every" | "once">("every");
  const [seconds, setSeconds] = useState("60");
  const [at, setAt] = useState(defaultOnceValue);
  const [actionError, setActionError] = useState<string | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<TaskOverview | null>(null);
  const [formDirty, setFormDirty] = useState(false);
  const [pendingFormAction, setPendingFormAction] = useState<
    { type: "close" } | { type: "select"; taskId: string } | { type: "create" } | null
  >(null);

  useEffect(() => {
    if (formOpen && !formAccountId && accounts.length > 0) {
      setFormAccountId(accounts[0].id);
    }
  }, [formOpen, formAccountId, accounts]);

  useEffect(() => {
    if (formOpen) {
      return;
    }
    if (tasks.length === 0) {
      if (selectedId !== null) {
        setSelectedId(null);
      }
      return;
    }
    if (
      selectedId === null ||
      !tasks.some((task) => task.id === selectedId)
    ) {
      setSelectedId(tasks[0].id);
    }
  }, [tasks, selectedId, formOpen]);

  const rulesQuery = useQuery({
    queryKey: ["automation-rules", formAccountId],
    enabled: formOpen && Boolean(formAccountId),
    queryFn: () => api.listRules(formAccountId as string),
  });
  const rules = rulesQuery.data ?? [];

  const scheduledRuleIds = useMemo(
    () =>
      new Set(
        tasks.flatMap((task) =>
          task.taskType.kind === "automation_rule" ? [task.taskType.ruleId] : [],
        ),
      ),
    [tasks],
  );
  const eligibleRules = useMemo(
    () =>
      rules.filter(
        (rule) =>
          rule.enabled &&
          rule.trigger.kind !== "timer" &&
          rule.actions.length > 0 &&
          rule.actions.every((action) => action.kind === "send_text") &&
          !scheduledRuleIds.has(rule.id),
      ),
    [rules, scheduledRuleIds],
  );

  useEffect(() => {
    if (!formOpen) {
      return;
    }
    if (eligibleRules.length === 0) {
      if (ruleId) {
        setRuleId("");
      }
      return;
    }
    if (!eligibleRules.some((rule) => rule.id === ruleId)) {
      setRuleId(eligibleRules[0].id);
      setName(eligibleRules[0].name);
    }
  }, [formOpen, eligibleRules, ruleId]);

  const selectedTask = tasks.find((task) => task.id === selectedId) ?? null;
  const executionsQuery = useQuery({
    queryKey: ["task-executions", selectedId],
    enabled: Boolean(selectedId),
    queryFn: () => api.taskExecutions(selectedId as string, 50),
    refetchInterval: 5000,
  });
  const executions = executionsQuery.data ?? [];
  const {
    refreshing: executionsRefreshing,
    refresh: refreshExecutionsManually,
  } = useManualRefresh();

  const invalidateTasks = () => {
    void queryClient.invalidateQueries({ queryKey: ["tasks"] });
  };

  const createMutation = useMutation({
    mutationFn: () => {
      if (!ruleId) {
        throw new Error("请选择自动化规则");
      }
      const schedule: TaskSchedule =
        scheduleKind === "every"
          ? { kind: "every", seconds: Number(seconds) }
          : { kind: "once", at: new Date(at).toISOString() };
      return api.createTask(ruleId, name, schedule);
    },
    onSuccess: (task) => {
      setFormOpen(false);
      setSelectedId(task.id);
      setActionError(null);
      setFormDirty(false);
      invalidateTasks();
      toast.success("定时任务已创建", `「${task.name}」已加入调度`);
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const runMutation = useMutation({
    mutationFn: (taskId: string) => api.runTaskNow(taskId),
    onSuccess: () => {
      setActionError(null);
      invalidateTasks();
      void queryClient.invalidateQueries({
        queryKey: ["task-executions", selectedId],
      });
      toast.success("已提交立即执行", "本次执行不会改变原有调度周期");
    },
    onError: (error) => {
      setActionError(errorMessage(error));
      invalidateTasks();
      void queryClient.invalidateQueries({
        queryKey: ["task-executions", selectedId],
      });
    },
  });

  const statusMutation = useMutation({
    mutationFn: (status: "enabled" | "paused") => {
      if (!selectedTask) {
        throw new Error("请先选择任务");
      }
      return api.setTaskStatus(selectedTask.id, status);
    },
    onSuccess: (_task, status) => {
      setActionError(null);
      invalidateTasks();
      toast.success(status === "enabled" ? "任务已启用" : "任务已暂停");
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const deleteMutation = useMutation({
    mutationFn: (taskId: string) => api.deleteTask(taskId),
    onSuccess: (_result, taskId) => {
      setActionError(null);
      setSelectedId(null);
      queryClient.setQueryData<TaskOverview[]>(
        ["tasks"],
        (current) => current?.filter((task) => task.id !== taskId),
      );
      invalidateTasks();
      toast.success("定时任务已删除");
    },
    onError: (error) => setActionError(errorMessage(error)),
  });

  const openCreateForm = () => {
    setFormDirty(false);
    setFormOpen(true);
    setSelectedId(null);
    setRuleId("");
    setName("");
    setScheduleKind("every");
    setSeconds("60");
    setAt(defaultOnceValue());
    setActionError(null);
    if (!formAccountId && accounts.length > 0) {
      setFormAccountId(accounts[0].id);
    }
  };

  const closeCreateForm = () => {
    setFormOpen(false);
    setActionError(null);
    setFormDirty(false);
  };

  const requestOpenForm = () => {
    if (formOpen && formDirty) {
      setPendingFormAction({ type: "create" });
      return;
    }
    openCreateForm();
  };

  const requestCloseForm = () => {
    if (formDirty) {
      setPendingFormAction({ type: "close" });
      return;
    }
    closeCreateForm();
  };

  const requestSelectTask = (taskId: string) => {
    if (formOpen && formDirty) {
      setPendingFormAction({ type: "select", taskId });
      return;
    }
    setSelectedId(taskId);
    setFormOpen(false);
    setActionError(null);
    setFormDirty(false);
  };

  const confirmPendingFormAction = () => {
    const pending = pendingFormAction;
    if (!pending) {
      return;
    }
    setPendingFormAction(null);
    if (pending.type === "close") {
      closeCreateForm();
    } else if (pending.type === "create") {
      openCreateForm();
    } else {
      setSelectedId(pending.taskId);
      setFormOpen(false);
      setActionError(null);
      setFormDirty(false);
    }
  };

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!name.trim()) {
      setActionError("请填写任务名称");
      return;
    }
    if (scheduleKind === "every") {
      const value = Number(seconds);
      if (!Number.isFinite(value) || value <= 0) {
        setActionError("调度周期必须是大于 0 的秒数");
        return;
      }
    } else if (!at || new Date(at).getTime() <= Date.now()) {
      setActionError("一次性任务的执行时间必须晚于当前时间");
      return;
    }
    createMutation.mutate();
  };

  return (
    <div className="mx-auto w-full max-w-[1240px]">
      <PageHeader
        title="任务调度"
        description="定时规则自动生成托管任务；也可以为只含发送文本动作的规则创建一次性或周期任务，并查看执行记录。"
        actions={
          <>
            <Badge tone={tasksQuery.isError ? "danger" : "neutral"}>
              {tasks.length} 个任务
            </Badge>
            <Button
              variant="outline"
              size="sm"
              onClick={() =>
                void refreshTasksManually(() => tasksQuery.refetch())
              }
              disabled={tasksRefreshing}
              aria-busy={tasksRefreshing}
            >
              <RefreshCw
                className={
                  tasksRefreshing
                    ? "h-3.5 w-3.5 animate-spin"
                    : "h-3.5 w-3.5"
                }
                strokeWidth={1.75}
              />
              刷新
            </Button>
          </>
        }
      />

      {accountsQuery.isError ? (
        <Alert tone="error" className="mt-4" title="无法读取账号">
          {errorMessage(accountsQuery.error)}
        </Alert>
      ) : null}

      {!accountsQuery.isPending &&
      !accountsQuery.isError &&
      accounts.length === 0 ? (
        <Alert
          tone="warning"
          className="mt-4"
          title="还没有可用的 Telegram 账号"
          action={
            <LinkButton to="/accounts" variant="outline" size="sm">
              前往账号管理
            </LinkButton>
          }
        >
          定时任务需要通过账号执行；登录账号后再创建或运行任务。
        </Alert>
      ) : null}

      {tasksQuery.isError && tasks.length > 0 ? (
        <Alert tone="error" className="mt-4" title="无法读取任务">
          {errorMessage(tasksQuery.error)}
        </Alert>
      ) : null}

      <div className="mt-6 grid items-start gap-4 lg:grid-cols-[minmax(300px,360px)_minmax(0,1fr)]">
        <Card className="flex flex-col overflow-hidden">
          <header className="flex items-center justify-between border-b border-border px-4 py-3">
            <div className="flex items-center gap-2">
              <CalendarClock
                className="h-4 w-4 text-secondary"
                strokeWidth={1.75}
                aria-hidden="true"
              />
              <h2 className="text-[14px] font-medium text-ink">任务</h2>
              <span className="font-mono text-[11px] text-secondary">
                {tasks.length}
              </span>
            </div>
            <Button
              variant="outline"
              size="sm"
              onClick={requestOpenForm}
              disabled={accounts.length === 0}
            >
              <Plus className="h-3.5 w-3.5" />
              新建
            </Button>
          </header>

          {tasksQuery.isPending ? (
            <LoadingState label="正在读取任务…" className="flex-1" />
          ) : tasksQuery.isError && tasks.length === 0 ? (
            <div className="p-3">
              <Alert tone="error" title="无法读取任务">
                {errorMessage(tasksQuery.error)}
              </Alert>
            </div>
          ) : tasks.length === 0 ? (
            <EmptyState
              icon={CalendarClock}
              title="还没有定时任务"
              description="定时触发的规则会自动出现在这里，也可以新建任务按计划发送文本。"
              action={
                accounts.length === 0 ? (
                  <LinkButton to="/accounts" variant="outline" size="sm">
                    前往账号管理
                  </LinkButton>
                ) : (
                  <Button variant="outline" size="sm" onClick={requestOpenForm}>
                    <Plus className="h-3.5 w-3.5" strokeWidth={1.75} />
                    新建任务
                  </Button>
                )
              }
              className="flex-1 py-10"
            />
          ) : (
            <div className="divide-y divide-border">
              {tasks.map((task) => {
                const meta = taskStatusMeta[task.status];
                return (
                  <button
                    key={task.id}
                    type="button"
                    aria-pressed={selectedId === task.id && !formOpen}
                    onClick={() => requestSelectTask(task.id)}
                    className={cn(
                      "block w-full px-4 py-3 text-left transition-colors hover:bg-surface-hover focus-visible:-outline-offset-2 focus-visible:outline-primary",
                      selectedId === task.id && !formOpen && "bg-surface-selected",
                    )}
                  >
                    <span className="flex items-center gap-2">
                      <span className="min-w-0 flex-1 truncate text-[13px] font-medium text-ink">
                        {task.name}
                      </span>
                      {task.managed ? (
                        <Badge tone="primary">托管</Badge>
                      ) : null}
                      <Badge tone={meta.tone}>{meta.label}</Badge>
                    </span>
                    <span className="mt-1 flex items-center gap-2 truncate text-[11px] text-secondary">
                      <span className="truncate">{scheduleLabel(task.schedule)}</span>
                      <span className="ml-auto shrink-0">
                        {task.ruleName ?? "关联规则已删除"}
                      </span>
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </Card>

        <Card className="flex flex-col overflow-hidden">
          {formOpen ? (
            <form onSubmit={submit} className="flex flex-col">
              <header className="flex items-center justify-between border-b border-border px-5 py-3">
                <div>
                  <h2 className="text-[15px] font-medium text-ink">新建任务</h2>
                  <p className="mt-1 text-[12px] text-secondary">
                    按计划发送规则文本
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  {formDirty ? <Badge tone="warning">未保存</Badge> : null}
                  <IconButton
                    label="关闭新建任务"
                    onClick={requestCloseForm}
                  >
                    <X className="h-3.5 w-3.5" />
                  </IconButton>
                </div>
              </header>

              <div className="space-y-5 px-5 py-4">
                <label className="block" htmlFor="task-account">
                  <span className="field-label">账号</span>
                  <select
                    id="task-account"
                    value={formAccountId ?? ""}
                    onChange={(event) => {
                      setFormDirty(true);
                      setFormAccountId(event.target.value || null);
                      setRuleId("");
                      setName("");
                    }}
                    disabled={!accounts.length}
                    className="field mt-2"
                  >
                    {!accounts.length ? (
                      <option value="">尚未登录账号</option>
                    ) : null}
                    {accounts.map((account) => (
                      <option key={account.id} value={account.id}>
                        {account.displayName || account.phone}
                      </option>
                    ))}
                  </select>
                </label>

                <label className="block" htmlFor="task-rule">
                  <span className="field-label">自动化规则</span>
                  <select
                    id="task-rule"
                    value={ruleId}
                    onChange={(event) => {
                      setFormDirty(true);
                      const value = event.target.value;
                      setRuleId(value);
                      const rule = eligibleRules.find((item) => item.id === value);
                      if (rule) {
                        setName(rule.name);
                      }
                    }}
                    disabled={!eligibleRules.length}
                    className="field mt-2"
                  >
                    {!eligibleRules.length ? (
                      <option value="">没有可调度的规则</option>
                    ) : null}
                    {eligibleRules.map((rule) => (
                      <option key={rule.id} value={rule.id}>
                        {rule.name}
                      </option>
                    ))}
                  </select>
                </label>

                {rulesQuery.isLoading ? (
                  <p className="text-[12px] text-secondary">正在读取规则……</p>
                ) : eligibleRules.length === 0 ? (
                  <Alert
                    tone="info"
                    action={
                      <LinkButton to="/automation" variant="ghost" size="sm">
                        前往自动化规则
                      </LinkButton>
                    }
                  >
                    需要一条已启用、只包含「发送文本」动作且尚未调度的规则。
                  </Alert>
                ) : null}

                <label className="block" htmlFor="task-name">
                  <span className="field-label">任务名称</span>
                  <input
                    id="task-name"
                    value={name}
                    onChange={(event) => {
                      setFormDirty(true);
                      setName(event.target.value);
                    }}
                    placeholder="例如：每日早报"
                    className="field mt-2"
                  />
                </label>

                <div>
                  <span className="field-label">调度方式</span>
                  <div className="mt-2 flex gap-2">
                    <button
                      type="button"
                      onClick={() => {
                        setFormDirty(true);
                        setScheduleKind("every");
                      }}
                      aria-pressed={scheduleKind === "every"}
                      className={cn(
                        "h-8 rounded-control border px-3 text-[12px] transition-colors focus-visible:outline-primary",
                        scheduleKind === "every"
                          ? "border-primary bg-primary text-on-primary"
                          : "border-border bg-surface-secondary text-secondary hover:text-ink",
                      )}
                    >
                      周期任务
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setFormDirty(true);
                        setScheduleKind("once");
                      }}
                      aria-pressed={scheduleKind === "once"}
                      className={cn(
                        "h-8 rounded-control border px-3 text-[12px] transition-colors focus-visible:outline-primary",
                        scheduleKind === "once"
                          ? "border-primary bg-primary text-on-primary"
                          : "border-border bg-surface-secondary text-secondary hover:text-ink",
                      )}
                    >
                      一次性任务
                    </button>
                  </div>
                  {scheduleKind === "every" ? (
                    <label className="mt-2 block">
                      <span className="text-[12px] text-secondary">间隔秒数</span>
                      <input
                        type="number"
                        min={1}
                        value={seconds}
                        onChange={(event) => {
                          setFormDirty(true);
                          setSeconds(event.target.value);
                        }}
                        className="field mt-1.5 font-mono"
                      />
                    </label>
                  ) : (
                    <label className="mt-2 block">
                      <span className="text-[12px] text-secondary">执行时间</span>
                      <input
                        type="datetime-local"
                        value={at}
                        onChange={(event) => {
                          setFormDirty(true);
                          setAt(event.target.value);
                        }}
                        className="field mt-1.5 font-mono"
                      />
                    </label>
                  )}
                </div>

                <p className="text-[11px] leading-relaxed text-secondary">
                  定时执行只运行规则中的固定文本动作；规则的「收到消息」触发条件不会参与。
                </p>
                {actionError ? (
                  <Alert tone="error" title="无法创建任务">
                    {actionError}
                  </Alert>
                ) : null}
              </div>

              <div className="flex items-center justify-end gap-2 border-t border-border px-5 py-3">
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={requestCloseForm}
                >
                  取消
                </Button>
                <Button
                  type="submit"
                  size="sm"
                  disabled={createMutation.isPending || !eligibleRules.length}
                  aria-busy={createMutation.isPending}
                >
                  {createMutation.isPending ? (
                    <Loader2
                      className="h-3.5 w-3.5 animate-spin"
                      strokeWidth={1.75}
                    />
                  ) : null}
                  创建任务
                </Button>
              </div>
            </form>
          ) : selectedTask ? (
            <div className="flex flex-col">
              <header className="flex flex-wrap items-start justify-between gap-3 border-b border-border px-5 py-4">
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <h2 className="truncate text-[15px] font-medium text-ink">
                      {selectedTask.name}
                    </h2>
                    <Badge tone={taskStatusMeta[selectedTask.status].tone}>
                      {taskStatusMeta[selectedTask.status].label}
                    </Badge>
                    {selectedTask.managed ? (
                      <Badge tone="primary">规则托管</Badge>
                    ) : null}
                  </div>
                  <p className="mt-1 font-mono text-[11px] text-secondary">
                    {scheduleLabel(selectedTask.schedule)}
                  </p>
                </div>
                <div className="flex flex-wrap items-center justify-end gap-1">
                  {selectedTask.status === "enabled" ? (
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={runMutation.isPending}
                      onClick={() => runMutation.mutate(selectedTask.id)}
                    >
                      <Play className="h-3.5 w-3.5" />
                      立即执行
                    </Button>
                  ) : null}
                  {!selectedTask.managed ? (
                    <>
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={statusMutation.isPending}
                        onClick={() =>
                          statusMutation.mutate(
                            selectedTask.status === "enabled" ? "paused" : "enabled",
                          )
                        }
                      >
                        {selectedTask.status === "enabled" ? (
                          <>
                            <Pause className="h-3.5 w-3.5" />
                            暂停
                          </>
                        ) : (
                          <>
                            <Play className="h-3.5 w-3.5" />
                            启用
                          </>
                        )}
                      </Button>
                      <Button
                        variant="danger-ghost"
                        size="sm"
                        disabled={deleteMutation.isPending}
                        onClick={() => setDeleteTarget(selectedTask)}
                      >
                        <Trash2 className="h-3.5 w-3.5" strokeWidth={1.75} />
                        删除
                      </Button>
                    </>
                  ) : null}
                </div>
              </header>

              <div>
                {actionError ? (
                  <Alert
                    tone="error"
                    className="mx-4 mt-3"
                    title="操作未完成"
                    onDismiss={() => setActionError(null)}
                  >
                    {actionError}
                  </Alert>
                ) : null}
                {selectedTask.managed ? (
                  <p className="border-b border-border bg-primary-light px-5 py-3 text-[12px] leading-relaxed text-secondary">
                    该任务由定时触发的自动化规则托管：启停与间隔请在「自动化规则」中修改；立即执行不会改变周期。
                  </p>
                ) : null}
                <dl className="grid grid-cols-2 gap-x-4 gap-y-3 border-b border-border px-5 py-4 text-[12px] sm:grid-cols-3">
                  <div>
                    <dt className="micro-label">
                      账号
                    </dt>
                    <dd className="mt-1 truncate text-ink">
                      {accountLabel(accounts, selectedTask.accountId)}
                    </dd>
                  </div>
                  <div>
                    <dt className="micro-label">
                      规则
                    </dt>
                    <dd className="mt-1 truncate text-ink">
                      {selectedTask.ruleName ?? "—"}
                    </dd>
                  </div>
                  <div>
                    <dt className="micro-label">
                      创建时间
                    </dt>
                    <dd className="mt-1 font-mono text-[11px] text-ink">
                      {formatDateTime(selectedTask.createdAt)}
                    </dd>
                  </div>
                  <div>
                    <dt className="micro-label">
                      最近执行
                    </dt>
                    <dd className="mt-1 font-mono text-[11px] text-ink">
                      {selectedTask.lastRunAt
                        ? formatDateTime(selectedTask.lastRunAt)
                        : "—"}
                    </dd>
                  </div>
                  <div>
                    <dt className="micro-label">
                      下次执行
                    </dt>
                    <dd className="mt-1 font-mono text-[11px] text-ink">
                      {selectedTask.nextRunAt
                        ? formatDateTime(selectedTask.nextRunAt)
                        : "—"}
                    </dd>
                  </div>
                </dl>

                <section>
                  <header className="flex items-center justify-between px-5 py-3">
                    <div className="flex items-center gap-2">
                      <History
                        className="h-4 w-4 text-secondary"
                        strokeWidth={1.75}
                        aria-hidden="true"
                      />
                      <h3 className="text-[14px] font-medium text-ink">执行记录</h3>
                      <span className="font-mono text-[11px] text-secondary">
                        {executions.length}
                      </span>
                    </div>
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() =>
                        void refreshExecutionsManually(() =>
                          executionsQuery.refetch(),
                        )
                      }
                      disabled={executionsRefreshing}
                    >
                      <RefreshCw
                        className={
                          executionsRefreshing
                            ? "h-3.5 w-3.5 animate-spin"
                            : "h-3.5 w-3.5"
                        }
                      />
                      刷新记录
                    </Button>
                  </header>
                  {executionsQuery.isPending ? (
                    <LoadingState label="正在读取执行记录…" />
                  ) : executionsQuery.isError ? (
                    <div className="px-4 pb-4">
                      <Alert tone="error" title="无法读取执行记录">
                        {errorMessage(executionsQuery.error)}
                      </Alert>
                    </div>
                  ) : executions.length === 0 ? (
                    <EmptyState
                      icon={History}
                      title="还没有执行记录"
                      description="任务首次执行后，结果会出现在这里。"
                      className="py-8"
                    />
                  ) : (
                    <div className="overflow-x-auto border-t border-border">
                      <table className="w-full min-w-[520px] text-left">
                        <thead className="bg-surface">
                          <tr className="border-b border-border micro-label">
                            <th scope="col" className="px-5 py-2 font-medium">开始时间</th>
                            <th scope="col" className="px-3 py-2 font-medium">状态</th>
                            <th scope="col" className="px-3 py-2 font-medium">耗时</th>
                            <th scope="col" className="px-5 py-2 font-medium">错误</th>
                          </tr>
                        </thead>
                        <tbody className="divide-y divide-border">
                          {executions.map((execution) => (
                            <tr key={execution.id} className="text-[12px]">
                              <td className="px-5 py-2 font-mono text-[11px] text-secondary">
                                {formatDateTimeSeconds(execution.startedAt)}
                              </td>
                              <td className="px-3 py-2">
                                <Badge
                                  tone={executionStatusMeta[execution.status].tone}
                                >
                                  {executionStatusMeta[execution.status].label}
                                </Badge>
                              </td>
                              <td className="px-3 py-2 font-mono text-[11px] text-secondary">
                                {durationLabel(
                                  execution.startedAt,
                                  execution.finishedAt,
                                )}
                              </td>
                              <td className="max-w-[260px] truncate px-5 py-2 text-secondary">
                                {execution.error ?? "—"}
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  )}
                </section>
              </div>
            </div>
          ) : (
            <EmptyState
              icon={CalendarClock}
              title="选择或新建任务"
              description="左侧选择已有任务查看调度与执行记录；定时触发的规则会自动生成托管任务。"
              className="flex-1"
            />
          )}
        </Card>
      </div>

      <ConfirmDialog
        open={deleteTarget !== null}
        title="删除定时任务？"
        description={
          deleteTarget ? (
            <>
              将删除
              <span className="font-medium text-ink">
                「{deleteTarget.name}」
              </span>
              ，关联的执行记录也会一并删除。
            </>
          ) : null
        }
        confirmLabel="删除任务"
        pending={deleteMutation.isPending}
        onCancel={() => {
          if (!deleteMutation.isPending) {
            setDeleteTarget(null);
          }
        }}
        onConfirm={() => {
          if (deleteTarget) {
            deleteMutation.mutate(deleteTarget.id, {
              onSettled: () => setDeleteTarget(null),
            });
          }
        }}
      />
      <ConfirmDialog
        open={pendingFormAction !== null}
        title="放弃未保存的任务配置？"
        description="关闭或切换任务会丢失当前尚未保存的创建表单。"
        confirmLabel="放弃并继续"
        cancelLabel="继续编辑"
        onCancel={() => setPendingFormAction(null)}
        onConfirm={confirmPendingFormAction}
      />
      <UnsavedChangesGuard
        dirty={formOpen && formDirty}
        description="切换页面会丢失当前尚未保存的任务配置。"
      />
    </div>
  );
}
