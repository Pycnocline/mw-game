"""从公有领域（CC0）录音剪出默认资源包的爆炸声。需要 ffmpeg 与 numpy，不在 CI 里跑。

用法：python3 -B tools/build_blast_sounds.py <录音目录> [资源包目录]
录音目录里按下面用到的代号放原始录音（.wav 或 .ogg），代号对应的作者与出处见 CREDITS.md。
只写 blast_*.wav；sounds.txt 由 build_sounds.py 写，其余音效也由它程序合成。
"""

import subprocess
import sys
from pathlib import Path

import numpy as np

from sound_dsp import RATE, write_wav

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


def main(argv):
    global SOURCES
    SOURCES = Path(argv[1])
    out = Path(argv[2] if len(argv) > 2 else "assets/packs/default") / "sounds"
    out.mkdir(parents=True, exist_ok=True)
    for key, (clips, db) in explosions().items():
        for n, x in enumerate(clips):
            write_wav(out / f"{key.replace('.', '_')}_{n + 1}.wav", level(x, db))


if __name__ == "__main__":
    main(sys.argv)
