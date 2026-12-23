"""对冻结的两条路线逐帧独立评分。两路预测均已生成后再读高采样参考和自研对照。"""

import argparse
import json
from multiprocessing import get_context
from pathlib import Path

import numpy as np
import torch
from compare import compare
from evaluate import _mean, _picture, metrics
from temporal import Reconstruction

from .bench import WINDOWS
from .data import sha, base_input, groups, fingerprints, audit
from .networks import Route

METHODS = ("a", "b", "own", "general")


def _init(models, window):
    global NET, WINDOW
    NET, WINDOW = models, window
    torch.set_num_threads(1)


def _segment(task):
    clip, panels = task
    a = Reconstruction(NET[0], 2)
    b = Reconstruction(NET[1], *WINDOWS[WINDOW])
    series = {k: [] for k in METHODS}
    last = {}
    for i, m in enumerate(clip.meta["frames"]):
        frame = clip.inputs(i)
        out_b = b(frame)
        base = base_input(clip, i)
        out_a = a(frame, base)
        ref = clip.target(i)
        images = (out_a, out_b, clip.target(i, "own"), base)
        if m["reset"]:
            last.clear()
        for name, v in zip(METHODS, images):
            if not np.isfinite(v).all() or v.shape != ref.shape:
                raise ValueError("画面无效")
            values, last[name] = metrics(v, ref, last.get(name))
            series[name].append(values)
        if panels is not None:
            _picture(panels / (clip.label + f"-{i:04d}.png"), [ref, *images])
    scores = {k: _mean(series[k]) for k in METHODS}
    print(clip.label, scores, flush=True)
    return dict(
        clip=clip.label,
        path=clip.meta["path"],
        frames=len(clip.meta["frames"]),
        scores=scores,
        per_frame=series,
    )


def _standard(data, key):
    """保留每帧的得分，供现有的八景复算器独立核对。"""

    def select(x):
        return dict(model=x[key], own=x["own"], general=x["general"])

    rows = [
        dict(row, per_frame=select(row["per_frame"]), scores=select(row["scores"]))
        for row in data["sequences"]
    ]
    return dict(
        data, model=key, sequences=rows, mean={k: select(v) for k, v in data["mean"].items()}
    )


def _write(path, data):
    with path.open("x", encoding="utf-8") as out:
        json.dump(data, out, allow_nan=False)


def _digests(root):
    return {k: sha(root / (k + ".npz")) for k in "ab"}


def _load(args):
    data = groups(args.samples, "train")
    digests = _digests(args.models)
    nets, configs = [], []
    for kind in "ab":
        net, cfg = Route.restore(args.models / (kind + ".npz"), kind)
        if (
            cfg["train"] != [c.label for c in data]
            or cfg["source"] != data[0].source
            or cfg["seed"] != 2687
            or cfg["steps"] != [2400, 3600, 700]
            or cfg["params"] != sum(p.numel() for p in net.parameters())
            or cfg["window"] != (2 if kind == "a" else 4)
        ):
            raise ValueError("训练记录与采样或训练方案不一致")
        nets.append(net)
        configs.append(cfg)
    return nets, configs, digests, fingerprints(data)


def _evaluate(args, split, data, pool, configs, digests):
    panels = None
    if args.panels and split == "vista":
        panels = args.out / "panels"
        panels.mkdir()
    results = pool.map(_segment, [(c, panels) for c in data], chunksize=1)
    mean = {}
    for path in ("all", "still", "walk"):
        rows = [r for r in results if path == "all" or r["path"] == path]
        if rows:
            mean[path] = {k: _mean([r["scores"][k] for r in rows]) for k in METHODS}
    result = dict(
        split=split,
        source=data[0].source,
        sequences=results,
        mean=mean,
        training=configs,
        weights=digests,
        window=args.window,
        gpu_ms=None,
        gpu_bytes=None,
    )
    if digests != _digests(args.models):
        raise ValueError("模型发生变化")
    _write(args.out / (split + ".json"), result)
    print(split, mean["all"], flush=True)
    for key in "ab":
        if split == "vista":
            standard = _standard(result, key)
            wins = compare(standard)["wins_all_metrics"]
            _write(args.out / (key + "-compare.json"), standard)
        else:
            wins = sum(_wins(r["scores"], key) for r in results)
        print(split, key, "三项全胜", wins, "/", len(results), flush=True)


def _wins(scores, key):
    return all(
        sign * scores[key][metric] > max(sign * scores[k][metric] for k in ("own", "general"))
        for metric, sign in (("psnr_db", 1), ("ssim", 1), ("temporal_mae", -1))
    )


def main():
    """从原始输入重算，拒绝不同引擎或设备生成的对照。"""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("samples", "vistas", "models", "out"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--hold", type=Path, help="另取种子的常速验证根目录")
    parser.add_argument("--confirm", type=Path, help="额外复核静止和常速的独立数据集")
    parser.add_argument("--panels", action="store_true", help="保存八景五列同帧图")
    parser.add_argument("--window", choices=WINDOWS, default="mix", help="只改变乙的走动推理窗口")
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args()
    torch.set_num_threads(1)
    nets, configs, digests, training = _load(args)
    sets = {"validation": groups(args.samples, "validation"), "vista": groups(args.vistas, "vista")}
    if args.hold:
        sets["hold"] = groups(args.hold, "hold")
    if args.confirm:
        sets["confirm"] = groups(args.confirm, "confirm")
    for data in sets.values():
        for field in ("engine", "device"):
            if data[0].source[field] != configs[0]["source"][field]:
                raise ValueError("采集环境不一致")
    report = audit(training, sets)
    args.out.mkdir(parents=True)
    _write(args.out / "audit.json", dict(training=list(map(len, training)), splits=report))
    with get_context("spawn").Pool(args.jobs, _init, (nets, args.window)) as pool:
        for split, data in sets.items():
            _evaluate(args, split, data, pool, configs, digests)


if __name__ == "__main__":
    main()
