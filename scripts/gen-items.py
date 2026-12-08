# 生成界面用的物品图标图集和中文名(开发工具,产物提交进仓库)。
#
# 图标:npm 包 minecraft-textures(GPL-3.0,github.com/destruc7i0n/minecraft-textures)的 <版本>.id.json,
#   里面是每个物品的物品栏渲染图(方块是斜看的立体小方块),和游戏里背包看到的一样。
#   下载:curl https://registry.npmjs.org/minecraft-textures/-/minecraft-textures-<ver>.tgz,解包取 package/dist/textures/json/<mc>.id.json
# 中文名:游戏 assets 里的 zh_cn.json(versions/<ver>.json → assetIndex → indexes/<id>.json 里 minecraft/lang/zh_cn.json 的 hash)
#
# 产出 app/src/assets/:
#   items.webp   图集,40 列,每格 32x32,无损
#   items.json   {"ids": [物品 id...], "names": {物品 id: 中文名}, "entities": {实体 id: 中文名}}
#
# 用法: python scripts/gen-items.py <26.1.id.json> <zh_cn.json>

import base64
import io
import json
import os
import sys

from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "app", "src", "assets")
COLS = 40
ICON = 32


def main():
    textures_path, lang_path = sys.argv[1], sys.argv[2]
    with open(textures_path, encoding="utf-8") as f:
        items = json.load(f)["items"]
    with open(lang_path, encoding="utf-8") as f:
        lang = json.load(f)

    ids = []
    names = {}
    icons = []
    for full_id, entry in items.items():
        item_id = full_id.removeprefix("minecraft:")
        data = entry["texture"].split(",", 1)[1]
        img = Image.open(io.BytesIO(base64.b64decode(data))).convert("RGBA")
        if img.size != (ICON, ICON):
            img = img.resize((ICON, ICON), Image.NEAREST)
        ids.append(item_id)
        icons.append(img)
        zh = lang.get(f"item.minecraft.{item_id}") or lang.get(f"block.minecraft.{item_id}")
        if zh:
            names[item_id] = zh

    rows = (len(icons) + COLS - 1) // COLS
    atlas = Image.new("RGBA", (COLS * ICON, rows * ICON), (0, 0, 0, 0))
    for i, img in enumerate(icons):
        atlas.paste(img, ((i % COLS) * ICON, (i // COLS) * ICON))

    entities = {}
    prefix = "entity.minecraft."
    for key, value in lang.items():
        if key.startswith(prefix) and "." not in key[len(prefix):]:
            entities[key[len(prefix):]] = value

    os.makedirs(OUT, exist_ok=True)
    atlas.save(os.path.join(OUT, "items.webp"), "WEBP", lossless=True, quality=100, method=6)
    with open(os.path.join(OUT, "items.json"), "w", encoding="utf-8") as f:
        json.dump({"cols": COLS, "cell": ICON, "ids": ids, "names": names, "entities": entities}, f, ensure_ascii=False, separators=(",", ":"))
    print(f"{len(ids)} 个物品,{len(names)} 个有中文名,{len(entities)} 个实体名,图集 {atlas.size}")


if __name__ == "__main__":
    main()
