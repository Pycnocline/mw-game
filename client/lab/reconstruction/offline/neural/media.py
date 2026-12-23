"""同帧对比图和短片：参考、自研、通用、网络并排，取画面中一块原样放大。

用法：python3 media.py 序列 输出目录 --model 名字=权重.pt [--crop x,y,宽,高] [--zoom 3]
图里从左到右依次是参考、自研、通用、各网络和外部结果；短片放慢到每秒 12 帧。需要 ffmpeg 和 Pillow。
"""

import argparse
from pathlib import Path
import shutil
import subprocess
import tempfile

import numpy as np
from PIL import Image, ImageDraw
import torch

from data import KEYS, load, shown
from model import restore
from score import run

LABELS = {"reference": "reference", "own": "own", "general": "FSR"}


def panel(images, names, zoom):
    cells = []
    for name, image in zip(names, images):
        pixels = (np.clip(image, 0, 1) * 255 + 0.5).astype(np.uint8)
        big = Image.fromarray(pixels).resize(
            (pixels.shape[1] * zoom, pixels.shape[0] * zoom), Image.NEAREST
        )
        cell = Image.new("RGB", (big.width, big.height + 16))
        cell.paste(big, (0, 16))
        ImageDraw.Draw(cell).text((4, 2), LABELS.get(name, name), fill=(255, 255, 255))
        cells.append(cell)
    out = Image.new("RGB", (sum(c.width + 4 for c in cells) - 4, cells[0].height), (255, 255, 255))
    x = 0
    for c in cells:
        out.paste(c, (x, 0))
        x += c.width + 4
    # 编码器要求偶数尺寸。
    return out.crop((0, 0, out.width // 2 * 2, out.height // 2 * 2))


def main():
    p = argparse.ArgumentParser()
    p.add_argument("clip")
    p.add_argument("out")
    p.add_argument("--model", action="append", default=[])
    p.add_argument("--pred", action="append", default=[], help="名字=目录，格式同 score.py")
    p.add_argument("--crop", default="200,100,160,120")
    p.add_argument("--zoom", type=int, default=3)
    a = p.parse_args()
    x, y, w, h = map(int, a.crop.split(","))
    seq = load(a.clip, (*KEYS, "own"))
    exposure = seq["exposure"].view(-1, 1, 1, 1)
    videos = {k: shown(seq[k].float(), exposure).numpy() for k in ("reference", "own", "general")}
    for item in a.model:
        name, path = item.split("=", 1)
        state = torch.load(path, weights_only=True)
        net = restore(state)
        videos[name] = run(net, seq)
    label = Path(a.clip).name.removesuffix(".npz")
    for item in a.pred:
        name, folder = item.split("=", 1)
        videos[name] = np.load(Path(folder) / f"{label}.npy", allow_pickle=False).astype(np.float32)
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for t in range(len(videos["reference"])):
            panel(
                [v[t, y : y + h, x : x + w] for v in videos.values()], list(videos), a.zoom
            ).save(f"{tmp}/{t:03d}.png")
        shutil.copy(f"{tmp}/{t:03d}.png", out / f"{label}.png")
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-framerate", "12", "-i", f"{tmp}/%03d.png",
             "-c:v", "libx264", "-crf", "12", "-pix_fmt", "yuv420p", str(out / f"{label}.mp4")],
            check=True,
        )


if __name__ == "__main__":
    main()
