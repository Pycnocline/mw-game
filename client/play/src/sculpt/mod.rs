//! 体素雕刻会话宿主适配：为 `mw-play` 提供独立于聊天解析器的命令入口与状态管理。

mod ops;
mod ops_extra;
mod remote;
mod wand;
mod world;
pub use remote::RemoteSculpt;

use crate::game::VoxelGame;
use crate::i18n::{tr, tr_args};
use mw_sculpt::{Direction, EditSummary, Region, SculptError};
use mw_world::BlockPos;

/// 笔刷切换请求（由宿主从命令行或界面翻译而来）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SculptBrushRequest {
    /// 关闭笔刷。
    Off,
    /// 球形填充笔刷。
    Sphere { pattern: String, radius: u32 },
    /// 竖直圆柱笔刷。
    Cyl {
        pattern: String,
        radius: u32,
        height: u32,
    },
    /// 地形平滑笔刷。
    Smooth { radius: u32, iterations: u32 },
}

/// 区域体素雕刻请求，不依赖聊天命令包。
#[derive(Clone, Debug, PartialEq)]
pub enum SculptRequest {
    Help,
    Pos1(Option<[i32; 3]>),
    Pos2(Option<[i32; 3]>),
    Sel,
    Size,
    Distr,
    Expand {
        amount: i32,
        dir: Option<String>,
    },
    Contract {
        amount: i32,
        dir: Option<String>,
    },
    Shift {
        amount: i32,
        dir: Option<String>,
    },
    Inset {
        amount: i32,
        horiz: bool,
    },
    Outset {
        amount: i32,
        horiz: bool,
    },
    Set {
        pattern: String,
    },
    Replace {
        from: Option<String>,
        to: String,
    },
    Walls {
        pattern: String,
    },
    Faces {
        pattern: String,
    },
    Hollow {
        thickness: u32,
        pattern: Option<String>,
    },
    Overlay {
        pattern: String,
    },
    Line {
        pattern: String,
    },
    Stack {
        count: u32,
        dir: Option<String>,
    },
    Move {
        dist: i32,
        dir: Option<String>,
    },
    Copy,
    Cut,
    Paste {
        ignore_air: bool,
    },
    Rotate {
        degrees: i32,
    },
    Flip {
        dir: Option<String>,
    },
    Sphere {
        pattern: String,
        radii: [u32; 3],
        hollow: bool,
    },
    Cyl {
        pattern: String,
        rx: u32,
        rz: u32,
        height: u32,
        hollow: bool,
    },
    Pyramid {
        pattern: String,
        size: u32,
        hollow: bool,
    },
    Smooth {
        iterations: u32,
    },
    Naturalize,
    Drain {
        radius: u32,
    },
    Undo {
        steps: u32,
    },
    Redo {
        steps: u32,
    },
    Wand(Option<bool>),
    Brush(SculptBrushRequest),
}

impl VoxelGame {
    /// 设置当前会话是否允许使用体素雕刻命令、选区权杖与笔刷。
    pub fn set_sculpt_allowed(&mut self, on: bool) {
        self.sculpt_allowed = on;
    }

    /// 至少设置了一个雕刻选区角点时返回规范化线框范围。
    pub fn sculpt_outline(&self) -> Option<([i32; 3], [i32; 3])> {
        let (a, b) = match (self.sculpt.pos1(), self.sculpt.pos2()) {
            (Some(a), Some(b)) => (a, b),
            (Some(a), None) => (a, a),
            (None, Some(b)) => (b, b),
            (None, None) => return None,
        };
        let r = Region::from_corners(a, b);
        Some(([r.min.x, r.min.y, r.min.z], [r.max.x, r.max.y, r.max.z]))
    }

    /// 执行一条体素雕刻请求，返回本地化的提示或错误消息。
    pub fn run_sculpt(&mut self, req: SculptRequest) -> Result<String, String> {
        if self.remote_edits.is_some() {
            return Err(tr("play.sculpt.remote_unsupported"));
        }
        if !self.sculpt_allowed {
            return Err(tr("play.sculpt.denied"));
        }
        self.run_sculpt_inner(req)
    }

    pub(crate) fn sculpt_player_cell(&self) -> BlockPos {
        let p = self.player.body.pos;
        BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)
    }

    pub(crate) fn sculpt_dir(&self, raw: Option<&str>) -> Result<Direction, SculptError> {
        match raw.map(str::trim) {
            None | Some("") => Ok(Direction::from_yaw_pitch(
                self.player.look.yaw,
                self.player.look.pitch,
            )),
            Some(word) if word.eq_ignore_ascii_case("me") => Ok(Direction::from_yaw_pitch(
                self.player.look.yaw,
                self.player.look.pitch,
            )),
            Some(word) => Direction::parse(word)
                .ok_or_else(|| SculptError::InvalidParam(format!("unknown direction '{word}'"))),
        }
    }
}

pub(crate) fn pos_msg(key: &str, p: BlockPos) -> String {
    tr_args(
        key,
        &[
            ("x", &p.x.to_string()),
            ("y", &p.y.to_string()),
            ("z", &p.z.to_string()),
        ],
    )
}

pub(crate) fn region_msg(key: &str, r: Region) -> String {
    let [sx, sy, sz] = r.size();
    tr_args(
        key,
        &[
            ("sx", &sx.to_string()),
            ("sy", &sy.to_string()),
            ("sz", &sz.to_string()),
            ("vol", &r.volume().to_string()),
        ],
    )
}

pub(crate) fn summary_msg(s: EditSummary) -> String {
    if s.skipped_stateful > 0 {
        tr_args(
            "play.sculpt.done_skipped",
            &[
                ("changed", &s.changed.to_string()),
                ("skipped", &s.skipped_stateful.to_string()),
                ("total", &s.total.to_string()),
            ],
        )
    } else {
        tr_args(
            "play.sculpt.done",
            &[
                ("changed", &s.changed.to_string()),
                ("total", &s.total.to_string()),
            ],
        )
    }
}

pub(crate) fn sculpt_err(err: SculptError) -> String {
    match err {
        SculptError::NoSelection => tr("play.sculpt.no_selection"),
        SculptError::NoClipboard => tr("play.sculpt.no_clipboard"),
        SculptError::EmptyHistory => tr("play.sculpt.empty_history"),
        SculptError::OutOfBounds => tr("play.sculpt.out_of_bounds"),
        SculptError::TooLarge { cells, max } => tr_args(
            "play.sculpt.too_large",
            &[("cells", &cells.to_string()), ("max", &max.to_string())],
        ),
        SculptError::UnloadedChunk(c) => tr_args(
            "play.sculpt.unloaded",
            &[
                ("cx", &c.x.to_string()),
                ("cy", &c.y.to_string()),
                ("cz", &c.z.to_string()),
            ],
        ),
        SculptError::StatefulBlock(p) => pos_msg("play.sculpt.stateful", p),
        SculptError::InvalidParam(why) => tr_args("play.sculpt.invalid", &[("why", &why)]),
    }
}
