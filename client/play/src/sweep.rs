//! 少点几下：按住右键扫过一格做一格，潜行时农活一次做 3×3。
//!
//! 只接“对着看就能做”的动作：机器快速放取与粘贴配方、开垦、播种、收割。
//! 扫过的格子没有可做的事就什么都不发生，不会开窗口或放方块。

use crate::game::VoxelGame;
use crate::game_interact::StepFrameEnv;
use crate::survival::Survival;
use mw_player::{FrameInput, FrameOutput, UseAction};
#[cfg(feature = "farm")]
use mw_world::BlockRegistry;
use mw_world::{BlockAccess, BlockPos};

impl VoxelGame {
    /// 本帧的右键是否已经由快速放取做掉。按住扫过的帧里顺带做下一格。
    #[cfg_attr(not(feature = "farm"), allow(clippy::needless_option_as_deref))]
    pub(crate) fn quick_or_sweep(
        &mut self,
        input: &FrameInput,
        out: &FrameOutput,
        survival: Option<&mut Survival<'_>>,
        #[cfg_attr(not(feature = "farm"), allow(unused_variables))] fx: &mut StepFrameEnv<'_>,
        notes: &mut Vec<String>,
    ) -> bool {
        let mut survival = survival;
        self.run_build(out, survival.as_deref_mut(), notes);
        let hit = out.target.filter(|_| input.use_pressed || input.use_held);
        let Some(hit) = hit else {
            if !input.use_held {
                self.swept = None;
            }
            return false;
        };
        let pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let fresh = !input.use_pressed;
        if fresh && self.swept == Some(pos) {
            return false;
        }
        self.swept = Some(pos);
        let sneak = input.movement.sneak;
        // 按住扫过时补一次“按下”；潜行拿着扳手扫过不改已经复制的配方。
        let mut input = *input;
        input.use_pressed = true;
        let mut out = out.clone();
        out.action = out.action.or(Some(UseAction::Use(hit.cell)));
        let copying = fresh && sneak && survival.as_deref().is_some_and(|s| s.inv.held().is_some());
        if !copying && self.quick_machine(&input, &out, survival.as_deref_mut(), notes) {
            return true;
        }
        // 第一下的中心格走原有的右键流程，这里只补扫过的格和潜行时的周围八格。
        #[cfg(feature = "farm")]
        if fresh || sneak {
            self.farm_area(pos, fresh, sneak, &mut fx.io(survival));
        }
        false
    }

    /// 右键床就睡；指的不是床返回 `false`。
    pub(crate) fn use_bed(&mut self, pos: BlockPos, notes: &mut Vec<String>) -> bool {
        let block = self.dim.streamer.world().block(pos);
        if !block.is_some_and(|b| crate::beds::is_bed(&*self.registry, b)) {
            return false;
        }
        notes.extend(self.life_sleep(pos));
        true
    }

    /// 对 `center`（`with_center` 为假时跳过它）及潜行时周围一圈做农活。
    #[cfg(feature = "farm")]
    fn farm_area(
        &mut self,
        center: BlockPos,
        with_center: bool,
        wide: bool,
        io: &mut crate::pack_dispatch::PackStepIO<'_, '_>,
    ) {
        let held = io.survival.as_deref().and_then(|s| {
            let held = s.inv.held()?;
            Some(s.items.get(held.item).key.clone())
        });
        let reach = i32::from(wide);
        for dx in -reach..=reach {
            for dz in -reach..=reach {
                if (dx, dz) == (0, 0) && !with_center {
                    continue;
                }
                let pos = center.offset([dx, 0, dz]);
                let farm = self
                    .dim
                    .streamer
                    .world()
                    .block(pos)
                    .and_then(|b| self.registry.def(b))
                    .is_some_and(|d| {
                        mw_mod_farm::host::use_kind(&d.name, held.as_deref()).is_some()
                    });
                if farm {
                    self.dispatch_use_block(pos, glam::IVec3::Y, io);
                }
            }
        }
    }
}
