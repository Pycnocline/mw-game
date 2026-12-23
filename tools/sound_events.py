"""其余 10 类游戏事件音效的可爱化合成配方（共 17 个变体）。"""

import numpy as np

from sound_dsp import (
    RATE,
    bandpass,
    bubble_chirp,
    fade,
    grain_cloud,
    lowpass,
    mallet_click,
    mix_norm,
    mix_raw,
    modal_hit,
    pink_noise,
    pitch_tone,
    rng_for,
    samples_of,
    soft_brush,
    unit,
    warm_shape,
)


def _land(rng):
    n = samples_of(0.22)
    t = np.arange(n, dtype=np.float64) / RATE
    env = (1.0 - np.exp(-t / 0.008)) * np.exp(-t / 0.055)
    boing = pitch_tone(n, rng.uniform(130, 148), 52, 0.065, harm2=0.20, attack_ms=3.0)
    cushion = soft_brush(n, 200, 980, env, rng)
    return fade(warm_shape(mix_norm((boing, 0.88, 0.0), (cushion, 0.62, 0.004)), 1.25), 0.003, 0.05)


def _splash(rng):
    n = samples_of(float(rng.uniform(0.36, 0.42)))
    t = np.arange(n, dtype=np.float64) / RATE
    plunge = pitch_tone(n, rng.uniform(170, 195), 68, 0.072, harm2=0.16, attack_ms=4.0)
    layers = [(plunge, 0.58, 0.0)]
    for i in range(int(rng.integers(7, 10))):
        f0 = float(rng.uniform(320, 820))
        b = bubble_chirp(samples_of(0.10), f0, float(rng.uniform(7.5, 13.0)),
                         float(rng.uniform(0.024, 0.044)))
        layers.append((b, float(rng.uniform(0.32, 0.65)) * (0.93 ** i),
                       float(rng.uniform(0.015, 0.24))))
    spray_env = (1.0 - np.exp(-t / 0.012)) * np.exp(-t / 0.14)
    spray = soft_brush(n, 320, 2450, spray_env, rng)
    layers.append((spray, 0.82, 0.0))
    return fade(mix_norm(*layers), 0.004, 0.085)


def _hurt(rng):
    n = samples_of(0.21)
    oof = pitch_tone(n, rng.uniform(335, 375), rng.uniform(142, 165), 0.09, harm2=0.2, attack_ms=4.5)
    thump = pitch_tone(n, rng.uniform(155, 175), 86, 0.052, harm2=0.18, attack_ms=2.0)
    return fade(warm_shape(mix_norm((oof, 0.9, 0.0), (thump, 0.65, 0.0)), 1.2), 0.003, 0.05)


def _death(rng):
    n = samples_of(0.88)
    notes = [(392.0, 0.0, 0.22, 0.9), (329.6, 0.20, 0.24, 0.82), (220.0, 0.42, 0.38, 0.95)]
    layers = []
    for f, delay, dur, gain in notes:
        sig = pitch_tone(samples_of(dur + 0.14), f, f * 0.94, dur * 0.62, harm2=0.18, attack_ms=8.0)
        layers.append((sig, gain, delay))
    puff = lowpass(grain_cloud(n, 14, (20, 42), 280, 1400, "late", rng, 0.85, 0.36, tone_mix=0.02), 1700)
    layers.append((puff, 0.32, 0.25))
    return fade(warm_shape(mix_norm(*layers), 1.1), 0.006, 0.14)


def _eat(rng):
    n = samples_of(0.42)
    layers = []
    for idx, delay in enumerate((0.0, 0.132, 0.258)):
        bite_n = samples_of(0.11)
        crunch = grain_cloud(bite_n, int(rng.integers(14, 19)), (6, 14), 950, 3200,
                             "early", rng, 0.56, 0.34, tone_mix=0.02)
        crunch = lowpass(crunch, 3600)
        chew = pitch_tone(bite_n, rng.uniform(225, 265) * (1.0 - 0.04 * idx),
                          rng.uniform(155, 185), 0.036, harm2=0.14, attack_ms=2.5)
        gain = 1.0 - 0.12 * idx
        layers.append((crunch, 0.90 * gain, delay))
        layers.append((chew, 0.54 * gain, delay))
    return fade(warm_shape(mix_norm(*layers)[:n], 1.15), 0.003, 0.045)


def _click(rng):
    n = samples_of(0.056)
    pop = pitch_tone(n, 580.0, 930.0, 0.022, harm2=0.14, attack_ms=1.8)
    tick = mallet_click(n, 1400, 2400, 3.0, rng)
    return fade(warm_shape(mix_norm((pop, 0.92, 0.0), (tick, 0.32, 0.0)), 1.12), 0.001, 0.018)


def _click_back(rng):
    n = samples_of(0.048)
    tap = pitch_tone(n, 640.0, 420.0, 0.020, harm2=0.12, attack_ms=1.6)
    wood = mallet_click(n, 900, 1750, 2.8, rng)
    return fade(warm_shape(mix_norm((tap, 0.92, 0.0), (wood, 0.28, 0.0)), 1.10), 0.001, 0.016)


def _click_tab(rng):
    n = samples_of(0.032)
    snip = pitch_tone(n, 820.0, 1080.0, 0.014, harm2=0.10, attack_ms=1.4)
    tick = mallet_click(n, 1500, 2600, 2.4, rng)
    return fade(warm_shape(mix_norm((snip, 0.90, 0.0), (tick, 0.26, 0.0)), 1.08), 0.001, 0.012)


def _click_toggle(rng):
    n = samples_of(0.038)
    pop = pitch_tone(n, 520.0, 780.0, 0.016, harm2=0.15, attack_ms=1.5)
    tick = mallet_click(n, 1100, 2100, 2.6, rng)
    return fade(warm_shape(mix_norm((pop, 0.90, 0.0), (tick, 0.28, 0.0)), 1.10), 0.001, 0.014)


def _click_denied():
    n = samples_of(0.090)
    t1 = pitch_tone(samples_of(0.046), 230.0, 175.0, 0.022, harm2=0.18, attack_ms=2.2)
    t2 = pitch_tone(samples_of(0.052), 210.0, 155.0, 0.022, harm2=0.18, attack_ms=2.2)
    return fade(warm_shape(mix_raw((t1, 0.72, 0.0), (t2, 0.56, 0.038))[:n], 1.10), 0.002, 0.022)


def _click_tick(rng):
    n = samples_of(0.022)
    detent = pitch_tone(n, 980.0, 760.0, 0.008, harm2=0.06, attack_ms=1.2)
    tick = mallet_click(n, 1600, 2800, 2.0, rng)
    return fade(warm_shape(mix_norm((detent, 0.92, 0.0), (tick, 0.20, 0.0)), 1.05), 0.001, 0.009)


def _rain(rng):
    # 与 weather.rs 的 RAIN_CLIP_MS = 3000ms 对齐：精确 3.50s，首尾各淡 0.50s 无缝衔接。
    n = samples_of(3.50)
    t = np.arange(n, dtype=np.float64) / RATE
    bed = bandpass(pink_noise(n, rng), 220.0, 2350.0, order=3)
    lfo = 0.86 + 0.14 * np.sin(2.0 * np.pi * float(rng.uniform(0.32, 0.45)) * t + float(rng.uniform(0, 6.28)))
    bed = unit(bed * lfo)
    drops = np.zeros(n, dtype=np.float64)
    for _ in range(180):
        pos = int(rng.integers(0, n - samples_of(0.03)))
        d_len = samples_of(float(rng.uniform(0.006, 0.018)))
        d_t = np.arange(d_len, dtype=np.float64) / RATE
        win = np.hanning(d_len)
        tap = bandpass(rng.standard_normal(d_len), 750.0, 3400.0, order=3)
        fc = float(rng.uniform(900, 2400))
        plink = np.sin(2.0 * np.pi * fc * d_t * (1.0 + 0.18 * np.exp(-d_t / 0.003)))
        drop = (0.72 * unit(tap) + 0.28 * plink) * win
        drops[pos: pos + d_len] += drop * float(rng.uniform(0.22, 0.85))
    combined = mix_raw((bed, 0.48, 0.0), (unit(drops), 0.62, 0.0))
    return fade(combined, head=0.50, tail=0.50)


def _thunder(rng):
    secs = float(rng.uniform(3.9, 4.5))
    n = samples_of(secs)
    t = np.arange(n, dtype=np.float64) / RATE
    base = bandpass(pink_noise(n, rng), 38.0, 220.0, order=3)
    rumble_env = np.zeros(n, dtype=np.float64)
    for c_s, w_s, amp in [
        (0.28, 0.32, 1.0),
        (0.95, 0.48, 0.72),
        (1.78, 0.62, 0.52),
        (2.72, 0.75, 0.32),
    ]:
        shift = float(rng.uniform(-0.08, 0.08))
        rumble_env += amp * np.exp(-0.5 * ((t - (c_s + shift)) / w_s) ** 2)
    low = unit(base * rumble_env)
    crack_src = bandpass(pink_noise(n, rng), 160.0, 490.0, order=3)
    crack_env = (1.0 - np.exp(-t / 0.04)) * np.exp(-t / 0.48)
    crack = unit(crack_src * crack_env)
    return fade(lowpass(mix_raw((low, 0.92, 0.0), (crack, 0.42, 0.0)), 620.0), 0.03, 0.55)


def _horn():
    # 可爱温暖的双音工场小汽笛：C5 → G4，带柔和铜管泛音与轻颤音。
    each = samples_of(0.34)
    parts = []
    for f_hz in (523.25, 392.0):
        t = np.arange(each, dtype=np.float64) / RATE
        vib = 1.0 + 0.004 * np.sin(2.0 * np.pi * 5.0 * t)
        phase = 2.0 * np.pi * np.cumsum(f_hz * vib) / RATE
        tone = (
            np.sin(phase)
            + 0.42 * np.sin(2.0 * phase)
            + 0.22 * np.sin(3.0 * phase)
            + 0.10 * np.sin(4.0 * phase)
            + 0.04 * np.sin(5.0 * phase)
        )
        tone = lowpass(tone, 2050.0, order=3)
        parts.append(fade(tone, head=0.025, tail=0.045))
    return warm_shape(np.concatenate([parts[0], np.zeros(samples_of(0.04)), parts[1]]), 1.15)


def _bell(rng):
    # 清澈悠扬的青铜钟声（A4 基音，非谐泛音与轻微拍频闪烁）。
    n = samples_of(3.6)
    f0 = 440.0
    ratios = [0.5, 1.0, 1.19, 1.50, 2.0, 2.51, 3.01]
    amps = [0.34, 1.0, 0.52, 0.28, 0.48, 0.22, 0.14]
    decays = [2.4, 2.1, 1.55, 1.25, 0.95, 0.65, 0.42]
    body = modal_hit(n, [f0 * r for r in ratios], amps, decays, rng, detune=0.0014, attack_ms=3.5)
    mallet = mallet_click(n, 900, 2400, 5.5, rng)
    return fade(warm_shape(mix_norm((body, 0.96, 0.0), (mallet, 0.24, 0.0)), 1.08), 0.002, 0.45)


def _splash_out(rng):
    n = samples_of(0.30)
    t = np.arange(n, dtype=np.float64) / RATE
    layers = []
    for i in range(6):
        b = bubble_chirp(
            samples_of(0.08),
            float(rng.uniform(420, 960)),
            float(rng.uniform(8.5, 13.5)),
            float(rng.uniform(0.022, 0.036)),
        )
        layers.append((b, float(rng.uniform(0.30, 0.58)) * (0.92 ** i), 0.01 + i * 0.030))
    spray_env = (1.0 - np.exp(-t / 0.010)) * np.exp(-t / 0.11)
    layers.append((soft_brush(n, 480, 2600, spray_env, rng), 0.72, 0.0))
    return fade(mix_norm(*layers), 0.003, 0.07)


def _swim(rng):
    n = samples_of(0.26)
    t = np.arange(n, dtype=np.float64) / RATE
    layers = []
    for i in range(4):
        b = bubble_chirp(
            samples_of(0.08),
            float(rng.uniform(240, 560)),
            float(rng.uniform(7.0, 11.5)),
            float(rng.uniform(0.026, 0.042)),
        )
        layers.append((b, float(rng.uniform(0.28, 0.50)), 0.012 + i * 0.044))
    brush_env = (1.0 - np.exp(-t / 0.018)) * np.exp(-t / 0.10)
    layers.append((soft_brush(n, 280, 1450, brush_env, rng), 0.62, 0.0))
    return fade(mix_norm(*layers), 0.012, 0.09)


def _drown(rng):
    n = samples_of(0.34)
    thud = pitch_tone(n, rng.uniform(260, 300), 105, 0.13, harm2=0.22, attack_ms=4.0)
    layers = [(thud, 0.72, 0.0)]
    for i in range(5):
        b = bubble_chirp(
            samples_of(0.09),
            float(rng.uniform(220, 520)),
            float(rng.uniform(7.5, 12.0)),
            float(rng.uniform(0.028, 0.046)),
        )
        layers.append((b, float(rng.uniform(0.36, 0.60)), 0.02 + i * 0.046))
    return fade(warm_shape(mix_norm(*layers), 1.06), 0.005, 0.07)


def build_event_sounds():
    """生成全部非材质事件音效，返回 {音效键: ([片段...], 目标响度dB)}。"""
    return {
        "land": ([_land(rng_for(f"land:{i}")) for i in range(2)], -19),
        "splash": ([_splash(rng_for(f"splash:{i}")) for i in range(2)], -20),
        "splash_out": ([_splash_out(rng_for(f"splash_out:{i}")) for i in range(2)], -20),
        "swim": ([_swim(rng_for(f"swim:{i}")) for i in range(3)], -23),
        "hurt": ([_hurt(rng_for(f"hurt:{i}")) for i in range(2)], -18),
        "drown": ([_drown(rng_for(f"drown:{i}")) for i in range(2)], -18),
        "death": ([_death(rng_for("death:0"))], -18),
        "eat": ([_eat(rng_for(f"eat:{i}")) for i in range(3)], -22),
        "click": ([_click(rng_for("click:0"))], -23),
        "click.back": ([_click_back(rng_for("click.back:0"))], -23),
        "click.tab": ([_click_tab(rng_for("click.tab:0"))], -24),
        "click.toggle": ([_click_toggle(rng_for("click.toggle:0"))], -24),
        "click.denied": ([_click_denied()], -22),
        "click.tick": ([_click_tick(rng_for("click.tick:0"))], -28),
        "rain": ([_rain(rng_for(f"rain:{i}")) for i in range(2)], -28),
        "thunder": ([_thunder(rng_for(f"thunder:{i}")) for i in range(3)], -17),
        "horn": ([_horn()], -20),
        "bell": ([_bell(rng_for("bell:0"))], -19),
    }
