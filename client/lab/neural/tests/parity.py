"""给 parity.rs 造一段合成序列，并用训练代码算出期望输出。

用法：parity.py 训练代码目录(含 model.py) 权重.pt 新输出目录 [宽 高 帧数]
画面是合成的：色块、深度台阶、小幅运动、抖动、反应遮罩，通用结果是放大后加噪。
"""

import json
import sys
from pathlib import Path

import numpy as np
import torch
from torch.nn import functional as F


def main(code, weights, out, w=98, h=70, frames=5):
    sys.path.insert(0, code)
    from model import Net

    state = torch.load(weights, map_location="cpu", weights_only=True)
    state = state.get("model", state)
    widths = tuple(state[f"{n}.0.0.weight"].shape[0] for n in ("first", "second", "third"))
    net = Net(True, widths).eval()
    net.load_state_dict(state)
    rng = np.random.default_rng(7)
    out = Path(out)
    out.mkdir(parents=True)
    near, far, light = 0.1, 500.0, 0.75
    blocks = lambda c, s: np.kron(rng.random((h // s + 1, w // s + 1, c)), np.ones((s, s, 1)))[:h, :w]
    base, distance = blocks(3, 6) * 2.0, 2.0 + blocks(1, 9) * 30.0
    history = previous = None
    records = []
    for i in range(frames):
        dir = out / f"{i:04d}"
        dir.mkdir()
        color = (np.roll(base, (i, 2 * i), (0, 1)) + rng.random((h, w, 3)) * 0.1).astype("<f2")
        metres = np.roll(distance, (i, 2 * i), (0, 1))[..., 0]
        raw = (far * (metres - near) / (metres * (far - near))).astype("<f4")
        motion = (np.array([-2.0, -1.0]) + blocks(2, 7) * 0.6 - 0.3) / (w, h)
        motion = motion.astype("<f2")
        reactive = (blocks(1, 11)[..., 0] > 0.8).astype("u1") * 255
        big = np.repeat(np.repeat(color.astype("<f4"), 2, 0), 2, 1)
        general = (big + rng.random(big.shape) * 0.05).astype("<f2")
        jitter = (rng.random(2) - 0.5).astype("<f4")
        alpha = lambda a: np.concatenate([a, np.ones((*a.shape[:2], 1), "<f2")], 2).astype("<f2")
        alpha(color).tofile(dir / "color.rgba16f")
        alpha(general).tofile(dir / "general.rgba16f")
        raw.tofile(dir / "depth.f32")
        motion.tofile(dir / "motion.rg16f")
        reactive.tofile(dir / "reactive.r8")

        def shown(a):
            x = torch.from_numpy(a.astype("<f4")).clamp(min=0) * light
            return ((x / (1 + x)) ** (1 / 2.2)).permute(2, 0, 1)[None]

        # 深度按显卡上同样的式子从缓冲值换回距离。
        d = torch.from_numpy(raw.copy())[None, None]
        f = {
            "color": shown(color),
            "depth": near * far / (far - d * (far - near)),
            "motion": torch.from_numpy(motion.astype("<f4")).permute(2, 0, 1)[None]
            * torch.tensor([w, h], dtype=torch.float32).view(1, 2, 1, 1),
            "reactive": torch.from_numpy(reactive.astype("<f4") / 255)[None, None],
            "general": shown(general),
            "jitter": torch.from_numpy(jitter.copy())[None],
        }
        with torch.no_grad():
            history, previous = net(f, history, previous)
        history[0].permute(1, 2, 0).numpy().astype("<f4").tofile(dir / "expect.f32")
        records.append({"jitter": jitter.tolist(), "reset": i == 0})
    meta = {"render": [w, h], "near": near, "far": far, "exposure": light, "frames": records}
    (out / "manifest.json").write_text(json.dumps(meta))


if __name__ == "__main__":
    main(*sys.argv[1:4], *map(int, sys.argv[4:7]))
