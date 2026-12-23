//! 面件与直插方块设置窗口的会话入口：认出右键的目标，读写沿用 `configure_pipe`。

use crate::game::VoxelGame;
use crate::survival::Survival;
use glam::IVec3;
use mw_player::{Hit, UseAction};
use mw_world::{BlockPos, BlockRegistry};

/// 设置文本的编解码，窗口和这里共用同一套。
pub use mw_factory_host::{
    cover_item, inline_item, parse_cover, parse_inline, CoverWant, InlineWant, COVER_PREFIX,
};

/// 手持面件右键了机器、箱子或储罐的一个面。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverTarget {
    /// 宿主格。
    pub pos: BlockPos,
    /// 面序号：+x、-x、+y、-y、+z、-z。
    pub face: u8,
    /// 手持面件的物品键，如 `cover_push_t1`。
    pub item: String,
}

/// 有设置窗口的直插方块；配方过滤跟着机器走，没有可设的。
const INLINE_WITH_SETTINGS: [&str; 3] = [
    "base:inline_filter",
    "base:inline_regulator",
    "base:inline_splitter",
];
const COVER_ITEMS: [&str; 6] = [
    "cover_readout",
    "cover_push_t",
    "cover_pump_t",
    "cover_meter",
    "cover_signal",
    "cover_switch",
];

impl VoxelGame {
    /// 这一格是带设置的直插方块时给出它的名字（不带朝向后缀）。
    pub fn inline_device(&self, p: BlockPos) -> Option<&'static str> {
        let name = &self.registry().def(self.block(p)?)?.name;
        INLINE_WITH_SETTINGS
            .into_iter()
            .find(|n| name.split(':').take(2).eq(n.split(':')))
    }

    /// 这次右键若是手持面件点在宿主上，给出目标。
    pub(crate) fn pick_cover(
        &mut self,
        action: Option<UseAction>,
        hit: Option<Hit>,
        survival: Option<&Survival>,
    ) -> Option<CoverTarget> {
        let Some(UseAction::Use(c)) = action else {
            return None;
        };
        let normal = hit.map_or(IVec3::Y, |h| h.normal);
        self.cover_target(BlockPos::new(c.x, c.y, c.z), normal, survival)
    }

    /// 手持面件右键时的目标；手里不是面件、或那一格装不了面件时为 `None`。
    pub(crate) fn cover_target(
        &mut self,
        pos: BlockPos,
        normal: IVec3,
        survival: Option<&Survival>,
    ) -> Option<CoverTarget> {
        let held = survival?;
        let item = &held.items.get(held.inv.held()?.item).key;
        if !COVER_ITEMS.iter().any(|k| item.starts_with(k)) {
            return None;
        }
        let face = [
            IVec3::X,
            IVec3::NEG_X,
            IVec3::Y,
            IVec3::NEG_Y,
            IVec3::Z,
            IVec3::NEG_Z,
        ]
        .iter()
        .position(|&n| n == normal)? as u8;
        let item = item.clone();
        let host = if self.remote_edits.is_some() {
            // 联机本机没有工厂状态：可能开得出窗口的格都算宿主，装不装得上由服务端裁决。
            let at = IVec3::new(pos.x, pos.y, pos.z);
            let ask = self.pick_remote_window(Some(UseAction::Use(at)));
            ask.chest.or(ask.tank).or(ask.opened).is_some()
        } else {
            let base = &self.dim.simulation.state().base;
            let chest = base.chests.is_chest(self.dim.streamer.world(), pos);
            chest || self.factory_window_target(pos).is_some() || self.is_tank_at(pos)
        };
        host.then_some(CoverTarget { pos, face, item })
    }
}
