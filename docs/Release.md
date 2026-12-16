# 发布与自动更新

本文记录 Teledesk 的构建、发布与应用内更新流程。设计取舍见 [Decisions.md](Decisions.md) 的 ADR-008。

## 仓库 Secrets

发布包必须内置 Telegram 凭据，但仓库不保存凭据。发布工作流从仓库 Secrets 读取并在编译期写入二进制：

| Secret | 用途 | 来源 |
|---|---|---|
| `TELEDESK_TELEGRAM_API_ID` | Telegram API ID | https://my.telegram.org 创建应用后获得 |
| `TELEDESK_TELEGRAM_API_HASH` | Telegram API Hash | 同上 |
| `TAURI_SIGNING_PRIVATE_KEY` | 更新包签名私钥 | `pnpm tauri signer generate -w ~/.tauri/teledesk-updater.key` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | 私钥口令 | 生成私钥时设置；私钥无口令时留空 |

配置入口：仓库 **Settings → Secrets and variables → Actions → New repository secret**。

- 私钥与口令同时丢失后，已安装的客户端无法再收到更新，只能让用户重新下载安装包；请离线备份私钥文件与口令。
- 更新签名公钥在 `src-tauri/tauri.conf.json` 的 `plugins.updater.pubkey`，可以公开；公钥与私钥必须配套。
- 轮换签名密钥等于更换信任根：老客户端不会接受新私钥签出的更新，需要用户重装。

## 本地构建

本地调试不需要凭据注入：首次启动会生成 `config.toml`，可手动填写 `telegram.apiId` / `telegram.apiHash`，配置文件里的显式值优先于内置默认值。

要产出与发布包一致的二进制，在编译期提供环境变量（PowerShell）：

```powershell
$env:TELEDESK_TELEGRAM_API_ID = "<api id>"
$env:TELEDESK_TELEGRAM_API_HASH = "<api hash>"
$env:TAURI_SIGNING_PRIVATE_KEY = "<私钥内容或文件路径>"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "<私钥口令>"
pnpm tauri build
```

`tauri.conf.json` 已启用 `bundle.createUpdaterArtifacts`，因此 `tauri build` 必须提供签名私钥：缺少 `TAURI_SIGNING_PRIVATE_KEY` 时打包会以「A public key has been found, but no private key」失败。仅调试界面时用 `pnpm tauri dev` 即可。

## 发布流程

1. 提升版本号并保持一致：
   - `src-tauri/tauri.conf.json` 的 `version`；
   - `src-tauri/Cargo.toml` 的 `[workspace.package] version`（随后运行 `cargo check` 同步 `Cargo.lock`）；
   - 根目录 `package.json`、`frontend/package.json` 以及文档中出现的版本说明。
2. 提交并推送到 `main`，确认 CI 全绿。
3. 打标签并推送：

   ```powershell
   git tag v0.1.0
   git push origin main --tags
   ```

   也可以在 Actions 页面手动运行 **Release** 工作流并填写标签。

4. 工作流会校验「标签 == tauri.conf.json version == Cargo workspace version」，然后构建 NSIS 安装包并创建**草稿** Release。
5. 在 GitHub 上检查安装包、`*.sig` 与 `latest.json`，确认无误后发布 Release。

只有已发布的 Release 才可通过 `/releases/latest/download/latest.json` 被更新检查读取；草稿和预发布都不会成为「最新版本」。

## 应用内更新

- 插件：`tauri-plugin-updater`（Rust）+ `@tauri-apps/plugin-updater`（前端）。
- 检查端点：`https://github.com/wuyan19/teledesk/releases/latest/download/latest.json`，由 `tauri-action` 在发布时生成。
- 签名：客户端用 `plugins.updater.pubkey` 校验更新包，校验失败不会安装。
- Windows 安装模式：`passive`（带进度条、无需交互）；安装开始后安装器会退出并重启应用。
- 权限：`src-tauri/capabilities/default.json` 中的 `updater:default` 与 `process:default`。
- 入口：**系统设置 → 版本与更新**，可检查、查看发布说明、下载安装并在需要时重启。

## 常见问题

| 现象 | 原因 |
|---|---|
| 检查更新提示找不到发布信息 | 没有已发布（非草稿）的 Release，或 `latest.json` 不在最新 Release 中 |
| 提示签名校验失败 | 私钥与 `plugins.updater.pubkey` 不配套，或发布包被篡改 |
| 发布工作流在「校验发布凭据」失败 | 仓库 Secrets 未配置齐全 |
| 发布工作流在「校验标签与版本一致」失败 | 标签、`tauri.conf.json`、`Cargo.toml` 版本不一致 |
| 发布包启动后 Telegram 未配置 | 构建时缺少 `TELEDESK_TELEGRAM_API_ID/HASH`，凭据未写入二进制 |

## 工作流

| 文件 | 触发 | 内容 |
|---|---|---|
| `.github/workflows/ci.yml` | push 到 `main`、PR、手动 | Rust fmt / clippy / test（Windows），前端类型检查与构建（Ubuntu） |
| `.github/workflows/release.yml` | 推送 `v*` 标签、手动 | 凭据与版本校验、签名构建、创建草稿 Release |
