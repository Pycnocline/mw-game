//! 要读写世界的生命类操作：开门、睡觉、死亡遗物、进食。

use super::Rig;
use crate::actions::{
    close_players, open_players, Aim, SpecTable, TerrainSnap, WorldWriter, ACTIONS_ID, LOCAL_PLAYER,
};
use crate::doors::DoorIds;
use crate::game::VoxelGame;
use crate::survival::Survival;
use glam::Vec3;
use mw_actions::life::LifeAction;
use mw_items::ItemStack;
use mw_mod_containers::Containers;
use mw_mod_player::{PlayerCore, PlayersState, Pose};
use mw_mod_vitals::Op as VitalsOp;
use mw_player::PlayerConfig;
use mw_runtime::action::Reject;
use mw_world::{BlockAccess, BlockPos};
use std::sync::Arc;

fn cell(v: Vec3) -> [i32; 3] {
    [v.x.floor() as i32, v.y.floor() as i32, v.z.floor() as i32]
}

/// 只有位姿的本机玩家，开门与睡觉不需要背包。
fn bare_player(items: &Arc<mw_items::ItemRegistry>, feet: Vec3) -> PlayersState {
    let pose = Pose {
        pos: [f64::from(feet.x), f64::from(feet.y), f64::from(feet.z)],
        yaw: 0.0,
        pitch: 0.0,
    };
    let mut players = PlayersState::new(items.clone());
    players.insert(LOCAL_PLAYER, PlayerCore::new(pose), 0);
    players
}

impl VoxelGame {
    /// 玩家点了 `at` 处的木门：上下两半在一次请求里一起切换。区块没加载、够不着或不是门时返回假。
    pub(crate) fn life_toggle_door(&mut self, at: BlockPos) -> bool {
        let reg = self.registry.clone();
        let Some(ids) = DoorIds::lookup(&*reg) else {
            return false;
        };
        let Some(id) = self.dim.streamer.world().block(at) else {
            return false;
        };
        let Some((lower, ..)) = ids.pair(at, id) else {
            return false;
        };
        let lower = [lower.x, lower.y, lower.z];
        let feet = self.player.body.pos;
        let items = self.life_items();
        let now = self.dim.simulation.now_ms();
        let Some(p) = self.dim.simulation.edit(ACTIONS_ID) else {
            return false;
        };
        let specs = p
            .actions
            .specs
            .get_or_insert_with(|| Arc::new(SpecTable::build(&reg, &p.base.items, &self.bindings)))
            .clone();
        let world = self.dim.streamer.world_mut();
        let snap = TerrainSnap::capture(
            world,
            &reg,
            specs,
            &p.actions.terrain,
            cell(feet),
            Aim::Block(lower),
        );
        let mut players = bare_player(&items, feet);
        let mut boxes = Containers::new(items);
        let mut store = WorldWriter {
            world,
            reg: &reg,
            refused: 0,
        };
        let rig = Rig {
            players: &mut players,
            terrain: &snap,
            store: &mut store,
            tstate: &mut p.actions.terrain,
            boxes: &mut boxes,
            env: None,
        };
        let done = self
            .life
            .dom
            .execute(rig, LifeAction::Door { lower }, now)
            .is_ok();
        let _ = p.actions.terrain.take_changes();
        if done {
            self.mark_door_cells(at);
        }
        done
    }

    fn mark_door_cells(&mut self, at: BlockPos) {
        for d in [[0, 0, 0], [0, 1, 0], [0, -1, 0]] {
            self.dim.streamer.mark_interactive(at.offset(d));
        }
    }

    /// 睡在 `bed`：绑定个人重生点；单人即“全员入睡”，夜晚或天气允许时跳到下一次日出。
    /// 返回要给玩家看的提示，没睡成也已绑定重生点（只是不能跳夜）。够不着床时没有提示。
    pub(crate) fn life_sleep(&mut self, bed: BlockPos) -> Option<String> {
        let target = [bed.x, bed.y, bed.z];
        let all = LifeAction::Sleep {
            bed: target,
            all_asleep: true,
        };
        match self.sleep_run(bed, all) {
            Ok(_) => Some(crate::i18n::tr("play.bed.slept")),
            Err(Reject::Invalid(msg)) => {
                let bind = LifeAction::Sleep {
                    bed: target,
                    all_asleep: false,
                };
                self.sleep_run(bed, bind).ok()?;
                Some(crate::i18n::tr_args("play.bed.bound", &[("msg", msg)]))
            }
            Err(_) => None,
        }
    }

    /// 靠着篝火 `fire` 过夜：睡到天亮，不绑定重生点。不是夜里、够不着都返回 `None`。
    pub(crate) fn rest_by_fire(&mut self, fire: BlockPos) -> Option<String> {
        let rest = LifeAction::Sleep {
            bed: [fire.x, fire.y, fire.z],
            all_asleep: true,
        };
        self.sleep_run(fire, rest).ok()?;
        Some(crate::i18n::tr("play.campfire.rested"))
    }

    fn sleep_run(&mut self, bed: BlockPos, action: LifeAction) -> Result<(), Reject> {
        let reg = self.registry.clone();
        let feet = self.player.body.pos;
        let items = self.life_items();
        let now = self.dim.simulation.now_ms();
        let p = self
            .dim
            .simulation
            .edit(ACTIONS_ID)
            .ok_or(Reject::Missing)?;
        let specs = p
            .actions
            .specs
            .get_or_insert_with(|| Arc::new(SpecTable::build(&reg, &p.base.items, &self.bindings)))
            .clone();
        let world = self.dim.streamer.world_mut();
        let target = [bed.x, bed.y, bed.z];
        let snap = TerrainSnap::capture(
            world,
            &reg,
            specs,
            &p.actions.terrain,
            cell(feet),
            Aim::Block(target),
        );
        let mut players = bare_player(&items, feet);
        let mut boxes = Containers::new(items);
        let mut store = WorldWriter {
            world,
            reg: &reg,
            refused: 0,
        };
        let rig = Rig {
            players: &mut players,
            terrain: &snap,
            store: &mut store,
            tstate: &mut p.actions.terrain,
            boxes: &mut boxes,
            env: Some(self.env.domain_mut()),
        };
        let ran = self.life.dom.execute(rig, action, now);
        self.env.refresh();
        ran?;
        if let Some(rp) = players.core(LOCAL_PLAYER).and_then(|c| c.respawn) {
            self.life.respawn = Some(Vec3::new(
                rp.pos[0] as f32,
                rp.pos[1] as f32,
                rp.pos[2] as f32,
            ));
            self.life.respawn_bed = rp.bed.map(|b| BlockPos::new(b[0], b[1], b[2]));
            self.life.respawn_dim = self.dims.active().clone();
        }
        Ok(())
    }

    /// 处理本机玩家的当前一次死亡：生存模式在死亡处放遗物箱并搬走背包，创造模式只标记。
    /// 每个死亡序号只办一次，已办过或没有背包可搬时返回 `None`。返回遗物箱所在格。
    pub(crate) fn life_die(&mut self, s: &mut Survival<'_>, at: Vec3) -> Option<BlockPos> {
        let seq = self.life.dom.rec().death_seq;
        let reg = self.registry.clone();
        let items = self.life_items();
        let now = self.dim.simulation.now_ms();
        // 掉出世界的死亡（低于 y=1）改在世界出生点放箱。
        let base = if at.y < 1.0 { self.admin.spawn } else { at };
        let eye = base + Vec3::Y * PlayerConfig::default().eye_height;
        let mut players = open_players(s, &items, eye)?;
        let p = self.dim.simulation.edit(ACTIONS_ID)?;
        let specs = p
            .actions
            .specs
            .get_or_insert_with(|| Arc::new(SpecTable::build(&reg, &p.base.items, &self.bindings)))
            .clone();
        let world = self.dim.streamer.world_mut();
        let snap = TerrainSnap::capture(
            world,
            &reg,
            specs,
            &p.actions.terrain,
            cell(base),
            Aim::Free,
        );
        let mut boxes = Containers::new(items.clone());
        let mut store = WorldWriter {
            world,
            reg: &reg,
            refused: 0,
        };
        let rig = Rig {
            players: &mut players,
            terrain: &snap,
            store: &mut store,
            tstate: &mut p.actions.terrain,
            boxes: &mut boxes,
            env: None,
        };
        let done = match self.life.dom.execute(rig, LifeAction::Die { seq }, now) {
            Ok(done) => done,
            Err(Reject::Missing) => return None,
            Err(_) => {
                // 核对不过（比如脚下没有可放箱的空格）：身上的东西原样留着，记为已办。
                let _ = self.life.dom.vitals_op(VitalsOp::MarkRelic { seq }, now);
                return None;
            }
        };
        let _ = p.actions.terrain.take_changes();
        close_players(&players, &items, s);
        // 回执：13、状态、箱位置三个 i32、移入总件数。状态 2 才放了箱。
        if done.output.get(1) != Some(&2) {
            return None;
        }
        let i32_at =
            |i: usize| i32::from_le_bytes(done.output[i..i + 4].try_into().unwrap_or([0; 4]));
        let pos = BlockPos::new(i32_at(2), i32_at(6), i32_at(10));
        let (boxes_ref, world) = (&boxes, self.dim.streamer.world());
        let shared = p.base.chests.chest_at(world, pos)?;
        sync_relic(boxes_ref, &shared, pos);
        Some(pos)
    }

    /// 吃掉当前手持格的一件食物：饮食域核对能吃，玩家域扣一件，同一次提交。
    pub(crate) fn life_eat(&mut self, s: &mut Survival<'_>) -> bool {
        let slot = s.inv.selected;
        self.life_eat_slot(s, slot)
    }

    /// 吃背包第 `slot` 格的东西；吃不了返回 `false`，状态不变。
    pub(crate) fn life_eat_slot(&mut self, s: &mut Survival<'_>, slot: usize) -> bool {
        let items = self.life_items();
        let now = self.dim.simulation.now_ms();
        let eye = self.player.body.pos + Vec3::Y * PlayerConfig::default().eye_height;
        let Some(mut players) = open_players(s, &items, eye) else {
            return false;
        };
        let slot = u16::try_from(slot).unwrap_or(u16::MAX);
        let ok = self
            .life
            .dom
            .light_with(&mut players, &items, LifeAction::Eat { slot }, now)
            .is_ok();
        if ok {
            close_players(&players, &items, s);
        }
        ok
    }
}

/// 遗物箱域状态里的内容写回单机箱子。域里的箱子格数与方块一致，不足时补空格。
pub(super) fn sync_relic(boxes: &Containers, shared: &crate::chests::SharedChest, pos: BlockPos) {
    let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
    let Some(domain) = boxes.get([pos.x, pos.y, pos.z]) else {
        return;
    };
    let mut after: Vec<Option<ItemStack>> = domain.slots().to_vec();
    after.resize(chest.slots().len().max(after.len()), None);
    chest.slots = after;
}
