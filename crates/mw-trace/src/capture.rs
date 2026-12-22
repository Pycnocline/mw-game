//! 取出来的一份录制。与录制端无关，别的进程也能读。

/// 一条记录是什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    /// 一段耗时。
    Zone = 1,
    /// 一个数值，`arg` 是 `f64` 的二进制位。
    Plot = 2,
    /// 一帧，`arg` 是帧号。
    Frame = 3,
}

impl Kind {
    pub(crate) fn from_byte(b: u8) -> Option<Self> {
        [Self::Zone, Self::Plot, Self::Frame]
            .into_iter()
            .find(|k| *k as u8 == b)
    }
}

/// 一条记录。时间是录制进程启动后的纳秒数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    /// 起点。
    pub start: u64,
    /// 终点，不早于起点。
    pub end: u64,
    /// [`Capture::sites`] 的下标。
    pub site: u32,
    /// 类别。
    pub kind: Kind,
    /// 附带的数字，含义随类别和位置而定。
    pub arg: u64,
}

/// 打点位置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteInfo {
    /// 显示名。
    pub name: String,
    /// 源文件；不来自源码时为空。
    pub file: String,
    /// 行号，从 1 起；不来自源码时为 0。
    pub line: u32,
}

/// 一条泳道：一个线程，或显卡这样的虚拟轨道。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thread {
    /// 线程名。
    pub name: String,
    /// 按结束先后排列，所以内层在外层之前。
    pub records: Vec<Record>,
}

/// 一份录制。用 [`Capture::encode`] 存成文件，用 [`Capture::decode`] 读回。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Capture {
    /// 版本、显卡等说明，键值成对。
    pub meta: Vec<(String, String)>,
    /// 全部打点位置。
    pub sites: Vec<SiteInfo>,
    /// 全部泳道。
    pub threads: Vec<Thread>,
}
