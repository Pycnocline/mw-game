//! 界面交互占位音效：与默认资源包 `tools/sound_events.py` 对齐的确定性合成配方。

use crate::synth_dsp::{add_tone, finish, len_of};

/// 按 `click.<subkey>` 子键合成界面音效，未知子键回退到主确认音。
pub(crate) fn ui_click(tail: &str) -> Vec<f32> {
    match tail {
        "back" => click_back(),
        "tab" => click_tab(),
        "toggle" => click_toggle(),
        "denied" => click_denied(),
        "tick" => click_tick(),
        _ => click(),
    }
}

/// 主确认点击：56 ms 柔和上行音。
fn click() -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.056)];
    add_tone(&mut out, 0, 0.7, 580.0, 930.0, 0.022, 0.14);
    finish(&mut out, 0.001, 0.018, 0.38);
    out
}

/// 返回或关闭：48 ms 下行木质轻敲（640 → 420 Hz）。
fn click_back() -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.048)];
    add_tone(&mut out, 0, 0.68, 640.0, 420.0, 0.020, 0.12);
    finish(&mut out, 0.001, 0.016, 0.36);
    out
}

/// 切页签：32 ms 轻脆短促音（820 → 1080 Hz）。
fn click_tab() -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.032)];
    add_tone(&mut out, 0, 0.62, 820.0, 1080.0, 0.014, 0.10);
    finish(&mut out, 0.001, 0.012, 0.32);
    out
}

/// 开关切换：38 ms 弹性短音（520 → 780 Hz，调用方可通过音高 1.08 / 0.92 区分开/关）。
fn click_toggle() -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.038)];
    add_tone(&mut out, 0, 0.66, 520.0, 780.0, 0.016, 0.15);
    finish(&mut out, 0.001, 0.014, 0.34);
    out
}

/// 禁用或锁定：90 ms 低沉柔和双敲（230 → 175 Hz）。
fn click_denied() -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.090)];
    add_tone(&mut out, 0, 0.72, 230.0, 175.0, 0.022, 0.18);
    add_tone(&mut out, len_of(0.038), 0.56, 210.0, 155.0, 0.022, 0.18);
    finish(&mut out, 0.002, 0.022, 0.40);
    out
}

/// 滑条刻度：22 ms 低音量轻响（980 → 760 Hz）。
fn click_tick() -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.022)];
    add_tone(&mut out, 0, 0.42, 980.0, 760.0, 0.008, 0.06);
    finish(&mut out, 0.001, 0.009, 0.22);
    out
}
