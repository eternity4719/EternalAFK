# 生成程序图标源图(开发工具):深色圆角底 + 钻石剑和鱼竿交叉(像素风,取自物品图集)。
# 用法: python scripts/gen-icon.py && cd app && npx tauri icon ../scripts/icon-manifest.json
# (电脑版各尺寸图标 + 安卓自适应图标的底和前景,安卓的直接写进 gen/android 的 res)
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


def gradient(size=SIZE):
    """竖向渐变:深蓝到墨绿"""
    grad = Image.new("RGBA", (1, size))
    for y in range(size):
        t = y / size
        grad.putpixel((0, y), (int(14 + 6 * t), int(28 + 40 * t), int(52 - 8 * t), 255))
    return grad.resize((size, size))


def items(scale, size=SIZE):
    """钻石剑和鱼竿交叉,居中;scale 是 32px 物品图的放大倍数(最近邻保持像素风)"""
    with open(os.path.join(ASSETS, "items.json"), encoding="utf-8") as f:
        meta = json.load(f)
    atlas = Image.open(os.path.join(ASSETS, "items.webp")).convert("RGBA")
    sword = icon(atlas, meta, "diamond_sword").resize((32 * scale, 32 * scale), Image.NEAREST)
    rod = icon(atlas, meta, "fishing_rod").resize((32 * scale, 32 * scale), Image.NEAREST)
    rod = rod.transpose(Image.FLIP_LEFT_RIGHT)
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    off = (size - 32 * scale) // 2
    img.alpha_composite(rod, (off, off))
    img.alpha_composite(sword, (off, off))
    return img


def main():
    out = os.path.join(ROOT, "scripts")

    # 电脑版:深色圆角底 + 一圈淡描边 + 物品(32px 放大 22 倍 ≈ 704px)
    img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    mask = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(mask).rounded_rectangle((40, 40, SIZE - 40, SIZE - 40), radius=200, fill=255)
    img.paste(gradient(), (0, 0), mask)
    ImageDraw.Draw(img).rounded_rectangle((40, 40, SIZE - 40, SIZE - 40), radius=200, outline=(120, 220, 200, 90), width=10)
    img.alpha_composite(items(22))
    img.save(os.path.join(out, "icon-1024.png"))

    # 安卓自适应图标:底和前景分开给,形状(圆、圆角方)由系统裁。
    # 直接按最大一档(xxxhdpi,432px)出,物品整数 6 倍放大,最常用的这档不会被再缩放糊掉;
    # 系统裁形状最多只露中间 72/108,物品占 192px,交叉后的剑尖刚好在圆里
    gradient(432).save(os.path.join(out, "icon-android-bg.png"))
    items(6, 432).save(os.path.join(out, "icon-android-fg.png"))
    with open(os.path.join(out, "icon-manifest.json"), "w", encoding="utf-8") as f:
        json.dump({"default": "icon-1024.png", "android_bg": "icon-android-bg.png", "android_fg": "icon-android-fg.png", "android_fg_scale": 100}, f, indent=2)
    print("scripts/icon-1024.png、icon-android-bg.png、icon-android-fg.png、icon-manifest.json")


if __name__ == "__main__":
    main()
