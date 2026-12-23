"""把检查点写成运行端直接读的 .mwnn。

用法：python3 export_weights.py 检查点.pt 输出.mwnn
格式：4 字节 "MWNN"，u32 版本 1，u32 头长度，UTF-8 JSON
{"arch": 名字, "tensors": [{"name", "shape"}]}，之后按 tensors 顺序紧排小端 f32。
通道宽度从张量形状读出。张量名是网络的参数键，卷积权重按 (输出, 输入, 高, 宽) 排列。
"""

import json
import struct
import sys

import torch

ARCH = {"correct": "mw-correct-unet-v1", "scratch": "mw-scratch-unet-v1"}


def write(state, path):
    """写一个文件；state 是 train.py 存的检查点。"""
    weights = state["model"]
    header = json.dumps(
        {
            "arch": ARCH[state["route"]],
            "tensors": [{"name": k, "shape": list(v.shape)} for k, v in weights.items()],
        }
    ).encode()
    with open(path, "wb") as f:
        f.write(b"MWNN" + struct.pack("<II", 1, len(header)) + header)
        for v in weights.values():
            f.write(v.float().numpy().astype("<f4").tobytes())


if __name__ == "__main__":
    write(torch.load(sys.argv[1], weights_only=True), sys.argv[2])
