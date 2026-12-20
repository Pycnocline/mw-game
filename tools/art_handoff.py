#!/usr/bin/env python3
"""把默认包的全部贴图整理成设计师能直接看的交接材料。

用法：python3 -B tools/art_handoff.py <包目录> <包目录64> <输出目录>

输出：
  catalog.csv        每张贴图一行：名称、类别、用途、色板、绘制难度、重画优先级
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

CELL = 96  # 联系表里每张图的放大尺寸
COLS = 10
PAGE_ROWS = 8

ORE = re.compile(r"^(ore|stone_ore|.*_ore)(_|$)|ore_overlay")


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


def classify(kind, stem, u):
    """返回（类别，子类，用途说明）。"""
    if kind == "gui":
        return "界面", "gui", "界面皮肤，九宫格或固定控件"
    if kind == "item":
        for pre, cat in (("bucket", "桶"), ("cable_t", "线缆管道图标"), ("tube_t", "线缆管道图标"),
                         ("ingot", "材料形态"), ("dust", "材料形态"), ("plate", "材料形态"),
                         ("gear", "材料形态"), ("rod", "材料形态"), ("nugget", "材料形态")):
            if stem.startswith(pre):
                return "物品图标", cat, "物品栏、快捷栏、掉落物图标，16 格设计坐标"
        return "物品图标", "其他物品", "物品栏、快捷栏、掉落物图标，16 格设计坐标"
    if re.match(r"(cable|tube|pipe|conduit)_", stem) or u["model"] == "connector":
        return "线缆管道", "部件", "三维连接器的核心、臂、轨道、辉光；必须完全不透明"
    if u["template"] == "machine" or re.search(r"_(front|side|top)$", stem) and u["template"]:
        return "机器", "外壳与正面", "珍珠金属外壳，正面是彩色屏幕；正面永远朝左面"
    if stem.startswith("tag_"):
        return "分组标签", "图标", "深色底白色图形，运行时乘标签颜色"
    if stem.startswith("biome_surface"):
        return "地形", "群系地表", "按群系变化的地表，保持噪点风格"
    if u["model"] == "cross":
        return "植物", "十字面片", "镂空，两片交叉；不用半透明"
    if ORE.search(stem):
        return "矿石", "矿脉", "岩石底图叠矿点，暖色矿物斑点"
    if stem in ("water", "lava") or "fluid" in stem or u["render"] == "translucent":
        return "流体与透明", "半透明", "只有水和玻璃类允许半透明"
    if u["tint"] or stem.startswith(("grass", "leaves")):
        return "地形", "随群系染色", "用灰度绘制，运行时乘色图"
    return "地形", "方块表面", "无缝贴图，噪声回绕，3 个相邻色阶为主"


def palette(img, n=5):
    """不透明像素里最常见的 n 个颜色。"""
    raw = img.convert("RGBA").tobytes()
    px = [tuple(raw[i:i + 4]) for i in range(0, len(raw), 4) if raw[i + 3] > 0]
    top = Counter(px).most_common(n)
    return " ".join("#%02x%02x%02x" % p[:3] for p, _ in top)


def native(im16, im64):
    """64 像素版不是 16 像素版的整数放大，就说明它是原生绘制的。"""
    return im64.convert("RGBA").tobytes() != im16.convert("RGBA").resize(im64.size, Image.NEAREST).tobytes()


def priority(cat, nat, anim):
    if cat in ("界面", "物品图标") and not nat:
        return "P1", "整张重画（16 像素放大件，高分辨率下发糊）"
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
    for kind in ("block", "item", "gui"):
        for fn in sorted(os.listdir(f"{p16}/textures/{kind}")):
            if not fn.endswith(".png"):
                continue
            stem = fn[:-4]
            u = use[stem] if kind == "block" else {"blocks": [], "template": "", "render": "",
                                                    "tint": False, "anim": False, "model": ""}
            path = f"{p16}/textures/{kind}/{fn}"
            im = Image.open(path)
            nat = native(im, Image.open(f"{p64}/textures/{kind}/{fn}"))
            cat, sub, role = classify(kind, stem, u)
            prio, how = priority(cat, nat, u["anim"])
            alpha = im.convert("RGBA").getextrema()[3][0] < 255
            rows.append({
                "文件": f"textures/{kind}/{fn}", "名称": stem, "类别": cat, "子类": sub,
                "用途": role, "尺寸16": f"{im.width}x{im.height}",
                "动画": "是" if u["anim"] else "", "染色": "灰度绘制" if u["tint"] else "",
                "透明": "有透明像素" if alpha else "完全不透明",
                "渲染": u["render"], "引用方块": ";".join(sorted(set(u["blocks"]))[:4]),
                "主色板": palette(im), "原生绘制": "是" if nat else "否",
                "优先级": prio, "重画方式": how,
            })
            groups[cat].append((stem, path, u["anim"]))
    with open(f"{out}/catalog.csv", "w", newline="", encoding="utf-8-sig") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]))
        w.writeheader()
        w.writerows(rows)
    for cat, items in groups.items():
        sheet(items, cat, out)
    cnt = Counter((r["类别"], r["优先级"]) for r in rows)
    with open(f"{out}/summary.md", "w", encoding="utf-8") as f:
        f.write(f"# 重画范围汇总\n\n共 {len(rows)} 张贴图。\n\n| 类别 | 数量 | P1 整张重画 | P2 精修 |\n| --- | --- | --- | --- |\n")
        for cat in groups:
            f.write(f"| {cat} | {len(groups[cat])} | {cnt[(cat, 'P1')]} | {cnt[(cat, 'P2')]} |\n")
    print(len(rows), "textures,", len(groups), "categories")


if __name__ == "__main__":
    main(*sys.argv[1:4])
