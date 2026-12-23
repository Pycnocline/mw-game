"""展开若干帧训练一条路线。监督只有高采样参考。

用法：python3 train.py 训练目录 输出.pt --route scratch|correct
"""

import argparse
import random
import time

import torch

from data import clips, frames, load
from model import Net, count, dilate, restore, warp

LENGTH = 8


def batch(data, size, crop, rng):
    """随机取段、起点和裁剪块。返回按时间排列的帧字典。"""
    parts = []
    for _ in range(size):
        seq = rng.choice(data)
        total, h, w = seq["depth"].shape[:3]
        start = rng.randrange(total - LENGTH + 1)
        top, left = rng.randrange(h - crop + 1), rng.randrange(w - crop + 1)
        parts.append(frames(seq, list(range(start, start + LENGTH)), top, left, (crop, crop)))
    return [{k: torch.stack([p[k][t] for p in parts]) for k in parts[0]} for t in range(LENGTH)]


def edges(x):
    return x[..., 1:, :] - x[..., :-1, :], x[..., :, 1:] - x[..., :, :-1]


def loss_of(model, seq, teacher=None):
    """颜色误差，加清晰度（相邻像素差），加沿运动方向的帧间残差变化。"""
    history = depth = previous = None
    taught = taught_depth = None
    total = 0
    for t, f in enumerate(seq):
        out, depth_now = model(f, history, depth)
        residual = out - f["reference"]
        step = residual.abs().mean()
        if teacher is not None:
            # 蒸馏：老师走自己的历史，学生顺带贴近老师；主监督仍是参考。
            with torch.no_grad():
                taught, taught_depth = teacher(f, taught, taught_depth)
            step = step + 0.5 * (out - taught).abs().mean()
        step = step + 0.5 * sum(
            (a - b).abs().mean() for a, b in zip(edges(out), edges(f["reference"]))
        )
        if previous is not None:
            moved = warp(previous + 0.5, dilate(f["motion"], f["depth"])) - 0.5
            step = step + 0.5 * (residual - moved).abs().mean()
        # 前两帧历史还没攒起来，权重小一些。
        total = total + step * (0.5 if t < 2 else 1)
        history, depth, previous = out, depth_now, residual
    return total / (len(seq) - 1)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("data")
    p.add_argument("out")
    p.add_argument("--route", choices=("scratch", "correct"), required=True)
    p.add_argument("--steps", type=int, default=20000)
    p.add_argument("--batch", type=int, default=8)
    p.add_argument("--crop", type=int, default=64)
    p.add_argument("--seed", type=int, default=2301)
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--resume")
    p.add_argument("--width", default="12,24,32", help="三层通道数")
    p.add_argument("--teacher", help="蒸馏用的大网络检查点")
    a = p.parse_args()
    torch.set_num_threads(a.threads)
    torch.manual_seed(a.seed)
    rng = random.Random(a.seed)
    width = tuple(map(int, a.width.split(",")))
    model = Net(a.route == "correct", width)
    teacher = restore(torch.load(a.teacher, weights_only=True)) if a.teacher else None
    print(f"参数 {sum(x.numel() for x in model.parameters())}，"
          f"每输入像素乘加 {count(model, a.route == 'correct'):.0f}", flush=True)
    opt = torch.optim.AdamW(model.parameters(), lr=2e-3, weight_decay=1e-4)
    schedule = torch.optim.lr_scheduler.OneCycleLR(
        opt, 2e-3, total_steps=a.steps, pct_start=0.03, anneal_strategy="cos"
    )
    first = 0
    if a.resume:
        state = torch.load(a.resume, weights_only=True)
        model.load_state_dict(state["model"])
        opt.load_state_dict(state["opt"])
        schedule.load_state_dict(state["schedule"])
        first = state["step"]
    data, known, since = [], set(), time.time()
    running = 0
    for step in range(first, a.steps):
        # 采样可能还在进行，隔一阵把新到的序列装进来。
        if step == first or step % 500 == 0:
            for path in clips(a.data):
                if path not in known:
                    data.append(load(path))
                    known.add(path)
        sequence = batch(data, a.batch, a.crop, rng)
        # 半精度只用来加速卷积（CPU 的矩阵指令），权重仍是单精度。
        with torch.autocast("cpu", dtype=torch.bfloat16):
            loss = loss_of(model, sequence, teacher)
        opt.zero_grad()
        loss.backward()
        torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
        opt.step()
        schedule.step()
        running += loss.item()
        if step % 200 == 199 or step == a.steps - 1:
            print(f"步 {step + 1} 损失 {running / 200:.5f} 段数 {len(data)} "
                  f"用时 {time.time() - since:.0f}s", flush=True)
            running = 0
            torch.save(
                {"model": model.state_dict(), "opt": opt.state_dict(),
                 "schedule": schedule.state_dict(), "step": step + 1, "route": a.route},
                a.out,
            )


if __name__ == "__main__":
    main()
