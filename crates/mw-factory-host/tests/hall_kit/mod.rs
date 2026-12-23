//! 整厂测试的公共部分：单机与服务端共用的 `FactoryState`，加一块空地。
#![allow(dead_code)]

use mw_factory_host::FactoryState;
use mw_machine::{machine_bodies::hulls, Machine};
use mw_mod_logistics::site::Containers;
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeSet;

/// 载具部件和整车由玩法包声明，这里照同样的键补上。
fn vehicle_items() -> String {
    let parts = ["core", "engine", "wheel", "propeller", "fin"].map(|p| format!("vehicle_{p}"));
    let kits = mw_vehicle_plan::PLANS.map(mw_vehicle_plan::item_of);
    let one = |k| format!(r#"{{"key": "{k}", "name": "{k}", "category": "device"}}"#);
    let items: Vec<_> = parts.into_iter().chain(kits).map(one).collect();
    format!(r#"{{"items": [{}]}}"#, items.join(","))
}

pub struct Hall {
    pub reg: Registry,
    pub world: World,
    pub state: FactoryState,
    pub chests: Containers,
    pub now: u64,
}

impl Hall {
    pub fn open(store: Option<&mut DirStore>) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        mw_content::steelworks_items::register_steelworks_blocks(&mut reg).unwrap();
        mw_content::press_line_items::register_press_line_blocks(&mut reg).unwrap();
        mw_content::copperworks_items::register_copperworks_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        // 大车间图纸上的装饰方块由建筑和库网的玩法包登记，这里照名字补上。
        let drawn = mw_factory_host::HALL_PRINTS.iter().flat_map(|p| p.layout());
        for name in drawn.map(|(_, name)| name).collect::<BTreeSet<_>>() {
            let full = format!("base:{name}");
            if !name.contains(':') && reg.lookup(&full).is_none() {
                reg.register(mw_world::BlockDef::solid(&full, 0)).unwrap();
            }
        }
        let (items, recipes) = mw_content::default_items_with(&vehicle_items()).unwrap();
        let (state, now) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
        let mut world = World::new();
        let columns = (0..4).flat_map(|x| (0..7).map(move |z| (x, z)));
        for (x, z) in columns {
            for y in 0..3 {
                world.insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
            }
        }
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
            now,
        }
    }

    pub fn put(&mut self, at: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at, id);
    }

    /// 从 (3,2,3) 起朝北排开这些设备，左右各空一格，排到 x=44 就另起一行；返回占到的最远一格。
    /// 用 `+` 连着写的几块紧挨着放，拼成一台。
    pub fn line_up(&mut self, devices: &[&str]) -> BlockPos {
        let (mut x, mut z, mut deep) = (3, 3, 0);
        let mut far = BlockPos::new(0, 0, 0);
        for row in devices {
            let find = |b: &str| hulls().iter().find(|h| h.block == b).unwrap();
            let pieces: Vec<_> = row.split('+').map(find).collect();
            let wide: i32 = pieces.iter().map(|h| h.size[0]).sum();
            if x + wide > 45 {
                (x, z, deep) = (3, z + deep + 2, 0);
            }
            for hull in pieces {
                let [w, h, d] = hull.size;
                self.put(BlockPos::new(x + hull.home()[0], 2, z), hull.block);
                far = BlockPos::new(far.x.max(x + w - 1), far.y.max(1 + h), far.z.max(z + d - 1));
                (x, deep) = (x + w, deep.max(d));
            }
            x += 1;
        }
        far
    }

    /// 从 (1,1,1) 到 `far` 围一个盒子，外壳按坐标轮着用 `walls`。
    pub fn shell(&mut self, far: BlockPos, walls: &[&str]) {
        for x in 1..=far.x {
            for y in 1..=far.y {
                for z in 1..=far.z {
                    let edge = |v, end| v == 1 || v == end;
                    if edge(x, far.x) || edge(y, far.y) || edge(z, far.z) {
                        let wall = walls[(x + y + z) as usize % walls.len()];
                        self.put(BlockPos::new(x, y, z), wall);
                    }
                }
            }
        }
    }

    pub fn flush(&mut self) {
        let mut events = self.world.drain_events();
        // 整机只放主格，其余格子照游戏里的规则补上。
        let fallen = mw_world::body::mend(&mut self.world, &self.reg, &events);
        assert!(fallen.is_empty(), "{fallen:?}");
        events.extend(self.world.drain_events());
        let back = self.state.on_events(&self.world, &events, &mut self.chests);
        assert!(back.is_empty(), "{back:?}");
    }

    pub fn item(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    pub fn run(&mut self, ms: u64) {
        for _ in 0..ms / 50 {
            self.flush();
            self.state.advance(50).unwrap();
            self.now += 50;
        }
    }

    /// 某个出料口里有几件。
    pub fn output(&self, at: BlockPos, key: &str) -> u32 {
        let id = self.item(key);
        let read = |m: &Machine| m.output.count(id);
        self.state.industry.read_machine(at, read).unwrap()
    }
}
