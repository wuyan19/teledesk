# TDLib 预编译原生库

按平台与版本归档，随应用分发。业务代码不直接加载该库；`telegram-adapter`
在运行时动态加载 `tdjson.dll`（架构 2.2、5.2）。

## 当前文件

| 文件 | 平台 | 版本 | 大小 | SHA-256 |
|---|---|---|---|---|
| `x64/1.8.70/tdjson.dll` | Windows x64 | TDLib 1.8.70 | 34,243,584 B | `397C33B8AAF376976B30C2667D2F993518225A011C889971FE24FE016184A543` |

来源：项目所有者提供的官方 TDLib 1.8.70 预编译 Windows x64 构建（`tdjson` 动态库）。

## 运行方式

- 开发：`src-tauri/build.rs` 把它复制为 `target/<profile>/tdjson.dll`，与可执行文件同目录。
- 发布：`tauri.conf.json` 的 `bundle.resources` 把它映射为 `tdjson.dll` 随安装包分发。
- 动态库对外名称固定为 `tdjson.dll`；目录中的版本号只用于仓库内追溯与多版本并存。
- 运行时可用 `TELEDESK_TDJSON_PATH` 覆盖库路径，便于调试其他构建。

## 升级流程

1. 新版本放到 `x64/<version>/tdjson.dll`；旧版本目录可保留以便回滚。
2. 同步更新 `telegram-adapter::TDLIB_VERSION`、`src-tauri/build.rs` 的源路径与
   `tauri.conf.json` 的资源路径。
3. 更新本文件的版本、大小与 SHA-256。
4. 验证：`cargo test -p teledesk-telegram-adapter`（会实际加载库）与
   `pnpm tauri build --debug`（验证资源打包）。
5. 发布前在干净环境验证账号授权与消息收发。

TDLib 采用 Boost Software License 1.0；分发时保留其许可声明。
