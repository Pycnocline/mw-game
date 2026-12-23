"""逐段递归推理，每段写一个 .npy，交给 ../offline/neural/score.py 的 --pred 打分。"""

import argparse
from pathlib import Path

import numpy as np
import torch

from data import clip, paths
from net import Net
from step import step


@torch.inference_mode()
def run(net, seq):
    """返回 (帧, 高, 宽, 3)，值域为显示映射后的 [0,1]。"""
    state, result = None, []
    for i in range(len(seq["rgb"])):
        frame = {k: seq[k][i : i + 1].float() for k in ("rgb", "depth", "motion", "reactive")}
        frame["jitter"], frame["ratio"] = seq["jitter"][i : i + 1], seq["ratio"][i : i + 1]
        out, state = step(net, frame, state)
        result.append(out[0].clamp(0, 1).permute(1, 2, 0).numpy())
    return np.stack(result)


def main(a):
    torch.set_num_threads(a.threads)
    net = Net()
    net.load_state_dict(torch.load(a.weights, weights_only=True)["net"])
    net.eval()
    a.out.mkdir(parents=True, exist_ok=True)
    for path in paths(a.data):
        np.save(a.out / f"{path.stem}.npy", run(net, clip(path, reference=False)).astype("f2"))
        print(path.stem, flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("data", type=Path)
    p.add_argument("weights", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--threads", type=int, default=4)
    main(p.parse_args())
