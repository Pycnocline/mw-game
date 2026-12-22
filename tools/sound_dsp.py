"""程序化音效合成的声学原语：滤波、模态共振、滑音体声、水泡、微颗粒云与混音定电平。

仅依赖 Python 标准库与 numpy，所有随机过程均由字符串种子确定性驱动。
"""

import hashlib
import wave

import numpy as np

RATE = 44_100


def samples_of(secs):
    """把秒数转成采样点数，至少 1 个采样。"""
    return max(1, int(round(secs * RATE)))


def rng_for(seed_key):
    """按音效键名与变体号生成确定性随机数生成器。"""
    digest = hashlib.sha256(seed_key.encode("utf-8")).digest()
    seed = int.from_bytes(digest[:8], "little")
    return np.random.default_rng(seed)


def _fft_filter(x, low=None, high=None, order=4):
    if len(x) == 0:
        return x.copy()
    pad = min(RATE // 4, max(256, len(x)))
    n_fft = int(2 ** np.ceil(np.log2(len(x) + pad)))
    spec = np.fft.rfft(x, n_fft)
    f = np.fft.rfftfreq(n_fft, 1.0 / RATE) + 1e-9
    gain = np.ones_like(f)
    if low is not None and low > 0.0:
        gain /= np.sqrt(1.0 + (low / f) ** (2 * order))
    if high is not None and high < RATE * 0.49:
        gain /= np.sqrt(1.0 + (f / high) ** (2 * order))
    return np.fft.irfft(spec * gain, n_fft)[: len(x)]


def bandpass(x, low, high, order=4):
    """零相位平缓带通滤波，避免振铃和刺耳高频。"""
    return _fft_filter(x, low=low, high=high, order=order)


def lowpass(x, cutoff, order=4):
    """零相位低通滤波。"""
    return _fft_filter(x, high=cutoff, order=order)


def highpass(x, cutoff, order=4):
    """零相位高通滤波。"""
    return _fft_filter(x, low=cutoff, order=order)


def pink_noise(n, rng):
    """生成 1/sqrt(f) 频谱斜率的温暖粉红噪声，替代刺耳白噪声。"""
    if n <= 1:
        return np.zeros(n)
    white = rng.standard_normal(n)
    spec = np.fft.rfft(white)
    freqs = np.fft.rfftfreq(n, 1.0 / RATE)
    scale = 1.0 / np.sqrt(np.maximum(freqs, 25.0) / 25.0)
    scale[0] = 0.0
    out = np.fft.irfft(spec * scale, n)
    return unit(out)


def unit(x):
    """按峰值归一化，零信号安全。"""
    peak = float(np.abs(x).max()) if len(x) else 0.0
    return x / peak if peak > 1e-9 else np.zeros_like(x)


def fade(x, head=0.002, tail=0.03):
    """平滑淡入与二次方淡出，杜绝起止爆音。"""
    out = x.copy()
    a = min(len(out), samples_of(head)) if head > 0 else 0
    b = min(len(out), samples_of(tail)) if tail > 0 else 0
    if a > 1:
        out[:a] *= 0.5 - 0.5 * np.cos(np.linspace(0.0, np.pi, a))
    if b > 1:
        out[-b:] *= np.linspace(1.0, 0.0, b) ** 2
    return out


def warm_shape(x, drive=1.2):
    """极轻柔的双曲正切暖色润饰，令瞬态更圆润可爱。"""
    denom = np.tanh(drive)
    return np.tanh(x * drive) / denom if denom > 1e-9 else x


def modal_hit(n, freqs, amps, decays, rng=None, detune=0.0, pitch_bend=0.0, attack_ms=1.5):
    """多模态阻尼正弦共振器，支持微失谐金属闪烁与起音弹性滑音。"""
    t = np.arange(n, dtype=np.float64) / RATE
    out = np.zeros(n, dtype=np.float64)
    atk_s = max(1e-4, attack_ms / 1000.0)
    atk_env = 1.0 - np.exp(-t / atk_s)
    if pitch_bend != 0.0:
        bend = 1.0 + pitch_bend * np.exp(-t / 0.018)
        phase_base = np.cumsum(bend) / RATE
    else:
        phase_base = t
    for freq, amp, decay in zip(freqs, amps, decays):
        env = np.exp(-t / max(1e-4, decay)) * atk_env
        if detune > 0.0 and rng is not None:
            d = detune * (0.6 + 0.8 * float(rng.random()))
            p1 = float(rng.uniform(0.0, 0.4))
            p2 = float(rng.uniform(0.0, 0.4))
            sig = 0.62 * np.sin(2.0 * np.pi * freq * phase_base + p1)
            sig += 0.38 * np.sin(2.0 * np.pi * freq * (1.0 + d) * phase_base + p2)
        else:
            phase0 = float(rng.uniform(0.0, 0.25)) if rng is not None else 0.0
            sig = np.sin(2.0 * np.pi * freq * phase_base + phase0)
        out += amp * env * sig
    return out


def pitch_tone(n, f0, f1, decay, harm2=0.0, harm3=0.0, attack_ms=3.0):
    """连续相位的平滑滑音体声，不含方波或锯齿波硬边。"""
    t = np.arange(n, dtype=np.float64) / RATE
    tau = max(1e-4, decay)
    curve = 1.0 - np.exp(-t / (tau * 0.65))
    freq = f0 + (f1 - f0) * curve
    phase = 2.0 * np.pi * np.cumsum(freq) / RATE
    atk = 1.0 - np.exp(-t / max(1e-4, attack_ms / 1000.0))
    env = atk * np.exp(-t / tau)
    sig = np.sin(phase)
    if harm2:
        sig += harm2 * np.sin(2.0 * phase) * np.exp(-t / (tau * 0.55))
    if harm3:
        sig += harm3 * np.sin(3.0 * phase) * np.exp(-t / (tau * 0.35))
    return sig * env


def bubble_chirp(n, f0, k, decay, attack_ms=2.0):
    """水泡物理方程 f(t) = f0 * exp(k * t) 生成清脆圆润的水滴泡泡声。"""
    t = np.arange(n, dtype=np.float64) / RATE
    freq = np.minimum(f0 * np.exp(k * t), f0 * 3.8)
    phase = 2.0 * np.pi * np.cumsum(freq) / RATE
    atk = 1.0 - np.exp(-t / max(1e-4, attack_ms / 1000.0))
    env = atk * np.exp(-t / max(1e-4, decay))
    return (np.sin(phase) + 0.14 * np.sin(2.0 * phase) * np.exp(-t / (decay * 0.5))) * env


def mallet_click(n, lo_hz, hi_hz, ms, rng):
    """2–6 ms 的柔和敲击瞬态，提供清晰触感起音而不刺耳。"""
    dur = min(n, samples_of(ms / 1000.0))
    if dur < 4:
        return np.zeros(n)
    burst = rng.standard_normal(dur) * np.hanning(dur)
    shaped = bandpass(burst, lo_hz, hi_hz, order=3)
    out = np.zeros(n)
    out[:dur] = unit(shaped)
    return out


def grain_cloud(n, count, dur_ms_range, lo_hz, hi_hz, env_curve, rng,
                spread=1.0, q_rel=0.32, start_frac=0.0, tone_mix=0.05):
    """微颗粒声云：用多颗窄带共振小颗粒错落叠加，塑造草叶、松土、细沙与咀嚼质感。"""
    out = np.zeros(n, dtype=np.float64)
    if count <= 0 or n < 16:
        return out
    lo_ms, hi_ms = dur_ms_range
    start_idx = int(n * start_frac)
    span = max(1, int((n - start_idx) * spread))
    log_lo, log_hi = np.log(max(30.0, lo_hz)), np.log(max(60.0, hi_hz))
    for _ in range(count):
        g_len = min(n, max(16, samples_of(float(rng.uniform(lo_ms, hi_ms)) / 1000.0)))
        if g_len >= n:
            pos = 0
        else:
            max_pos = min(n - g_len, start_idx + span)
            u = float(rng.random())
            if env_curve == "early":
                u = u ** 1.7
            elif env_curve == "mid":
                u = 0.5 + (u - 0.5) * 0.72
            elif env_curve == "late":
                u = 1.0 - (1.0 - u) ** 1.6
            pos = int(np.clip(start_idx + u * max(0, max_pos - start_idx), 0, n - g_len))
        fc = float(np.exp(rng.uniform(log_lo, log_hi)))
        bw_lo = max(40.0, fc * (1.0 - q_rel))
        bw_hi = min(RATE * 0.45, fc * (1.0 + q_rel))
        # 以柔和窄带噪声颗粒为主，仅混入极少量共振基音保持圆润且不发“哔”声。
        t_g = np.arange(g_len, dtype=np.float64) / RATE
        win = np.hanning(g_len)
        noise_g = bandpass(rng.standard_normal(g_len), bw_lo, bw_hi, order=3)
        body_g = np.sin(2.0 * np.pi * fc * t_g + float(rng.uniform(0.0, 2.0 * np.pi)))
        grain = ((1.0 - tone_mix) * unit(noise_g) + tone_mix * body_g) * win
        amp = float(rng.uniform(0.45, 1.0))
        out[pos: pos + g_len] += grain * amp
    return out


def soft_brush(n, lo_hz, hi_hz, env, rng, order=3):
    """带包络的温暖粉红带通刷声，用于草叶拂动、泥土松散与水花流动基底。"""
    if n <= 1:
        return np.zeros(n)
    tex = bandpass(pink_noise(n, rng), lo_hz, hi_hz, order=order)
    return unit(tex * env)


def mix_raw(*layers):
    """按 (片段, 音量, 延迟秒) 叠加，保持各层相对电平。"""
    parts = [(np.asarray(x, dtype=np.float64) * g, int(round(d * RATE))) for x, g, d in layers]
    total = max((len(x) + d for x, d in parts), default=1)
    out = np.zeros(max(1, total), dtype=np.float64)
    for x, d in parts:
        start = max(0, d)
        out[start: start + len(x)] += x
    return out


def mix_norm(*layers):
    """按 (片段, 音量, 延迟秒) 叠加，先将每层归一化到峰值 1。"""
    return mix_raw(*[(unit(x), g, d) for x, g, d in layers])


def level(x, rms_db, peak_db=-3.8):
    """按最响的 80 毫秒窗口定响度，软压峰值并确保不削波且落入游戏测试区间。"""
    arr = np.asarray(x, dtype=np.float64)
    if len(arr) == 0 or float(np.abs(arr).max()) < 1e-9:
        return arr
    win = min(len(arr), max(1, samples_of(0.08)))
    kernel = np.ones(win, dtype=np.float64) / win
    power = np.convolve(arr ** 2, kernel, "valid").max()
    target_rms = 10.0 ** (rms_db / 20.0)
    out = arr * (target_rms / (np.sqrt(power) + 1e-9))
    ceil = 10.0 ** (peak_db / 20.0)
    knee = ceil * 0.58
    mag = np.abs(out)
    over = mag > knee
    soft = knee + (ceil - knee) * np.tanh((mag - knee) / max(1e-9, ceil - knee))
    out = np.where(over, np.sign(out) * soft, out)
    # 若整体能量偏集中导致峰值略低，适度抬升；上限仍严格守在 0.68 以下。
    peak = float(np.abs(out).max())
    if peak > 0.68:
        out *= 0.66 / peak
    elif peak < 0.14:
        out *= 0.14 / peak
    return out


def write_wav(path, x):
    """写出 44.1 kHz、16 位单声道 PCM WAV。"""
    pcm = (np.clip(x, -1.0, 1.0) * 32767.0).round().astype("<i2").tobytes()
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(pcm)
