//! 区域体素编辑命令（`//<子命令>` 与 `/edit <子命令>`）的类型定义与重导出。

use crate::command::Coord;

pub use crate::edit_parse::{parse_edit, parse_edit_args};
pub use crate::edit_suggest::{suggest_edit, suggest_edit_args, try_suggest};

/// `//brush` 子命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditBrushCmd {
    Off,
    Sphere {
        pattern: String,
        radius: u32,
    },
    Cyl {
        pattern: String,
        radius: u32,
        height: u32,
    },
    Smooth {
        radius: u32,
        iterations: u32,
    },
}

/// 区域体素编辑命令集合，只描述玩家意图，由执行层校验权限并落地。
#[derive(Clone, Debug, PartialEq)]
pub enum EditCmd {
    Help,
    Pos1(Option<[Coord; 3]>),
    Pos2(Option<[Coord; 3]>),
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
    Brush(EditBrushCmd),
}

/// 清单文件名：不带目录和扩展名。
pub(crate) fn file_name(name: &str) -> bool {
    name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}
