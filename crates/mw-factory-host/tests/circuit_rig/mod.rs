//! 电路与工厂一起推进的最小世界：发电机、电缆、粉碎机、箱子一排。
#![allow(dead_code)]

use mw_circuit::{Cell, Look, Piece, Site, Switch};
use mw_factory_host::FactoryState;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::{Block, MachineView, Status};
use mw_mod_factory::{cover_item, CoverWant};
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

pub const GENERATOR: BlockPos = BlockPos::new(2, 4, 8);
pub const CABLE: BlockPos = BlockPos::new(3, 4, 8);
pub const CRUSHER: BlockPos = BlockPos::new(4, 4, 8);
pub const CHEST: BlockPos = BlockPos::new(5, 4, 8);
pub const TOP: u8 = 2;
/// 连到粉碎机顶面的线，另一头是拉杆。
pub const LEVER: Cell = [4, 5, 11];
/// 箱子顶上的灯，隔着一格蓝线。
pub const LAMP: Cell = [5, 6, 8];

pub struct Rig {
    pub world: World,
    pub factory: FactoryState,
    pub chests: Containers,
    pub circuit: Site,
    pub now: u64,
    /// 先推进工厂还是先推进电路，不该影响结果。
    pub factory_first: bool,
}

impl Rig {
    pub fn open() -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (factory, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        for (p, name) in [
            (GENERATOR, "generator"),
            (CABLE, "cable"),
            (CRUSHER, "crusher"),
            (CHEST, "chest"),
        ] {
            world.set_block(p, reg.lookup(&format!("base:{name}")).unwrap());
        }
        let mut rig = Self {
            world,
            factory,
            chests: Containers::new(&reg, 64),
            circuit: Site::new(),
            now: 0,
            factory_first: false,
        };
        rig.feed();
        rig.factory.join_circuit(&mut rig.circuit, 0);
        rig.circuit.advance(0, &[]);
        assert_eq!(rig.factory.industry.add_fuel(GENERATOR, "coal", 64), 64);
        rig.insert(CRUSHER, 64);
        rig
    }

    pub fn ore(&self) -> u32 {
        self.factory.industry.items().id("copper_ore").unwrap().0
    }

    pub fn insert(&mut self, machine: BlockPos, n: u32) {
        let ore = self.ore();
        let ind = &mut self.factory.industry;
        ind.with_machine(machine, |m| m.input.insert(ore, n))
            .unwrap();
    }

    pub fn fill_chest(&mut self, count: u32) {
        let item = self.ore();
        let chest = self.chests.chest_at(&self.world, CHEST).unwrap();
        assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
    }

    pub fn feed(&mut self) {
        let events = self.world.drain_events();
        self.factory
            .on_events(&self.world, &events, &mut self.chests);
    }

    pub fn cover(&mut self, at: BlockPos, face: u8, want: Option<CoverWant<'_>>) {
        let spec = cover_item(face, want.as_ref());
        self.factory.industry.configure(at, &spec).unwrap();
        self.feed();
        // 当场登记，与之后每步推进多长无关。
        self.factory.take_circuit_links().apply(&mut self.circuit);
    }

    pub fn part(&mut self, cell: Cell, piece: Piece) {
        self.circuit.edit(cell, Some(piece));
    }

    pub fn step(&mut self, dt: u64) {
        self.now += dt;
        if self.factory_first {
            self.run_factory(dt);
        }
        let out = self.circuit.advance(self.now, &[]);
        self.factory.feed_circuit(&out.ports);
        for (cell, piece) in out.writes {
            self.circuit.edit(cell, Some(piece));
        }
        if !self.factory_first {
            self.run_factory(dt);
        }
    }

    pub fn run_factory(&mut self, dt: u64) {
        self.factory.advance(dt).unwrap();
        self.feed();
        self.factory.take_circuit_links().apply(&mut self.circuit);
    }

    pub fn run(&mut self, step: u64, total: u64) {
        let end = self.now + total;
        while self.now < end {
            self.step(step.min(end - self.now));
        }
    }

    pub fn status(&self) -> Status {
        let ind = &self.factory.industry;
        ind.read_machine(CRUSHER, |m| m.status()).unwrap()
    }

    pub fn stopped(&self) -> bool {
        self.status() == Status::Idle(Block::Switched)
    }

    pub fn work(&mut self) -> (u32, Vec<u64>) {
        let dust = self.factory.industry.items().id("copper_dust").unwrap().0;
        let ind = &mut self.factory.industry;
        ind.with_machine(CRUSHER, |m| {
            let left = m.batches().iter().map(|b| b.progress_ms).collect();
            (m.output.count(dust), left)
        })
        .unwrap()
    }

    pub fn lever_line(&mut self) {
        for z in 8..11 {
            self.part([4, 5, z], Piece::Wire(0));
        }
        self.lever(false);
    }

    pub fn lever(&mut self, on: bool) {
        self.part(LEVER, Piece::Switch(Switch::Lever, on));
    }

    pub fn lamp_line(&mut self) {
        self.part([5, 5, 8], Piece::Wire(1));
        self.part(LAMP, Piece::Lamp(Look::Off));
    }
}
