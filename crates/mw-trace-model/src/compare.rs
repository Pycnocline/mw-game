//! 两份录制逐位置对比。

use crate::frames::median;
use crate::Timeline;
use std::collections::BTreeMap;

/// 每份录制按时间切成几块，块与块之间的差当作波动。
const BLOCKS: usize = 5;
/// 每帧相差不到这么多毫秒，一律不下结论。
const MIN_MS: f64 = 0.01;
/// 相差不到这个比例，一律不下结论。
const MIN_RATIO: f64 = 0.03;

/// 变化是不是真的。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// 新的每一块都比旧的每一块快。
    Faster,
    /// 新的每一块都比旧的每一块慢。
    Slower,
    /// 差距太小，或与波动分不开。
    Unclear,
}

/// 一个位置每帧自身耗时的变化。
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// 泳道类别，去掉了线程序号，如 `stream-0` 和 `stream-1` 都是 `stream`。
    pub lane: String,
    /// 位置的名字。
    pub name: String,
    /// 旧的，每帧毫秒。
    pub old: f64,
    /// 新的，每帧毫秒。
    pub new: f64,
    /// 结论。两份录制来自不同机器时没有意义。
    pub verdict: Verdict,
}

/// 同一组线程池里的线程算一类。
fn group(lane: &str) -> &str {
    let base = lane.trim_end_matches(|c: char| c.is_ascii_digit());
    base.strip_suffix('-').unwrap_or(lane)
}

type Rows = BTreeMap<(String, String), Vec<f64>>;

fn rows(t: &Timeline) -> Rows {
    let mut out = Rows::new();
    let mut add = |lane: &str, name: &str, row: &[f64]| {
        let key = (lane.to_owned(), name.to_owned());
        let sum = out.entry(key).or_insert_with(|| vec![0.; row.len()]);
        sum.iter_mut().zip(row).for_each(|(a, b)| *a += b);
    };
    for lane in 0..t.lanes.len() {
        for (site, row) in t.per_frame(lane) {
            add(group(&t.lanes[lane].name), t.name(site), &row);
        }
    }
    let frames: Vec<f64> = t.frames.iter().map(crate::FrameSpan::ms).collect();
    if !frames.is_empty() {
        add("", "整帧", &frames);
    }
    out
}

/// 各块每帧平均值。帧数不够时为空。
fn blocks(row: &[f64]) -> Vec<f64> {
    let size = row.len() / BLOCKS;
    if size == 0 {
        return Vec::new();
    }
    let mean = |b: &[f64]| b.iter().sum::<f64>() / b.len() as f64;
    row.chunks_exact(size).take(BLOCKS).map(mean).collect()
}

fn judge(old: &[f64], new: &[f64], delta: f64, base: f64) -> Verdict {
    if old.is_empty() || new.is_empty() || delta.abs() < MIN_MS.max(base * MIN_RATIO) {
        return Verdict::Unclear;
    }
    let low = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
    let high = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if high(new) < low(old) {
        Verdict::Faster
    } else if low(new) > high(old) {
        Verdict::Slower
    } else {
        Verdict::Unclear
    }
}

/// 对比两份录制，变化大的在前，“整帧”总在第一条。只在一份里出现的位置，另一份算 0。
pub fn compare(old: &Timeline, new: &Timeline) -> Vec<Change> {
    let (mut before, mut after) = (rows(old), rows(new));
    let keys: Vec<_> = before.keys().chain(after.keys()).cloned().collect();
    for k in keys {
        before
            .entry(k.clone())
            .or_insert_with(|| vec![0.; old.frames.len()]);
        after.entry(k).or_insert_with(|| vec![0.; new.frames.len()]);
    }
    let mut out: Vec<Change> = before
        .into_iter()
        .zip(after.into_values())
        .map(|(((lane, name), a), b)| {
            let (x, y) = (blocks(&a), blocks(&b));
            let (p, q) = (median(&mut x.clone()), median(&mut y.clone()));
            Change {
                verdict: judge(&x, &y, q - p, p),
                lane,
                name,
                old: p,
                new: q,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        let size = |c: &Change| (c.new - c.old).abs();
        let whole = |c: &Change| c.lane.is_empty();
        whole(b).cmp(&whole(a)).then(size(b).total_cmp(&size(a)))
    });
    out
}
