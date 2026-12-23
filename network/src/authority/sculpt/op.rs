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
    /// 客户端笔刷点中 `center` 时发来的一下。
    BrushAt {
        center: [i32; 3],
        brush: Brush,
    },
    Undo {
        steps: u32,
    },
    Redo {
        steps: u32,
    },
}

/// 笔刷的形状和参数；图样到落笔时才按服务端方块表解析。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Brush {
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

impl Brush {
    /// 落笔点各方向最多够到多远。
    pub(super) fn reach(&self) -> u32 {
        match self {
            Self::Sphere { radius, .. } | Self::Smooth { radius, .. } => *radius,
            Self::Cyl { radius, height, .. } => (*radius).max(*height),
        }
    }
}
