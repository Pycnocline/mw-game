//! 工业状态里的管线：世界事件触发重建，货物随工厂时钟搬运。

use crate::industry::Industry;
use mw_machine::Dropped;
use mw_mod_logistics::site::Conduits;
use mw_mod_logistics::site::Containers;
use mw_mod_logistics::site::FilterError;
use mw_mod_logistics::site::FluidPipes;
use mw_mod_logistics::site::Moves;
use mw_mod_logistics::site::Pipes;
use mw_mod_logistics::site::ENTRY_SLOT;
use mw_mod_logistics::site::{ChestAccess, Tanks};
use mw_world::{BlockPos, World, WorldEvent};
use std::collections::BTreeSet;

impl Industry {
    /// 处理本帧的世界事件和标签变化，必要时重建管线。必须在 [`Industry::apply`] 之后调用，
    /// 这样新放下的机器已经有编号。返回退不回源机器的在途货物，交给玩家背包。
    pub fn run_pipes(
        &mut self,
        world: &World,
        conduits: &mut Conduits,
        containers: &mut Containers,
        events: &[WorldEvent],
    ) -> Vec<Dropped> {
        self.pipes.note(world, conduits, events);
        self.fluid_pipes.note(world, conduits, events);
        if let Some(scope) = conduits.take_changes() {
            self.pipes.mark(&scope);
            self.fluid_pipes.mark(&scope);
        }
        self.pipes.sync_drivers(&mut self.shop.factory);
        self.covers.note(events);
        self.covers.rebuild(world, &self.shop.factory, containers);
        self.covers
            .rebuild_tanks(world, &self.shop.factory, containers.tanks());
        self.run_inline(world, containers, events);
        let belts = self.run_conveyor(world, containers, events);
        let mut back = self
            .pipes
            .rebuild(world, conduits, &self.shop.factory, containers);
        back.extend(belts);
        self.buffers
            .refresh(world, events, &self.shop.factory, containers);
        back.extend(
            self.fluid_pipes
                .rebuild(world, conduits, &self.shop.factory, containers),
        );
        back.extend(self.run_controllers(world, containers, events));
        back
    }

    /// 使用底座箱子与独立储罐重建管线，返回需要落地的在途货物。
    pub fn run_pipes_with_chests(
        &mut self,
        world: &World,
        conduits: &mut Conduits,
        chests: &mut impl ChestAccess,
        tanks: &mut Tanks,
        events: &[WorldEvent],
    ) -> Vec<Dropped> {
        self.pipes.note(world, conduits, events);
        self.fluid_pipes.note(world, conduits, events);
        if let Some(scope) = conduits.take_changes() {
            self.pipes.mark(&scope);
            self.fluid_pipes.mark(&scope);
        }
        self.pipes.sync_drivers(&mut self.shop.factory);
        self.covers.note(events);
        self.covers.rebuild(world, &self.shop.factory, chests);
        self.covers.rebuild_tanks(world, &self.shop.factory, tanks);
        self.run_inline(world, chests, events);
        let belts = self.run_conveyor(world, chests, events);
        let mut back = self
            .pipes
            .rebuild_with_chests(world, conduits, &self.shop.factory, chests);
        back.extend(belts);
        self.buffers
            .refresh(world, events, &self.shop.factory, chests);
        back.extend(self.fluid_pipes.rebuild_with_tanks(
            world,
            conduits,
            &self.shop.factory,
            tanks,
        ));
        back.extend(self.run_controllers(world, chests, events));
        back
    }

    /// 一帧的世界事件：先让机器入账，再重建管线，两边的还物合在一起返回。
    pub fn apply_with_pipes(
        &mut self,
        world: &World,
        conduits: &mut Conduits,
        containers: &mut Containers,
        events: &[WorldEvent],
    ) -> Vec<Dropped> {
        let mut drops = self.apply(world, events);
        drops.extend(self.run_pipes(world, conduits, containers, events));
        drops
    }

    /// 管子搬家，货和设置跟着走，约定见 [`Pipes::haul`]。
    pub fn haul_pipes(&mut self, moves: &Moves, conduits: &mut Conduits) {
        conduits.haul(moves);
        conduits.keep_ways(self.pipes.haul(moves));
        conduits.keep_ways(self.fluid_pipes.haul(moves));
    }

    /// 管子搬家时要带上的位置。
    pub fn pipe_spots(&self) -> BTreeSet<BlockPos> {
        let mut out = self.pipes.haul_spots();
        out.extend(self.fluid_pipes.haul_spots());
        out
    }

    /// 流体管状态，测试和界面读。
    pub fn fluid_pipes(&self) -> &FluidPipes {
        &self.fluid_pipes
    }

    /// 管里所有在途货现在的位置，画面读。
    pub fn pipe_cargo(&self) -> Vec<mw_mod_logistics::site::CargoPlace> {
        let now = self.shop.factory.plant.now_ms();
        let mut cargo = self.pipes.cargo_places(now);
        cargo.extend(self.conveyor.cargo_places(now));
        cargo
    }

    /// 管线状态，测试和界面读。
    pub fn pipes(&self) -> &Pipes {
        &self.pipes
    }

    /// 设一格物品管的入口白名单（物品用登记键，带 `base:` 前缀也认）。空名单清除过滤。
    /// 单机与服务端共用这一个入口，规则只在这里写一次。
    pub fn set_pipe_filter(&mut self, cell: BlockPos, items: &[&str]) -> Result<(), FilterError> {
        let ids = items
            .iter()
            .map(|n| {
                let key = n.strip_prefix("base:").unwrap_or(n);
                self.items().id(key).map(|i| i.0)
            })
            .collect::<Option<Vec<u32>>>()
            .ok_or(FilterError::UnknownItem)?;
        self.pipes.set_filter(cell, &ids)
    }

    /// 设一格限量管的每种物品上限，0 清除。
    pub fn set_pipe_limit(&mut self, cell: BlockPos, cap: u32) -> Result<(), FilterError> {
        self.pipes.set_limit(cell, cap)
    }

    /// 一格限量管上的上限。
    pub fn pipe_limit(&self, cell: BlockPos) -> Option<u32> {
        self.pipes.limit_at(cell)
    }

    /// 一格物品管上手动设的入口白名单，物品用登记键。按规则卡片设的返回空，规则原文见
    /// [`Industry::config_of`]。
    pub fn pipe_filter(&self, cell: BlockPos) -> Vec<String> {
        if self.pipes.rule_at(cell, ENTRY_SLOT).is_some() {
            return Vec::new();
        }
        let items = self.items();
        self.pipes
            .filter_at(cell)
            .iter()
            .map(|&i| items.get(mw_items::ItemId(i)).key.clone())
            .collect()
    }
}
