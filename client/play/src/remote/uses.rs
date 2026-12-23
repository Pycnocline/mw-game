//! 联机使用类操作的决策：右键门与床、按住右键吃东西与死亡通知。
//!
//! 本机不预测这些操作的结果：门、床与食物都由服务端裁决，回来的区块与背包快照覆盖本机画面。
//! 这里只判断“玩家做了什么”，把 [`RemoteCmd`] 攒在同步状态里，由宿主取走再发出。

use super::RemoteCmd;
use crate::doors::DoorIds;
use crate::survival::{Mode, Survival};
use crate::{Death, VoxelGame};
use mw_player::{FrameInput, UseAction};
use mw_sandbox::opening::rest_spots;
use mw_vitals::DamageSource;
use mw_world::{BlockPos, BlockRegistry};

/// 右键由服务端的远行规则裁决的方块。
fn voyage_block(name: &str) -> bool {
    use mw_voyage::capsule::{Ship, BEACON};
    name == BEACON
        || name == mw_voyage::structures::CARGO_CONSOLE
        || Ship::of_console(name).is_some()
}

impl VoxelGame {
    pub(crate) fn push_remote_use(&mut self, cmd: RemoteCmd) {
        if let Some(edits) = self.remote_edits.as_mut() {
            edits.sync.uses.push(cmd);
        }
    }

    /// 联机且已收到首份服务端背包时为真。
    pub(crate) fn remote_inv_ready(&self) -> bool {
        self.remote_edits
            .as_ref()
            .is_some_and(|edits| edits.sync.selected.is_some())
    }

    /// 右键点在门、床或状态方块上：门切换，床睡下，其余交服务端裁决。返回这次右键是否已有去处。
    pub(crate) fn pick_remote_use(&mut self, action: Option<UseAction>) -> bool {
        let Some(UseAction::Use(c)) = action else {
            return false;
        };
        let at = BlockPos::new(c.x, c.y, c.z);
        let Some(id) = self.block(at) else {
            return false;
        };
        let door = DoorIds::lookup(&*self.registry).and_then(|d| d.pair(at, id));
        let cmd = if let Some((lower, ..)) = door {
            RemoteCmd::Door {
                lower: [lower.x, lower.y, lower.z],
            }
        } else if self.registry.lookup(mw_ruins::CHEST_BLOCK) == Some(id) {
            // 第一次右键撬开封存的遗迹宝箱，之后它就是普通箱子。
            RemoteCmd::ToolUse {
                pos: [at.x, at.y, at.z],
            }
        } else if self.registry.lookup(mw_ruins::ARCHIVE_BLOCK) == Some(id) {
            // 种子只在服务端，档案内容由它读给本人。
            RemoteCmd::ToolUse {
                pos: [at.x, at.y, at.z],
            }
        } else if crate::beds::is_bed(&*self.registry, id) {
            RemoteCmd::Sleep {
                bed: [at.x, at.y, at.z],
            }
        } else if self.environment_view().is_night
            && self
                .registry
                .def(id)
                .is_some_and(|d| rest_spots().any(|name| name == d.name))
        {
            // 夜里右键篝火：没有床也能靠着它睡到天亮。
            RemoteCmd::Sleep {
                bed: [at.x, at.y, at.z],
            }
        } else if self.registry.def(id).is_some_and(|d| voyage_block(&d.name)) {
            // 远行舱控制台起航、返航信标回家、货运控制台清点钻机。
            RemoteCmd::ToolUse {
                pos: [at.x, at.y, at.z],
            }
        } else if self.registry.def(id).is_some_and(|d| {
            mw_mod_blocks::interactive(&d.name)
                || mw_circuit::Piece::parse(&d.name)
                    .and_then(mw_circuit::activate)
                    .is_some()
        }) {
            RemoteCmd::Interact {
                pos: [at.x, at.y, at.z],
            }
        } else {
            return false;
        };
        self.push_remote_use(cmd);
        true
    }

    /// 手持遗迹指南针右键、点着的不是可交互方块：问服务端最近遗迹的方位。
    pub(crate) fn pick_remote_compass(
        &mut self,
        use_pressed: bool,
        action: Option<UseAction>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
        if !use_pressed
            || matches!(action, Some(UseAction::Use(_)))
            || held.is_none_or(|d| d.key != "ruin_compass")
        {
            return false;
        }
        let feet = self.player.body.pos.floor().as_ivec3().to_array();
        self.push_remote_use(RemoteCmd::ToolUse { pos: feet });
        true
    }

    /// 手持共鸣矿罗盘右键：读数在本机算，看的是已经收到的区块。
    #[cfg(feature = "vault")]
    pub(crate) fn pick_remote_ore_compass(
        &mut self,
        use_pressed: bool,
        action: Option<UseAction>,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
        if !use_pressed
            || matches!(action, Some(UseAction::Use(_)))
            || held.is_none_or(|d| d.key != mw_vault_host::tools::ORE_COMPASS)
        {
            return false;
        }
        let world = self.dim.streamer.world();
        let line = crate::vault_tools::ore_compass(&self.registry, world, self.player.body.pos);
        notes.push(line);
        true
    }

    #[cfg(feature = "factory")]
    pub(crate) fn pick_remote_card(
        &mut self,
        action: Option<UseAction>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let Some(UseAction::Use(c)) = action else {
            return false;
        };
        let pos = BlockPos::new(c.x, c.y, c.z);
        if self.vacuum_card_at(pos, survival).is_none() {
            return false;
        }
        self.push_remote_use(RemoteCmd::VacuumCard { pos: c.to_array() });
        true
    }

    /// 手持食物按住右键，按该食物的进食时长累计满后发一次 `Eat`。饱腹不同步到本机，
    /// 吃不吃得下由服务端判定，被拒的原因由宿主提示。创造模式不吃。
    pub(crate) fn tick_remote_eating(
        &mut self,
        input: &FrameInput,
        survival: Option<&Survival<'_>>,
        ms: u32,
    ) {
        let food = survival
            .filter(|s| s.mode == Mode::Survival)
            .and_then(|s| {
                let held = s.inv.held()?;
                let f = s.items.get(held.item).food.as_ref()?;
                Some((held.item, s.inv.selected, f.eat_duration_ms()))
            })
            .filter(|_| input.use_held);
        let Some((item, slot, eat_ms)) = food else {
            self.life.hunger.reset_eating();
            return;
        };
        if self.life.hunger.hold_for(item, ms, eat_ms) {
            let slot = u16::try_from(slot).unwrap_or(u16::MAX);
            self.push_remote_use(RemoteCmd::Eat { slot });
        }
    }

    /// 服务端下发的体征与饮食：首行 `生命 氧气毫秒`，其余是饮食记录。
    pub fn apply_remote_status(&mut self, text: &str) {
        let (vitals, diet) = text.split_once('\n').unwrap_or((text, ""));
        let now = self.dim.simulation.now_ms();
        let before = self.vitals_view().health;
        self.life.dom.restore_vitals(vitals, now);
        if self.vitals_view().health < before {
            self.nearest_mob_strikes();
        }
        self.life.dom.restore_diet(diet);
    }

    /// 服务端通知本玩家死亡：给界面一份与单机相同的死亡记录。
    ///
    /// 位置取本机当前位置（以服务端上报为准）。
    pub fn remote_death(&mut self, relic: Option<[i32; 3]>, cause: DamageSource) -> Death {
        self.mark_remote_dead();
        Death {
            at: self.player.body.pos,
            source: cause,
            relic: relic.map(|p| BlockPos::new(p[0], p[1], p[2])),
        }
    }
}
