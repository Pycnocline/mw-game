"""8 种材质 × 4 种动作的可爱化物理建模合成入口（共 111 个变体）。

本模块保留硬质材质（石、金属、木、玻璃）配方，并聚合软质材质模块 sound_surfaces_soft。
"""

from sound_dsp import (
    fade,
    grain_cloud,
    lowpass,
    mallet_click,
    mix_norm,
    modal_hit,
    pitch_tone,
    rng_for,
    samples_of,
    warm_shape,
)
from sound_surfaces_soft import dirt, grass, sand, water


def _stone(action, rng):
    ratios = [1.0, 1.48, 2.15, 2.91, 3.74]
    if action == "step":
        n = samples_of(float(rng.uniform(0.13, 0.16)))
        f0 = float(rng.uniform(370, 490))
        modes = modal_hit(n, [f0 * r for r in ratios], [1.0, 0.65, 0.42, 0.24, 0.12],
                          [0.036, 0.026, 0.019, 0.014, 0.010], rng, pitch_bend=0.05)
        tap = mallet_click(n, 1400, 3000, 4.0, rng)
        return fade(warm_shape(mix_norm((modes, 0.92, 0.0), (tap, 0.48, 0.0)), 1.15), 0.001, 0.03)
    if action == "dig":
        n = samples_of(float(rng.uniform(0.17, 0.21)))
        f0 = float(rng.uniform(455, 585))
        body = modal_hit(n, [f0 * r for r in ratios], [1.0, 0.72, 0.48, 0.28, 0.15],
                         [0.048, 0.034, 0.024, 0.017, 0.012], rng, pitch_bend=0.07)
        chip_f = float(rng.uniform(860, 1220))
        chip = modal_hit(n, [chip_f, chip_f * 1.62], [0.8, 0.35], [0.028, 0.016], rng, pitch_bend=0.05)
        tap = mallet_click(n, 1800, 3600, 3.5, rng)
        return fade(warm_shape(mix_norm((body, 0.92, 0.0), (tap, 0.56, 0.0), (chip, 0.44, 0.026)), 1.2), 0.001, 0.035)
    if action == "break":
        n = samples_of(float(rng.uniform(0.30, 0.36)))
        f0 = float(rng.uniform(340, 430))
        crack = modal_hit(n, [f0 * r for r in ratios], [1.0, 0.68, 0.44, 0.26, 0.14],
                          [0.068, 0.046, 0.032, 0.022, 0.015], rng, pitch_bend=0.06)
        thump = pitch_tone(n, 165, 78, 0.055, harm2=0.18)
        tap = mallet_click(n, 1600, 3500, 4.5, rng)
        layers = [(crack, 0.9, 0.0), (thump, 0.48, 0.0), (tap, 0.5, 0.0)]
        for i in range(int(rng.integers(4, 7))):
            pf = float(rng.uniform(590, 1420))
            pebble = modal_hit(samples_of(0.08), [pf, pf * 1.54, pf * 2.28], [1.0, 0.52, 0.24],
                               [0.026, 0.016, 0.010], rng, pitch_bend=0.04)
            layers.append((pebble, float(rng.uniform(0.28, 0.55)) * (0.85 ** i),
                           float(rng.uniform(0.032, 0.205))))
        return fade(warm_shape(mix_norm(*layers), 1.2), 0.001, 0.05)
    n = samples_of(0.16)
    lock = pitch_tone(n, rng.uniform(230, 265), rng.uniform(320, 360), 0.038, harm2=0.22, attack_ms=2.0)
    f0 = float(rng.uniform(430, 520))
    clack = modal_hit(n, [f0, f0 * 1.52, f0 * 2.22], [1.0, 0.55, 0.26], [0.035, 0.024, 0.015], rng)
    return fade(warm_shape(mix_norm((lock, 0.68, 0.0), (clack, 0.85, 0.004)), 1.15), 0.001, 0.032)


def _metal(action, rng):
    ratios = [1.0, 1.59, 2.38, 3.16, 4.18]
    if action == "step":
        n = samples_of(float(rng.uniform(0.16, 0.20)))
        f0 = float(rng.uniform(500, 630))
        ring = modal_hit(n, [f0 * r for r in ratios], [1.0, 0.58, 0.36, 0.2, 0.1],
                         [0.092, 0.072, 0.052, 0.034, 0.022], rng, detune=0.004, pitch_bend=0.02)
        heel = pitch_tone(n, 165, 92, 0.03, harm2=0.14)
        tap = mallet_click(n, 2000, 4400, 3.0, rng)
        return fade(warm_shape(mix_norm((heel, 0.42, 0.0), (tap, 0.42, 0.0), (ring, 0.88, 0.0)), 1.15), 0.001, 0.038)
    if action == "dig":
        # 挖铁块招牌音：清脆俏皮的小铁砧“叮-铛”。
        n = samples_of(float(rng.uniform(0.22, 0.27)))
        f0 = float(rng.uniform(760, 960))
        clang = modal_hit(n, [f0 * r for r in ratios], [1.0, 0.68, 0.44, 0.25, 0.13],
                          [0.18, 0.135, 0.095, 0.062, 0.038], rng, detune=0.0055, pitch_bend=0.035)
        shimmer = modal_hit(n, [f0 * 2.02, f0 * 3.07], [0.42, 0.2], [0.11, 0.068], rng, detune=0.008)
        anvil = pitch_tone(n, rng.uniform(195, 225), 118, 0.048, harm2=0.22)
        tap = mallet_click(n, 2400, 4900, 2.8, rng)
        sig = mix_norm((clang, 0.98, 0.0), (shimmer, 0.42, 0.0), (anvil, 0.46, 0.0), (tap, 0.55, 0.0))
        return fade(warm_shape(sig, 1.12), 0.001, 0.05)
    if action == "break":
        n = samples_of(float(rng.uniform(0.35, 0.42)))
        f0 = float(rng.uniform(540, 670))
        main = modal_hit(n, [f0 * r for r in ratios], [1.0, 0.7, 0.46, 0.26, 0.14],
                         [0.29, 0.21, 0.14, 0.088, 0.054], rng, detune=0.006, pitch_bend=0.04)
        ping1 = modal_hit(samples_of(0.18), [f0 * 1.42, f0 * 2.26], [1.0, 0.48],
                          [0.12, 0.072], rng, detune=0.006)
        ping2 = modal_hit(samples_of(0.16), [f0 * 1.85, f0 * 2.94], [1.0, 0.44],
                          [0.105, 0.06], rng, detune=0.006)
        pop = pitch_tone(n, 185, 115, 0.052, harm2=0.2)
        tap = mallet_click(n, 2200, 4800, 3.0, rng)
        sig = mix_norm((main, 0.96, 0.0), (pop, 0.42, 0.0), (tap, 0.48, 0.0),
                       (ping1, 0.52, 0.042), (ping2, 0.4, 0.095))
        return fade(warm_shape(sig, 1.12), 0.001, 0.07)
    n = samples_of(0.19)
    latch = pitch_tone(n, rng.uniform(265, 300), rng.uniform(365, 415), 0.04, harm2=0.22, attack_ms=2.0)
    f0 = float(rng.uniform(740, 880))
    chime = modal_hit(n, [f0, f0 * 1.62, f0 * 2.41], [1.0, 0.46, 0.2], [0.09, 0.06, 0.036], rng, detune=0.004)
    return fade(warm_shape(mix_norm((latch, 0.65, 0.0), (chime, 0.82, 0.004)), 1.12), 0.001, 0.04)


def _wood(action, rng):
    ratios = [1.0, 2.52, 4.45]
    if action == "step":
        n = samples_of(float(rng.uniform(0.15, 0.19)))
        f0 = float(rng.uniform(230, 305))
        hollow = modal_hit(n, [f0 * r for r in ratios], [1.0, 0.38, 0.14],
                           [0.068, 0.036, 0.018], rng, pitch_bend=0.06, attack_ms=2.2)
        tap = mallet_click(n, 700, 1800, 4.5, rng)
        return fade(warm_shape(mix_norm((hollow, 0.95, 0.0), (tap, 0.34, 0.0)), 1.15), 0.002, 0.038)
    if action == "dig":
        n = samples_of(float(rng.uniform(0.16, 0.20)))
        f0 = float(rng.uniform(310, 405))
        knock = modal_hit(n, [f0 * r for r in ratios], [1.0, 0.44, 0.18],
                          [0.062, 0.034, 0.016], rng, pitch_bend=0.09, attack_ms=1.8)
        tap = mallet_click(n, 900, 2200, 3.8, rng)
        return fade(warm_shape(mix_norm((knock, 0.96, 0.0), (tap, 0.44, 0.0)), 1.18), 0.001, 0.038)
    if action == "break":
        n = samples_of(float(rng.uniform(0.26, 0.32)))
        f1 = float(rng.uniform(320, 380))
        f2 = f1 * float(rng.uniform(1.36, 1.52))
        block1 = modal_hit(n, [f1 * r for r in ratios], [1.0, 0.42, 0.16],
                           [0.085, 0.044, 0.02], rng, pitch_bend=0.1)
        block2 = modal_hit(samples_of(0.18), [f2 * r for r in ratios], [1.0, 0.4, 0.15],
                           [0.072, 0.036, 0.018], rng, pitch_bend=0.08)
        chips = lowpass(grain_cloud(n, 12, (9, 20), 650, 2100, "early", rng, 0.68, 0.32, tone_mix=0.03), 2500)
        snap = mallet_click(n, 1000, 2500, 4.0, rng)
        return fade(warm_shape(mix_norm((block1, 0.95, 0.0), (snap, 0.45, 0.0),
                                        (block2, 0.68, 0.038), (chips, 0.42, 0.008)), 1.18), 0.001, 0.048)
    n = samples_of(0.16)
    f0 = float(rng.uniform(210, 250))
    pop = pitch_tone(n, f0, f0 * 1.38, 0.052, harm2=0.22, attack_ms=2.2)
    knock = modal_hit(n, [f0 * 1.25, f0 * 3.1], [0.8, 0.25], [0.048, 0.02], rng)
    return fade(warm_shape(mix_norm((pop, 0.85, 0.0), (knock, 0.62, 0.0)), 1.15), 0.002, 0.036)


def _glass(action, rng):
    ratios = [1.0, 2.31, 3.74]
    if action == "step":
        n = samples_of(float(rng.uniform(0.14, 0.18)))
        f0 = float(rng.uniform(1350, 1740))
        ping = modal_hit(n, [f0 * r for r in ratios], [1.0, 0.42, 0.14],
                         [0.08, 0.048, 0.026], rng, detune=0.003)
        tap = mallet_click(n, 2200, 4600, 2.5, rng)
        return fade(mix_norm((ping, 0.9, 0.0), (tap, 0.28, 0.0)), 0.001, 0.035)
    if action == "dig":
        n = samples_of(float(rng.uniform(0.17, 0.21)))
        f0 = float(rng.uniform(1550, 1950))
        bell = modal_hit(n, [f0 * r for r in ratios], [1.0, 0.48, 0.18],
                         [0.12, 0.072, 0.038], rng, detune=0.004)
        tap = mallet_click(n, 2600, 5000, 2.4, rng)
        return fade(mix_norm((bell, 0.94, 0.0), (tap, 0.34, 0.0)), 0.001, 0.042)
    if action == "break":
        # 可爱梦幻的风铃水晶散落，避免砸碎酒瓶的刺耳感。
        n = samples_of(float(rng.uniform(0.35, 0.42)))
        f0 = float(rng.uniform(1650, 2100))
        lead = modal_hit(n, [f0, f0 * 1.98, f0 * 2.95], [1.0, 0.46, 0.18],
                         [0.2, 0.12, 0.07], rng, detune=0.004)
        layers = [(lead, 0.85, 0.0)]
        for i in range(int(rng.integers(6, 9))):
            sf = float(rng.uniform(1850, 4100))
            shard = modal_hit(samples_of(0.17), [sf, sf * 1.76], [1.0, 0.32],
                              [float(rng.uniform(0.065, 0.13)), 0.045], rng, detune=0.005)
            layers.append((shard, float(rng.uniform(0.28, 0.56)) * (0.9 ** i),
                           float(rng.uniform(0.016, 0.215))))
        return fade(mix_norm(*layers), 0.001, 0.06)
    n = samples_of(0.16)
    f0 = float(rng.uniform(1120, 1340))
    clink = modal_hit(n, [f0, f0 * 2.28], [1.0, 0.38], [0.095, 0.052], rng, detune=0.003)
    pop = pitch_tone(n, 320, 520, 0.038, harm2=0.12)
    return fade(mix_norm((clink, 0.85, 0.0), (pop, 0.52, 0.0)), 0.001, 0.038)


BUILDERS = {
    "grass": grass,
    "dirt": dirt,
    "sand": sand,
    "stone": _stone,
    "metal": _metal,
    "wood": _wood,
    "glass": _glass,
    "water": water,
}

VARIANT_COUNTS = {
    "step": {"stone": 5, "wood": 5, "grass": 5, "dirt": 5, "sand": 5, "metal": 5, "glass": 4, "water": 4},
    "dig": {k: 3 for k in BUILDERS},
    "break": {k: 3 for k in BUILDERS},
    "place": {k: 3 for k in BUILDERS},
}

TARGET_DB = {"step": -24, "dig": -22, "break": -18, "place": -20}


def build_surface_sounds():
    """生成全部材质动作音效，返回 {音效键: ([片段...], 目标响度dB)}。"""
    out = {}
    for action, counts in VARIANT_COUNTS.items():
        for surface, count in counts.items():
            key = f"{action}.{surface}"
            clips = [BUILDERS[surface](action, rng_for(f"{key}:{i}")) for i in range(count)]
            out[key] = (clips, TARGET_DB[action])
    return out
