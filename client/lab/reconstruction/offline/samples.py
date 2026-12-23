"""从首帧重新推理，导出等比例局部四联图。只用于人工检查。"""
import argparse
from pathlib import Path

import torch

from dataset import clips
from evaluate import _picture
from network import Models
from temporal import Reconstruction


def sample(root, weights, output, clip, index, x, y, width, height):
    """坐标和帧号从零开始，四列各自使用同一个显示像素矩形。"""
    data = {c.label: c for c in clips(root, "vista")}
    seq = data[clip]
    w, h = seq.meta["display"]
    if not (0 <= x < x + width <= w and 0 <= y < y + height <= h):
        raise ValueError("检查区域超出画面")
    if not 0 <= index < len(seq.meta["frames"]):
        raise ValueError("检查帧超出序列")
    if output.exists():
        raise FileExistsError(output)
    torch.set_num_threads(1)
    render = Reconstruction(Models.load(weights)[0].to(memory_format=torch.channels_last))
    for i in range(index + 1):
        rgb = render(seq.inputs(i))
    views = [seq.target(index), rgb, seq.target(index, "own"), seq.target(index, "general")]
    _picture(output, [v[y : y + height, x : x + width] for v in views])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("root", "weights", "output"):
        parser.add_argument(key, type=Path)
    parser.add_argument("clip")
    for key in ("index", "x", "y", "width", "height"):
        parser.add_argument(key, type=int)
    sample(**vars(parser.parse_args()))
