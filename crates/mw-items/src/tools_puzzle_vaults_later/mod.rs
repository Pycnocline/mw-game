//! 宝库后期玩法规则（组 `tools-puzzle-vaults-later`）：专用墙顶地与裂纹、房间一次性、
//! 剩余尝试次数与冷却、奖励台，以及四种谜题（数独、序列记忆、电路连线、排查）。
//!
//! 纯逻辑、整数运算、只依赖游戏时间（刻数由调用方传入）；同样输入得到同样结果。
//! 说明列没有给出的数值（预填格数、冷却时长、序列按键数、奖励袋等级表等）一律由调用方传入，
//! 不在这里编造；缺口见分片 README 的“待设计”。

pub mod circuit;
pub mod sequence;
pub mod sudoku;
pub mod sweep;

/// 宝库的三种专用表面。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// 墙。
    Wall,
    /// 顶板。
    Ceiling,
    /// 地面。
    Floor,
}

impl Surface {
    /// 方块 id；`cracked` 为真时是裂纹版本。
    pub fn block_id(self, cracked: bool) -> String {
        let part = match self {
            Surface::Wall => "wall",
            Surface::Ceiling => "ceiling",
            Surface::Floor => "floor",
        };
        let tail = if cracked { "_cracked" } else { "" };
        format!("{ID_PREFIX}_{part}{tail}")
    }
}

/// 宝库方块标识的公共前缀。
const ID_PREFIX: &str = "base:vault";

/// 敌对生物能否在该方块上生成：三种专用表面（墙、顶、地）都不能。
/// 说明列没写裂纹版本是否同样禁止，这里只对非裂纹版本给出“不能”，裂纹版本按未规定处理（返回 `true`）。
pub fn hostile_spawn_allowed(block_id: &str) -> bool {
    ![Surface::Wall, Surface::Ceiling, Surface::Floor]
        .iter()
        .any(|s| s.block_id(false) == block_id)
}

/// 裂纹表面的状态：用镐凿开后不可复原。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cracked {
    opened: bool,
}

impl Cracked {
    /// 新的、尚未凿开的裂纹表面。
    pub fn new() -> Self {
        Cracked { opened: false }
    }

    /// 用镐凿一下；`has_pickaxe` 为假时不起作用。返回这一下是否凿开了它。
    pub fn chisel(&mut self, has_pickaxe: bool) -> bool {
        if self.opened || !has_pickaxe {
            return false;
        }
        self.opened = true;
        true
    }

    /// 是否已被凿开（不可复原）。
    pub fn is_open(&self) -> bool {
        self.opened
    }
}

impl Default for Cracked {
    fn default() -> Self {
        Self::new()
    }
}

/// 破损谜题灯是否发光：不发光，只作线索与装饰。
pub fn broken_lamp_emits_light() -> bool {
    false
}

/// 游戏板边框的作用：板面失败后重置（边框本身只围住板面）。
pub fn border_resets_board_on_fail() -> bool {
    true
}

/// 世界生成的房间模板：进入一次后关闭。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    entered: bool,
}

impl Room {
    /// 新的、尚未进入的房间。
    pub fn new() -> Self {
        Room { entered: false }
    }

    /// 玩家进入；只有第一次返回 `true`（触发谜题），之后房间关闭。
    pub fn enter(&mut self) -> bool {
        !std::mem::replace(&mut self.entered, true)
    }

    /// 房间是否已关闭。
    pub fn is_closed(&self) -> bool {
        self.entered
    }
}

impl Default for Room {
    fn default() -> Self {
        Self::new()
    }
}

/// 游戏板上方显示的剩余尝试次数；用完后房间在 `lockout` 刻内不响应，不惩罚玩家。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attempts {
    total: u32,
    remaining: u32,
    locked_until: Option<u64>,
}

impl Attempts {
    /// 共 `total` 次尝试。
    pub fn new(total: u32) -> Self {
        Attempts {
            total,
            remaining: total,
            locked_until: None,
        }
    }

    /// 剩余次数（冷却结束后会补满）。
    pub fn remaining(&self, now: u64) -> u32 {
        match self.locked_until {
            Some(t) if now >= t => self.total,
            _ => self.remaining,
        }
    }

    /// 房间此刻是否响应（不在冷却里）。
    pub fn responsive(&self, now: u64) -> bool {
        self.locked_until.is_none_or(|t| now >= t)
    }

    /// 记一次失败：不响应时无效，返回 `false`；次数用完则从 `now` 起冷却 `lockout` 刻。
    pub fn fail(&mut self, now: u64, lockout: u64) -> bool {
        if !self.responsive(now) {
            return false;
        }
        if self.locked_until.take().is_some() {
            self.remaining = self.total;
        }
        self.remaining = self.remaining.saturating_sub(1);
        if self.remaining == 0 {
            self.locked_until = Some(now + lockout);
        }
        true
    }
}

/// 奖励台：按所在区域阶段（从 0 起）在 `table`（各阶段的奖励袋等级）里选等级；
/// 阶段超出表长时取最后一项，表为空返回 `None`。等级表说明列没有给出，由调用方传入。
pub fn pedestal_bag_tier(stage: usize, table: &[u8]) -> Option<u8> {
    table.get(stage).or(table.last()).copied()
}
