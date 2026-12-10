//! 应用装配冒烟测试：验证启动、服务装配与关闭流程可用。

use std::path::PathBuf;

use teledesk_app_core::App;
use teledesk_infrastructure::config::AppConfig;
use teledesk_infrastructure::paths::AppPaths;

fn temporary_root() -> PathBuf {
    let unique = format!(
        "teledesk-core-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("系统时间应晚于 Unix 纪元")
            .as_nanos()
    );
    std::env::temp_dir().join(unique)
}

#[tokio::test]
async fn starts_and_shuts_down() {
    let root = temporary_root();
    let paths = AppPaths {
        config_dir: root.join("config"),
        data_dir: root.join("data"),
        log_dir: root.join("logs"),
        cache_dir: root.join("cache"),
    };
    let database_file = paths.database_file();

    let app = App::start(AppConfig::default(), paths)
        .await
        .expect("应用应能启动");

    assert!(database_file.exists(), "启动后应创建业务数据库");
    let accounts = app
        .context()
        .services
        .accounts
        .list()
        .await
        .expect("账号列表查询应成功");
    assert!(accounts.is_empty());
    app.shutdown().await.expect("应用应能正常关闭");

    std::fs::remove_dir_all(&root).expect("清理临时目录应成功");
}
