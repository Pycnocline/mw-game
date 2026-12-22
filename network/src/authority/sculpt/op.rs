//! 服务端体素雕刻子命令枚举定义。

/// 服务端已解析的雕刻子命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SculptOp {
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
}
