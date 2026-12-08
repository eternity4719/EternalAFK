# 生成程序图标源图(开发工具):深色圆角底 + 钻石剑和鱼竿交叉(像素风,取自物品图集)。
# 用法: python scripts/gen-icon.py && cd app && npx tauri icon ../scripts/icon-1024.png
import json
import os

from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS = os.path.join(ROOT, "app", "src", "assets")
SIZE = 1024


def icon(atlas, meta, item_id):
    i = meta["ids"].index(item_id)
    cell, cols = meta["cell"], meta["cols"]
    x, y = (i % cols) * cell, (i // cols) * cell
    return atlas.crop((x, y, x + cell, y + cell))


def main():
    with open(os.path.join(ASSETS, "items.json"), encoding="utf-8") as f:
        meta = json.load(f)
    atlas = Image.open(os.path.join(ASSETS, "items.webp")).convert("RGBA")

    img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    bg = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    # 竖向渐变底:深蓝到墨绿
    grad = Image.new("RGBA", (1, SIZE))
    for y in range(SIZE):
        t = y / SIZE
        grad.putpixel((0, y), (int(14 + 6 * t), int(28 + 40 * t), int(52 - 8 * t), 255))
    grad = grad.resize((SIZE, SIZE))
    mask = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(mask).rounded_rectangle((40, 40, SIZE - 40, SIZE - 40), radius=200, fill=255)
    bg.paste(grad, (0, 0), mask)
    # 一圈淡淡的描边
    ImageDraw.Draw(bg).rounded_rectangle((40, 40, SIZE - 40, SIZE - 40), radius=200, outline=(120, 220, 200, 90), width=10)
    img.alpha_composite(bg)

    scale = 22  # 32px 物品图放大 22 倍 ≈ 704px,最近邻保持像素风
    sword = icon(atlas, meta, "diamond_sword").resize((32 * scale, 32 * scale), Image.NEAREST)
    rod = icon(atlas, meta, "fishing_rod").resize((32 * scale, 32 * scale), Image.NEAREST)
    rod = rod.transpose(Image.FLIP_LEFT_RIGHT)
    off = (SIZE - 32 * scale) // 2
    img.alpha_composite(rod, (off, off))
    img.alpha_composite(sword, (off, off))
    img.save(os.path.join(ROOT, "scripts", "icon-1024.png"))
    print("scripts/icon-1024.png")


if __name__ == "__main__":
    main()
