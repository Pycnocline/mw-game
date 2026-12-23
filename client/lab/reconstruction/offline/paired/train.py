"""以固定训练图块和相同损失，从头训练两条路线。"""

import argparse
import time
from multiprocessing import get_context
from tempfile import TemporaryDirectory
from pathlib import Path
import numpy as np
import torch
from .data import groups, sha, combine, base_input
from .patches import generate
from .networks import Route, new_filter
from gate import fit

SEED = 2687


def learn(kind, group, fixed, steps, root):
    """用相同批次、步数与损失训练指定滤波器。"""
    if not group or any(
        c.meta["split"] != "train"
        or c.meta.get("paired") is not True
        or (c.meta["path"] == "still") != fixed
        for c in group
    ):
        raise ValueError("训练集或机位错误")
    channels = 29 if kind == "a" else 24
    arrays = []
    for c in group:
        data = np.load(root / kind / (c.label + ".npy"), mmap_mode="r", allow_pickle=False)
        if (
            data.shape != (24 * (31 if fixed else 30), 2, 32, 32, channels + 3)
            or data.dtype != "f2"
        ):
            raise ValueError("训练缓存损坏")
        arrays.append(data)
    rng = np.random.default_rng(SEED)
    torch.manual_seed(SEED)
    net = new_filter(kind).to(memory_format=torch.channels_last)
    opt = torch.optim.AdamW(net.parameters(), lr=0.0028, weight_decay=0.0001)
    schedule = torch.optim.lr_scheduler.CosineAnnealingLR(opt, steps, eta_min=0.00015)
    for step in range(steps):
        idx = rng.integers(len(arrays), size=8)
        patch = rng.integers(len(arrays[0]), size=8)
        batch = np.concatenate([arrays[j][k] for j, k in zip(idx, patch)])
        x = torch.from_numpy(batch.astype("f")).permute(0, 3, 1, 2)
        opt.zero_grad(set_to_none=True)
        error = (net(x[:, :channels]) - x[:, channels:])[:, :, 3:-3, 3:-3]
        spatial = error.abs().mean() + 10 * error.square().mean()
        temporal = (error[::2] - error[1::2]).abs().mean()
        # 匹配参考梯度，避免用平滑抑制闪烁。
        edges = (error.diff(dim=-1).abs().mean() + error.diff(dim=-2).abs().mean()) * 0.06
        loss = spatial + (0.5 if fixed else 0.35) * temporal + edges
        loss.backward()
        torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0, error_if_nonfinite=True)
        opt.step()
        schedule.step()
        if (step + 1) % 400 == 0:
            print(
                kind,
                "still" if fixed else "walk",
                step + 1,
                float(loss.detach()),
                time.time(),
                flush=True,
            )
    return net.eval()


def _augment(c, i, frame, x):
    return combine(frame, x, base_input(c, i))


def _train(kind, data, root, out):
    start = time.perf_counter()
    target = out / (kind + ".npz")
    if target.exists():
        raise FileExistsError(target)
    torch.set_num_threads(2)
    model = Route(kind)
    still = [c for c in data if c.meta["path"] == "still"]
    walk = [c for c in data if c.meta["path"] == "walk"]
    print("start", kind, time.time(), len(still), len(walk), flush=True)
    model.still = learn(kind, still, True, 2400, root)
    static = time.perf_counter()
    model.motion = learn(kind, walk, False, 3600, root)
    motion = time.perf_counter()
    torch.set_num_threads(1)
    model.gate = fit(still, model.still, 700, seed=SEED, prepare=_augment if kind == "a" else None)
    end = time.perf_counter()
    cfg = dict(
        kind=kind,
        seed=SEED,
        steps=[2400, 3600, 700],
        source=data[0].source,
        train=[c.label for c in data],
        torch=str(torch.__version__),
        numpy=np.__version__,
        window=2 if kind == "a" else 4,
        params=sum(p.numel() for p in model.parameters()),
    )
    model.save(target, cfg)
    print("static, motion, gate, total", static - start, motion - static, end - motion, end - start)
    print("frozen", kind, cfg["params"], sha(target))
    check, desc = Route.restore(target, kind)
    assert desc == cfg
    for k, t in model.state_dict().items():
        assert torch.equal(t, check.state_dict()[k])


def main():
    """在新目录中保存模型。临时缓存不跨训练复用。"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("samples", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--scratch", type=Path)
    parser.add_argument("--jobs", type=int, default=4, help="预计算进程数")
    args = parser.parse_args()
    data = groups(args.samples, "train")
    args.out.mkdir(parents=True)
    with TemporaryDirectory(dir=args.scratch) as scratch:
        root = Path(scratch)
        generate(data, root, args.jobs)
        with get_context("spawn").Pool(2) as workers:
            workers.starmap(_train, [(kind, data, root, args.out) for kind in ("a", "b")])


if __name__ == "__main__":
    main()
