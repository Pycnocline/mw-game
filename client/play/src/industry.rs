//! 世界里的机器：方块放下就有机器，拆掉就还回物品，每帧随游戏时间运转。
//!
//! 本模块只连接世界和 [`Factory`]。机器界面、背包和存档各有自己的包，
//! 通过 [`Industry::with_machine`] 与 [`Dropped`] 这两个小接口交换数据。

use crate::fluid_pipes::FluidPipes;
use crate::pipes::Pipes;
use crate::wells::Wells;
use mw_content::Content;
use mw_items::{builtin, ItemRegistry, RecipeRegistry};
use mw_machine::{Dropped, Factory, Machine, Plant};
use mw_power::{GreedyAllocator, Grid, GridSpec};
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, World, WorldEvent, CHUNK_SIZE,
};
use std::cell::RefCell;
use std::rc::Rc;

/// 一个机器一次最多自动排的批数。
const AUTO_BATCHES: u64 = 1_000;

pub struct Industry {
    pub(crate) factory: Factory,
    content: Content,
    /// 化工第一步：抽水机、电解槽、蒸馏釜。
    chem: Content,
    pub(crate) items: ItemRegistry,
    /// 游戏时间，毫秒。只按帧时间累加，不读墙钟。
    ms: u64,
    carry: f64,
    /// 地下流体田的账本，接在来源配方的闸门上；`with_wells` 之前没有。
    pub(crate) wells: Option<Rc<RefCell<Wells>>>,
    pub(crate) pipes: Pipes,
    pub(crate) fluid_pipes: FluidPipes,
}

impl Industry {
    pub fn new(blocks: &dyn BlockRegistry) -> Result<Self, String> {
        let (items, recipes): (ItemRegistry, RecipeRegistry) =
            builtin().map_err(|e| format!("物品表：{e:?}"))?;
        let content = Content::load(&items, &recipes, blocks).map_err(|e| e.0)?;
        let mut factory = Factory::new(Plant::new(
            Grid::new(GridSpec::default()),
            Box::new(GreedyAllocator),
        ));
        let chem = Content::load_chem(&items, &recipes, blocks).map_err(|e| e.0)?;
        content.install(&mut factory);
        chem.install(&mut factory);
        let pipes = Pipes::new(&mut factory, items.len());
        let fluid_pipes = FluidPipes::new(&mut factory);
        Ok(Self {
            factory,
            content,
            chem,
            items,
            ms: 0,
            carry: 0.0,
            wells: None,
            pipes,
            fluid_pipes,
        })
    }

    /// 让来源配方（抽水机）按这个种子的地下流体田出产，而不是无限供应。
    pub fn with_wells(mut self, seed: i64) -> Self {
        let names = ["water", "crude_oil", "light_gas"]
            .into_iter()
            .filter_map(|k| self.chem.fluid_id(k).map(|id| (id, k.to_string())))
            .collect();
        let wells = Rc::new(RefCell::new(Wells::new(seed, names)));
        self.factory.set_gate(wells.clone());
        self.wells = Some(wells);
        self
    }

    pub fn items(&self) -> &ItemRegistry {
        &self.items
    }

    /// 流体编号对应的键，例如 `water`。
    pub fn fluid_key(&self, id: u32) -> Option<&str> {
        self.content
            .fluid_key(id)
            .or_else(|| self.chem.fluid_key(id))
    }

    pub fn now_ms(&self) -> u64 {
        self.ms
    }

    /// 世界事件交给工厂：新机器入账，拆掉的机器还出库存。
    ///
    /// 区块加载（读档、重新进入视野）时，里面已有的机器和发电设备当作刚放下，
    /// 但位置上已经有的不重复建档，区块卸载时机器照常留在工厂里。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let mut all = Vec::with_capacity(events.len());
        for event in events {
            all.push(*event);
            if let WorldEvent::ChunkLoaded(c) = *event {
                self.present_in(world, c, &mut all);
            }
        }
        self.factory.on_events(world, &all)
    }

    fn present_in(&self, world: &World, chunk: ChunkPos, out: &mut Vec<WorldEvent>) {
        let o = chunk.origin();
        let f = &self.factory;
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    let pos = o.offset([x, y, z]);
                    let Some(id) = world.block(pos) else { continue };
                    let known = f.machines.machine_at(pos).is_some()
                        || f.power.source_at(pos).is_some()
                        || f.power.store_at(pos).is_some();
                    if !known && (f.machines.is_machine(id) || f.power.is_terminal(id)) {
                        out.push(WorldEvent::BlockChanged {
                            pos,
                            old: BlockId(0),
                            new: id,
                        });
                    }
                }
            }
        }
    }

    /// 推进 `dt` 秒游戏时间。
    pub fn tick(&mut self, world: &World, dt: f32) {
        self.carry += f64::from(dt) * 1000.0;
        let whole = self.carry.floor();
        self.carry -= whole;
        self.ms += whole as u64;
        if let Some(w) = &self.wells {
            w.borrow_mut().advance(whole as u64);
        }
        self.auto_orders(world);
        // 时间只会往前，推进不会失败。
        let _ = self.factory.tick_to(self.ms);
    }

    /// 没有活可干的机器，按库存里有料的第一个配方排单。
    fn auto_orders(&mut self, world: &World) {
        for pos in self.factory.machines.positions() {
            let (Some(id), Some(block)) = (self.factory.machines.machine_at(pos), world.block(pos))
            else {
                continue;
            };
            let mut machine = self.factory.plant.machine_mut(id);
            if machine.remaining_batches() > 0 {
                continue;
            }
            let all = self
                .content
                .recipes_for(block)
                .iter()
                .chain(self.chem.recipes_for(block));
            for recipe in all {
                let items = recipe
                    .inputs
                    .iter()
                    .map(|&(item, k)| u64::from(machine.input.count(item) / k.max(1)));
                let fluids = recipe.fluids.inputs.iter().enumerate().map(|(i, &(f, k))| {
                    match machine.tanks_in.get(i).and_then(|t| t.borrow().contents()) {
                        Some((tf, ml)) if tf == f => u64::from(ml / k.max(1)),
                        _ => 0,
                    }
                });
                // 没有任何输入的配方（抽水机）靠出口空间限制，开单即可。
                let fit = items.chain(fluids).min().unwrap_or(AUTO_BATCHES);
                if fit > 0
                    && machine
                        .set_order(recipe.clone(), fit.min(AUTO_BATCHES), 0)
                        .is_ok()
                {
                    break;
                }
            }
        }
    }

    /// 该位置有机器就借给 `f`，没有则返回 `None`。
    pub fn with_machine<R>(
        &mut self,
        pos: BlockPos,
        f: impl FnOnce(&mut Machine) -> R,
    ) -> Option<R> {
        let id = self.factory.machines.machine_at(pos)?;
        let mut machine = self.factory.plant.machine_mut(id);
        Some(f(&mut machine))
    }

    /// 往位置上的发电机加燃料，`key` 是物品名。返回收下的个数。
    pub fn add_fuel(&mut self, pos: BlockPos, key: &str, n: u32) -> u32 {
        let Some(item) = self.items.id(key) else {
            return 0;
        };
        let f = &mut self.factory;
        f.power.insert_fuel(f.plant.grid_mut(), pos, item.0, n)
    }

    pub fn is_machine(&self, pos: BlockPos) -> bool {
        self.factory.machines.machine_at(pos).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{register_machine_blocks, Chunk, ChunkPos, Registry, AIR};

    fn world_with(reg: &Registry, put: &[(i32, &str)]) -> (World, Vec<WorldEvent>) {
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        for &(x, name) in put {
            world.set_block(BlockPos::new(x, 1, 1), reg.lookup(name).unwrap());
        }
        let events = world.drain_events();
        (world, events)
    }

    fn at(x: i32) -> BlockPos {
        BlockPos::new(x, 1, 1)
    }

    #[test]
    fn placed_machines_run_on_game_time_and_breaking_returns_items() {
        let mut reg = Registry::new();
        register_machine_blocks(&mut reg).unwrap();
        let mut ind = Industry::new(&reg).unwrap();
        let ore = ind.items().id("copper_ore").unwrap().0;
        let dust = ind.items().id("copper_dust").unwrap().0;
        let (mut world, events) = world_with(
            &reg,
            &[
                (0, "base:generator"),
                (1, "base:cable"),
                (2, "base:crusher"),
            ],
        );
        assert!(ind.apply(&world, &events).is_empty());
        assert!(ind.is_machine(at(2)) && !ind.is_machine(at(0)));
        assert!(ind.add_fuel(at(0), "coal", 5) > 0);
        ind.with_machine(at(2), |m| m.input.insert(ore, 4)).unwrap();
        for _ in 0..200 {
            ind.tick(&world, 0.1);
        }
        let made = ind.with_machine(at(2), |m| m.output.count(dust)).unwrap();
        assert_eq!(made, 6, "两批，每批 2 矿出 3 粉");
        // 拆掉后，成品原样还出，不会消失。
        world.set_block(at(2), AIR);
        let events = world.drain_events();
        let drops = ind.apply(&world, &events);
        let back: u32 = drops
            .iter()
            .flat_map(|d| &d.items)
            .filter(|i| i.0 == dust)
            .map(|i| i.1)
            .sum();
        assert_eq!(back, 6);
        assert!(!ind.is_machine(at(2)));
    }

    #[test]
    fn machines_already_in_a_loaded_chunk_get_entries_once() {
        let mut reg = Registry::new();
        register_machine_blocks(&mut reg).unwrap();
        let mut ind = Industry::new(&reg).unwrap();
        let mut world = World::new();
        let mut chunk = Chunk::filled(AIR);
        chunk.set(
            BlockPos::new(2, 1, 1).local(),
            reg.lookup("base:press").unwrap(),
        );
        world.insert_chunk(ChunkPos::new(0, 0, 0), chunk);
        let events = world.drain_events();
        ind.apply(&world, &events);
        assert!(ind.is_machine(at(2)));
        // 同一区块再次进入视野，机器和它的库存还是原来那台。
        let key = ind.items().id("copper_ore").unwrap().0;
        ind.with_machine(at(2), |m| m.input.insert(key, 3)).unwrap();
        ind.apply(&world, &events);
        assert_eq!(ind.with_machine(at(2), |m| m.input.count(key)), Some(3));
    }

    #[test]
    fn game_time_follows_frame_time_not_frame_count() {
        let mut reg = Registry::new();
        register_machine_blocks(&mut reg).unwrap();
        let world = world_with(&reg, &[]).0;
        let (mut a, mut b) = (Industry::new(&reg).unwrap(), Industry::new(&reg).unwrap());
        for _ in 0..600 {
            a.tick(&world, 0.01);
        }
        b.tick(&world, 6.0);
        assert!(a.now_ms().abs_diff(b.now_ms()) <= 1);
    }
}
