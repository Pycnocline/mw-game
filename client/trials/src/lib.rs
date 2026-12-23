//! 功能试玩场景：每个场景是一份现搭的超平坦存档，加上进场时要给玩家的状态。
//!
//! 对外只有分类场景表 [`GROUPS`]、[`all`]、[`find`] 和 [`build`]。名称、说明和进场提示不在这里写，
//! 界面按 `ui.trial.<标识>.name|desc|hint` 三个语言包键取。
//! 加一个场景：在 `scenes.rs`（或新文件）写搭建函数，在 `list/` 里它所属类别的文件加一项，
//! 补语言包。

mod burners;
mod creatures;
mod dock;
mod farming;
mod glass;
mod ice;
mod infusion;
mod life;
mod list;
mod monitor;
mod rites;
mod scenes;
mod stage;
mod steam;
mod storage;
mod textile;
mod wand;

pub use list::{all, Group, GROUPS};
pub use stage::build;

use mw_play::VoxelGame;
use mw_worldgen::{vista::View, Vista};

/// 一个试玩场景。
pub struct Trial {
    /// 稳定标识，也是存档目录名。
    pub id: &'static str,
    /// 进场时的模式：创造，否则生存。
    pub creative: bool,
    /// 进场时就在飞。
    pub flying: bool,
    /// 用最高档光影开局。
    pub top_tier: bool,
    /// 进场时放进背包的物品标识和数量。
    pub items: &'static [(&'static str, u32)],
    /// 进场时的朝向（偏航、俯仰），弧度；偏航 0 朝北。
    pub look: (f32, f32),
    scene: Scene,
}

#[derive(Clone, Copy)]
enum Scene {
    /// 在超平坦地面上搭。
    Flat(fn(&mut VoxelGame) -> Result<(), String>),
    /// 在超平坦地面上搭，进场后让玩家匀速左右平移，用来看插帧。
    Sweep(fn(&mut VoxelGame) -> Result<(), String>),
    /// 用光影验收景观。
    Vista(Vista),
}

impl Trial {
    /// 场景要求的竖直加载半径（区块）；缺省的范围够用时没有。
    pub fn vertical_view(&self) -> Option<i32> {
        (self.id == "sky_towers").then_some(mw_showcase::sky_towers::VIEW_CHUNKS)
    }

    /// 光影景观场景的固定机位、时刻、天气和视距；其他场景没有。
    pub fn view(&self) -> Option<View> {
        match self.scene {
            Scene::Vista(vista) => Some(vista.view()),
            Scene::Flat(_) | Scene::Sweep(_) => None,
        }
    }

    /// 进场后要不要让玩家匀速平移，并开着插帧。
    pub fn sweeps(&self) -> bool {
        matches!(self.scene, Scene::Sweep(_))
    }
}

/// 按标识找场景。
pub fn find(id: &str) -> Option<&'static Trial> {
    all().find(|t| t.id == id)
}
