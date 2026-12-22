"""监控网页的贴图图集：从默认材质包取每种方块的顶面和侧面，拼成一张图和一张索引表。

网页按方块名查表。图集随网关一起编进可执行文件，材质包的方块贴图有改动后找时间重新生成（缺的方块在网页上是灰格）：

用法：python3 -B tools/build_camera_atlas.py
"""
import json
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
PACK = ROOT / "assets/packs/default"
OUT_PNG = ROOT / "web/camera-atlas.png"
OUT_JSON = ROOT / "web/camera-atlas.json"
TILE = 16
COLUMNS = 32


def pick(faces, *keys):
    for key in keys:
        if isinstance(faces.get(key), str):
            return faces[key]
    return next((v for v in faces.values() if isinstance(v, str)), None)


def tile(name):
    path = PACK / "textures/block" / f"{name}.png"
    if not path.is_file():
        return None
    image = Image.open(path).convert("RGBA")
    # 动画贴图竖着排帧，取第一帧；大于一格的缩到一格。
    side = min(image.size)
    return image.crop((0, 0, side, side)).resize((TILE, TILE), Image.NEAREST)


def build():
    """返回（图集，索引）。第 0 格是找不到贴图时用的灰格。"""
    blocks = json.loads((PACK / "blocks.json").read_text(encoding="utf-8"))["blocks"]
    tiles = [Image.new("RGBA", (TILE, TILE), (140, 140, 148, 255))]
    index, table = {}, {}

    def slot(name):
        if name is None:
            return 0
        if name not in index:
            image = tile(name)
            index[name] = 0 if image is None else len(tiles)
            if image is not None:
                tiles.append(image)
        return index[name]

    for block, entry in sorted(blocks.items()):
        faces = entry.get("faces", {})
        top = slot(pick(faces, "up", "top", "all"))
        side = slot(pick(faces, "front", "side", "all"))
        if top or side:
            table[block] = [top or side, side or top]
    rows = (len(tiles) + COLUMNS - 1) // COLUMNS
    atlas = Image.new("RGBA", (COLUMNS * TILE, rows * TILE))
    for i, image in enumerate(tiles):
        atlas.paste(image, (i % COLUMNS * TILE, i // COLUMNS * TILE))
    return atlas, {"tile": TILE, "columns": COLUMNS, "rows": rows, "blocks": table}


def encode(data):
    return json.dumps(data, separators=(",", ":"), sort_keys=True) + "\n"


def main():
    atlas, data = build()
    atlas.save(OUT_PNG, format="PNG", optimize=True)
    OUT_JSON.write_text(encode(data), encoding="utf-8")
    print(f"{len(data['blocks'])} 种方块，{OUT_PNG.stat().st_size} 字节图集")


if __name__ == "__main__":
    main()
