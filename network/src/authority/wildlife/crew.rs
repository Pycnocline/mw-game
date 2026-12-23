//! 服务端的工程单位宿主：排任务、飞行和停工由 `mw-crew` 独占，与单机同一份，本文件只做接线。
//!
//! - 归属：每名玩家在每个维度各有一队，互不影响。下令的核对在 `exec_crew.rs`。
//! - 时间：在物理与爆炸之后按世界步长推进，玩家离线也接着干。
//! - 搭建：按图成批运料，见 `crew/build.rs`；和挖填共用飞行机，挖填先做。
//! - 权限：工程仓和每一格都在动手那一刻按下令者的编辑权核对，见 `crew/site.rs`。
//!   失去工程仓或它的使用权就收工。
//! - 写格子：每一格的地形与工程仓变化在同一条交接日志里，崩溃后不会多料也不会少料。
//! - 位置：借生物分区同步广播，见 `crew/units.rs`。
//! - 存档：每个维度各一份，重启后接着干，见 `crew/save.rs`。

mod build;
mod hold;
pub(super) mod save;
mod site;
mod sources;
mod units;

use super::physics_view::PhysicsBlocks;
use crate::authority::command::chunk_of_block;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use build::Build;
use mw_construct::BuildPlan;
use mw_crew::{Crew, Stall, Task, DEPOT_BLOCK};
use mw_mod_blast::CellKind;
use mw_mod_player::Mode;
use mw_session::PlayerId;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use site::{Stock, Yard};
use std::collections::BTreeMap;
use std::sync::Arc;
pub(super) use units::{DRONE_SPEC, TRUCK_SPEC};

/// 一名玩家的工程队。
#[derive(Default)]
struct Work {
    crew: Crew,
    /// 填方放的方块的名称。
    material: Option<String>,
    /// 下令者最近一次在场时是不是创造模式；重启后他还没上线时按它算。
    creative: bool,
    /// 正在搭的一座多方块。
    build: Option<Build>,
    /// 存档里读出、还没对上方块表的搭建：工程仓与队列字节。
    saved: Option<([i32; 3], Vec<u8>)>,
    units: units::Units,
}

/// 本维度里的全部工程队。
#[derive(Default)]
pub(super) struct CrewHost {
    works: BTreeMap<PlayerId, Work>,
    held: hold::Held,
}

/// 哪些方块能挖、能拿来填、能被填掉。
#[derive(Clone)]
pub(in crate::authority) struct Ground {
    known: Arc<super::blast::Known>,
    blocks: Arc<PhysicsBlocks>,
}

impl Ground {
    /// 存档方块表上的方块规则。
    pub(in crate::authority) fn blocks(&self) -> &dyn BlockRegistry {
        &*self.blocks
    }

    /// 地形或普通建材的整块：能挖，也能当填方材料。能右键使用的一律当设备，不碰。
    fn is_plain(&self, block: BlockId) -> bool {
        let def = self.blocks.def(block);
        def.is_some_and(|d| d.solid && !d.usable) && self.kind(block) == CellKind::Breakable
    }

    /// 手持这种物品（按物品名）时填方放下的方块；不是地形或普通建材的不行。
    pub(in crate::authority) fn material_of(&self, item: &str) -> Option<BlockId> {
        let name = mw_sandbox::mapping::block_for_item(&*self.blocks, item)?;
        self.blocks.lookup(&name).filter(|&b| self.is_plain(b))
    }

    /// 填方可以占掉的格子：空气、流体和花草这类挡不住人的东西。
    fn gives_way(&self, block: BlockId) -> bool {
        let def = self.blocks.def(block);
        def.is_some_and(|d| !d.solid && !d.usable)
            && matches!(self.kind(block), CellKind::Open | CellKind::Breakable)
    }

    fn kind(&self, block: BlockId) -> CellKind {
        self.known.rules.cell(block).kind
    }
}

impl AuthorityState {
    /// 工程单位看方块的规则，方块表不变就一直有效。
    pub(in crate::authority) fn crew_ground(&mut self) -> Result<Ground> {
        Ok(Ground {
            known: self.blast_known()?,
            blocks: self.physics_blocks()?,
        })
    }

    /// 某一格的方块，区块没加载时为 `None`。
    pub(in crate::authority) fn block_at(&self, pos: [i32; 3]) -> Option<BlockId> {
        let (_, terrain) = self.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        Some(terrain.chunks.get(&at.chunk())?.get(at.local()))
    }

    /// 这名玩家能不能动用这个工程仓：区块归他编辑，仓上的锁也认他。
    pub(in crate::authority) fn may_use_depot(&self, player: PlayerId, depot: [i32; 3]) -> bool {
        self.grants.owns(player, chunk_of_block(&depot))
            && self.chests.containers.locks.allows(depot, player.0)
    }

    /// 这名玩家还没做完的格数。
    pub(in crate::authority) fn crew_remaining(&self, player: PlayerId) -> usize {
        let work = self.wildlife.crews.works.get(&player);
        work.map_or(0, |w| w.crew.remaining())
    }

    /// 这一格上有箱子、锁或弃置点。
    fn boxed(&self, pos: [i32; 3]) -> bool {
        let boxes = &self.chests.containers;
        boxes.get(pos).is_some()
            || boxes.locks.get(pos).is_some()
            || boxes.disposals.get(pos).is_some()
    }

    /// 在本维度的在线玩家和他们的位置。
    fn people_here(&self) -> Vec<(PlayerId, [f32; 3])> {
        let mut people = self.online_positions();
        people.retain(|(p, _)| self.dims.current(*p).dim == self.cur_dim);
        people
    }

    /// 从 `depot` 供料搭一座，顶掉没搭完的上一座。权限由调用方核对。
    pub(in crate::authority) fn crew_build(
        &mut self,
        player: PlayerId,
        depot: [i32; 3],
        plan: BuildPlan,
    ) -> Result<()> {
        let build = Build::new(depot, plan, &self.crew_ground()?);
        let work = self.wildlife.crews.works.entry(player).or_default();
        (work.build, work.saved) = (build, None);
        Ok(())
    }

    /// 这名玩家正在搭的一座还差的格数。
    #[cfg(test)]
    pub(super) fn crew_unbuilt(&self, player: PlayerId) -> usize {
        let work = self.wildlife.crews.works.get(&player);
        let build = work.and_then(|w| w.build.as_ref());
        build.map_or(0, Build::remaining)
    }

    /// 派工：接在已有任务后面，换了工程仓则旧任务作废。权限由调用方核对。
    pub(in crate::authority) fn crew_dispatch(
        &mut self,
        player: PlayerId,
        depot: [i32; 3],
        tasks: Vec<Task>,
        material: Option<BlockId>,
    ) {
        let name = material.and_then(|b| self.block_names.get(b.0 as usize).cloned());
        let work = self.wildlife.crews.works.entry(player).or_default();
        if tasks.iter().any(|t| t.fill) {
            work.material = name;
        }
        work.crew.order(depot, tasks);
    }

    /// 撤销这名玩家的全部任务，收回单位；返回撤掉的格数。
    pub(in crate::authority) fn crew_cancel(&mut self, player: PlayerId) -> usize {
        let Some(mut work) = self.wildlife.crews.works.remove(&player) else {
            return 0;
        };
        self.wildlife.recall_units(&mut work.units);
        work.crew.remaining() + work.build.as_ref().map_or(0, Build::remaining)
    }

    /// 把各队推进一个世界步长。
    pub(super) fn step_crews(&mut self) -> Result<()> {
        self.hold_crew_sites()?;
        if self.wildlife.crews.works.is_empty() {
            return Ok(());
        }
        let ground = self.crew_ground()?;
        let depot_block = self.block_table.id(DEPOT_BLOCK);
        let players: Vec<PlayerId> = self.wildlife.crews.works.keys().copied().collect();
        for player in players {
            let works = &mut self.wildlife.crews.works;
            let mut work = works.remove(&player).context("crew work")?;
            let done = self.step_crew(player, &mut work, &ground, depot_block);
            if work.crew.home().is_some() || work.build.is_some() {
                self.wildlife.show_units(&mut work.units, &work.crew);
                self.wildlife.crews.works.insert(player, work);
            } else {
                self.wildlife.recall_units(&mut work.units);
            }
            done?;
        }
        Ok(())
    }

    fn step_crew(
        &mut self,
        player: PlayerId,
        work: &mut Work,
        ground: &Ground,
        depot_block: Option<BlockId>,
    ) -> Result<()> {
        if let Some((depot, bytes)) = work.saved.take() {
            work.build = Build::revive(depot, &bytes, ground);
        }
        // 挖填用着别的工程仓时，搭建等它收工。
        if let Some(build) = &work.build {
            if work.crew.home().is_none() {
                work.crew.order(build.depot, Vec::new());
            }
            work.crew.set_standby(work.crew.home() == Some(build.depot));
        }
        let Some(depot) = work.crew.home() else {
            return Ok(());
        };
        // 工程仓所在区块没加载就原地等。
        let Some(now) = self.block_at(depot) else {
            return Ok(());
        };
        if Some(now) != depot_block || !self.may_use_depot(player, depot) {
            work.crew.cancel();
            work.build = work.build.take().filter(|b| b.depot != depot);
            self.chat
                .tell(player, "工程仓不在了或不再归你使用，工程单位已收工".into())?;
            return Ok(());
        }
        let ms = self.world.tick_ms();
        if let Some(core) = self.players.core(player) {
            work.creative = core.mode == Mode::Creative;
        }
        let material = work.material.as_deref();
        let stock = Stock {
            depot,
            material: material.and_then(|n| self.block_table.id(n)),
            free: work.creative,
        };
        let build = work.build.as_mut().filter(|b| b.depot == depot);
        let mut yard = Yard::new(self, player, stock, ground, build);
        let done = work.crew.advance(ms, &mut yard);
        yard.finish()?;
        if work.build.as_ref().is_some_and(|b| b.remaining() == 0) {
            work.build = None;
            work.crew.set_standby(false);
            self.chat.tell(player, "搭建完成".into())?;
        }
        let stall = work.crew.take_new_stall();
        let short = work.build.as_ref().map_or(Vec::new(), Build::missing);
        if stall == Some(Stall::NoMaterial) && !short.is_empty() {
            let text = format!(
                "缺料暂停：{}。补进工程仓、附近箱子或库网后自动继续",
                self.name_list(&short)
            );
            self.chat.tell(player, text)?;
            return Ok(());
        }
        let text = match stall {
            Some(Stall::NoMaterial) => "工程仓里没有填方材料，工程单位在等料",
            Some(Stall::DepotFull) => "工程仓满了，工程单位在等空位",
            None if done => "工程单位已完工",
            None => return Ok(()),
        };
        self.chat.tell(player, text.into())?;
        Ok(())
    }

    /// 前几种材料的名称与数量。
    fn name_list(&self, short: &[(BlockId, u32)]) -> String {
        let items = self.players.registry();
        let name = |b: BlockId| {
            let block = self.block_names.get(b.0 as usize)?;
            let item = mw_sandbox::mapping::item_for_block(items, block)?;
            Some(items.get(items.id(&item)?).name.clone())
        };
        let text = |&(b, n): &(BlockId, u32)| format!("{}×{n}", name(b).unwrap_or_default());
        short.iter().take(3).map(text).collect::<Vec<_>>().join(" ")
    }
}
