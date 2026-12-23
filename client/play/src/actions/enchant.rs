//! 单机铭刻附魔事务执行接线，复用 `mw-actions::enchant` 规则。

use super::bridge::{close_players, open_players};
use super::LOCAL_PLAYER;
use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use glam::DVec3;
use mw_actions::enchant::{
    mob_kill_xp, preview_at, run_enchant, EnchantOp, EnchantOutcome, ResonanceSummary, RouteOffer,
};
use mw_items::{PlayerInv, PlayerProgress};
use mw_mod_player::{Mode as DomainMode, PlayerCore, PlayersState, Pose};
use mw_mod_terrain::{BlockPos as ArrPos, BreakSpec, TerrainRead};
use mw_runtime::action::Reject;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Registry, World};
use std::collections::BTreeMap;

/// 仅覆盖附魔设施周围 323 格共鸣立方体的只读地形快照。
struct ResonanceSnap {
    cells: BTreeMap<ArrPos, BlockId>,
    specs: BTreeMap<BlockId, BreakSpec>,
}

impl ResonanceSnap {
    fn capture(world: &World, reg: &Registry, origin: ArrPos) -> Self {
        let mut cells = BTreeMap::new();
        let mut specs = BTreeMap::new();
        for dy in -1..=2 {
            for dz in -4..=4 {
                for dx in -4..=4 {
                    let pos = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
                    let Some(id) = world.block(BlockPos::new(pos[0], pos[1], pos[2])) else {
                        continue;
                    };
                    cells.insert(pos, id);
                    specs.entry(id).or_insert_with(|| {
                        let (name, hardness_ms) = reg.def(id).map_or_else(
                            || (String::new(), mw_world::UNBREAKABLE),
                            |d| (d.name.clone(), d.break_ms),
                        );
                        BreakSpec {
                            name,
                            hardness_ms,
                            tool: None,
                            min_tier: 0,
                            drops: Vec::new(),
                            container: None,
                        }
                    });
                }
            }
        }
        Self { cells, specs }
    }
}

impl TerrainRead for ResonanceSnap {
    fn block(&self, pos: ArrPos) -> Option<BlockId> {
        self.cells.get(&pos).copied()
    }
    fn chunk_rev(&self, _chunk: [i32; 3]) -> Option<u64> {
        Some(0)
    }
    fn break_spec(&self, block: BlockId) -> Option<BreakSpec> {
        self.specs.get(&block).cloned()
    }
    fn solid(&self, pos: ArrPos) -> bool {
        self.cells.contains_key(&pos)
    }
    fn block_id(&self, name: &str) -> Option<BlockId> {
        self.specs
            .iter()
            .find(|(_, s)| s.name == name)
            .map(|(id, _)| *id)
    }
}

fn station_of(op: &EnchantOp) -> ArrPos {
    match op {
        EnchantOp::Inscribe { table_pos, .. } | EnchantOp::Retune { table_pos } => *table_pos,
        EnchantOp::Transfer { forge_pos, .. }
        | EnchantOp::Upgrade { forge_pos, .. }
        | EnchantOp::Imprint { forge_pos, .. } => *forge_pos,
        EnchantOp::Cleanse { basin_pos, .. } | EnchantOp::Extract { basin_pos, .. } => *basin_pos,
    }
}

impl VoxelGame {
    /// 读取单机玩家当前的历练与铭刻候选池推进序号。
    pub fn player_progress(&self) -> PlayerProgress {
        self.dim.simulation.state().actions.progress
    }

    /// 设置单机玩家的历练与铭刻候选池推进序号（开档同步 `PlayerHost` 或测试用）。
    pub fn set_player_progress(&mut self, progress: PlayerProgress) {
        if let Some(state) = self.dim.simulation.edit(super::ACTIONS_ID) {
            state.actions.progress = progress;
        }
    }

    /// 发放单机玩家历练点数（饱和加法）。
    pub fn award_player_xp(&mut self, amount: u64) {
        if let Some(state) = self.dim.simulation.edit(super::ACTIONS_ID) {
            state.actions.progress.award_xp(amount);
        }
    }

    /// 单机击杀敌怪时发放历练点数（普通 8 点，精英 25 点）。
    pub fn award_mob_kill_xp(&mut self, is_elite: bool) {
        self.award_player_xp(mob_kill_xp(is_elite));
    }

    /// 只读预览单机铭刻台当前的三路线候选池。
    pub fn preview_enchant(
        &self,
        table_pos: ArrPos,
        slot: u16,
        inv: &PlayerInv,
        mode: Mode,
    ) -> Result<(ResonanceSummary, Vec<RouteOffer>), Reject> {
        let p = self.dim.simulation.state();
        let mut core = PlayerCore::new(Pose {
            pos: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
        });
        core.mode = match mode {
            Mode::Survival => DomainMode::Survival,
            Mode::Creative => DomainMode::Creative,
        };
        *core.inv_mut(core.mode) = inv.clone();
        core.progress = p.actions.progress;
        let mut players = PlayersState::new(p.base.items.clone());
        players.insert(LOCAL_PLAYER, core, 0);
        let snap = ResonanceSnap::capture(self.dim.streamer.world(), &self.registry, table_pos);
        preview_at(
            &players,
            LOCAL_PLAYER,
            &snap,
            table_pos,
            slot,
            self.seed() as u64,
        )
    }

    /// 在单机世界原子执行一次铭刻附魔事务（与服务端共用 `mw-actions::enchant::run_enchant`）。
    pub fn run_enchant_op(
        &mut self,
        op: &EnchantOp,
        survival: &mut Survival<'_>,
    ) -> Result<EnchantOutcome, Reject> {
        let station = station_of(op);
        let snap = ResonanceSnap::capture(self.dim.streamer.world(), &self.registry, station);
        let now_ms = self.dim.simulation.now_ms();
        let Some(p) = self.dim.simulation.edit(super::ACTIONS_ID) else {
            return Err(Reject::Invalid("远程局不执行本地铭刻"));
        };
        let items = p.base.items.clone();
        let mut players =
            open_players(survival, &items, DVec3::ZERO).ok_or(Reject::Invalid("物品表不一致"))?;
        if let Some(mut core) = players.core(LOCAL_PLAYER).cloned() {
            core.progress = p.actions.progress;
            players.insert(LOCAL_PLAYER, core, now_ms);
        }
        let outcome = run_enchant(&players, LOCAL_PLAYER, &snap, op, None)?;
        mw_mod_player::commit(&mut players, outcome.stage.clone(), now_ms);
        if !close_players(&players, &items, survival) {
            return Err(Reject::Invalid("背包写回失败"));
        }
        if let Some(core) = players.core(LOCAL_PLAYER) {
            p.actions.progress = core.progress;
        }
        Ok(outcome)
    }
}
