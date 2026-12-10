//! 真实 TDLib 客户端冒烟测试。
//!
//! 默认忽略：需要 `tdjson.dll` 并会访问 Telegram 网络；使用假 API 凭据时
//! 只验证客户端可创建、授权状态更新可接收、客户端可正常关闭。

use std::time::Duration;

use teledesk_domain::AccountId;
use teledesk_telegram_adapter::{TdlibClient, TdlibConfig, TdlibUpdate};

#[tokio::test]
#[ignore = "需要 TDLib 原生库并访问 Telegram 网络"]
async fn opens_client_and_receives_authorization_state() {
    let root = std::env::temp_dir().join(format!("teledesk-tdlib-{}", std::process::id()));
    let account_id = AccountId::new();
    let config = TdlibConfig::for_account(
        account_id,
        1,
        "0123456789abcdef0123456789abcdef",
        root.join(account_id.to_string()),
    );

    let (client, mut updates) = TdlibClient::open(config)
        .await
        .expect("TDLib 客户端应能打开");
    let update = tokio::time::timeout(Duration::from_secs(15), updates.recv())
        .await
        .expect("应在超时前收到更新")
        .expect("更新通道应可用");

    match update {
        TdlibUpdate::AuthorizationState { .. } => {}
        other => panic!("首条更新应为授权状态: {other:?}"),
    }

    client.close().await;
    let _ = std::fs::remove_dir_all(&root);
}
