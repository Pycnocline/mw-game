#!/usr/bin/env python3
"""把默认包的全部贴图整理成设计师能直接看的交接材料。

用法：python3 -B tools/art_handoff.py <包目录> <包目录64> <输出目录>

输出：
  catalog.csv        每张颜色贴图一行：类别、尺寸、现状、优先级、引用方块、主色板
  sheets/<类别>.png  带文件名的联系表（最近邻放大），设计师不用开命令行就能浏览
  summary.md         各类别数量与重画优先级汇总（给任务拆分用）

只读包目录，不改仓库；<包目录64> 由 gen_default_pack.py --size 64 生成，
用来判断哪些贴图已经是“任意分辨率原生绘制”，哪些只是 16 像素放大。
"""
import csv
import json
import os
import re
import sys
from collections import Counter, defaultdict

from PIL import Image, ImageDraw

from pack_handdrawn import NAMES

CELL = 96  # 联系表里每张图的放大尺寸
COLS = 10
PAGE_ROWS = 8



def load_usage(pack):
    """贴图名 -> 引用它的方块名、模板与渲染方式。"""
    blocks = json.load(open(f"{pack}/blocks.json"))["blocks"]
    use = defaultdict(lambda: {"blocks": [], "template": "", "render": "",
                               "tint": False, "anim": False, "model": ""})

    def walk(v, name, e):
        if isinstance(v, str):
            u = use[v]
            u["blocks"].append(name)
            u["template"] = u["template"] or e.get("parts", {}).get("template", "")
            u["render"] = u["render"] or e.get("render", "opaque")
            u["model"] = u["model"] or e.get("model", "")
            u["anim"] = u["anim"] or bool(e.get("animation"))
        elif isinstance(v, dict):
            if "tint" in v or "overlay_tint" in v:
                tex = v.get("texture")
                if tex:
                    use[tex]["tint"] = True
            for k, x in v.items():
                if k in ("tint", "overlay_tint", "template"):
                    continue
                walk(x, name, e)

    for name, e in blocks.items():
        for key in ("faces", "texture", "core", "arm", "animation", "overlay"):
            if key in e:
                walk(e[key], name, e)
        for key in ("parts", "tag_overlay"):
            if key in e:
                walk(e[key].get("params", {}), name, e)
    return use


# 方块贴图按文件名前缀分组；没列到的归“地形与自然方块”。
GROUPS = (
    ("机器与设备外壳", "tech vault plant chest workbench steam factory fractionator signal voyage vehicle exp realm"),
    ("立体造型材质", "rig"),
    ("线缆管道", "cable pipe tube conduit"),
    ("分组标签", "tag"),
    ("流体与透明", "fluid water lava"),
    ("植物", "flora leaves flower crop wild specialty tall log"),
    ("建筑与装饰", "deco dye cloth carpet door lamp campfire ruin"),
    ("特效", "break"),
    ("矿石", "ore outcrop"),
)
PREFIX = {word: group for group, words in GROUPS for word in words.split()}
ITEM_GROUPS = (("creature_", "生物"), ("mob_", "生物"), ("player_", "人物"))


def classify(kind, stem, u, fronted):
    """返回（类别，子类，用途说明）。`fronted` 是有 `_front` 面的贴图组，都算机器。"""
    if kind == "gui":
        return "界面", "gui", "界面皮肤，九宫格或固定控件"
    head = stem.split("_")[0]
    if kind == "item":
        for pre, cat in ITEM_GROUPS:
            if stem.startswith(pre):
                return "生物与人物皮肤", cat, "模型部件的皮肤贴图"
        return "物品图标", head, "物品栏、快捷栏、掉落物图标，16 格设计坐标"
    if u["model"] == "cross":
        return "植物", "十字面片", "镂空，两片交叉；不用半透明"
    group = PREFIX.get(head, "地形与自然方块")
    if stem in NAMES or group == "地形与自然方块" and re.sub(r"_(front|side|top)$", "", stem) in fronted:
        group = "机器与设备外壳"
    if re.search(r"(^|_)ore(_|$)", stem):
        group = "矿石"
    return group, head, "方块或部件表面"


def palette(img, n=5):
    """不透明像素里最常见的 n 个颜色。"""
    raw = img.convert("RGBA").tobytes()
    px = [tuple(raw[i:i + 4]) for i in range(0, len(raw), 4) if raw[i + 3] > 0]
    top = Counter(px).most_common(n)
    return " ".join("#%02x%02x%02x" % p[:3] for p, _ in top)


def native(im16, im64):
    """64 像素版不是 16 像素版的整数放大，就说明它是原生绘制的。"""
    return im64.convert("RGBA").tobytes() != im16.convert("RGBA").resize(im64.size, Image.NEAREST).tobytes()


def priority(cat, nat, anim, hand):
    if hand:
        return "", "已是手绘稿"
    if not nat:
        return "P1", "整张重画（16 像素放大件，高分辨率下发糊）"
    return "P2", "原生程序绘制，保留结构，只调细节和质感"


def sheet(items, title, out):
    pages = [items[i:i + COLS * PAGE_ROWS] for i in range(0, len(items), COLS * PAGE_ROWS)]
    for n, page in enumerate(pages):
        rows = (len(page) + COLS - 1) // COLS
        w, h = COLS * (CELL + 8) + 8, rows * (CELL + 28) + 36
        im = Image.new("RGBA", (w, h), (40, 44, 56, 255))
        d = ImageDraw.Draw(im)
        d.text((8, 8), f"{title}  page {n + 1}/{len(pages)}  ({len(items)})", fill=(235, 235, 235, 255))
        for i, (name, path, anim) in enumerate(page):
            x, y = 8 + (i % COLS) * (CELL + 8), 30 + (i // COLS) * (CELL + 28)
            t = Image.open(path).convert("RGBA")
            if anim and t.height > t.width:
                t = t.crop((0, 0, t.width, t.width))
            t = t.resize((CELL, CELL), Image.NEAREST)
            d.rectangle([x - 1, y - 1, x + CELL, y + CELL], fill=(86, 90, 104, 255))
            im.alpha_composite(t, (x, y))
            d.text((x, y + CELL + 3), name[:17], fill=(220, 220, 220, 255))
        suffix = "" if len(pages) == 1 else f"-{n + 1}"
        im.convert("RGB").save(f"{out}/sheets/{title}{suffix}.png")


def main(p16, p64, out):
    os.makedirs(f"{out}/sheets", exist_ok=True)
    use = load_usage(p16)
    rows, groups = [], defaultdict(list)
    fronted = {f[:-10] for f in os.listdir(f"{p16}/textures/block") if f.endswith("_front.png")}
    for kind in ("block", "item", "gui"):
        for fn in sorted(os.listdir(f"{p16}/textures/{kind}")):
            if not fn.endswith(".png") or fn.endswith("_m.png"):
                continue
            stem = fn[:-4]
            u = use[stem] if kind == "block" else {"blocks": [], "template": "", "render": "",
                                                    "tint": False, "anim": False, "model": ""}
            path = f"{p16}/textures/{kind}/{fn}"
            im = Image.open(path)
            nat = native(im, Image.open(f"{p64}/textures/{kind}/{fn}"))
            cat, sub, role = classify(kind, stem, u, fronted)
            hand = kind == "block" and stem.removesuffix("_m") in NAMES
            prio, how = priority(cat, nat, u["anim"], hand)
            alpha = im.convert("RGBA").getextrema()[3][0] < 255
            rows.append({
                "文件": f"textures/{kind}/{fn}", "类别": cat, "子类": sub, "尺寸": f"{im.width}x{im.height}",
                "现状": "已手绘" if hand else "脚本占位", "优先级": prio,
                "动画": "是" if u["anim"] else "", "染色": "灰度绘制" if u["tint"] else "",
                "透明": "是" if alpha else "", "引用方块": ";".join(sorted(set(u["blocks"]))[:2]),
                "主色板": palette(im, 3),
            })
            groups[cat].append((stem, path, u["anim"]))
    with open(f"{out}/catalog.csv", "w", newline="", encoding="utf-8-sig") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]))
        w.writeheader()
        w.writerows(rows)
    for cat, items in groups.items():
        sheet(items, cat, out)
    cnt = Counter((r["类别"], r["现状"]) for r in rows)
    with open(f"{out}/summary.md", "w", encoding="utf-8") as f:
        f.write(f"# 贴图清点\n\n由 `tools/art_handoff.py` 生成。颜色贴图共 {len(rows)} 张（材质图 `_m.png` 不单列）。\n\n"
                "| 类别 | 数量 | 脚本占位 | 已手绘 |\n| --- | --- | --- | --- |\n")
        for cat in sorted(groups):
            f.write(f"| {cat} | {len(groups[cat])} | {cnt[(cat, '脚本占位')]} | {cnt[(cat, '已手绘')]} |\n")
    print(len(rows), "textures,", len(groups), "categories")


if __name__ == "__main__":
    main(*sys.argv[1:4])
