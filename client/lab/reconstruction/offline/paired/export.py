"""只将乙路线的两套滤波器和融合门转为客户端能直接装入的单精度常量。"""

import argparse
import zlib
from pathlib import Path

import numpy as np

from .networks import Route


def _parameters(net):
    return {name: p.detach().cpu().numpy() for name, p in net.named_parameters()}


def _pointwise(matrix):
    # 先按每四个输出和每四个输入分块。着色器的矩阵按列存放，列内是四个输出。
    outputs, inputs, _, _ = matrix.shape
    blocks = matrix.reshape(outputs // 4, 4, inputs // 4, 4)
    return blocks.transpose(0, 2, 3, 1).ravel()


def _filter(net):
    weights = _parameters(net)
    arrays = []
    for layer in (0, 2, 4, 6):
        matrix = weights[f"net.{layer}.weight"]
        if layer == 2:
            # 逐通道卷积按邻域的行优先顺序，每处连续放 16 个通道。
            arrays.append(matrix.reshape(16, 9).T.ravel())
        else:
            arrays.append(_pointwise(matrix))
        arrays.append(weights[f"net.{layer}.bias"])
    return np.concatenate(arrays)


def _gate(net):
    weights = _parameters(net)
    return np.concatenate(
        [
            # 先计算前四个隐藏通道，再计算后四个。每组十个列向量。
            weights["net.0.weight"].reshape(2, 4, 10).transpose(0, 2, 1).ravel(),
            weights["net.0.bias"],
            weights["net.2.weight"].ravel(),
            weights["net.2.bias"],
            np.zeros(3, dtype=np.float32),
        ]
    )


def encode(path):
    """每行 16 字节的十六进制小端位模式，保留全部精度，不携带训练清单。"""
    model, _ = Route.restore(path, "b")
    groups = _filter(model.still), _filter(model.motion), _gate(model.gate)
    if tuple(g.size for g in groups) != (1036, 1036, 100):
        raise ValueError("乙路线的权重布局已改变")
    raw = np.concatenate(groups).astype("<f4", copy=False).tobytes()
    lines = [raw[i : i + 16].hex() for i in range(0, len(raw), 16)]
    # 校验原始字节。头部、换行和十六进制字符不参与计算。
    lines.append(f"{zlib.adler32(raw):08x}")
    return ("MWAIB1\n" + "\n".join(lines) + "\n").encode("ascii")


def main():
    """导出为独立开发用权重文件，拒绝覆盖已有文件。"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("weights", type=Path, help="乙路线的数值参数文件")
    parser.add_argument("out", type=Path, help="新的输出文件路径")
    args = parser.parse_args()
    data = encode(args.weights)
    with args.out.open("xb") as stream:
        stream.write(data)


if __name__ == "__main__":
    main()
