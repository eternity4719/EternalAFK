# 生成击杀统计用的生物头像图集(开发工具,产物提交进仓库)。
#
# 照物品栏里僵尸头那样,把生物的头渲染成斜着看的立体小方块:看得到正脸、顶面和它的左侧面。
# 贴图取自游戏客户端 jar 里的 assets/minecraft/textures/entity/,头部的方块尺寸和贴图坐标照原版模型(*Model.java 的
# texOffs/addBox)抄的;耳朵、触角这类小零件和带旋转的部件省掉了。没在表里的生物界面上退回刷怪蛋图标。
#
# 产出 app/src/assets/:
#   heads.webp   图集,16 列,每格 64x64
#   heads.json   {"cols", "cell", "ids": [实体 id...]}
#
# 用法: python scripts/gen-heads.py [客户端 jar,默认 D:/26.1/.minecraft/versions/26.2/26.2.jar]

import io
import json
import os
import sys
import zipfile

from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "app", "src", "assets")
COLS = 16
CELL = 64
SS = 8  # 超采样倍数
COS30 = 0.8660254
SIN30 = 0.5
# 原版物品栏的方块光照:顶面最亮,正面次之,侧面最暗
SHADE = {"top": 1.0, "front": 0.82, "side": 0.62}


def box(tex, uv, size, pos=(0, 0, 0), inflate=0.0, scale=1):
    """一个方块:tex 贴图名,uv 贴图起点(texOffs),size (宽, 高, 深),pos 最小角(x 向右、y 向上、z 往里),inflate 外扩(帽子层)"""
    return {"tex": tex, "uv": uv, "size": size, "pos": pos, "inflate": inflate, "scale": scale}


def biped(tex, hat=True, overlay=None):
    boxes = [box(tex, (0, 0), (8, 8, 8))]
    if hat:
        boxes.append(box(tex, (32, 0), (8, 8, 8), inflate=0.5))
    if overlay:
        boxes.append(box(overlay, (0, 0), (8, 8, 8), inflate=0.25))
        boxes.append(box(overlay, (32, 0), (8, 8, 8), inflate=0.5))
    return boxes


def illager(tex):
    # 头 8x10x8,鼻子 2x4x2 从脸下半截凸出来
    return [box(tex, (0, 0), (8, 10, 8)), box(tex, (24, 0), (2, 4, 2), pos=(3, -2, -2))]


PIGLIN_SNOUT = lambda t: box(t, (31, 1), (4, 4, 1), pos=(3, 0, -1))

MOBS = {
    "zombie": biped("zombie/zombie"),
    "husk": biped("zombie/husk"),
    "drowned": biped("zombie/drowned", overlay="zombie/drowned_outer_layer"),
    "zombie_villager": [box("zombie_villager/zombie_villager", (0, 0), (8, 10, 8)),
                        box("zombie_villager/zombie_villager", (24, 0), (2, 4, 2), pos=(3, -2, -2))],
    "skeleton": biped("skeleton/skeleton", hat=False),
    "stray": biped("skeleton/stray", hat=False) + [box("skeleton/stray_overlay", (0, 0), (8, 8, 8), inflate=0.25)],
    "bogged": biped("skeleton/bogged", hat=False) + [box("skeleton/bogged_overlay", (0, 0), (8, 8, 8), inflate=0.25)],
    "parched": biped("skeleton/parched", hat=False),
    "wither_skeleton": biped("skeleton/wither_skeleton", hat=False),
    "creeper": [box("creeper/creeper", (0, 0), (8, 8, 8))],
    "spider": [box("spider/spider", (32, 4), (8, 8, 8)), box("spider/spider_eyes", (32, 4), (8, 8, 8))],
    "cave_spider": [box("spider/cave_spider", (32, 4), (8, 8, 8)), box("spider/spider_eyes", (32, 4), (8, 8, 8))],
    "enderman": [box("enderman/enderman", (0, 0), (8, 8, 8)), box("enderman/enderman_eyes", (0, 0), (8, 8, 8))],
    "endermite": [box("endermite/endermite", (0, 0), (4, 3, 2))],
    "piglin": [box("piglin/piglin", (0, 0), (10, 8, 8)), PIGLIN_SNOUT("piglin/piglin")],
    "piglin_brute": [box("piglin/piglin_brute", (0, 0), (10, 8, 8)), PIGLIN_SNOUT("piglin/piglin_brute")],
    "zombified_piglin": [box("piglin/zombified_piglin", (0, 0), (10, 8, 8)), PIGLIN_SNOUT("piglin/zombified_piglin")],
    "blaze": [box("blaze/blaze", (0, 0), (8, 8, 8))],
    "witch": [
        box("witch/witch", (0, 0), (8, 10, 8)),
        box("witch/witch", (24, 0), (2, 4, 2), pos=(3, -2, -2)),
        box("witch/witch", (0, 64), (10, 2, 10), pos=(-1, 10, -1)),
        box("witch/witch", (0, 76), (7, 4, 7), pos=(0.5, 12, 0.5)),
        box("witch/witch", (0, 87), (4, 4, 4), pos=(2, 16, 2)),
    ],
    "pillager": illager("illager/pillager"),
    "vindicator": illager("illager/vindicator"),
    "evoker": illager("illager/evoker"),
    "illusioner": illager("illager/illusioner"),
    "vex": [box("illager/vex", (0, 0), (5, 5, 5))],
    "ravager": [box("illager/ravager", (0, 0), (16, 20, 16))],
    "slime": [box("slime/slime", (0, 16), (6, 6, 6), pos=(1, 1, 1)),
              box("slime/slime", (32, 0), (2, 2, 2), pos=(1.5, 4, 0)),
              box("slime/slime", (32, 4), (2, 2, 2), pos=(4.5, 4, 0)),
              box("slime/slime", (0, 0), (8, 8, 8))],
    "ghast": [box("ghast/ghast", (0, 0), (16, 16, 16), scale=2)],
    "hoglin": [box("hoglin/hoglin", (61, 1), (14, 6, 19))],
    "zoglin": [box("hoglin/zoglin", (61, 1), (14, 6, 19))],
    "wither": [box("wither/wither", (0, 0), (8, 8, 8))],
    "warden": [box("warden/warden", (0, 32), (16, 16, 10))],
}


def faces(b):
    """方块看得见的三个面:(面名, 贴图区域 (u, v, 宽, 高), 把贴图格 (i, j) 的四个角映射到三维点的函数)"""
    u, v = b["uv"]
    w, h, d = b["size"]
    x0, y0, z0 = b["pos"]
    f = b["inflate"]
    sx, sy, sz = (w + 2 * f) / w, (h + 2 * f) / h, (d + 2 * f) / d
    X0, Y0, Z0 = x0 - f, y0 - f, z0 - f
    X1, Y1 = X0 + w * sx, Y0 + h * sy

    def front(i, j):
        return [(X0 + a * sx, Y1 - c * sy, Z0) for a, c in ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))]

    def side(i, j):
        return [(X1, Y1 - c * sy, Z0 + a * sz) for a, c in ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))]

    def top(i, j):
        return [(X0 + a * sx, Y1, Z0 + (d - c) * sz) for a, c in ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))]

    return [
        ("side", (u + d + w, v + d, d, h), side),
        ("front", (u + d, v + d, w, h), front),
        ("top", (u + d, v, w, d), top),
    ]


def project(p):
    x, y, z = p
    return ((x + z) * COS30, (x - z) * SIN30 - y)


def render(boxes, textures):
    polys = []  # (面名, 贴图, [(屏幕点), ...], 颜色) 按绘制顺序
    for b in boxes:
        tex = textures[b["tex"]]
        k = b["scale"]
        for name, (u, v, tw, th), corner in faces(b):
            layer = []
            for j in range(th):
                for i in range(tw):
                    px = tex.getpixel(((u + i) * k, (v + j) * k))
                    if px[3] == 0:
                        continue
                    s = SHADE[name]
                    color = (round(px[0] * s), round(px[1] * s), round(px[2] * s), px[3])
                    layer.append(([project(p) for p in corner(i, j)], color))
            polys.append(layer)

    pts = [p for layer in polys for poly, _ in layer for p in poly]
    minx, maxx = min(p[0] for p in pts), max(p[0] for p in pts)
    miny, maxy = min(p[1] for p in pts), max(p[1] for p in pts)
    big = CELL * SS
    pad = 3 * SS
    scale = (big - 2 * pad) / max(maxx - minx, maxy - miny)
    ox = (big - (maxx - minx) * scale) / 2 - minx * scale
    oy = (big - (maxy - miny) * scale) / 2 - miny * scale

    canvas = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    for layer in polys:
        # 同一个面的格子互不重叠,画在一层上再整层叠上去,半透明的(史莱姆外壳、帽子层)才叠得对
        face = Image.new("RGBA", (big, big), (0, 0, 0, 0))
        draw = ImageDraw.Draw(face)
        for poly, color in layer:
            xy = [(ox + x * scale, oy + y * scale) for x, y in poly]
            draw.polygon(xy, fill=color, outline=color)
        canvas.alpha_composite(face)
    return canvas.resize((CELL, CELL), Image.LANCZOS)


def main():
    jar = sys.argv[1] if len(sys.argv) > 1 else "D:/26.1/.minecraft/versions/26.2/26.2.jar"
    z = zipfile.ZipFile(jar)
    textures = {}
    for boxes in MOBS.values():
        for b in boxes:
            if b["tex"] not in textures:
                data = z.read(f"assets/minecraft/textures/entity/{b['tex']}.png")
                textures[b["tex"]] = Image.open(io.BytesIO(data)).convert("RGBA")

    ids = list(MOBS)
    rows = (len(ids) + COLS - 1) // COLS
    atlas = Image.new("RGBA", (COLS * CELL, rows * CELL), (0, 0, 0, 0))
    for n, mob in enumerate(ids):
        atlas.paste(render(MOBS[mob], textures), ((n % COLS) * CELL, (n // COLS) * CELL))

    os.makedirs(OUT, exist_ok=True)
    atlas.save(os.path.join(OUT, "heads.webp"), "WEBP", lossless=True, quality=100, method=6)
    with open(os.path.join(OUT, "heads.json"), "w", encoding="utf-8") as f:
        json.dump({"cols": COLS, "cell": CELL, "ids": ids}, f, separators=(",", ":"))
    print(f"{len(ids)} 个生物头像,图集 {atlas.size}")


if __name__ == "__main__":
    main()
