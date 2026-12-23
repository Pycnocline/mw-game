"""从随机参数起训练。损失比颜色、局部梯度和相邻帧残差变化。可断点续训。"""

import argparse
from pathlib import Path
import time

import numpy as np
import torch

from data import batch, clip, paths
from net import Net
from step import step

SEED = 2687


def _grad(x):
    return x[..., 1:, :] - x[..., :-1, :], x[..., :, 1:] - x[..., :, :-1]


def loss_of(net, frames):
    """整段展开反向传播。首帧只计一半权重，避免只顾单帧。"""
    state = previous = None
    total = 0.0
    for i, frame in enumerate(frames):
        out, state = step(net, frame, state)
        err = (out - frame["target"])[..., 4:-4, 4:-4]
        value = err.abs().mean() + 4 * err.square().mean()
        value = value + 0.5 * sum(g.abs().mean() for g in _grad(err))
        if previous is not None:
            value = value + (err - previous).abs().mean()
        previous = err
        total = total + value * (0.5 if i == 0 else 1.0)
    return total / len(frames)


def main(a):
    torch.manual_seed(SEED)
    torch.set_num_threads(a.threads)
    data = [clip(path) for root in a.data for path in paths(root)]
    print("序列", len(data), flush=True)
    net = Net()
    opt = torch.optim.AdamW(net.parameters(), lr=a.rate, weight_decay=1e-4)
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, a.steps, eta_min=a.rate / 20)
    start = 0
    if a.init and not a.out.exists():
        net.load_state_dict(torch.load(a.init, weights_only=True)["net"])
    if a.out.exists():
        saved = torch.load(a.out, weights_only=True)
        net.load_state_dict(saved["net"])
        opt.load_state_dict(saved["opt"])
        sched.load_state_dict(saved["sched"])
        start = saved["step"]
    begin, running = time.time(), 0.0
    for n in range(start, a.steps):
        rng = np.random.default_rng((SEED, n))
        frames = batch(data, rng, a.batch, a.length, a.crop)
        opt.zero_grad(set_to_none=True)
        loss = loss_of(net, frames)
        loss.backward()
        torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0, error_if_nonfinite=True)
        opt.step()
        sched.step()
        running += float(loss.detach())
        if (n + 1) % 200 == 0 or n + 1 == a.steps:
            count = (n % 200) + 1
            spent = (time.time() - begin) / (n + 1 - start)
            print(f"步 {n + 1} 损失 {running / count:.5f} 每步 {spent:.2f}s", flush=True)
            running = 0.0
            saved = dict(net=net.state_dict(), opt=opt.state_dict(), sched=sched.state_dict())
            torch.save(dict(saved, step=n + 1, args=str(vars(a))), a.out.with_suffix(".tmp"))
            a.out.with_suffix(".tmp").replace(a.out)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("data", type=Path, nargs="+", help="序列所在目录")
    p.add_argument("out", type=Path)
    p.add_argument("--init", type=Path, help="只取网络权重作起点")
    p.add_argument("--steps", type=int, default=30000)
    p.add_argument("--batch", type=int, default=6)
    p.add_argument("--length", type=int, default=8)
    p.add_argument("--crop", type=int, default=64)
    p.add_argument("--rate", type=float, default=2e-3)
    p.add_argument("--threads", type=int, default=4)
    main(p.parse_args())
