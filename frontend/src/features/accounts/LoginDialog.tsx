import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { KeyRound, Loader2, ShieldCheck, X } from "lucide-react";
import { parsePhoneNumberFromString } from "libphonenumber-js";
import type { CountryCode } from "libphonenumber-js";
import { useEffect, useState } from "react";

import { Button } from "../../components/common/Button";
import { api } from "../../lib/api";
import { accountStatusLabels, errorMessage } from "../../lib/format";
import { findCountry, storedCountry } from "../../lib/countries";
import { cn } from "../../lib/utils";
import { CountryCodeSelect } from "./CountryCodeSelect";

interface LoginDialogProps {
  open: boolean;
  onClose: () => void;
  telegramConfigured: boolean;
}

const inputStyles =
  "mt-2 h-10 w-full rounded-md border border-line bg-paper px-3 font-mono text-[13px] text-ink outline-none transition-colors placeholder:text-muted/50 focus:border-petrol";

/** 手机号 → 验证码 → 二步验证密码的登录流程。 */
export function LoginDialog({ open, onClose, telegramConfigured }: LoginDialogProps) {
  const [countryIso, setCountryIso] = useState<CountryCode>(() => storedCountry());
  const [national, setNational] = useState("");
  const [code, setCode] = useState("");
  const [password, setPassword] = useState("");
  const [accountId, setAccountId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [retryUntil, setRetryUntil] = useState<number | null>(null);
  const queryClient = useQueryClient();

  const country = findCountry(countryIso);
  // 允许直接粘贴 "+8613800000000"：带 + 时按完整号码解析并同步区号选择。
  const typed = national.trim();
  const digits = national.replace(/\D/g, "");
  const parsed = (() => {
    if (typed.startsWith("+")) {
      return parsePhoneNumberFromString(typed);
    }
    if (!digits) {
      return undefined;
    }
    // 兼容粘贴带国家码但漏了 "+" 的号码（仅当它以所选区号开头时才补 +，
    // 否则 "13800000000" 这类国内号码会被误当成 +1 号码）。
    return (
      parsePhoneNumberFromString(digits, countryIso) ??
      (digits.startsWith(country.dial)
        ? parsePhoneNumberFromString(`+${digits}`)
        : undefined)
    );
  })();
  const e164 = parsed?.number ?? "";
  const canSubmitPhone = parsed?.isPossible() ?? false;
  const phonePreview = parsed?.formatInternational() ?? "";

  const stateQuery = useQuery({
    queryKey: ["login-state", accountId],
    queryFn: () => api.loginState(accountId as string),
    enabled: open && Boolean(accountId),
    refetchInterval: (query) => {
      const status = query.state.data?.status;
      return status === "online" || status === "failed" || status === "offline"
        ? false
        : 1500;
    },
  });

  const loginState = stateQuery.data;
  const status = loginState?.status;

  // 重发倒计时需要每秒刷新，否则只有轮询时才更新。
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!open) {
      return;
    }
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [open]);

  useEffect(() => {
    if (!open) {
      setNational("");
      setCode("");
      setPassword("");
      setAccountId(null);
      setError(null);
      setRetryUntil(null);
    }
  }, [open]);

  useEffect(() => {
    if (status === "online") {
      void queryClient.invalidateQueries({ queryKey: ["accounts"] });
    }
  }, [status, queryClient]);

  // 失败状态会停止轮询，把限流解除时间留在本地，跨「重新开始」继续倒计时。
  useEffect(() => {
    const deadline = loginState?.retryAt;
    if (deadline) {
      setRetryUntil((current) => Math.max(current ?? 0, deadline));
    }
  }, [loginState?.retryAt]);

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

  const resendMutation = useMutation({
    mutationFn: () => api.resendCode(accountId as string),
    onSuccess: () => {
      setError(null);
      void stateQuery.refetch();
    },
    onError: (mutationError) => setError(errorMessage(mutationError)),
  });

  /** 距离可以重发还剩多少秒；0 表示可以立即重发。 */
  const resendIn = (() => {
    const info = loginState?.code;
    if (!info || info.timeoutSeconds <= 0) {
      return 0;
    }
    const remaining = info.sentAt + info.timeoutSeconds * 1000 - now;
    return Math.max(0, Math.ceil(remaining / 1000));
  })();

  /** Telegram 限流剩余秒数；0 表示可以继续操作。 */
  const retryIn =
    retryUntil === null ? 0 : Math.max(0, Math.ceil((retryUntil - now) / 1000));
  const throttled = retryIn > 0;

  if (!open) {
    return null;
  }

  /**
   * 未完成登录的账号只是草稿记录：关窗或重来时直接删除，
   * 否则会留下占着手机号唯一索引的「未授权」账号，导致之后无法重新登录。
   */
  const discardDraft = async () => {
    if (!accountId) {
      return;
    }
    await api.deleteAccount(accountId).catch(() => {});
    await queryClient.invalidateQueries({ queryKey: ["accounts"] });
  };

  const resetSession = () => {
    void discardDraft();
    setAccountId(null);
    setCode("");
    setPassword("");
    setError(null);
  };

  const handleClose = () => {
    if (status !== "online") {
      void discardDraft();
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
                if (canSubmitPhone && telegramConfigured && !throttled) {
                  startMutation.mutate(e164);
                }
              }}
            >
              <div className="block">
                <label
                  htmlFor="login-phone"
                  className="font-mono text-[9px] uppercase tracking-[0.18em] text-muted"
                >
                  手机号
                </label>
                <div className="mt-2 flex items-start gap-2">
                  <CountryCodeSelect
                    value={countryIso}
                    onChange={setCountryIso}
                    disabled={!telegramConfigured || busy}
                  />
                  <input
                    id="login-phone"
                    className={cn(inputStyles, "mt-0 w-auto flex-1")}
                    inputMode="tel"
                    autoComplete="tel-national"
                    placeholder="138 0000 0000"
                    value={national}
                    onChange={(event) => {
                      const value = event.target.value;
                      setNational(value);
                      if (value.trim().startsWith("+")) {
                        const detected = parsePhoneNumberFromString(value.trim());
                        if (detected?.country) {
                          setCountryIso(detected.country);
                        }
                      }
                    }}
                    disabled={!telegramConfigured || busy}
                  />
                </div>
              </div>

              <p className="text-[11px] leading-relaxed text-muted">
                {canSubmitPhone && phonePreview ? (
                  <>
                    将以{" "}
                    <span className="font-mono text-ink">{phonePreview}</span>{" "}
                    登录（{country.name}）。
                  </>
                ) : typed ? (
                  "号码位数看起来不完整，请检查国家/地区与本地号码。"
                ) : (
                  "先选择国家/地区，再输入本地号码；也可以直接粘贴完整的国际号码。"
                )}
              </p>

              <p className="text-[11px] leading-relaxed text-muted">
                验证码由 Telegram 发送；登录成功后账号数据保存在本机独立目录。
              </p>
              <Button
                className="w-full"
                type="submit"
                disabled={
                  !telegramConfigured || !canSubmitPhone || busy || throttled
                }
              >
                {busy ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <ShieldCheck className="h-3.5 w-3.5" />
                )}
                {throttled ? `${retryIn} 秒后可重试` : "发送验证码"}
              </Button>
            </form>
          ) : (
            <div className="space-y-4">
              <div className="flex items-center justify-between rounded-lg bg-paper px-4 py-3">
                <div>
                  <p className="text-[12px] text-ink">
                    {loginState?.displayName ?? phonePreview}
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

              {loginState?.error &&
              status !== "failed" &&
              status !== "offline" ? (
                <p className="rounded-lg border border-err/30 bg-err/5 px-3 py-2 text-[11px] leading-relaxed text-err">
                  {loginState.error}
                </p>
              ) : null}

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
                      placeholder={
                        loginState?.code?.length
                          ? "·".repeat(loginState.code.length)
                          : "12345"
                      }
                      value={code}
                      onChange={(event) => setCode(event.target.value)}
                      disabled={busy}
                    />
                  </label>

                  {loginState?.code ? (
                    <div className="rounded-lg border border-line bg-paper px-4 py-3 text-[11px] leading-relaxed text-muted">
                      <p>
                        投递方式：
                        <span className="text-ink">{loginState.code.label}</span>
                        {loginState.code.length
                          ? `（${loginState.code.length} 位数字）`
                          : null}
                      </p>
                      {loginState.code.nextLabel ? (
                        <p className="mt-1">
                          重发时改为：
                          <span className="text-ink">
                            {loginState.code.nextLabel}
                          </span>
                        </p>
                      ) : null}
                    </div>
                  ) : (
                    <p className="text-[11px] leading-relaxed text-muted">
                      验证码已发送，请查看手机短信或已登录的 Telegram 客户端。
                    </p>
                  )}

                  <Button
                    className="w-full"
                    type="submit"
                    disabled={!code.trim() || busy || throttled}
                  >
                    {codeMutation.isPending ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : null}
                    提交验证码
                  </Button>

                  <Button
                    className="w-full"
                    variant="outline"
                    size="sm"
                    onClick={() => resendMutation.mutate()}
                    disabled={resendIn > 0 || busy || throttled}
                  >
                    {resendMutation.isPending ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : null}
                    {throttled
                      ? `${retryIn} 秒后可重试`
                      : resendIn > 0
                        ? `${resendIn} 秒后可重新发送`
                        : "重新发送验证码"}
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
                    disabled={!password || busy || throttled}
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
                    {loginState?.error ??
                      "登录未完成，请检查手机号、验证码或网络后重试。"}
                  </p>
                  {throttled ? (
                    <p className="rounded-lg border border-warn/30 bg-warn/5 px-4 py-3 text-[12px] leading-relaxed text-warn">
                      Telegram 要求等待 {retryIn} 秒后再试；反复重试会延长限制时间。
                    </p>
                  ) : null}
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
