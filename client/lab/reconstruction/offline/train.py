"""只取由采集工具生成的训练段。每个前端分别从随机参数起步。"""

import argparse
from multiprocessing import get_context
from pathlib import Path
import tempfile

import numpy as np
import torch

from dataset import clips
from gate import fit
from motion import History
from network import Models
from still import Still

SEED = 2301


def prepare(job):
    """先从当前和历史低分画面生成候选，之后才读取监督目标。"""
    c, path, stationary = job
    if c.meta["split"] != "train" or (stationary and c.meta["path"] != "still"):
        raise ValueError("训练组或机位错误")
    history = Still(reject=False) if stationary else History(8)
    w, h = c.meta["display"]
    rows = np.lib.format.open_memmap(
        path, mode="w+", dtype="f2", shape=(len(c.meta["frames"]), h, w, 27)
    )
    for i in range(len(rows)):
        rows[i, :, :, :24] = history(c.inputs(i))
        rows[i, :, :, 24:] = c.target(i)
    return path


def optimize(net, data, steps, rate, temporal):
    """从同一屏幕位置取相邻两帧，损失比较对参考的残差，允许真实颜色改变。"""
    rng = np.random.default_rng(SEED)
    opt = torch.optim.AdamW(net.parameters(), lr=rate, weight_decay=0.0001)
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, steps, eta_min=0.0002)
    for step in range(steps):
        rows = []
        for _ in range(8):
            a = data[int(rng.integers(len(data)))]
            n, h, w, _ = a.shape
            i = rng.integers(n - 1)
            x = rng.integers(w - 31)
            y = rng.integers(h - 31)
            rows.append(a[i : i + 2, y : y + 32, x : x + 32])
        batch = torch.from_numpy(np.concatenate(rows).astype("f")).permute(0, 3, 1, 2)
        opt.zero_grad(set_to_none=True)
        err = (net(batch[:, :24]) - batch[:, 24:])[:, :, 3:-3, 3:-3]
        delta = err[::2] - err[1::2]
        loss = err.abs().mean() + 10 * err.square().mean() + temporal * delta.abs().mean()
        loss.backward()
        torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0, error_if_nonfinite=True)
        opt.step()
        sched.step()
        if (step + 1) % 400 == 0:
            print("步数", step + 1, "损失", float(loss.detach()), flush=True)


def sets(root):
    """按预定训练集合划分普通机位、横移和额外长片段。"""
    base, extra, long = [clips(root / name, "train") for name in ("data", "extra", "long")]
    for group, seeds, frames in (
        (base, range(2352, 2356), 32),
        (extra, [2582, 2583], 32),
        (long, [2912], 64),
    ):
        if len(group) != 4 * len(seeds) or any(
            (c.meta["seed"] % (1 << 61)) not in seeds
            or c.meta.get("command", [])[2:]
            != [
                "train",
                "all",
                str(c.meta["seed"] % (1 << 61)),
                "464x256",
                str(frames),
                "4",
                "--stress" if group is extra else "--motion",
            ]
            or len(c.meta["frames"]) != frames
            or c.meta["path"] != ("still" if c.meta["seed"] % 4 == 0 else "walk")
            or c.source != base[0].source
            or c.meta["display"] != [464, 256]
            or c.meta["reference_spp"] != 4
            or any(m["reset"] for m in c.meta["frames"][1:])
            for c in group
        ):
            raise ValueError("请按说明重建完整的同版训练集")
    return base, extra, [c for c in base if c.meta["path"] == "still"] + long


def fit_filter(group, cache, stationary, jobs, steps=2400):
    """在全新目录生成缓存，训练结束即可移除。"""
    from network import Filter

    tasks = [(c, cache / (c.label + ".npy"), stationary) for c in group]
    with get_context("spawn").Pool(jobs) as pool:
        paths = pool.map(prepare, tasks, chunksize=1)
    data = [np.load(p, mmap_mode="r", allow_pickle=False) for p in paths]
    torch.manual_seed(SEED)
    net = Filter().to(memory_format=torch.channels_last)
    if stationary:
        optimize(net, data, steps, 0.0028, 0.5)
    else:
        optimize(net, data[:16], steps, 0.0028, 0.35)
        optimize(net, data, steps // 2, 0.0008, 0.35)
    return net.eval()


def main(args):
    if args.out.exists():
        raise FileExistsError(args.out)
    base, extra, still = sets(args.root)
    torch.set_num_threads(3)
    model = Models()
    with tempfile.TemporaryDirectory(dir=args.scratch) as d:
        model.still = fit_filter(still, Path(d), True, args.jobs)
    torch.set_num_threads(1)
    model.gate = fit(still, model.still)
    torch.set_num_threads(3)
    with tempfile.TemporaryDirectory(dir=args.scratch) as d:
        model.motion = fit_filter(base + extra, Path(d), False, args.jobs)
    model.save(
        args.out,
        dict(
            seed=SEED,
            torch=str(torch.__version__),
            numpy=np.__version__,
            source=base[0].source,
            train=[c.label for c in base + extra + still[4:]],
            steps=[2400, 700, 2400, 1200],
        ),
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--scratch", type=Path)
    p.add_argument("--jobs", type=int, default=3)
    main(p.parse_args())
