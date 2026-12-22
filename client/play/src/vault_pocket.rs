//! 手持随身终端右键：找附近的无线接入点，当作右键了它。带着它直接右键终端则绑定并充电。

use crate::game::VoxelGame;
use crate::remote::WindowAsk;
use crate::survival::Survival;
use mw_vault_host::{distance_squared, in_reach_of_point, POCKET_ITEM, POCKET_RADIUS, POINT_BLOCK};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 单机只有一个玩家。
const ME: u64 = 0;

/// 手上拿的是不是随身终端。
pub(crate) fn holds_pocket(survival: Option<&Survival>) -> bool {
    survival.is_some_and(|s| {
        let held = s.inv.held();
        held.is_some_and(|h| s.items.get(h.item).key == POCKET_ITEM)
    })
}

impl VoxelGame {
    /// 玩家够得着的接入点，近的在前。
    fn points_near(&self) -> Vec<BlockPos> {
        let Some(point) = self.registry().lookup(POINT_BLOCK) else {
            return Vec::new();
        };
        let p = self.player().body.pos;
        let feet = BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
        let span = -POCKET_RADIUS..=POCKET_RADIUS;
        let world = self.dim.streamer.world();
        let mut out = Vec::new();
        for dx in span.clone() {
            for dy in span.clone() {
                for dz in span.clone() {
                    let at = feet.offset([dx, dy, dz]);
                    if in_reach_of_point(at, feet) && world.block(at) == Some(point) {
                        out.push(at);
                    }
                }
            }
        }
        out.sort_by_key(|&at| (distance_squared(at, feet), at.x, at.y, at.z));
        out
    }

    /// 单机：最近的在线接入点。没有就提示。
    pub(crate) fn pocket_window(&mut self, notes: &mut Vec<String>) -> Option<BlockPos> {
        let near = self.points_near();
        let vault = self.vault()?;
        let online: Vec<BlockPos> = near
            .into_iter()
            .filter(|&at| vault.site().online(at))
            .collect();
        let found = online
            .iter()
            .copied()
            .find(|&at| vault.pocket_accepts(ME, at));
        let note = match found {
            None if online.is_empty() => Some("play.vault.pocket.no_point"),
            None => Some("play.vault.pocket.other_net"),
            Some(at) => {
                vault.pocket_opened(at);
                (vault.pocket_charge(ME) == 0).then_some("play.vault.pocket.empty")
            }
        };
        notes.extend(note.map(crate::i18n::tr));
        found
    }

    /// 单机直接右键开了库网窗口：带着随身终端就绑定这张网并充满。
    pub(crate) fn dock_pocket(
        &mut self,
        at: BlockPos,
        survival: Option<&Survival>,
        notes: &mut Vec<String>,
    ) {
        let carried = survival.is_some_and(|s| {
            let id = s.items.id(POCKET_ITEM);
            id.is_some_and(|id| s.inv.inv.count(id) > 0)
        });
        if carried && self.vault().is_some_and(|v| v.pocket_dock(ME, at)) {
            notes.push(crate::i18n::tr("play.vault.pocket.docked"));
        }
    }

    /// 联机：没有别的窗口要开时，取最近的接入点交给服务端核对（本机不知道在不在线）。
    pub(crate) fn ask_pocket(&self, ask: &mut WindowAsk) {
        let others = [ask.chest, ask.furnace, ask.opened, ask.tank, ask.vault];
        if !ask.bench && others.iter().all(Option::is_none) {
            ask.vault = self.points_near().into_iter().next();
        }
    }
}
