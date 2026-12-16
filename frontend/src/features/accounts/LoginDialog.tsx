import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  CheckCircle2,
  KeyRound,
  Loader2,
  ShieldCheck,
  Smartphone,
} from "lucide-react";
import { parsePhoneNumberFromString } from "libphonenumber-js";
import type { CountryCode } from "libphonenumber-js";
import { useEffect, useRef, useState } from "react";

import { Alert } from "../../components/common/Alert";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Dialog } from "../../components/common/Dialog";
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

const inputStyles = "field mt-2 h-10 font-mono";

/** 手机号 → 验证码 → 二步验证密码的登录流程。 */
export function LoginDialog({
  open,
  onClose,
  telegramConfigured,
}: LoginDialogProps) {
  const [countryIso, setCountryIso] = useState<CountryCode>(() => storedCountry());
  const [national, setNational] = useState("");
  const [code, setCode] = useState("");
  const [password, setPassword] = useState("");
  const [accountId, setAccountId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [retryUntil, setRetryUntil] = useState<number | null>(null);
  const phoneInputRef = useRef<HTMLInputElement>(null);
  const codeInputRef = useRef<HTMLInputElement>(null);
  const passwordInputRef = useRef<HTMLInputElement>(null);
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

  // 登录步骤切换后把焦点交给当前输入框，避免键盘用户重新寻找位置。
  useEffect(() => {
    if (!open) {
      return;
    }
    const timer = window.setTimeout(() => {
      if (accountId === null) {
        phoneInputRef.current?.focus();
      } else if (status === "waiting_for_code") {
        codeInputRef.current?.focus();
      } else if (status === "waiting_for_password") {
        passwordInputRef.current?.focus();
      }
    }, 0);
    return () => window.clearTimeout(timer);
  }, [open, accountId, status]);

  const startMutation = useMutation({
    mutationFn: (value: string) => api.startLogin(value),
    onSuccess: (created) => {
      setAccountId(created.id);
      setError(null);
    },
    onError: (mutationError) => setError(errorMessage(mutationError)),
  });

  const codeMutation = useMutation({
    mutationFn: (value: string) =>
      api.submitLoginCode(accountId as string, value),
    onSuccess: () => {
      setCode("");
      setError(null);
    },
    onError: (mutationError) => setError(errorMessage(mutationError)),
  });

  const passwordMutation = useMutation({
    mutationFn: (value: string) =>
      api.submitLoginPassword(accountId as string, value),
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
    passwordMutation.isPending ||
    resendMutation.isPending;

  return (
    <Dialog
      open={open}
      onClose={handleClose}
      title="添加账号"
      description="使用手机号登录。每个账号的数据与授权都只保存在本机。"
      size="md"
      dismissible={!busy}
    >
      <div className="space-y-4">
        {!telegramConfigured ? (
          <Alert tone="warning" title="Telegram API 尚未配置">
            请先在应用配置文件中填写 API ID / API Hash，重启应用后再尝试登录。
          </Alert>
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
            <div>
              <label htmlFor="login-phone" className="field-label">
                手机号
              </label>
              <div className="mt-2 flex items-start gap-2">
                <CountryCodeSelect
                  value={countryIso}
                  onChange={setCountryIso}
                  disabled={!telegramConfigured || busy}
                />
                <input
                  ref={phoneInputRef}
                  id="login-phone"
                  data-autofocus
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
              <p className="mt-2 text-[12px] leading-5 text-secondary" role="status">
                {canSubmitPhone && phonePreview ? (
                  <>
                    将以{" "}
                    <span className="font-mono text-ink">{phonePreview}</span>{" "}
                    登录（{country.name}）。
                  </>
                ) : typed ? (
                  "号码位数看起来不完整，请检查国家/地区与本地号码。"
                ) : (
                  "选择国家/地区后输入本地号码；也可以直接粘贴完整的国际号码。"
                )}
              </p>
            </div>

            <div className="flex items-start gap-2 rounded-control border border-border bg-surface-secondary px-3.5 py-3 text-[12px] leading-5 text-secondary">
              <Smartphone
                className="mt-0.5 h-4 w-4 shrink-0 text-muted"
                strokeWidth={1.75}
                aria-hidden="true"
              />
              <p>
                验证码由 Telegram 发送。登录成功后，账号数据保存在本机独立目录，验证码与密码不会写入日志。
              </p>
            </div>

            <Button
              className="w-full"
              type="submit"
              disabled={
                !telegramConfigured || !canSubmitPhone || busy || throttled
              }
              aria-busy={startMutation.isPending}
            >
              {startMutation.isPending ? (
                <Loader2 className="h-4 w-4 animate-spin" strokeWidth={1.75} />
              ) : (
                <ShieldCheck className="h-4 w-4" strokeWidth={1.75} />
              )}
              {throttled ? `${retryIn} 秒后可重试` : "发送验证码"}
            </Button>
          </form>
        ) : (
          <div className="space-y-4">
            <div className="flex items-center justify-between gap-3 rounded-control border border-border bg-surface-secondary px-4 py-3">
              <div className="flex min-w-0 items-center gap-3">
                <span
                  className={cn(
                    "flex h-9 w-9 shrink-0 items-center justify-center rounded-full",
                    status === "online"
                      ? "bg-success/10 text-success"
                      : "bg-primary-light text-primary",
                  )}
                >
                  {status === "online" ? (
                    <CheckCircle2 className="h-4.5 w-4.5" strokeWidth={1.75} />
                  ) : (
                    <Loader2
                      className="h-4 w-4 animate-spin"
                      strokeWidth={1.75}
                    />
                  )}
                </span>
                <div className="min-w-0">
                  <p className="truncate text-[13px] font-medium text-ink">
                    {loginState?.displayName || phonePreview || "Telegram 账号"}
                  </p>
                  <p className="mt-0.5 text-[11px] text-secondary">
                    {status ? accountStatusLabels[status] : "正在连接"}
                  </p>
                </div>
              </div>
              {status === "online" ? (
                <Badge tone="success">在线</Badge>
              ) : status === "failed" ? (
                <Badge tone="danger">未完成</Badge>
              ) : status === "offline" ? (
                <Badge tone="offline">离线</Badge>
              ) : (
                <Badge tone="info">处理中</Badge>
              )}
            </div>

            {loginState?.error &&
            status !== "failed" &&
            status !== "offline" ? (
              <Alert tone="error">{loginState.error}</Alert>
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
                <label className="block" htmlFor="login-code">
                  <span className="field-label">验证码</span>
                  <input
                    ref={codeInputRef}
                    id="login-code"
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
                  <div className="rounded-control border border-border bg-surface-secondary px-4 py-3 text-[12px] leading-5 text-secondary">
                    <p>
                      投递方式：
                      <span className="font-medium text-ink">
                        {loginState.code.label}
                      </span>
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
                  <p className="text-[12px] leading-5 text-secondary">
                    验证码已发送，请查看手机短信或已登录的 Telegram 客户端。
                  </p>
                )}

                <Button
                  className="w-full"
                  type="submit"
                  disabled={!code.trim() || busy || throttled}
                  aria-busy={codeMutation.isPending}
                >
                  {codeMutation.isPending ? (
                    <Loader2
                      className="h-4 w-4 animate-spin"
                      strokeWidth={1.75}
                    />
                  ) : null}
                  提交验证码
                </Button>

                <Button
                  className="w-full"
                  variant="outline"
                  size="sm"
                  onClick={() => resendMutation.mutate()}
                  disabled={resendIn > 0 || busy || throttled}
                  aria-busy={resendMutation.isPending}
                >
                  {resendMutation.isPending ? (
                    <Loader2
                      className="h-3.5 w-3.5 animate-spin"
                      strokeWidth={1.75}
                    />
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
                <label className="block" htmlFor="login-password">
                  <span className="field-label">二步验证密码</span>
                  <input
                    ref={passwordInputRef}
                    id="login-password"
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
                  aria-busy={passwordMutation.isPending}
                >
                  {passwordMutation.isPending ? (
                    <Loader2
                      className="h-4 w-4 animate-spin"
                      strokeWidth={1.75}
                    />
                  ) : (
                    <KeyRound className="h-4 w-4" strokeWidth={1.75} />
                  )}
                  确认密码
                </Button>
              </form>
            ) : null}

            {status === "online" ? (
              <div className="space-y-3">
                <Alert tone="success">
                  账号已登录，消息监听与事件推送已启动。
                </Alert>
                <Button className="w-full" onClick={handleClose}>
                  完成
                </Button>
              </div>
            ) : null}

            {status === "failed" || status === "offline" ? (
              <div className="space-y-3">
                <Alert tone="error">
                  {loginState?.error ??
                    "登录未完成，请检查手机号、验证码或网络后重试。"}
                </Alert>
                {throttled ? (
                  <Alert tone="warning">
                    Telegram 要求等待 {retryIn} 秒后再试；反复重试会延长限制时间。
                  </Alert>
                ) : null}
                <Button
                  className="w-full"
                  variant="outline"
                  onClick={resetSession}
                >
                  重新开始
                </Button>
              </div>
            ) : null}

            {status !== "online" &&
            status !== "failed" &&
            status !== "offline" &&
            status !== "waiting_for_code" &&
            status !== "waiting_for_password" ? (
              <p className="text-[12px] leading-5 text-secondary">
                正在与 Telegram 建立连接，请稍候…
              </p>
            ) : null}

            {status !== "online" ? (
              <p className="text-[11px] leading-5 text-secondary">
                关闭窗口会取消本次登录，并清理未完成的账号草稿。
              </p>
            ) : null}
          </div>
        )}

        {error ? (
          <Alert
            tone="error"
            title="操作失败"
            onDismiss={() => setError(null)}
          >
            {error}
          </Alert>
        ) : null}
      </div>
    </Dialog>
  );
}
