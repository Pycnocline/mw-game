//! 打开了什么、选中了什么。界面只读写这里，不直接碰文件。

use crate::source::{self, Loaded};
use crate::view::View;
use mw_trace_model::{compare, states::Report, Blame, Change, SiteStats, Timeline};
use std::path::{Path, PathBuf};

/// 下半部分显示哪张表。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Blame,
    Stats,
    Compare,
    /// 显存、内存、区块数等随时间变化的数值。
    Values,
}

#[derive(Default)]
pub struct State {
    pub time: Timeline,
    /// 正在看的文件名。
    pub title: String,
    pub view: View,
    /// 能看的最大范围。
    pub limit: View,
    /// 选中的帧，[`Timeline::frames`] 的下标。
    pub frame: Option<usize>,
    pub blame: Vec<Blame>,
    /// 看得见的范围内的统计，和它对应的范围。
    stats: (View, Vec<SiteStats>),
    pub base: Option<(String, Timeline)>,
    pub changes: Vec<Change>,
    pub tab: Tab,
    /// 正在看的状态比对；有它时不画时间线。
    pub states: Option<Report>,
    /// 鼠标在“数值”曲线上指着的时刻。
    pub mark: Option<u64>,
    pub files: Vec<PathBuf>,
    /// 最近一次操作失败的原因。
    pub notice: Option<String>,
}

fn short(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

impl State {
    /// 打开一份录制并选中最慢的一帧，或打开一份状态比对。
    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        match source::load(path)? {
            Loaded::Trace(time) => {
                self.states = None;
                self.show(short(path), time);
            }
            Loaded::States(report) => {
                self.title = short(path);
                self.states = Some(report);
            }
        }
        Ok(())
    }

    /// 打开一份旧录制作对比。
    pub fn open_base(&mut self, path: &Path) -> Result<(), String> {
        let Loaded::Trace(old) = source::load(path)? else {
            return Err("状态比对本身就是两次运行的对比，直接点名字打开".into());
        };
        self.base = Some((short(path), old));
        self.tab = Tab::Compare;
        self.refresh_changes();
        Ok(())
    }

    fn show(&mut self, title: String, time: Timeline) {
        self.limit = View::fit(time.start..time.end);
        self.view = self.limit;
        self.stats = Default::default();
        self.title = title;
        self.time = time;
        self.frame = None;
        self.mark = None;
        self.blame.clear();
        self.refresh_changes();
        if let Some(&slow) = self.time.slowest(1).first() {
            self.select(slow);
        }
    }

    fn refresh_changes(&mut self) {
        let base = self.base.as_ref();
        self.changes = base.map_or(Vec::new(), |(_, old)| compare(old, &self.time));
    }

    /// 选中一帧，时间线放大到它前后各一帧。
    pub fn select(&mut self, frame: usize) {
        let Some(&f) = self.time.frames.get(frame) else {
            return;
        };
        self.frame = Some(frame);
        self.blame = self.time.blame(frame);
        let around = (f.end - f.start) / 2;
        self.view = View::fit(f.start.saturating_sub(around)..f.end + around);
    }

    /// 选中前一帧或后一帧。
    pub fn step(&mut self, by: isize) {
        let next = self.frame.unwrap_or(0).saturating_add_signed(by);
        self.select(next.min(self.time.frames.len().saturating_sub(1)));
    }

    /// 看得见的范围内的统计，范围没变就用上次的。
    pub fn stats(&mut self) -> &[SiteStats] {
        if self.stats.0 != self.view {
            self.stats = (self.view, self.time.stats(self.view.range()));
        }
        &self.stats.1
    }

    /// 向正在运行的游戏要一份。
    pub fn grab(&mut self) -> Result<(), String> {
        let path = source::grab()?;
        self.files = source::recent();
        self.open(&path)
    }

    /// 执行一步操作，失败时把原因留给界面显示。
    pub fn attempt(&mut self, f: impl FnOnce(&mut Self) -> Result<(), String>) {
        self.notice = f(self).err();
    }
}
