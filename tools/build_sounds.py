"""从公有领域（CC0）录音剪出默认资源包的音效。需要 ffmpeg 与 numpy，不在 CI 里跑。

用法：python3 -B tools/build_sounds.py <录音目录> [资源包目录]
录音目录里按下面用到的代号放原始录音（.wav 或 .ogg），代号对应的作者与出处见 CREDITS.md。
"""

import subprocess
import sys
import wave
from pathlib import Path

import numpy as np

RATE = 44_100
SOURCES = Path()


def load(name):
    path = next(p for p in (SOURCES / f"{name}.wav", SOURCES / f"{name}.ogg") if p.exists())
    cmd = ["ffmpeg", "-v", "error", "-i", str(path), "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"]
    data = subprocess.run(cmd, capture_output=True, check=True).stdout
    return np.frombuffer(data, "<f4").astype(np.float64)


def cut(name, start=0.0, secs=None):
    x = load(name)[int(start * RATE):]
    return x if secs is None else x[: int(secs * RATE)]


def speed(x, ratio):
    """变速即变调：ratio 大于 1 更高更短。"""
    return np.interp(np.arange(0, len(x) - 1, ratio), np.arange(len(x)), x)


def band(x, low=20.0, high=20_000.0):
    """平缓的带通，去掉隆隆声和刺耳的高频。"""
    n = len(x) + RATE // 2
    spec = np.fft.rfft(x, n)
    f = np.fft.rfftfreq(n, 1 / RATE) + 1e-9
    gain = 1 / np.sqrt(1 + (low / f) ** 4) / np.sqrt(1 + (f / high) ** 4)
    return np.fft.irfft(spec * gain, n)[: len(x)]


def fade(x, head=0.002, tail=0.04):
    x = x.copy()
    a, b = min(len(x), int(head * RATE)), min(len(x), int(tail * RATE))
    x[:a] *= np.linspace(0, 1, a)
    if b:
        x[-b:] *= np.linspace(1, 0, b) ** 2
    return x


def trim(x, floor=0.02):
    """去掉开头的静音，让声音跟手。"""
    loud = np.nonzero(np.abs(x) > floor * np.abs(x).max())[0]
    return x[max(0, loud[0] - RATE // 500):] if len(loud) else x


def unit(x):
    return x / (np.abs(x).max() + 1e-9)


def mix(*layers):
    """(片段, 音量, 延迟秒) 叠在一起，每层先按峰值对齐。"""
    parts = [(unit(x) * g, int(d * RATE)) for x, g, d in layers]
    out = np.zeros(max(len(x) + d for x, d in parts))
    for x, d in parts:
        out[d: d + len(x)] += x
    return out


def level(x, rms_db, peak_db=-3.0):
    """按最响的 100 毫秒定响度，峰值超了就软压，保证不削波。"""
    win = min(len(x), RATE // 10)
    power = np.convolve(x**2, np.ones(win) / win, "valid").max()
    x = x * 10 ** (rms_db / 20) / (np.sqrt(power) + 1e-9)
    ceil = 10 ** (peak_db / 20)
    knee = ceil * 0.6
    over = np.abs(x) > knee
    soft = knee + (ceil - knee) * np.tanh((np.abs(x) - knee) / (ceil - knee))
    return np.where(over, np.sign(x) * soft, x)


def one(x, secs=None, tail=0.05):
    x = trim(x)
    return fade(x if secs is None else x[: int(secs * RATE)], tail=tail)


def slices(name, starts, secs, lead=0.02):
    return [one(cut(name, max(0, t - lead), secs + lead)) for t in starts]


def footsteps():
    grass = slices("walk_grass", [0.11, 0.81, 1.50, 2.28, 3.06], 0.30)
    soft = slices("walk_carpet", [0.36, 0.67, 1.03, 1.38, 1.85], 0.24)
    boards = slices("walk_floor", [0.71, 1.29, 1.84], 0.28)
    hard = slices("walk_concrete", [3.14, 4.36], 0.24)
    stone = [one(cut(f"step_hard_{c}"), 0.22) for c in "abc"] + hard
    wood = [one(cut(f"step_wood_{c}"), 0.26) for c in "ab"] + boards
    dirt = [band(x, 50, 2_500) for x in soft]
    sand = [one(band(cut("rubble", t, 0.2), 500, 9_000)) for t in [1.20, 1.48, 1.68, 1.86, 0.65]]
    ring = band(cut("metal_hit", 0.05, 0.3), 200, 7_000)
    metal = [one(mix((stone[i], 1, 0), (speed(ring, r), 0.22, 0)), 0.22)
             for i, r in enumerate([1.0, 1.12, 0.92, 1.06, 0.97])]
    glass = [one(mix((cut(f"glass_tap_{c}"), 0.6, 0), (stone[i], 0.5, 0)), 0.2)
             for i, c in enumerate("abab")]
    wet = [one(mix((cut(f"splash_{c}", t, 0.28), 1, 0)), 0.28, 0.12)
           for c, t in [("a", 0.0), ("b", 0.0), ("a", 0.12), ("b", 0.12)]]
    return {"stone": stone, "wood": wood, "grass": grass, "dirt": dirt,
            "sand": sand, "metal": metal, "glass": glass, "water": wet}


def digging(steps):
    hits = {
        "stone": [mix((cut(f"thunk_{c}"), 0.5, 0), (speed(cut(f"step_hard_{s}"), r), 1, 0))
                  for c, s, r in [("a", "a", 0.8), ("b", "b", 0.75), ("a", "c", 0.7)]],
        "wood": [cut("knock_wood_a"), cut("knock_wood_b"), speed(cut("knock_wood_a"), 1.15)],
        "dirt": [mix((cut(f"soft_{c}"), 0.7, 0), (steps["dirt"][i], 1, 0)) for i, c in enumerate("aba")],
        "grass": [mix((cut("soft_a"), 0.35, 0), (steps["grass"][i], 1, 0)) for i in range(3)],
        "sand": [speed(x, 0.85) for x in steps["sand"][:3]],
        "metal": [band(speed(cut("metal_hit", 0.05, 0.32), r), 150, 7_000) for r in [1.0, 1.15, 0.87]],
        "glass": [cut("glass_tap_a"), cut("glass_tap_b"), speed(cut("glass_tap_a"), 1.12)],
        "water": steps["water"][:3],
    }
    return {k: [one(x, 0.28, 0.1) for x in v] for k, v in hits.items()}


def breaking(steps):
    crash = [band(cut("rubble", t, 0.7), 60, 9_000) for t in [0.02, 0.31, 0.51]]
    thud = [cut("thud_dirt", t, 0.55) for t in [0.37, 0.88, 0.14]]
    out = {
        "stone": [mix((c, 1, 0), (cut("thunk_a"), 0.6, 0)) for c in crash],
        "dirt": [mix((t, 1, 0), (speed(steps["sand"][i], 0.8), 0.4, 0.03)) for i, t in enumerate(thud)],
        "grass": [mix((cut(f"soft_{c}"), 0.6, 0), (speed(steps["grass"][i], 0.85), 1, 0),
                      (steps["grass"][i + 2], 0.6, 0.09)) for i, c in enumerate("aba")],
        "sand": [mix((speed(crash[i], 1.25), 0.5, 0), (steps["sand"][i], 1, 0),
                     (steps["sand"][i + 1], 0.7, 0.1)) for i in range(3)],
        "wood": [mix((cut("wood_crack", t, 0.6), 1, 0), (cut("knock_wood_a"), 0.6, 0))
                 for t in [0.11, 0.45, 1.35]],
        "metal": [mix((speed(cut("metal_hit", 0.05), r), 1, 0), (cut("thunk_b"), 0.5, 0))
                  for r in [0.8, 0.95, 0.7]],
        "glass": [cut("glass_break", 0.5, 0.8),
                  mix((cut("glass_hit_a"), 1, 0), (cut("glass_break", 0.73, 0.6), 0.7, 0.03)),
                  mix((cut("glass_hit_b"), 1, 0), (cut("glass_break", 0.9, 0.5), 0.7, 0.03))],
        "water": [cut("splash_a"), cut("splash_b"), speed(cut("splash_a"), 0.85)],
    }
    return {k: [one(x, 0.75, 0.2) for x in v] for k, v in out.items()}


def placing(steps):
    body = {"stone": "stone", "wood": "wood", "grass": "grass", "dirt": "dirt",
            "sand": "sand", "metal": "metal", "glass": "glass", "water": "water"}
    out = {}
    for key, src in body.items():
        out[key] = [one(mix((cut("thunk_a" if i % 2 else "thunk_b"), 0.45, 0),
                            (speed(steps[src][i], 0.82), 1, 0)), 0.3, 0.1) for i in range(3)]
    return out


def explosions():
    """近处：冲击的一下，低沉的轰，碎石落下。远处：只剩滤掉高频的轰响。"""
    near, far = [], []
    for i, (ratio, debris) in enumerate([(0.9, 0.02), (0.75, 0.31), (0.82, 0.51)]):
        boom = trim(speed(cut("boom", 0, 3.0), ratio))
        hit = speed(cut(f"soft_{'ab'[i % 2]}"), 0.5)
        roll = band(cut(f"thunder_{'abc'[i]}", 0.3, 2.2), 30, 900)
        rock = band(cut("rubble", debris, 1.6), 80, 6_000)
        near.append(one(mix((boom, 1, 0), (hit, 0.8, 0), (roll, 0.55, 0.04), (rock, 0.45, 0.12)), 2.4, 1.2))
        far.append(fade(band(mix((boom, 1, 0), (roll, 0.6, 0.1)), 25, 350)[: int(2.8 * RATE)], 0.06, 1.5))
    return {"blast.near": (near, -12), "blast.far": (far, -17)}


def others(steps):
    rain = load("rain")
    bite = [speed(steps["grass"][i][: int(0.11 * RATE)], 1.3) for i in range(5)]
    drop = [band(cut("thud_dirt", t, 0.45), 30, 5_000) for t in [0.37, 0.88]]
    return {
        "land": ([one(mix((d, 1, 0), (cut(f"soft_{c}"), 0.8, 0)), 0.45, 0.15)
                  for d, c in zip(drop, "ab")], -19),
        "splash": ([one(cut("splash_a"), 0.6, 0.2), one(cut("splash_b"), 0.6, 0.2)], -20),
        "hurt": ([one(band(mix((cut(f"punch_{c}"), 1, 0), (cut(f"soft_{c}"), 0.7, 0)), 40, 3_500), 0.35)
                  for c in "ab"], -18),
        "death": ([one(speed(mix((cut("soft_a"), 1, 0), (cut("thud_dirt", 0.42, 0.8), 0.9, 0.12)), 0.7),
                       1.2, 0.4)], -17),
        "eat": ([fade(mix((fade(bite[i]), 1, 0), (fade(bite[i + 1]), 0.8, 0.14),
                          (fade(bite[i + 2]), 0.6, 0.27))) for i in range(3)], -23),
        "click": ([one(band(cut("click_a"), 200, 8_000), 0.08, 0.02)], -24),
        "rain": ([fade(rain[int(t * RATE): int((t + 3.5) * RATE)], 0.5, 0.5) for t in [2.0, 14.0]], -28),
        "thunder": ([one(cut(f"thunder_{c}", 0, 6.0), None, 2.0) for c in "abc"], -16),
        "horn": ([fade(band(cut("horn", 11.55, 0.75), 150, 6_000), 0.02, 0.1)], -20),
        "bell": ([one(speed(cut("bowl", 0, 5.0), 0.8), 5.5, 2.5)], -18),
        **explosions(),
    }


def all_sounds():
    steps = footsteps()
    groups = [("step", steps, -24), ("dig", digging(steps), -22),
              ("break", breaking(steps), -18), ("place", placing(steps), -20)]
    sounds = {f"{head}.{k}": (v, db) for head, group, db in groups for k, v in group.items()}
    sounds.update(others(steps))
    return {key: [level(x, db) for x in clips] for key, (clips, db) in sounds.items()}


def write_wav(path, x):
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes((np.clip(x, -1, 1) * 32767).round().astype("<i2").tobytes())


def main(argv):
    global SOURCES
    SOURCES = Path(argv[1])
    pack = Path(argv[2] if len(argv) > 2 else "assets/packs/default")
    sounds = all_sounds()
    out = pack / "sounds"
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("*.wav"):
        old.unlink()
    table = ["# 音效名 = 文件（随机挑一个）。由 tools/build_sounds.py 从 CC0 录音剪出，可整体替换。"]
    for key, clips in sounds.items():
        names = [f"{key.replace('.', '_')}_{n + 1}.wav" for n in range(len(clips))]
        for name, x in zip(names, clips):
            write_wav(out / name, x)
        table.append(f"{key} = {', '.join(names)}")
    (pack / "sounds.txt").write_text("\n".join(table) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main(sys.argv)
