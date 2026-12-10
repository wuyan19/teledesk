# TDLib 预编译原生库

本目录保存随应用分发的 TDLib 原生库。业务代码不直接加载它，`telegram-adapter`
在阶段 2 通过 `rtdlib` 使用；业务模块不得直接依赖该库（见 `docs/Architecture.md` 2.2、5.2）。

## 当前文件

| 文件 | 平台 | 版本 | 大小 | SHA-256 |
|---|---|---|---|---|
| `x64/tdjson-x64-1.8.70.dll` | Windows x64 | TDLib 1.8.70 | 34,243,584 B | `397C33B8AAF376976B30C2667D2F993518225A011C889971FE24FE016184A543` |

来源：项目所有者提供的官方 TDLib 1.8.70 预编译 Windows x64 构建（`tdjson` 动态库）。

## 运行方式

- 开发：`src-tauri/build.rs` 在构建时把它复制为 `tdjson.dll`，放在可执行文件旁边
  （`target/debug/tdjson.dll`），满足 TDLib 的动态库查找顺序。
- 发布：`src-tauri/tauri.conf.json` 的 `bundle.resources` 把它映射为 `tdjson.dll`
  随安装包分发到可执行文件目录。
- 动态库对外名称固定为 `tdjson.dll`；带版本号的文件名仅用于仓库内追溯。

## 升级流程

1. 用目标 TDLib 版本重新生成 `tdjson`（Windows x64）并放入 `x64/`。
2. 同步升级 `rtdlib`，确认其与 TDLib 版本兼容。
3. 更新本文件的版本、大小与 SHA-256。
4. 更新 `build.rs` 与 `tauri.conf.json` 中的文件名。
5. 在干净环境验证启动、授权与消息收发。

TDLib 采用 Boost Software License 1.0；分发时保留其许可声明。
