//! 时间线正在看哪一段：缩放、平移和坐标换算。与界面库无关。

use std::ops::Range;

/// 最多放大到整个宽度只有这么多纳秒。
const MIN_SPAN: f64 = 1_000.;

/// 看得见的时间范围，纳秒。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    pub start: f64,
    pub span: f64,
}

impl View {
    /// 放下整个 `range`，两边各留一点空。
    pub fn fit(range: Range<u64>) -> Self {
        let span = ((range.end - range.start.min(range.end)) as f64).max(MIN_SPAN);
        Self {
            start: range.start as f64 - span * 0.02,
            span: span * 1.04,
        }
    }

    /// 时间在宽 `width` 的画面上的横坐标。
    pub fn x(&self, at: u64, width: f32) -> f32 {
        ((at as f64 - self.start) / self.span * f64::from(width)) as f32
    }

    /// 以横坐标 `x` 处为中心缩放，`factor` 小于 1 是放大。不超出 `limit` 的整体范围。
    pub fn zoom(&mut self, factor: f64, x: f32, width: f32, limit: &Self) {
        let part = f64::from(x / width.max(1.));
        let pivot = self.start + self.span * part;
        self.span = (self.span * factor).clamp(MIN_SPAN, limit.span.max(MIN_SPAN));
        self.start = pivot - self.span * part;
        self.clamp(limit);
    }

    /// 画面向右拖了 `dx`。
    pub fn pan(&mut self, dx: f32, width: f32, limit: &Self) {
        self.start -= f64::from(dx / width.max(1.)) * self.span;
        self.clamp(limit);
    }

    fn clamp(&mut self, limit: &Self) {
        let last = limit.start + limit.span - self.span;
        self.start = self.start.clamp(limit.start, last.max(limit.start));
    }

    pub fn range(&self) -> Range<u64> {
        self.start.max(0.) as u64..(self.start + self.span).max(0.) as u64
    }

    /// 刻度间隔：1、2、5 乘 10 的幂，画面上大约 `count` 格。
    pub fn step(&self, count: f64) -> f64 {
        let rough = (self.span / count.max(1.)).max(1.);
        let power = 10f64.powf(rough.log10().floor());
        let nice = [1., 2., 5., 10.].into_iter().find(|n| n * power >= rough);
        nice.unwrap_or(10.) * power
    }
}

/// 时长的文字，单位随大小变。
pub fn duration(ns: f64) -> String {
    match ns.abs() {
        v if v >= 1e9 => format!("{:.2} 秒", ns / 1e9),
        v if v >= 1e6 => format!("{:.2} 毫秒", ns / 1e6),
        v if v >= 1e3 => format!("{:.1} 微秒", ns / 1e3),
        v if v < 0.5 => "0".to_owned(),
        _ => format!("{ns:.0} 纳秒"),
    }
}

/// 数值的文字。单位看名字开头：`mem.` 是字节，`net.recv.`、`net.sent.` 是每秒字节，
/// `net.wait.` 是毫秒，其余是个数。
pub fn amount(name: &str, v: f64) -> String {
    if name.starts_with("mem.") {
        match v {
            v if v < 104_858. => format!("{:.1} KiB", v / 1024.),
            v => format!("{:.1} MiB", v / f64::from(1 << 20)),
        }
    } else if name.starts_with("net.recv.") || name.starts_with("net.sent.") {
        format!("{:.1} KiB/秒", v / 1024.)
    } else if name.starts_with("net.wait.") {
        format!("{v:.1} 毫秒")
    } else {
        format!("{v:.0}")
    }
}

/// 涨跌的文字，带正负号；没变时写“不变”。
pub fn change(name: &str, v: f64) -> String {
    let sign = if v > 0. { "+" } else { "-" };
    if v == 0. {
        "不变".to_owned()
    } else {
        format!("{sign}{}", amount(name, v.abs()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_carry_their_unit_and_sign() {
        assert_eq!(amount("mem.gpu.used", 3. * 1048576.), "3.0 MiB");
        assert_eq!(change("mem.gpu.used", -1048576.), "-1.0 MiB");
        assert_eq!(change("mem.gpu.used", 512.), "+0.5 KiB");
        assert_eq!(amount("net.recv.chunks", 2048.), "2.0 KiB/秒");
        assert_eq!(change("net.wait.commands", -12.5), "-12.5 毫秒");
        assert_eq!(change("world.chunks", 12.), "+12");
        assert_eq!(change("world.chunks", 0.), "不变");
    }

    #[test]
    fn zoom_keeps_the_time_under_the_pointer() {
        let limit = View::fit(0..1_000_000_000);
        let mut v = limit;
        let at = |v: &View| v.start + v.span * 0.25;
        let before = at(&v);
        v.zoom(0.1, 200., 800., &limit);
        assert!((at(&v) - before).abs() < 1.);
        assert!((v.span - limit.span * 0.1).abs() < 1.);
    }

    #[test]
    fn never_leaves_the_recording_or_zooms_to_nothing() {
        let limit = View::fit(500..2_000_000);
        let mut v = limit;
        (0..200).for_each(|_| v.zoom(0.5, 0., 100., &limit));
        assert_eq!(v.span, MIN_SPAN);
        v.pan(1e9, 100., &limit);
        assert_eq!(v.start, limit.start);
        v.pan(-1e9, 100., &limit);
        assert!(v.start + v.span <= limit.start + limit.span + 1.);
        (0..200).for_each(|_| v.zoom(2., 50., 100., &limit));
        assert_eq!(v.span, limit.span);
        assert!(View::fit(5..5).span >= MIN_SPAN, "空录制也有宽度");
    }

    #[test]
    fn ticks_are_round_numbers() {
        let v = View {
            start: 0.,
            span: 33e6,
        };
        assert_eq!(v.step(10.), 5e6);
        assert_eq!(duration(5e6), "5.00 毫秒");
        assert_eq!(duration(12_300.), "12.3 微秒");
    }
}
