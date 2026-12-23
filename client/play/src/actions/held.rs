//! 手持物品与工厂窗口共用服务端的动作、背包和工厂差量，单机只做视图适配与提交。

use super::{bridge::convert_inv, open_players, LOCAL_PLAYER};
use crate::{Survival, VoxelGame};
use mw_actions::base::BaseViews;
use mw_actions::factory::{run_factory, FactoryOp, FactoryRequest, FactoryViews, Kind};
use mw_factory_host::FactoryView;
use mw_mod_containers::Containers;
use mw_mod_machine::MACHINE_ID;
use mw_mod_terrain::{BreakSpec, TerrainRead};
use mw_runtime::action::Stage;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::HashMap;

/// 只截取从眼位到目标格的短射线范围。远程动作与纯手持动作不需要地形。
#[derive(Default)]
struct SightCells(HashMap<[i32; 3], BlockId>);

impl SightCells {
    fn capture(game: &VoxelGame, eye: [f32; 3], target: [i32; 3]) -> Self {
        let mut cells = Self::default();
        let start = eye.map(|v| v.floor() as i32);
        if mw_actions::reach::check_reach(eye, target, mw_actions::reach::block_reach()).is_err() {
            return cells;
        }
        let span = |a: usize| start[a].min(target[a])..=start[a].max(target[a]);
        for x in span(0) {
            for y in span(1) {
                for z in span(2) {
                    let Some(id) = game.block(BlockPos::new(x, y, z)) else {
                        continue;
                    };
                    if game.registry().is_solid(id) {
                        cells.0.insert([x, y, z], id);
                    }
                }
            }
        }
        cells
    }
}

impl TerrainRead for SightCells {
    fn block(&self, pos: [i32; 3]) -> Option<BlockId> {
        self.0.get(&pos).copied()
    }
    fn chunk_rev(&self, _: [i32; 3]) -> Option<u64> {
        None
    }
    fn break_spec(&self, _: BlockId) -> Option<BreakSpec> {
        None
    }
    fn solid(&self, pos: [i32; 3]) -> bool {
        self.0.contains_key(&pos)
    }
    fn block_id(&self, _: &str) -> Option<BlockId> {
        None
    }
}

impl VoxelGame {
    /// 执行一次带手持物的工厂设置。背包取自本机玩家，联机时应由服务端执行。
    pub fn configure_held(
        &mut self,
        s: &mut Survival<'_>,
        p: BlockPos,
        spec: &str,
    ) -> Result<(), String> {
        self.factory_held(s, p, Kind::Configure, spec, 1)
    }

    /// 从 `p` 处的机器或站点出货盘取出物品到背包，联机时应由服务端执行。
    pub fn take_output(
        &mut self,
        s: &mut Survival<'_>,
        p: BlockPos,
        item: &str,
        n: u32,
    ) -> Result<(), String> {
        self.factory_held(s, p, Kind::Take, item, n)
    }

    /// 把背包里的物品放进 `p` 处的机器或站点，联机时应由服务端执行。
    pub fn put_input(
        &mut self,
        s: &mut Survival<'_>,
        p: BlockPos,
        item: &str,
        n: u32,
    ) -> Result<(), String> {
        self.factory_held(s, p, Kind::Insert, item, n)
    }

    /// 按页面按钮键在背包与站点之间搬一只个体，联机时应由服务端执行。
    pub fn move_specimen(
        &mut self,
        s: &mut Survival<'_>,
        p: BlockPos,
        key: &str,
    ) -> Result<(), String> {
        let spec = format!("{}{key}", mw_actions::factory::SPECIMEN_REQUEST);
        self.factory_held(s, p, Kind::Configure, &spec, 1)
    }

    fn factory_held(
        &mut self,
        s: &mut Survival<'_>,
        p: BlockPos,
        kind: Kind,
        spec: &str,
        n: u32,
    ) -> Result<(), String> {
        if self.remote_life.is_some() {
            return Err("联机设置需由服务端执行".into());
        }
        let sim = &self.dim.simulation;
        let rev = sim.revision(MACHINE_ID).ok_or("工厂包未启用")?;
        let state = sim.state();
        let factory = state.factory.as_ref().ok_or("工厂包未启用")?;
        let now_ms = sim.now_ms();
        let items = &state.base.items;
        let eye = self.player.body.pos + glam::DVec3::Y * f64::from(self.player.body.eye_height);
        let pos = [p.x, p.y, p.z];
        let mut players = open_players(s, items, eye).ok_or("物品表不一致")?;
        let terrain = if mw_actions::factory::without_terrain(kind, pos, spec) {
            SightCells::default()
        } else {
            SightCells::capture(self, eye.as_vec3().to_array(), pos)
        };
        let views = FactoryViews {
            base: BaseViews {
                player: &players,
                terrain: &terrain,
                containers: &Containers::new(items.clone()),
                drops: state.base.loose.all(),
                gate: &mw_runtime::action::OpenGate,
            },
            factory: &FactoryView::new(factory, rev),
            seat: None,
        };
        let req = FactoryRequest {
            player: LOCAL_PLAYER,
            op: state.actions.next_op + 1,
            now_ms,
            seq: state.actions.next_op + 1,
            action: FactoryOp {
                kind,
                pos,
                item: spec.to_owned(),
                n,
            },
            expect: Vec::new(),
        };
        let stages = run_factory(&views, &req)
            .map_err(|r| format!("{r:?}"))?
            .stages;
        let mut updated = None;
        if !stages.base.player.is_empty() {
            mw_mod_player::commit(&mut players, stages.base.player, now_ms);
            let active = players.core(LOCAL_PLAYER).ok_or("没有玩家")?.active();
            updated = Some(convert_inv(active, items, s.items).ok_or("背包写回失败")?);
        }
        let domain = if stages.factory.is_empty() {
            super::ACTIONS_ID
        } else {
            MACHINE_ID
        };
        let state = self.dim.simulation.edit(domain).ok_or("动作域未启用")?;
        if !stages.factory.is_empty() {
            state
                .factory
                .as_mut()
                .ok_or("工厂包未启用")?
                .apply_stage(&stages.factory)?;
        }
        if let Some(inv) = updated {
            *s.inv = inv;
        }
        state.actions.next_op = req.op;
        Ok(())
    }
}
