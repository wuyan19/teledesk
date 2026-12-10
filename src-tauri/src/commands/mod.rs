//! Tauri Command 注册入口。
//!
//! 接入 Tauri 2 后，本模块只负责 IPC 参数/错误转换并调用 `AppContext` 中的
//! Application Service；业务逻辑不得写在 command 层（架构 5.1、16）。
//!
//! 阶段 1 只保留模块边界，具体命令随 Tauri 桌面壳一起落地。
