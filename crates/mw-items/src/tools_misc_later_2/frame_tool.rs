//! 框架覆面（雪、藤、苔）与框架槌：在框架上切换形态、拆下贴面、复制贴面。

/// 覆面种类：框架顶面可叠的覆盖。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    /// 雪。
    Snow,
    /// 藤。
    Vine,
    /// 苔。
    Moss,
}

impl Overlay {
    /// 内容 id。
    pub fn id(self) -> &'static str {
        match self {
            Overlay::Snow => "base:frame_overlay_snow",
            Overlay::Vine => "base:frame_overlay_vine",
            Overlay::Moss => "base:frame_overlay_moss",
        }
    }
}

/// 方块的面。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// 顶面。
    Top,
    /// 底面。
    Bottom,
    /// 四个侧面之一。
    Side,
}

/// 覆面只能叠在框架顶面。
pub fn overlay_allowed(face: Face) -> bool {
    face == Face::Top
}

/// 叠上覆面后的物理属性：覆面不改变物理属性，原样返回。
pub fn physics_with_overlay<T: Clone>(base: &T, _overlay: Overlay) -> T {
    base.clone()
}

/// 框架槌切换形态的顺序（循环）：斜坡、内角、外角、半砖、楼梯、分层方块。
pub const SHAPE_CYCLE: [&str; 6] = [
    "base:frame_slope",
    "base:frame_inner_corner",
    "base:frame_outer_corner",
    "base:frame_slab",
    "base:frame_stair",
    "base:frame_layer",
];

/// 框架槌的操作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameOp {
    /// 切换到下一种形态。
    Switch,
    /// 拆下贴面。
    Strip,
    /// 复制贴面到槌上。
    Copy,
}

/// 框架方块当前状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameState {
    /// 当前形态的内容 id。
    pub shape: String,
    /// 贴面方块的 id，没有则为 `None`。
    pub facing: Option<String>,
}

/// 一次操作的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolOutcome {
    /// 拆下并返还给玩家的贴面方块（数量 1）。
    pub returned: Option<String>,
}

/// 用框架槌对框架操作。`copied` 是槌上已复制的贴面。
/// 切换在 [`SHAPE_CYCLE`] 里取下一项，当前形态不在循环内时不动；拆下贴面返还 1 个并清空贴面；
/// 复制只记下贴面，不改变框架。
pub fn use_tool(state: &mut FrameState, op: FrameOp, copied: &mut Option<String>) -> ToolOutcome {
    let mut out = ToolOutcome { returned: None };
    match op {
        FrameOp::Switch => {
            if let Some(i) = SHAPE_CYCLE.iter().position(|s| *s == state.shape) {
                state.shape = SHAPE_CYCLE[(i + 1) % SHAPE_CYCLE.len()].to_owned();
            }
        }
        FrameOp::Strip => out.returned = state.facing.take(),
        FrameOp::Copy => {
            if state.facing.is_some() {
                *copied = state.facing.clone();
            }
        }
    }
    out
}
