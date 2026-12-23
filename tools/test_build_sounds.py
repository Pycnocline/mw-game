"""校验程序化音效管线的确定性、文件完整性、格式规范与声学差异性。"""

import sys
import unittest
import wave
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
try:
    import numpy as np
except ImportError:
    raise unittest.SkipTest("numpy is not installed")

import build_sounds
from sound_dsp import RATE

ROOT = Path(__file__).resolve().parent.parent
PACK = ROOT / "assets" / "packs" / "default"


def load_wav(path):
    with wave.open(str(path), "rb") as w:
        assert w.getnchannels() == 1, path
        assert w.getsampwidth() == 2, path
        assert w.getframerate() == RATE, path
        raw = w.readframes(w.getnframes())
    return np.frombuffer(raw, "<i2").astype(np.float64) / 32768.0


def spectral_stats(x):
    spec = np.abs(np.fft.rfft(x))
    freqs = np.fft.rfftfreq(len(x), 1.0 / RATE)
    centroid = float(np.sum(freqs * spec) / (np.sum(spec) + 1e-12))
    flatness = float(np.exp(np.mean(np.log(spec + 1e-12))) / (np.mean(spec) + 1e-12))
    return centroid, flatness


def parse_table(path):
    entries = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, rest = line.split("=", 1)
        entries[key.strip()] = [item.strip() for item in rest.split(",") if item.strip()]
    return entries


class BuildSoundsTests(unittest.TestCase):
    def test_generation_is_deterministic(self):
        a = build_sounds.all_sounds()
        b = build_sounds.all_sounds()
        self.assertEqual(list(a.keys()), list(b.keys()))
        self.assertEqual(len(a), 50)
        self.assertEqual(sum(len(v) for v in a.values()), 140)
        for key in (
            "step.grass",
            "dig.dirt",
            "dig.metal",
            "break.wood",
            "eat",
            "bell",
            "click.back",
            "click.tab",
            "click.toggle",
            "click.denied",
            "click.tick",
        ):
            np.testing.assert_array_equal(a[key][0], b[key][0])

    def test_committed_pack_matches_format_and_peak_bounds(self):
        table = parse_table(PACK / "sounds.txt")
        self.assertEqual(len(table), 50 + len(build_sounds.RECORDED))
        wavs = sorted((PACK / "sounds").glob("*.wav"))
        self.assertEqual(len(wavs), 140 + 6)
        listed = [f for files in table.values() for f in files]
        self.assertEqual(sorted(listed), [p.name for p in wavs])
        recorded = {f for files in build_sounds.RECORDED.values() for f in files}
        for name in [n for n in listed if n not in recorded]:
            x = load_wav(PACK / "sounds" / name)
            peak = float(np.abs(x).max())
            self.assertGreater(peak, 0.05, name)
            self.assertLess(peak, 0.72, name)
        for rain_name in ("rain_1.wav", "rain_2.wav"):
            dur = len(load_wav(PACK / "sounds" / rain_name)) / RATE
            self.assertAlmostEqual(dur, 3.50, delta=0.05)

    def test_materials_have_distinct_non_noise_spectra(self):
        dig_metal_c, dig_metal_f = spectral_stats(load_wav(PACK / "sounds" / "dig_metal_1.wav"))
        dig_dirt_c, dig_dirt_f = spectral_stats(load_wav(PACK / "sounds" / "dig_dirt_1.wav"))
        _, break_wood_f = spectral_stats(load_wav(PACK / "sounds" / "break_wood_1.wav"))
        _, step_sand_f = spectral_stats(load_wav(PACK / "sounds" / "step_sand_1.wav"))
        self.assertGreater(dig_metal_c, dig_dirt_c * 1.4, "挖铁应比挖土更清亮")
        for label, flat in (
            ("dig_metal_1", dig_metal_f),
            ("dig_dirt_1", dig_dirt_f),
            ("break_wood_1", break_wood_f),
            ("step_sand_1", step_sand_f),
        ):
            self.assertLess(flat, 0.30, f"{label} 频谱平坦度过高 ({flat:.3f})，像白噪声")
        for label in ("click_1", "click_back_1", "click_tab_1", "click_toggle_1", "click_denied_1", "click_tick_1"):
            _, flat = spectral_stats(load_wav(PACK / "sounds" / f"{label}.wav"))
            self.assertLess(flat, 0.25, f"{label} 频谱平坦度过高 ({flat:.3f})，像白噪声")


if __name__ == "__main__":
    unittest.main()
