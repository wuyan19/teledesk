"""生成 Teledesk 应用图标（无外部设计资源）。

用法：python src-tauri/icons/generate.py
产出：同目录下的 png 与 icon.ico。视觉母题来自“电报交换台”：深孔雀色底、
米白色 T 形信号键、橙色在线信号点。
"""

from pathlib import Path

from PIL import Image, ImageDraw

INK = (12, 28, 24, 255)
PETROL = (14, 107, 92, 255)
PAPER = (243, 244, 239, 255)
SIGNAL = (217, 104, 54, 255)

OUT_DIR = Path(__file__).resolve().parent
CANVAS = 1024


def draw_icon() -> Image.Image:
    image = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle([0, 0, CANVAS, CANVAS], radius=CANVAS // 5, fill=PETROL)

    bar_left, bar_right = 190, 760
    bar_top, bar_bottom = 268, 398
    stem_left = (bar_left + bar_right) // 2 - 74
    stem_right = (bar_left + bar_right) // 2 + 74
    stem_bottom = 786

    draw.rectangle([bar_left, bar_top, bar_right, bar_bottom], fill=PAPER)
    draw.rectangle([stem_left, bar_top, stem_right, stem_bottom], fill=PAPER)

    dot_radius = 74
    dot_center = (788, 236)
    draw.ellipse(
        [
            dot_center[0] - dot_radius,
            dot_center[1] - dot_radius,
            dot_center[0] + dot_radius,
            dot_center[1] + dot_radius,
        ],
        fill=SIGNAL,
    )
    draw.ellipse(
        [
            dot_center[0] - dot_radius // 2,
            dot_center[1] - dot_radius // 2,
            dot_center[0] + dot_radius // 2,
            dot_center[1] + dot_radius // 2,
        ],
        fill=INK,
    )
    return image


def main() -> None:
    icon = draw_icon()
    icon.save(OUT_DIR / "icon.png")
    for size, name in (
        (32, "32x32.png"),
        (128, "128x128.png"),
        (256, "128x128@2x.png"),
        (512, "512x512.png"),
    ):
        icon.resize((size, size), Image.LANCZOS).save(OUT_DIR / name)
    icon.resize((256, 256), Image.LANCZOS).save(
        OUT_DIR / "icon.ico",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )


if __name__ == "__main__":
    main()
