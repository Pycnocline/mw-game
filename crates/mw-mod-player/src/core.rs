//! 单个玩家的权威状态与全体玩家的状态表。

use mw_items::{ItemRegistry, PlayerInv, PlayerProgress, RecipeRegistry};
use mw_runtime::Coord;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 玩家当前模式，两套背包不随切换交换。
///
/// 现有 `Mode` 在 `client/play`、`mw-player-store` 各有一份，#1204 的 `PlayerHost`
/// 还会再带一份。本包先定义自己的一份，字段与取值与前者一致；
/// 待 #1204 合入后统一收到 `mw-items::player`，届时本类型改为再导出。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mode {
    /// 生存。
    Survival,
    /// 创造。能否进入由宿主授权，本域不判。
    Creative,
}

impl Mode {
    /// 稳定的编码值，存档与差量共用。
    pub const fn code(self) -> u8 {
        match self {
            Mode::Survival => 0,
            Mode::Creative => 1,
        }
    }

    /// [`Mode::code`] 的逆，未知值返回 `None`。
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Mode::Survival),
            1 => Some(Mode::Creative),
            _ => None,
        }
    }
}

/// 权威位姿，纯数据。位置单位为方块，角度为弧度。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// 脚底位置。
    pub pos: [f64; 3],
    /// 水平朝向。
    pub yaw: f32,
    /// 俯仰角。
    pub pitch: f32,
}

impl Pose {
    /// 各分量是否有限，且俯仰角不超过正负九十度。
    pub fn is_valid(&self) -> bool {
        self.pos.iter().all(|v| v.is_finite())
            && self.yaw.is_finite()
            && self.pitch.is_finite()
            && self.pitch.abs() <= std::f32::consts::FRAC_PI_2 + 1e-4
    }
}

/// 个人重生点与绑定的床。床是否还在由宿主在重生前确认。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Respawn {
    /// 重生的脚底位置。
    pub pos: [f64; 3],
    /// 绑定床的方块坐标。
    pub bed: Option<[Coord; 3]>,
}

/// 一名玩家由本域独占的状态。
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerCore {
    /// 当前模式。
    pub mode: Mode,
    /// 权威位姿。
    pub pose: Pose,
    /// 个人重生点，无则用世界出生点。
    pub respawn: Option<Respawn>,
    /// 生存背包，含光标物品与选中的快捷栏格。
    pub survival: PlayerInv,
    /// 创造背包。
    pub creative: PlayerInv,
    /// 玩家历练与铭刻候选池推进序号（不占背包区域槽位）。
    pub progress: PlayerProgress,
}

impl PlayerCore {
    /// 生存模式、空背包、给定位姿的新玩家。
    pub fn new(pose: Pose) -> Self {
        Self {
            mode: Mode::Survival,
            pose,
            respawn: None,
            survival: PlayerInv::new(),
            creative: PlayerInv::new(),
            progress: PlayerProgress::default(),
        }
    }

    /// 指定模式的背包。
    pub fn inv(&self, mode: Mode) -> &PlayerInv {
        match mode {
            Mode::Survival => &self.survival,
            Mode::Creative => &self.creative,
        }
    }

    /// 指定模式的背包，可写。
    pub fn inv_mut(&mut self, mode: Mode) -> &mut PlayerInv {
        match mode {
            Mode::Survival => &mut self.survival,
            Mode::Creative => &mut self.creative,
        }
    }

    /// 当前模式的背包。
    pub fn active(&self) -> &PlayerInv {
        self.inv(self.mode)
    }

    /// 当前模式的背包，可写。
    pub fn active_mut(&mut self) -> &mut PlayerInv {
        self.inv_mut(self.mode)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub(crate) core: PlayerCore,
    pub(crate) rev: u64,
    pub(crate) updated_ms: u64,
}

/// 全体玩家的状态表：玩家号对应状态与该玩家的修订。
///
/// 持有物品表，用于把稳定键还原为运行期句柄。修订只在 [`crate::commit`]
/// 与 [`PlayersState::insert`] 中递增，不会回绕或倒退。
#[derive(Clone, Debug)]
pub struct PlayersState {
    pub(crate) reg: Arc<ItemRegistry>,
    pub(crate) entries: BTreeMap<u64, Entry>,
    pub(crate) recipes: Arc<RecipeRegistry>,
}

impl PlayersState {
    /// 空状态表，使用给定物品表。
    pub fn new(reg: Arc<ItemRegistry>) -> Self {
        Self {
            reg,
            entries: BTreeMap::new(),
            recipes: Arc::default(),
        }
    }

    /// 配方表，合成格取成品时用；不设置就是空表，什么都合不出来。
    pub fn set_recipes(&mut self, recipes: Arc<RecipeRegistry>) {
        self.recipes = recipes;
    }

    /// 物品表。
    pub fn registry(&self) -> &ItemRegistry {
        &self.reg
    }

    /// 物品表的共享句柄。
    pub fn registry_arc(&self) -> Arc<ItemRegistry> {
        self.reg.clone()
    }

    /// 玩家入场或整体替换其状态，修订加一（新玩家为 1）。宿主在入场时调用。
    pub fn insert(&mut self, player: u64, core: PlayerCore, now_ms: u64) -> u64 {
        let rev = self.entries.get(&player).map_or(0, |e| e.rev) + 1;
        self.entries.insert(
            player,
            Entry {
                core,
                rev,
                updated_ms: now_ms,
            },
        );
        rev
    }

    /// 玩家离场，返回其最后的状态。
    pub fn remove(&mut self, player: u64) -> Option<PlayerCore> {
        self.entries.remove(&player).map(|e| e.core)
    }

    /// 玩家状态。
    pub fn core(&self, player: u64) -> Option<&PlayerCore> {
        self.entries.get(&player).map(|e| &e.core)
    }

    /// 玩家修订，不存在为 0。
    pub fn rev(&self, player: u64) -> u64 {
        self.entries.get(&player).map_or(0, |e| e.rev)
    }

    /// 玩家最近一次被提交的游戏毫秒。
    pub fn updated_ms(&self, player: u64) -> Option<u64> {
        self.entries.get(&player).map(|e| e.updated_ms)
    }

    /// 全体玩家号，升序。
    pub fn ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.entries.keys().copied()
    }

    /// 玩家数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否没有玩家。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
