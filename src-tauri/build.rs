//! Tauri 构建脚本。
//!
//! 除生成 Tauri 上下文外，还负责在开发构建时把 vendored TDLib 原生库复制到
//! 可执行文件目录，使 `tdjson.dll` 能按系统动态库查找顺序被加载。

use std::path::{Path, PathBuf};

fn main() {
    tauri_build::build();
    copy_tdlib_runtime();
}

fn copy_tdlib_runtime() {
    let manifest_dir =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR 应存在"));
    let source = manifest_dir.join("vendor/tdlib/x64/tdjson-x64-1.8.70.dll");
    println!("cargo:rerun-if-changed={}", source.display());

    // OUT_DIR = target/<profile>/build/<package>-<hash>/out，可执行文件目录在其上三级。
    let Ok(out_dir) = std::env::var("OUT_DIR") else {
        return;
    };
    let Some(target_dir) = PathBuf::from(out_dir)
        .ancestors()
        .nth(3)
        .map(Path::to_path_buf)
    else {
        return;
    };

    if !source.exists() {
        println!(
            "cargo:warning=TDLib 原生库缺失：{}（阶段 2 的 Telegram 功能不可用）",
            source.display()
        );
        return;
    }

    let destination = target_dir.join("tdjson.dll");
    let up_to_date = std::fs::metadata(&destination)
        .ok()
        .zip(std::fs::metadata(&source).ok())
        .is_some_and(|(existing, vendored)| existing.len() == vendored.len());
    if up_to_date {
        return;
    }

    if let Err(error) = std::fs::copy(&source, &destination) {
        println!("cargo:warning=复制 TDLib 原生库失败：{error}");
    }
}
