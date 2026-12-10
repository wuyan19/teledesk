import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { KeyRound, Loader2, ShieldCheck, X } from "lucide-react";
import { useEffect, useState } from "react";

import { Button } from "../../components/common/Button";
import { api } from "../../lib/api";
import { accountStatusLabels } from "../../lib/format";
import { cn } from "../../lib/utils";

interface LoginDialogProps {
  open: boolean;
  onClose: () => void;
  telegramConfigured: boolean;
}

const inputStyles =
  "mt-2 h-10 w-full rounded-md border border-line bg-paper px-3 font-mono text-[13px] text-ink outline-none transition-colors placeholder:text-muted/50 focus:border-petrol";

function errorMessage(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }
  if (typeof error === "string") {
    return error;
  }
  return "操作失败，请重试";
}

/** 手机号 → 验证码 → 二步验证密码的登录流程。 */
export function LoginDialog({ open, onClose, telegramConfigured }: LoginDialogProps) {
  const [phone, setPhone] = useState("");
  const [code, setCode] = useState("");
  const [password, setPassword] = useState("");
  const [accountId, setAccountId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const queryClient = useQueryClient();

  const accountQuery = useQuery({
    queryKey: ["account", accountId],
    queryFn: () => api.getAccount(accountId as string),
    enabled: open && Boolean(accountId),
    refetchInterval: (query) => {
      const status = query.state.data?.status;
      return status === "online" || status === "failed" || status === "offline"
        ? false
        : 1500;
    },
  });

  const account = accountQuery.data;
  const status = account?.status;

  useEffect(() => {
    if (!open) {
      setPhone("");
      setCode("");
      setPassword("");
      setAccountId(null);
      setError(null);
    }
  }, [open]);

  useEffect(() => {
    if (status === "online") {
      void queryClient.invalidateQueries({ queryKey: ["accounts"] });
    }
  }, [status, queryClient]);

  const startMutation = useMutation({
    mutationFn: (value: string) => api.startLogin(value),
    onSuccess: (created) => {
      setAccountId(created.id);
      setError(null);
    },
    onError: (mutationError) => setError(errorMessage(mutationError)),
  });

  const codeMutation = useMutation({
    mutationFn: (value: string) => api.submitLoginCode(accountId as string, value),
    onSuccess: () => {
      setCode("");
      setError(null);
    },
    onError: (mutationError) => setError(errorMessage(mutationError)),
  });

  const passwordMutation = useMutation({
    mutationFn: (value: string) => api.submitLoginPassword(accountId as string, value),
    onSuccess: () => {
      setPassword("");
      setError(null);
    },
    onError: (mutationError) => setError(errorMessage(mutationError)),
  });

  if (!open) {
    return null;
  }

  const resetSession = () => {
    if (accountId) {
      void api.logout(accountId).catch(() => {});
    }
    setAccountId(null);
    setCode("");
    setPassword("");
    setError(null);
  };

  const handleClose = () => {
    if (accountId && status !== "online") {
      void api.logout(accountId).catch(() => {});
    }
    onClose();
  };

  const busy =
    startMutation.isPending ||
    codeMutation.isPending ||
    passwordMutation.isPending;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-ink/45 p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="login-dialog-title"
    >
      <div className="w-full max-w-md rounded-xl border border-line bg-surface shadow-2xl">
        <header className="flex items-start justify-between border-b border-line px-6 py-5">
          <div>
            <p className="font-mono text-[9px] uppercase tracking-[0.22em] text-muted">
              Telegram
            </p>
            <h2
              id="login-dialog-title"
              className="mt-1 text-[18px] font-semibold text-ink"
            >
              添加账号
            </h2>
          </div>
          <button
            type="button"
            onClick={handleClose}
            aria-label="关闭登录窗口"
            className="rounded-md p-1.5 text-muted transition-colors hover:bg-ink/5 hover:text-ink"
          >
            <X className="h-4 w-4" />
          </button>
        </header>

        <div className="space-y-4 px-6 py-5">
          {!telegramConfigured ? (
            <div className="rounded-lg border border-warn/30 bg-warn/5 px-4 py-3 text-[12px] leading-relaxed text-warn">
              尚未配置 Telegram API ID / API Hash。请先在应用配置文件中填写，再重启应用。
            </div>
          ) : null}

          {accountId === null ? (
            <form
              className="space-y-4"
              onSubmit={(event) => {
                event.preventDefault();
                if (phone.trim() && telegramConfigured) {
                  startMutation.mutate(phone.trim());
                }
              }}
            >
              <label className="block">
                <span className="font-mono text-[9px] uppercase tracking-[0.18em] text-muted">
                  手机号
                </span>
                <input
                  className={inputStyles}
                  inputMode="tel"
                  autoComplete="tel"
                  placeholder="+86 138 0000 0000"
                  value={phone}
                  onChange={(event) => setPhone(event.target.value)}
                  disabled={!telegramConfigured || busy}
                />
              </label>
              <p className="text-[11px] leading-relaxed text-muted">
                验证码由 Telegram 发送；登录成功后账号数据保存在本机独立目录。
              </p>
              <Button
                className="w-full"
                type="submit"
                disabled={!telegramConfigured || !phone.trim() || busy}
              >
                {busy ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <ShieldCheck className="h-3.5 w-3.5" />
                )}
                发送验证码
              </Button>
            </form>
          ) : (
            <div className="space-y-4">
              <div className="flex items-center justify-between rounded-lg bg-paper px-4 py-3">
                <div>
                  <p className="text-[12px] text-ink">
                    {account?.displayName ?? phone}
                  </p>
                  <p className="mt-0.5 font-mono text-[10px] text-muted">
                    {status ? accountStatusLabels[status] : "正在连接"}
                  </p>
                </div>
                {status === "online" ? (
                  <ShieldCheck className="h-5 w-5 text-ok" />
                ) : (
                  <Loader2 className="h-4 w-4 animate-spin text-muted" />
                )}
              </div>

              {status === "waiting_for_code" ? (
                <form
                  className="space-y-3"
                  onSubmit={(event) => {
                    event.preventDefault();
                    if (code.trim()) {
                      codeMutation.mutate(code.trim());
                    }
                  }}
                >
                  <label className="block">
                    <span className="font-mono text-[9px] uppercase tracking-[0.18em] text-muted">
                      验证码
                    </span>
                    <input
                      className={cn(inputStyles, "tracking-[0.3em]")}
                      inputMode="numeric"
                      autoComplete="one-time-code"
                      placeholder="12345"
                      value={code}
                      onChange={(event) => setCode(event.target.value)}
                      disabled={busy}
                    />
                  </label>
                  <Button
                    className="w-full"
                    type="submit"
                    disabled={!code.trim() || busy}
                  >
                    {codeMutation.isPending ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : null}
                    提交验证码
                  </Button>
                </form>
              ) : null}

              {status === "waiting_for_password" ? (
                <form
                  className="space-y-3"
                  onSubmit={(event) => {
                    event.preventDefault();
                    if (password) {
                      passwordMutation.mutate(password);
                    }
                  }}
                >
                  <label className="block">
                    <span className="font-mono text-[9px] uppercase tracking-[0.18em] text-muted">
                      二步验证密码
                    </span>
                    <input
                      className={inputStyles}
                      type="password"
                      autoComplete="current-password"
                      value={password}
                      onChange={(event) => setPassword(event.target.value)}
                      disabled={busy}
                    />
                  </label>
                  <Button
                    className="w-full"
                    type="submit"
                    disabled={!password || busy}
                  >
                    {passwordMutation.isPending ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <KeyRound className="h-3.5 w-3.5" />
                    )}
                    确认密码
                  </Button>
                </form>
              ) : null}

              {status === "online" ? (
                <div className="space-y-3">
                  <p className="text-[12px] leading-relaxed text-muted">
                    账号已登录，消息监听与事件推送已启动。
                  </p>
                  <Button className="w-full" onClick={onClose}>
                    完成
                  </Button>
                </div>
              ) : null}

              {status === "failed" || status === "offline" ? (
                <div className="space-y-3">
                  <p className="rounded-lg border border-err/30 bg-err/5 px-4 py-3 text-[12px] leading-relaxed text-err">
                    登录未完成，请检查手机号、验证码或网络后重试。
                  </p>
                  <Button className="w-full" variant="outline" onClick={resetSession}>
                    重新开始
                  </Button>
                </div>
              ) : null}

              {status !== "online" &&
              status !== "failed" &&
              status !== "offline" &&
              status !== "waiting_for_code" &&
              status !== "waiting_for_password" ? (
                <p className="text-[11px] leading-relaxed text-muted">
                  正在与 Telegram 建立连接，请稍候…
                </p>
              ) : null}
            </div>
          )}

          {error ? (
            <p className="rounded-lg border border-err/30 bg-err/5 px-4 py-3 text-[12px] leading-relaxed text-err">
              {error}
            </p>
          ) : null}
        </div>
      </div>
    </div>
  );
}
