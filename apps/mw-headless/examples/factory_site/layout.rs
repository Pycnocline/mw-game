//! 成排的真实方块：电缆沿 x 铺开，光伏板在上方，机器与电池在下方。每八排由支路并成一片电网。
use mw_machine::register_machine_blocks;
use mw_mod_machine::Workshop;
use mw_mod_power::site;
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, Registry, World, WorldEvent, AIR};
use std::collections::BTreeSet;

/// 每排电缆格数。
pub(crate) const ROW: usize = 200;
const ROWS_PER_ISLAND: usize = 8;
const Y: i32 = 8;

/// 场景用到的方块编号。
#[derive(Clone, Copy)]
pub(crate) struct Ids {
    pub(crate) cable: BlockId,
    pub(crate) panel: BlockId,
    machine: BlockId,
    battery: BlockId,
}

/// 世界、工场与未交给工场的事件。
pub(crate) struct Site {
    pub(crate) world: World,
    pub(crate) shop: Workshop,
    pub(crate) ids: Ids,
    pub(crate) rows: usize,
}

/// 第 `row` 排第 `x` 格电缆。
pub(crate) fn cable(row: usize, x: usize) -> BlockPos {
    BlockPos::new(x as i32, Y, row as i32 * 3)
}

impl Site {
    /// 铺好全部方块但不接线，返回按机器、电力、电缆次序排列的登记事件（与读档一致）。
    pub(crate) fn world(cables: usize) -> (Self, Vec<WorldEvent>) {
        let mut reg = Registry::new();
        register_machine_blocks(&mut reg).unwrap();
        let id = |n: &str| reg.lookup(n).unwrap();
        let ids = Ids {
            cable: id("base:cable"),
            panel: id("base:solar_panel_t1"),
            machine: id("base:crusher"),
            battery: id("base:battery"),
        };
        let shop = Workshop::new(&reg).unwrap();
        let rows = cables.div_ceil(ROW);
        let (mut machines, mut power, mut wires) = (vec![], vec![], vec![]);
        for row in 0..rows {
            for x in 0..ROW {
                let p = cable(row, x);
                wires.push((p, ids.cable));
                if x % 10 == 5 {
                    power.push((p.offset([0, 1, 0]), ids.panel));
                }
                if x % 40 == 20 {
                    machines.push((p.offset([0, -1, 0]), ids.machine));
                }
                if x == 30 {
                    power.push((p.offset([0, -1, 0]), ids.battery));
                }
            }
            if row % ROWS_PER_ISLAND + 1 < ROWS_PER_ISLAND && row + 1 < rows {
                for dz in 1..3 {
                    wires.push((cable(row, 0).offset([0, 0, dz]), ids.cable));
                }
            }
        }
        wires.sort_unstable();
        let mut world = World::new();
        let mut events = Vec::new();
        for (pos, block) in machines.into_iter().chain(power).chain(wires) {
            if !world.is_loaded(pos.chunk()) {
                world.insert_chunk(pos.chunk(), Chunk::default());
            }
            world.set_block(pos, block);
            events.push(WorldEvent::BlockChanged {
                pos,
                old: AIR,
                new: block,
            });
        }
        world.drain_events();
        world.take_dirty();
        let site = Self {
            world,
            shop,
            ids,
            rows,
        };
        (site, events)
    }

    /// 读档：一次登记全部常驻位置。
    pub(crate) fn install(&mut self, events: &[WorldEvent]) {
        self.shop.factory.on_events(&World::new(), events);
        // 首次实际装载地形，读回天空遮挡。
        self.settle();
    }

    /// 把世界积累的事件交给工场。
    pub(crate) fn settle(&mut self) {
        let events = self.world.drain_events();
        site::apply(&mut self.shop.factory, &self.world, &events);
        self.world.take_dirty();
    }

    /// 只装入地形的流式加载。`edit` 在离线期间改动区块。
    pub(crate) fn reload(&mut self, at: BlockPos, edit: impl FnOnce(&mut Chunk)) {
        let c = at.chunk();
        let mut chunk = self.world.remove_chunk(c).unwrap();
        self.settle();
        edit(&mut chunk);
        self.world.insert_chunk(c, chunk);
    }

    /// 工场全部可观察状态的摘要，前后版本应一致。
    pub(crate) fn digest(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let f = &self.shop.factory;
        let spec = f.plant.grid().spec();
        format!(
            "{:?}{:?}{:?}{:?}",
            spec.nodes, spec.links, spec.sources, spec.stores
        )
        .hash(&mut h);
        format!("{:?}", f.plant.flows()).hash(&mut h);
        f.power
            .energy_levels(f.plant.grid())
            .iter()
            .for_each(|v| v.hash(&mut h));
        for pos in f.machines.positions().into_iter().collect::<BTreeSet<_>>() {
            let id = f.machines.machine_at(pos).unwrap();
            format!("{:?}", f.plant.machine_state(id)).hash(&mut h);
        }
        h.finish()
    }
}
