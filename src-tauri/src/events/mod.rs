//! 内部事件总线到 Tauri Event 的桥接。
//!
//! 事件结构遵循架构 7.2 的统一 envelope；前端按 `模块://事件` 订阅。高频消息
//! 事件的批量与节流在阶段 3 随消息量增加后再引入。

use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::broadcast::error::RecvError;

use teledesk_app_core::App;

/// 启动事件桥接任务；应在 Tauri setup 阶段调用一次。
pub fn spawn_bridge(app: AppHandle) {
    let events = app.state::<App>().context().events.clone();

    tauri::async_runtime::spawn(async move {
        let mut receiver = events.subscribe();
        loop {
            match receiver.recv().await {
                Ok(event) => {
                    let name = tauri_event_name(&event.event_type);
                    if let Err(error) = app.emit(&name, event.as_ref().clone()) {
                        tracing::warn!(
                            %error,
                            event_type = %event.event_type,
                            "事件推送到前端失败"
                        );
                    }
                }
                Err(RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "事件桥接滞后，部分事件已丢弃");
                }
                Err(RecvError::Closed) => break,
            }
        }
    });
}

/// 领域事件类型到 Tauri 事件名的映射（架构 7.2）。
fn tauri_event_name(event_type: &str) -> String {
    match event_type {
        "account.authorization" => "telegram://authorization".to_owned(),
        "telegram.connection" => "telegram://connection".to_owned(),
        "message.new" => "message://new".to_owned(),
        "message.updated" => "message://updated".to_owned(),
        "forward.started" => "forward://started".to_owned(),
        "forward.completed" => "forward://completed".to_owned(),
        "forward.failed" => "forward://failed".to_owned(),
        "automation.triggered" => "automation://triggered".to_owned(),
        "automation.failed" => "automation://failed".to_owned(),
        "task.failed" => "automation://task-failed".to_owned(),
        "system.error" => "system://error".to_owned(),
        "system.status" => "system://status".to_owned(),
        other => format!("system://{other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::tauri_event_name;

    #[test]
    fn maps_domain_events_to_tauri_channels() {
        assert_eq!(tauri_event_name("message.new"), "message://new");
        assert_eq!(
            tauri_event_name("account.authorization"),
            "telegram://authorization"
        );
        assert_eq!(tauri_event_name("forward.failed"), "forward://failed");
        assert_eq!(tauri_event_name("automation.failed"), "automation://failed");
        assert_eq!(tauri_event_name("task.failed"), "automation://task-failed");
        assert_eq!(tauri_event_name("system.status"), "system://status");
        assert_eq!(tauri_event_name("custom.event"), "system://custom.event");
    }
}
