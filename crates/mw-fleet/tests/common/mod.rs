//! 测试共用：一块草地、一辆小车和内存存储。
#![allow(dead_code)]
use mw_fleet::{Catalog, Fleet, Heading, Outcome, SpaceKey, Spaces, Stop, Stuck, Tune};
use mw_save::{SaveError, StateStore};
use mw_world::{
    BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, HarvestReq, Registry, StateKind,
    ToolKind, World, AIR,
};
use std::collections::BTreeMap;

/// 地面最上一层。
pub const FLOOR: i32 = 3;
/// 小车核心放哪。
pub const CAR: BlockPos = BlockPos {
    x: 5,
    y: FLOOR + 2,
    z: 5,
};
/// 世界半边长，区块。
const WIDE: i32 = 6;

pub struct Yard {
    pub registry: Registry,
    pub catalog: Catalog,
    pub world: World,
    pub spaces: Spaces,
    pub fleet: Fleet,
    pub ms: u64,
}

pub fn fleet() -> Fleet {
    Fleet::new(Tune::default())
}

fn registry() -> Registry {
    let mut r = Registry::new();
    let tool = |kind| Some(HarvestReq { kind, min_tier: 0 });
    for (name, harvest) in [
        ("base:grass", tool(ToolKind::Shovel)),
        ("base:stone", tool(ToolKind::Pickaxe)),
        ("base:planks", tool(ToolKind::Axe)),
        ("base:chest", tool(ToolKind::Axe)),
        ("base:vehicle_core", None),
        ("base:vehicle_wheel", None),
        ("base:vehicle_engine", None),
        ("base:vehicle_envelope", None),
        ("base:vehicle_propeller", None),
        ("base:vehicle_fin", None),
        ("base:vehicle_burner", None),
        ("base:vehicle_wing", None),
        ("base:vehicle_rotor", None),
        ("base:vehicle_gyro", None),
        ("base:iron_block", tool(ToolKind::Pickaxe)),
        ("base:copper_block", tool(ToolKind::Pickaxe)),
    ] {
        let mut d = BlockDef::solid(name, 0);
        d.harvest = harvest;
        r.register(d).unwrap();
    }
    let stairs = BlockDef::solid("base:stairs", 0);
    r.register_stateful(stairs, StateKind::Facing4).unwrap();
    let mut glass = BlockDef::solid("base:glass", 0);
    glass.translucent = true;
    r.register(glass).unwrap();
    let mut torch = BlockDef::solid("base:torch", 0);
    (torch.solid, torch.needs_support) = (false, true);
    r.register(torch).unwrap();
    let mut water = BlockDef::solid("base:water", 0);
    (water.solid, water.liquid) = (false, true);
    r.register(water).unwrap();
    r
}

impl Yard {
    pub fn new() -> Self {
        let registry = registry();
        let id = |n: &str| registry.lookup(n).unwrap();
        let ground = [id("base:grass"), id("base:stone")];
        let catalog = Catalog::read(&registry, registry.len(), |b| ground.contains(&b));
        let mut world = World::new();
        for x in -WIDE..WIDE {
            for z in -WIDE..WIDE {
                for y in -1..3 {
                    let mut c = Chunk::filled(AIR);
                    for i in 0..16 * 16 * 16 {
                        let at = [i % 16, i / 16 % 16, i / 256];
                        if y * 16 + at[1] <= FLOOR {
                            let p = BlockPos::new(at[0], at[1], at[2]);
                            c.set(p.local(), ground[0]);
                        }
                    }
                    world.insert_chunk(ChunkPos::new(x, y, z), c);
                }
            }
        }
        world.drain_events();
        Self {
            registry,
            catalog,
            world,
            spaces: Spaces::new(),
            fleet: fleet(),
            ms: 10_000,
        }
    }

    pub fn id(&self, name: &str) -> BlockId {
        self.registry.lookup(name).unwrap()
    }

    pub fn block(&self, x: i32, y: i32, z: i32) -> BlockId {
        self.world.block_or_air(BlockPos::new(x, y, z))
    }

    pub fn set(&mut self, at: BlockPos, id: BlockId) {
        self.world.set_block(at, id);
        self.fleet.ground_changed(at);
    }

    /// 在 `core` 周围拼一辆小车：五乘五的木板车身，四角下面是轮子，核心旁边两台发动机。
    pub fn car(&mut self, core: BlockPos) -> BlockPos {
        let [planks, wheel, engine, middle] = [
            "base:planks",
            "base:vehicle_wheel",
            "base:vehicle_engine",
            "base:vehicle_core",
        ]
        .map(|n| self.id(n));
        for x in -2i32..=2 {
            for z in -2i32..=2 {
                let block = match (x.abs(), z.abs()) {
                    (0, 0) => middle,
                    (1, 0) => engine,
                    _ => planks,
                };
                self.set(core.offset([x, 0, z]), block);
                if (x.abs(), z.abs()) == (2, 2) {
                    self.set(core.offset([x, -1, z]), wheel);
                }
            }
        }
        core
    }

    /// 世界里有多少格不是地面、水和空气。
    pub fn count(&self) -> usize {
        let skip = ["base:grass", "base:stone", "base:water"].map(|n| self.id(n));
        self.world
            .loaded()
            .filter_map(|p| self.world.chunk(p))
            .flat_map(|c| c.iter())
            .filter(|(_, b)| *b != AIR && !skip.contains(b))
            .count()
    }

    pub fn launch(&mut self, core: BlockPos, heading: Heading) -> Result<SpaceKey, Stop> {
        let chest = self.id("base:chest");
        self.fleet
            .launch(
                &mut self.world,
                &mut self.spaces,
                &self.catalog,
                (core, heading),
                &|_, b| b == chest,
            )
            .map(|(key, _)| key)
    }

    pub fn park(&mut self, key: SpaceKey) -> Result<BlockPos, Stuck> {
        let water = self.id("base:water");
        let free = |b| b == AIR || b == water;
        self.fleet
            .park(&mut self.world, &mut self.spaces, &self.catalog, key, &free)
            .map(|p| p.core)
    }

    /// 把停稳的残骸放回世界，返回拆成掉落物的格数。
    pub fn wrecks(&mut self) -> usize {
        let free = |b| b == AIR;
        self.fleet
            .clear_wrecks(&mut self.world, &mut self.spaces, &self.catalog, &free)
            .lost
            .len()
    }

    /// 按 20 毫秒一帧推进。
    pub fn run(&mut self, seconds: f32) -> Outcome {
        let mut all = Outcome::default();
        for _ in 0..(seconds * 50.0).round() as u32 {
            self.ms += 20;
            let o = self
                .fleet
                .step(&self.world, &mut self.spaces, &self.catalog, self.ms);
            all.lost.extend(o.lost);
            all.ground.extend(o.ground);
            all.gone.extend(o.gone);
            all.split.extend(o.split);
        }
        all
    }
}

#[derive(Default)]
pub struct Shelf(BTreeMap<String, Vec<u8>>);

impl StateStore for Shelf {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.into(), bytes.to_vec());
        Ok(())
    }
    fn remove_state(&mut self, domain: &str) -> Result<(), SaveError> {
        self.0.remove(domain);
        Ok(())
    }
}
