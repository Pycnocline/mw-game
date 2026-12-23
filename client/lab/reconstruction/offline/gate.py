"""固定机位下，按当前采样的不确定度决定每个像素沿用多少历史。"""

import numpy as np
import torch
from torch import nn


class Gate(nn.Module):
    """用 97 个参数为三个颜色通道估计同一个历史混合系数。"""

    def __init__(self):
        super().__init__()
        self.net = nn.Sequential(nn.Linear(10, 8), nn.LeakyReLU(0.1), nn.Linear(8, 1))
        nn.init.zeros_(self.net[-1].weight)
        nn.init.constant_(self.net[-1].bias, 1.25)

    def forward(self, x, old, guides, ratio, age):
        """接收当前观测、上帧输出、上帧运动与反应值、曝光比和已有历史帧数。"""
        if age < 1:
            raise ValueError("首帧和重置帧应直接使用当前颜色")
        rgb, motion, mask, spread, noise, current = x.split([3, 1, 1, 1, 1, 3], -1)
        # 在显示映射的逆变换中调整曝光，避免拿不同曝光下的颜色直接比较。
        t = old.clamp(1e-7, 1).pow(2.2)
        prev = (t * ratio / (1 + t * (ratio - 1))).pow(1 / 2.2)
        speed = torch.maximum(motion, guides[..., :1])
        reaction = torch.maximum(mask, guides[..., 1:2])
        delta = (rgb - prev).abs()
        peak = delta.amax(-1, keepdim=True)
        now = (current - rgb).abs().mean(-1, keepdim=True)
        prior = (current - prev).abs().mean(-1, keepdim=True)

        # 窄核的有效样本越少，spread 越大。用观测离散度和当前色差估计误差尺度。
        sigma = 0.005 + (noise * 0.20 + now * 0.25) * spread
        key = torch.cat([
            speed * 12, reaction, spread, noise * 3, peak * 24,
            delta.mean(-1, keepdim=True) / sigma, now * 16, prior * 16,
            rgb.mean(-1, keepdim=True), torch.full_like(speed, 2 / age),
        ], -1)
        trust = torch.sigmoid(self.net(key.clamp_max(3)))
        # 训练权重无法绕过快速移动、全反应或显著颜色突变时的历史释放。
        cap = torch.minimum(2 - reaction * 2, 1.65 - speed * 5)
        cap = torch.minimum(cap, 1.75 - peak * 7).clamp(0, 0.995)
        return rgb + (prev - rgb) * (trust * cap)


@torch.no_grad()
def _observe(clip, model, seed, prepare):
    """沿同一组显示像素取 32 帧的轨迹，参考图只参与损失计算。"""
    from still import Still

    history = Still()
    w, h = clip.meta["display"]
    rng = np.random.default_rng(seed + clip.meta["seed"])
    ids = rng.choice(w * h, size=min(16384, w * h), replace=False)
    records = []
    exposure = []
    for i, meta in enumerate(clip.meta["frames"][:32]):
        frame = clip.inputs(i)
        a = history(frame)
        if prepare is not None:
            a = prepare(clip, i, frame, a)
        raw = model(torch.from_numpy(a).permute(2, 0, 1)[None])[0].permute(1, 2, 0).numpy()
        fields = [raw, a[..., 14:16], a[..., 18:20], a[..., :3], clip.target(i)]
        records.append(np.concatenate([v.reshape(w * h, -1)[ids] for v in fields], axis=-1))
        exposure.append(meta["exposure"])
    data = torch.from_numpy(np.stack(records))
    return data[..., :10], data[..., 10:], torch.tensor(exposure, dtype=torch.float32)


def fit(clips, model, steps=700, *, seed=2301, prepare=None):
    """固定已训练的静止滤波器，在八段训练序列上从头学习逐像素门控。"""
    clips = sorted(clips, key=lambda c: c.label)
    if type(steps) is not int or steps < 1:
        raise ValueError("训练步数须为正整数")
    if len(clips) != 8 or len({c.label for c in clips}) != 8:
        raise ValueError("需要八段不同的训练序列")
    for clip in clips:
        m = clip.meta
        if m["split"] != "train" or m["path"] != "still":
            raise ValueError("门控只允许使用固定机位训练序列")
        frames = m["frames"][:32]
        if len(frames) != 32 or any(f["reset"] != (i == 0) for i, f in enumerate(frames)):
            raise ValueError("需要从首帧起连续 32 帧")
        if any(f[k] != frames[0][k] for f in frames for k in ("eye", "forward", "up", "near", "far")):
            raise ValueError("固定机位的相机参数发生变化")

    # 先检查完全部清单，再读取训练输入。每段使用独立的采样历史。
    training = model.training
    model.eval()
    try:
        series = [_observe(c, model, seed, prepare) for c in clips]
    finally:
        model.train(training)

    with torch.random.fork_rng(devices=[]):
        torch.random.default_generator.manual_seed(seed)
        gate = Gate()
        optimizer = torch.optim.AdamW(gate.parameters(), lr=0.018)
        schedule = torch.optim.lr_scheduler.CosineAnnealingLR(optimizer, steps, eta_min=0.0005)
        for _ in range(steps):
            optimizer.zero_grad(set_to_none=True)
            inputs, targets, exposures = [], [], []
            for values, images, light in series:
                indices = torch.randint(values.shape[1], (80,))
                inputs.append(values[:, indices])
                targets.append(images[:, indices])
                exposures.append(light[:, None, None].expand(-1, len(indices), 1))
            x, y, e = [torch.cat(items, 1) for items in (inputs, targets, exposures)]

            # 递归使用网络自己的输出，整段反向传播，避免从参考图取得历史。
            outputs = [x[0, ..., :3]]
            for i in range(1, len(x)):
                outputs.append(gate(x[i], outputs[-1], x[i - 1, ..., 3:5], e[i] / e[i - 1], i))
            error = torch.stack(outputs) - y
            changed = (y.diff(dim=0).abs().mean(-1, keepdim=True) > 0.03).float()
            spatial = error[1:].abs() + 10 * error[1:].square()
            temporal = error.diff(dim=0).abs()
            loss = (spatial * (1 + changed) + (5 + changed * 2) * temporal).mean()
            if not torch.isfinite(loss):
                raise ValueError("门控训练损失非有限")
            loss.backward()
            torch.nn.utils.clip_grad_norm_(gate.parameters(), 1.0, error_if_nonfinite=True)
            optimizer.step()
            schedule.step()
    return gate.eval()
