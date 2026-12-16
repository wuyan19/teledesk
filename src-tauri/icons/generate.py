"""从 icon.svg 生成 Teledesk 的桌面应用图标。

用法：python src-tauri/icons/generate.py
依赖：项目自带的 pnpm、@tauri-apps/cli 与 Pillow。

图标源文件是 icons/icon.svg。Tauri CLI 会按平台生成完整图标集，
脚本只保留 tauri.conf.json 引用的桌面图标，避免提交无关的移动端资产生成。
"""

from __future__ import annotations

import shutil
import subprocess
import tempfile
from pathlib import Path

from PIL import Image

OUT_DIR = Path(__file__).resolve().parent
PROJECT_ROOT = OUT_DIR.parents[1]
SOURCE_ICON = OUT_DIR / "icon.svg"

DESKTOP_ICONS = (
    "32x32.png",
    "128x128.png",
    "128x128@2x.png",
    "icon.png",
    "icon.ico",
)


def main() -> None:
    if not SOURCE_ICON.exists():
        raise SystemExit(f"找不到图标源文件：{SOURCE_ICON}")

    pnpm = shutil.which("pnpm") or shutil.which("pnpm.cmd")
    if not pnpm:
        raise SystemExit("找不到 pnpm，请先启用项目所需的 Node.js / pnpm 环境。")

    with tempfile.TemporaryDirectory(prefix="teledesk-icons-") as temp_dir:
        generated = Path(temp_dir)
        result = subprocess.run(
            [pnpm, "tauri", "icon", str(SOURCE_ICON), "--output", str(generated)],
            cwd=PROJECT_ROOT,
        )
        if result.returncode != 0:
            raise SystemExit("Tauri 图标生成失败。")

        for name in DESKTOP_ICONS:
            shutil.copyfile(generated / name, OUT_DIR / name)

        with Image.open(generated / "icon.png") as image:
            image.resize((512, 512), Image.LANCZOS).save(OUT_DIR / "512x512.png")

    print("Updated desktop icons from icon.svg.")


if __name__ == "__main__":
    main()
