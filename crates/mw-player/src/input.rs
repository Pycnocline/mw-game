use glam::Vec2;
use mw_world::MiningTool;

/// 每个物理步使用的移动输入。`forward`、`right` 取值 -1..=1。
#[derive(Clone, Copy, Debug, Default)]
pub struct MoveInput {
    pub forward: f32,
    pub right: f32,
    pub jump: bool,
    pub sprint: bool,
    pub sneak: bool,
}

/// 一帧内采样到的全部输入。
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameInput {
    pub mouse_delta: Vec2,
    pub movement: MoveInput,
    /// 疾跑键本帧刚按下。按一下进入疾跑，直到停止前进。
    pub sprint_pressed: bool,
    pub attack_held: bool,
    /// 创造模式：左键瞬间破坏，不需要挖掘时间，按住时按 `creative_break_delay` 连续破坏。
    pub creative_break: bool,
    /// 手持武器（剑类）：左键不破坏方块。
    pub holds_weapon: bool,
    pub use_pressed: bool,
    pub use_held: bool,
    /// 滚轮格数，正值选下一格。
    pub scroll: i32,
    /// 数字键 0..=8 对应第 1 到第 9 格。
    pub slot_key: Option<usize>,
    /// 手持物是否可放置的方块。
    pub holds_block: bool,
    /// 手持方块不挡身体（火把、花草之类）：可以放进自己站的格子。
    pub block_passable: bool,
    /// 当前手持挖掘工具的属性；空手或非工具时为 `None`。
    pub held_tool: Option<MiningTool>,
}
