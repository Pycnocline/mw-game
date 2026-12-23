#!/usr/bin/env python3
"""把 `.vox` 体素文件转成长方体清单（格式见 `crates/mw-world/src/boxlist.rs`）。

用法：`python3 -B tools/vox_to_boxlist.py 模型.vox 对照表.txt [-o 清单.txt]`

对照表一行一项：`#RRGGBB 键`，颜色取自模型调色板；`#` 后跟空格是注释。
模型里出现、表里没有的颜色会逐个列出并报错。模型的 z 朝上，转成游戏的 y 朝上；
x 以中线为原点，y、z 从 0 起。只读文件里的第一个模型。
"""
import argparse
import re
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from box_list import encode  # noqa: E402

COLOR = re.compile(r"#[0-9A-Fa-f]{6}")


def _chunks(data, start, end):
    while start + 12 <= end:
        name, size, children = struct.unpack_from("<4sii", data, start)
        body = start + 12
        yield name, data[body:body + size]
        # MAIN 的子块紧跟在它后面，往里走；别的块跳过子块。
        start = body + size + (0 if name == b"MAIN" else children)


def read_vox(data):
    """返回 `[(x, y, z, 颜色号)]` 和 `{颜色号: "#RRGGBB"}`。"""
    if data[:4] != b"VOX ":
        raise ValueError("不是 .vox 文件")
    voxels, palette = None, {}
    for name, body in _chunks(data, 8, len(data)):
        if name == b"XYZI" and voxels is None:
            count = struct.unpack_from("<i", body)[0]
            voxels = [tuple(body[4 + i * 4:8 + i * 4]) for i in range(count)]
        elif name == b"RGBA":
            # 文件里第 i 项对应颜色号 i + 1。
            for i in range(255):
                r, g, b = body[i * 4:i * 4 + 3]
                palette[i + 1] = f"#{r:02X}{g:02X}{b:02X}"
    if voxels is None:
        raise ValueError("文件里没有体素")
    if not palette:
        raise ValueError("文件里没有调色板，请另存一次带调色板的版本")
    return voxels, palette


def read_keys(text):
    """读对照表。"""
    keys = {}
    for line in text.splitlines():
        parts = line.split(maxsplit=1)
        if not parts or parts[0] == "#":
            continue
        if len(parts) != 2 or not COLOR.fullmatch(parts[0]):
            raise ValueError(f"对照表有坏行：{line}")
        keys[parts[0].upper()] = parts[1].strip()
    return keys


def convert(data, keys):
    """模型文件和对照表转成清单正文。"""
    voxels, palette = read_vox(data)
    missing = sorted({palette[c] for *_, c in voxels} - keys.keys())
    if missing:
        raise ValueError("对照表里缺这些颜色：" + " ".join(missing))
    xs = [v[0] for v in voxels]
    middle = (min(xs) + max(xs) + 1) // 2
    far = max(v[1] for v in voxels)
    low = min(v[2] for v in voxels)
    # 绕 x 轴转 90 度：上下左右不会镜像。
    cells = {(x - middle, z - low, far - y): keys[palette[c]] for x, y, z, c in voxels}
    return encode(cells)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("model", type=Path)
    parser.add_argument("table", type=Path)
    parser.add_argument("-o", "--out", type=Path)
    args = parser.parse_args(argv)
    try:
        text = convert(args.model.read_bytes(), read_keys(args.table.read_text("utf-8")))
    except (OSError, ValueError) as error:
        print(error, file=sys.stderr)
        return 1
    if args.out:
        args.out.write_text(text, "utf-8")
    else:
        sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
