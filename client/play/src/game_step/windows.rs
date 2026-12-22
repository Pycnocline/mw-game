//! 右键的去向：快速操作、方块自身的交互、要打开的窗口，最后才轮到玩法包。

use super::pos;
use crate::game::VoxelGame;
use crate::game_interact::StepFrameEnv;
use crate::survival::Survival;
use glam::IVec3;
use mw_player::{FrameInput, FrameOutput, UseAction};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 进入方块交互之前已经确定的情况。
pub(super) struct Click {
    /// 生物已经接了这次右键。
    pub used_actor: bool,
    /// 手上没有可放置的方块。
    pub empty_hand: bool,
    /// 手持随身袋并按了使用键。
    #[cfg(feature = "factory")]
    pub pouch: bool,
}

/// 本步右键的结果：要打开的窗口、提示，以及是否已被处理。
#[derive(Default)]
pub(super) struct Windows {
    pub used: bool,
    pub opened: Option<BlockPos>,
    pub opened_vault: Option<BlockPos>,
    pub chest: Option<BlockPos>,
    pub furnace: Option<BlockPos>,
    pub sorter: Option<BlockPos>,
    pub tank: Option<BlockPos>,
    #[cfg(feature = "factory")]
    pub cover: Option<crate::sorter_api::cover::CoverTarget>,
    pub bench: bool,
    pub notes: Vec<String>,
}

#[cfg(feature = "vault")]
impl Windows {
    fn opens_something(&self) -> bool {
        let blocks = [self.opened, self.opened_vault, self.chest, self.furnace];
        blocks.iter().any(Option::is_some)
            || self.sorter.is_some()
            || self.tank.is_some()
            || self.bench
    }
}

impl VoxelGame {
    /// 处理本步右键，返回要打开的窗口。
    pub(super) fn use_target(
        &mut self,
        input: &FrameInput,
        out: &FrameOutput,
        mut survival: Option<&mut Survival<'_>>,
        fx: &mut StepFrameEnv<'_>,
        click: Click,
    ) -> Windows {
        let Click {
            used_actor,
            empty_hand,
            ..
        } = click;
        let mut w = Windows::default();
        #[cfg(feature = "vault")]
        let pocket = crate::vault_pocket::holds_pocket(survival.as_deref());
        let quick = !used_actor
            && self.quick_or_sweep(input, out, survival.as_deref_mut(), fx, &mut w.notes);
        w.used = used_actor || quick;
        if !w.used {
            if let Some(UseAction::Use(cell)) = out.action {
                let p = pos(cell);
                w.used = self.use_state_block(p, survival.as_deref(), &mut w.notes);
                if !w.used {
                    w.used = self.use_bed(p, &mut w.notes);
                }
                #[cfg(feature = "factory")]
                if !w.used {
                    w.used = self.use_core_drill(p, survival.as_deref_mut(), &mut w.notes);
                }
                #[cfg(feature = "factory")]
                if !w.used {
                    w.used = self.use_vacuum_card(p, survival.as_deref(), &mut w.notes);
                }
                #[cfg(feature = "factory")]
                if !w.used {
                    // 手持面件右键宿主：开面件窗口，不开宿主自己的窗口。
                    let normal = out.target.map_or(IVec3::Y, |h| h.normal);
                    w.cover = self.cover_target(p, normal, survival.as_deref());
                    w.used = w.cover.is_some();
                }
                if !w.used {
                    #[cfg(feature = "factory")]
                    {
                        w.opened = self.factory_window_target(p);
                    }
                    #[cfg(feature = "factory")]
                    {
                        // 分拣管和筛管都开名单窗口（筛管只有入口过滤一行）。
                        w.sorter = self.opens_pipe_settings(p).then_some(p);
                    }
                    #[cfg(feature = "factory")]
                    {
                        w.tank = self.gauge_target(p).or_else(|| {
                            Some(p)
                                .filter(|&p| self.is_tank_at(p) || self.site_page_at(p).is_some())
                        });
                    }
                    let base = &self.dim.simulation.state().base;
                    let world = self.dim.streamer.world();
                    w.chest = (base.chests.is_chest(world, p) || self.is_disposal(p)).then_some(p);
                    w.furnace = base.furnaces.is_furnace(world, p).then_some(p);
                    #[cfg(feature = "vault")]
                    {
                        w.opened_vault = self.vault_window_target(p, survival.as_deref());
                        if let Some(at) = w.opened_vault {
                            self.dock_pocket(at, survival.as_deref(), &mut w.notes);
                        }
                    }
                    w.bench = self.dim.streamer.world().block(p)
                        == self.registry().lookup("base:workbench");
                    // 通用“使用方块”：工业线登记的右键交互（转动之类），不开窗口。
                    #[cfg(feature = "factory")]
                    if w.opened.is_none() {
                        w.used = self.use_factory_block(p);
                        if let Some(key) = self.industry().and_then(|i| i.take_notice()) {
                            w.notes.push(crate::i18n::tr(key));
                        }
                    }
                    if !w.used
                        && w.opened.is_none()
                        && w.chest.is_none()
                        && w.furnace.is_none()
                        && w.sorter.is_none()
                        && w.tank.is_none()
                        && w.opened_vault.is_none()
                        && !w.bench
                    {
                        let normal = out.target.map_or(IVec3::Y, |h| h.normal);
                        let mut io = fx.io(survival.as_deref_mut());
                        w.used = self.use_ruin_compass(io.survival.as_deref(), &mut w.notes)
                            || self.dispatch_use_block(p, normal, &mut io);
                    }
                }
            } else if input.use_pressed && out.action.is_none() && empty_hand {
                if let Some(hit) = out.target {
                    let mut io = fx.io(survival);
                    w.used = self.dispatch_use_block(pos(hit.cell), hit.normal, &mut io);
                }
            }
        }
        // 手持随身终端右键，没有别的东西接走时打开附近接入点的终端。
        #[cfg(feature = "vault")]
        if pocket && input.use_pressed && !w.used && !used_actor && !w.opens_something() {
            w.opened_vault = self.pocket_window(&mut w.notes);
        }
        #[cfg(feature = "factory")]
        {
            let bare = input.use_pressed && out.action.is_none() && empty_hand;
            w.opened =
                self.late_window(click.pouch, bare, out.target.map(|h| pos(h.cell)), w.opened);
        }
        w
    }
}
