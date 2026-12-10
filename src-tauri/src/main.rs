//! Teledesk 桌面端可执行程序入口。
//!
//! 本文件只负责参数解析、配置与日志初始化、启动和关闭，不承载业务逻辑。

mod commands;
mod events;

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use teledesk_app_core::App;
use teledesk_infrastructure::config::AppConfig;
use teledesk_infrastructure::logging;
use teledesk_infrastructure::paths::AppPaths;

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::from_args().map_err(anyhow::Error::msg)?;
    if cli.help {
        print_usage();
        return Ok(());
    }
    if cli.version {
        println!("teledesk {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let paths = AppPaths::resolve().context("无法确定应用目录")?;
    paths.ensure().context("无法创建应用目录")?;

    let config_path = cli.config.unwrap_or_else(|| paths.config_file());
    let config = AppConfig::load_or_create(&config_path)
        .with_context(|| format!("无法加载配置 {}", config_path.display()))?;

    let _logging_guard = logging::init(&config.logging, &paths).context("日志初始化失败")?;
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        config = %config_path.display(),
        data = %paths.data_dir.display(),
        "Teledesk 启动"
    );

    let app = App::start(config, paths).await?;
    app.run_until_shutdown().await?;
    app.shutdown().await?;

    tracing::info!("Teledesk 退出");
    Ok(())
}

/// 命令行参数。
struct Cli {
    /// 配置文件路径；缺省时使用应用配置目录下的 `config.toml`。
    config: Option<PathBuf>,
    /// 是否打印帮助。
    help: bool,
    /// 是否打印版本。
    version: bool,
}

impl Cli {
    fn from_args() -> Result<Self, String> {
        let mut cli = Self {
            config: None,
            help: false,
            version: false,
        };
        let mut args = std::env::args().skip(1);

        while let Some(argument) = args.next() {
            match argument.as_str() {
                "--config" => {
                    let value = args
                        .next()
                        .ok_or_else(|| "--config 需要一个路径参数".to_owned())?;
                    cli.config = Some(PathBuf::from(value));
                }
                "-h" | "--help" => cli.help = true,
                "-V" | "--version" => cli.version = true,
                other => return Err(format!("未知参数: {other}（使用 --help 查看用法）")),
            }
        }

        Ok(cli)
    }
}

fn print_usage() {
    println!(
        "Teledesk {}\n\n用法: teledesk [--config <path>] [--version] [--help]",
        env!("CARGO_PKG_VERSION")
    );
}
