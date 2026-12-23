"""同一批序列上给各种结果打分。指标定义沿用 ../evaluate.py。

用法：python3 score.py 数据目录 [--model 名字=权重.pt …] [--pred 名字=目录 …] [--out 结果.json]

自研（own）和通用（general）两条基线总是会算。外部结果用 --pred 交进来：
目录里每段一个 <序列名>.npy，形状 (帧, 高, 宽, 3)，值域为 data.shown 映射后的 [0,1]。
清晰度误差是相邻像素差相对参考的平均绝对偏差，专门看方块贴图有没有被抹糊。
"""

import argparse
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from evaluate import metrics  # noqa: E402

from data import KEYS, clips, frames, load, shown  # noqa: E402
from model import restore  # noqa: E402


def run(model, seq):
    """整段递归推理，返回 (帧, 高, 宽, 3)。"""
    history = depth = None
    result = []
    with torch.no_grad():
        for t in range(len(seq["depth"])):
            f = frames(seq, [t])
            history, depth = model(f, history, depth)
            result.append(history[0].permute(1, 2, 0).numpy())
    return np.stack(result)


def detail(x, y):
    return float(
        np.mean(np.abs(np.diff(x, axis=0) - np.diff(y, axis=0))) / 2
        + np.mean(np.abs(np.diff(x, axis=1) - np.diff(y, axis=1))) / 2
    )


def score(video, reference):
    """逐帧打分再取平均；时间误差跳过首帧。"""
    rows, previous = [], None
    for image, target in zip(video, reference):
        row, previous = metrics(image, target, previous)
        row["detail_mae"] = detail(image, target)
        rows.append(row)
    return {k: float(np.mean([r[k] for r in rows if r[k] is not None])) for k in rows[0]}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("data")
    p.add_argument("--model", action="append", default=[])
    p.add_argument("--pred", action="append", default=[])
    p.add_argument("--out")
    a = p.parse_args()
    models = {}
    for item in a.model:
        name, path = item.split("=", 1)
        state = torch.load(path, weights_only=True)
        net = restore(state)
        models[name] = net
    table = {}
    for path in clips(a.data):
        seq = load(path, (*KEYS, "own"))
        exposure = seq["exposure"].view(-1, 1, 1, 1)
        show = lambda k: shown(seq[k].float(), exposure).numpy()
        reference = show("reference")
        videos = {k: show(k) for k in ("own", "general")}
        videos.update({name: run(net, seq) for name, net in models.items()})
        for item in a.pred:
            name, folder = item.split("=", 1)
            videos[name] = np.load(
                Path(folder) / f"{path.name.removesuffix('.npz')}.npy", allow_pickle=False
            ).astype(np.float32)
        table[path.name.removesuffix(".npz")] = {k: score(v, reference) for k, v in videos.items()}
        print(path.name.removesuffix(".npz"), " ".join(f"{k} {v['psnr_db']:.2f}" for k, v in table[path.name.removesuffix(".npz")].items()), flush=True)
    names = list(next(iter(table.values())))
    mean = {
        n: {k: float(np.mean([row[n][k] for row in table.values()])) for k in table[path.name.removesuffix(".npz")][n]}
        for n in names
    }
    print(f"\n{'方法':12} PSNR↑   SSIM↑   时间误差↓  清晰度误差↓（{len(table)} 段平均）")
    for n, m in mean.items():
        print(f"{n:12} {m['psnr_db']:.3f}  {m['ssim']:.4f}  {m['temporal_mae']:.5f}    {m['detail_mae']:.5f}")
    if a.out:
        Path(a.out).write_text(json.dumps({"mean": mean, "clips": table}, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
