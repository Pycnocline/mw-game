"""软质材质（草、土、沙、水）的可爱化物理建模合成配方。"""

import numpy as np

from sound_dsp import (
    RATE,
    bubble_chirp,
    fade,
    grain_cloud,
    lowpass,
    mix_norm,
    mix_raw,
    pitch_tone,
    samples_of,
    soft_brush,
    warm_shape,
)


def _swell(n, atk_s, tau_s):
    t = np.arange(n, dtype=np.float64) / RATE
    return (1.0 - np.exp(-t / max(1e-4, atk_s))) * np.exp(-t / max(1e-4, tau_s))


def grass(action, rng):
    """草地/树叶/苔藓：轻柔草叶刷动与弹性小茎弹出。"""
    if action == "step":
        n = samples_of(float(rng.uniform(0.18, 0.22)))
        thump = pitch_tone(n, rng.uniform(90, 106), 56, 0.036, harm2=0.12)
        env = _swell(n, 0.018, 0.068)
        brush = soft_brush(n, 1050, 3350, env, rng)
        blades = grain_cloud(n, int(rng.integers(14, 20)), (12, 26), 1150, 3450,
                             "mid", rng, 0.82, 0.34, tone_mix=0.02)
        blades = lowpass(blades * env, 3800)
        return fade(mix_norm((thump, 0.44, 0.0), (brush, 0.52, 0.005), (blades, 0.78, 0.008)), 0.004, 0.045)
    if action == "dig":
        n = samples_of(float(rng.uniform(0.17, 0.21)))
        pluck = pitch_tone(n, rng.uniform(285, 340), rng.uniform(410, 485), 0.026, harm2=0.12, attack_ms=2.5)
        env = _swell(n, 0.010, 0.064)
        brush = soft_brush(n, 950, 3200, env, rng)
        rustle = grain_cloud(n, int(rng.integers(14, 20)), (11, 23), 1150, 3550,
                             "early", rng, 0.78, 0.34, tone_mix=0.02)
        rustle = lowpass(rustle * env, 3900)
        return fade(mix_norm((pluck, 0.36, 0.006), (brush, 0.56, 0.0), (rustle, 0.82, 0.0)), 0.003, 0.04)
    if action == "break":
        n = samples_of(float(rng.uniform(0.24, 0.29)))
        pop = pitch_tone(n, rng.uniform(240, 280), rng.uniform(415, 480), 0.05, harm2=0.16, attack_ms=3.0)
        env = _swell(n, 0.012, 0.09)
        brush = soft_brush(n, 850, 3300, env, rng)
        tuft = grain_cloud(n, int(rng.integers(20, 28)), (12, 26), 950, 3500,
                           "early", rng, 0.88, 0.34, tone_mix=0.02)
        tuft = lowpass(tuft * env, 3900)
        soft = pitch_tone(n, 126, 70, 0.042)
        return fade(mix_norm((soft, 0.36, 0.0), (pop, 0.42, 0.014),
                             (brush, 0.58, 0.0), (tuft, 0.85, 0.0)), 0.003, 0.055)
    n = samples_of(0.18)
    poof = pitch_tone(n, rng.uniform(122, 144), rng.uniform(188, 222), 0.046, harm2=0.14, attack_ms=4.0)
    env = _swell(n, 0.010, 0.055)
    blades = lowpass(grain_cloud(n, 12, (12, 24), 1050, 3100, "early", rng, 0.65, 0.34, tone_mix=0.02) * env, 3600)
    return fade(mix_norm((poof, 0.70, 0.0), (blades, 0.68, 0.008)), 0.003, 0.04)


def dirt(action, rng):
    """泥土/黏土/耕地：温润厚实的土体低弹与松散土块颗粒。"""
    if action == "step":
        n = samples_of(float(rng.uniform(0.17, 0.21)))
        body = pitch_tone(n, rng.uniform(122, 142), rng.uniform(62, 74), 0.045, harm2=0.18, attack_ms=3.5)
        env = _swell(n, 0.010, 0.062)
        earth = soft_brush(n, 180, 1450, env, rng)
        clods = grain_cloud(n, int(rng.integers(10, 14)), (12, 24), 250, 1150,
                            "early", rng, 0.72, 0.36, tone_mix=0.03)
        soil = lowpass(mix_norm((earth, 0.68, 0.0), (clods, 0.78, 0.006)), 2000)
        return fade(warm_shape(mix_norm((body, 0.74, 0.0), (soil, 0.88, 0.004)), 1.2), 0.003, 0.045)
    if action == "dig":
        n = samples_of(float(rng.uniform(0.19, 0.23)))
        scoop = pitch_tone(n, rng.uniform(148, 174), rng.uniform(76, 92), 0.048, harm2=0.20, attack_ms=2.5)
        env = _swell(n, 0.008, 0.072)
        earth = soft_brush(n, 200, 1650, env, rng)
        clods = grain_cloud(n, int(rng.integers(14, 20)), (10, 24), 280, 1550,
                            "early", rng, 0.82, 0.35, tone_mix=0.03)
        thump2 = pitch_tone(n, rng.uniform(116, 134), 72, 0.036, harm2=0.12)
        tex = lowpass(mix_norm((earth, 0.70, 0.0), (clods * env, 0.88, 0.004)), 2200)
        return fade(warm_shape(mix_norm((scoop, 0.70, 0.0), (tex, 0.96, 0.003), (thump2, 0.36, 0.056)), 1.22), 0.003, 0.045)
    if action == "break":
        n = samples_of(float(rng.uniform(0.28, 0.34)))
        thud = pitch_tone(n, rng.uniform(138, 162), 60, 0.068, harm2=0.20, attack_ms=3.0)
        pop = pitch_tone(n, rng.uniform(168, 198), rng.uniform(265, 310), 0.042, harm2=0.12)
        env = _swell(n, 0.009, 0.105)
        earth = soft_brush(n, 180, 1700, env, rng)
        clods = grain_cloud(n, int(rng.integers(20, 28)), (12, 26), 240, 1650,
                            "early", rng, 0.88, 0.35, tone_mix=0.03)
        tex = lowpass(mix_norm((earth, 0.72, 0.0), (clods * env, 0.92, 0.006)), 2300)
        return fade(warm_shape(mix_norm((thud, 0.72, 0.0), (tex, 0.98, 0.005), (pop, 0.34, 0.02)), 1.22), 0.003, 0.06)
    n = samples_of(0.18)
    plop = pitch_tone(n, rng.uniform(110, 130), rng.uniform(172, 198), 0.048, harm2=0.16, attack_ms=3.5)
    env = _swell(n, 0.008, 0.055)
    clods = lowpass(mix_norm((soft_brush(n, 200, 1350, env, rng), 0.6, 0.0),
                             (grain_cloud(n, 9, (11, 22), 280, 1200, "early", rng, 0.6, 0.35, tone_mix=0.03), 0.72, 0.0)), 2000)
    return fade(warm_shape(mix_norm((plop, 0.78, 0.0), (clods, 0.72, 0.008)), 1.2), 0.003, 0.04)


def sand(action, rng):
    """沙子/砂砾：细腻温润的细沙微颗粒滑落与轻柔缓冲。"""
    if action == "step":
        n = samples_of(float(rng.uniform(0.19, 0.23)))
        pad = pitch_tone(n, rng.uniform(104, 122), 70, 0.038, harm2=0.08, attack_ms=5.0)
        env = _swell(n, 0.026, 0.072)
        sift = soft_brush(n, 1150, 3900, env, rng)
        shimmer = grain_cloud(n, int(rng.integers(42, 56)), (6, 14), 1250, 3850,
                              "mid", rng, 0.88, 0.30, tone_mix=0.01)
        shimmer = lowpass(shimmer * env, 4300)
        return fade(mix_norm((pad, 0.38, 0.0), (sift, 0.56, 0.004), (shimmer, 0.82, 0.004)), 0.006, 0.055)
    if action == "dig":
        n = samples_of(float(rng.uniform(0.20, 0.24)))
        scoop = pitch_tone(n, rng.uniform(120, 140), 74, 0.04, harm2=0.08, attack_ms=4.0)
        env = _swell(n, 0.014, 0.08)
        sift = soft_brush(n, 1100, 4100, env, rng)
        grains = grain_cloud(n, int(rng.integers(46, 62)), (6, 14), 1200, 4000,
                             "early", rng, 0.9, 0.30, tone_mix=0.01)
        grains = lowpass(grains * env, 4400)
        return fade(mix_norm((scoop, 0.40, 0.0), (sift, 0.60, 0.0), (grains, 0.86, 0.0)), 0.004, 0.05)
    if action == "break":
        n = samples_of(float(rng.uniform(0.29, 0.35)))
        sink = pitch_tone(n, rng.uniform(128, 150), 62, 0.064, harm2=0.1, attack_ms=5.0)
        env = _swell(n, 0.018, 0.115)
        sift = soft_brush(n, 1050, 3900, env, rng)
        wave1 = lowpass(grain_cloud(n, 42, (6, 14), 1200, 3900, "early", rng, 0.78, 0.30, tone_mix=0.01), 4300)
        wave2 = lowpass(grain_cloud(n, 36, (6, 14), 1000, 3300, "mid", rng, 0.92, 0.30, tone_mix=0.01), 3900)
        return fade(mix_norm((sink, 0.38, 0.0), (sift, 0.62, 0.0),
                             (wave1, 0.80, 0.0), (wave2, 0.66, 0.052)), 0.005, 0.07)
    n = samples_of(0.18)
    poof = pitch_tone(n, rng.uniform(128, 150), rng.uniform(190, 218), 0.044, harm2=0.1, attack_ms=4.0)
    env = _swell(n, 0.012, 0.058)
    grains = lowpass(mix_norm((soft_brush(n, 1150, 3600, env, rng), 0.56, 0.0),
                              (grain_cloud(n, 28, (6, 13), 1250, 3600, "early", rng, 0.68, 0.30, tone_mix=0.01), 0.78, 0.0)), 4000)
    return fade(mix_norm((poof, 0.62, 0.0), (grains, 0.78, 0.006)), 0.004, 0.045)


def _bubble_cluster(n, count, f_range, delay_range, rng):
    layers = []
    for _ in range(count):
        f0 = float(rng.uniform(*f_range))
        b = bubble_chirp(samples_of(0.085), f0, float(rng.uniform(7.5, 13.0)),
                         float(rng.uniform(0.020, 0.038)))
        layers.append((b, float(rng.uniform(0.36, 0.80)), float(rng.uniform(*delay_range))))
    return mix_raw(*layers)[:n] if layers else np.zeros(n)


def water(action, rng):
    """水体：柔和流动水花叠加轻快圆润的水泡声。"""
    if action == "step":
        n = samples_of(float(rng.uniform(0.20, 0.24)))
        env = _swell(n, 0.016, 0.075)
        bubbles = _bubble_cluster(n, int(rng.integers(3, 5)), (340, 720), (0.0, 0.11), rng)
        swish = soft_brush(n, 380, 1950, env, rng)
        return fade(mix_norm((bubbles, 0.72, 0.0), (swish, 0.76, 0.0)), 0.004, 0.055)
    if action == "dig":
        n = samples_of(float(rng.uniform(0.20, 0.24)))
        env = _swell(n, 0.012, 0.075)
        bubbles = _bubble_cluster(n, int(rng.integers(3, 5)), (360, 780), (0.0, 0.105), rng)
        swish = soft_brush(n, 400, 2100, env, rng)
        return fade(mix_norm((bubbles, 0.78, 0.0), (swish, 0.72, 0.004)), 0.003, 0.05)
    if action == "break":
        n = samples_of(float(rng.uniform(0.28, 0.34)))
        env = _swell(n, 0.014, 0.115)
        bubbles = _bubble_cluster(n, int(rng.integers(5, 7)), (320, 840), (0.0, 0.17), rng)
        wave = soft_brush(n, 340, 2250, env, rng)
        return fade(mix_norm((bubbles, 0.78, 0.0), (wave, 0.80, 0.0)), 0.004, 0.065)
    n = samples_of(0.20)
    b1 = bubble_chirp(samples_of(0.105), rng.uniform(350, 430), 11.5, 0.040)
    b2 = bubble_chirp(samples_of(0.085), rng.uniform(700, 860), 10.5, 0.030)
    return fade(mix_norm((b1, 0.90, 0.0), (b2, 0.62, 0.052)), 0.002, 0.045)
