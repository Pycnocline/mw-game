//! 把一份时间线录制整理成能看、能比的样子：泳道与嵌套、每帧每段的自身耗时、
//! 卡顿归因、两份录制对比；另有两次运行的逐刻状态比对（[`states`]）。
//!
//! 纯计算，不读时钟、不碰文件和界面，调试器窗口和自动化工具共用。
//!
//! **自身耗时**：一段时间减去它里面更细的分段。同一时刻只算给最里层，
//! 所以同一条泳道各段的自身耗时相加不会超过实际时间。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod compare;
mod frames;
mod lanes;
mod series;
pub mod states;

pub use compare::{compare, Change, Verdict};
pub use frames::{Blame, FrameSpan, SiteStats};
pub use lanes::{Bar, Lane};
pub use series::{Series, Step};

use mw_trace::{Capture, Kind, Record, SiteInfo};

/// 主循环主动等待的分段名：按帧率上限补足时间、窗口失焦或看不见。
pub const WAITS: [&str; 2] = ["pace", "away"];

/// 整理好的一份录制。
#[derive(Clone, Debug, Default)]
pub struct Timeline {
    /// 录制时附带的说明，键值成对。
    pub meta: Vec<(String, String)>,
    /// 打点位置，[`Bar::site`] 是它的下标。
    pub sites: Vec<SiteInfo>,
    /// 泳道，记录多的线程在前，但有帧标记的主线程总是第一条。
    pub lanes: Vec<Lane>,
    /// 全部帧，按时间先后。
    pub frames: Vec<FrameSpan>,
    /// 随时间变化的数值，按名字排列。
    pub series: Vec<Series>,
    /// 最早一段或一帧的起点，纳秒。数值取样留得久得多，不算在内。
    pub start: u64,
    /// 最晚一段或一帧的终点，纳秒。
    pub end: u64,
}

impl Timeline {
    /// 整理一份录制。
    pub fn new(capture: Capture) -> Self {
        let mut frames = Vec::new();
        let mut lanes = Vec::new();
        let mut waits = Vec::new();
        for t in &capture.threads {
            let marks = t.records.iter().filter(|r| r.kind == Kind::Frame);
            let before = frames.len();
            frames.extend(marks.map(|r| FrameSpan {
                number: r.arg,
                start: r.start,
                end: r.end,
                idle: 0,
            }));
            let idle = |r: &&Record| {
                let site = capture.sites.get(r.site as usize);
                r.kind == Kind::Zone && site.is_some_and(|s| WAITS.contains(&s.name.as_str()))
            };
            if frames.len() > before {
                waits.extend(t.records.iter().filter(idle).map(|r| r.start..r.end));
            }
            let lane = Lane::new(t);
            if !lane.bars.is_empty() {
                lanes.push((frames.len() == before, lane));
            }
        }
        frames.sort_by_key(|f| f.start);
        frames::mark_idle(&mut frames, waits);
        lanes.sort_by_key(|(other, l)| (*other, std::cmp::Reverse(l.bars.len())));
        let records = || {
            let all = capture.threads.iter().flat_map(|t| &t.records);
            all.filter(|r| r.kind != Kind::Plot)
        };
        Self {
            series: Series::all(&capture.threads, &capture.sites),
            meta: capture.meta,
            lanes: lanes.into_iter().map(|(_, l)| l).collect(),
            start: records().map(|r| r.start).min().unwrap_or(0),
            end: records().map(|r| r.end).max().unwrap_or(0),
            sites: capture.sites,
            frames,
        }
    }

    /// 打点位置的显示名。
    pub fn name(&self, site: u32) -> &str {
        self.sites.get(site as usize).map_or("?", |s| &s.name)
    }
}

#[cfg(test)]
mod tests;
