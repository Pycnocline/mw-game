//! 迁移前后对照：桌面现场原来直接驱动工厂，现在经运行时的方块电网模块。
//! 同一份操作序列，在相同时刻读出的电量与燃料必须逐项相同，
//! 并且旧存档夹具读回后继续运行，与不间断运行的结果一致。
use mw_content::default_items;
use mw_content::Content;
use mw_machine::{register_machine_blocks, Factory, Plant};
use mw_mod_power::{site, BlockPowerModule, PowerReading, BLOCK_POWER_ID};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, StateStore, World, WorldConfig};
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, Registry, AIR};
use std::collections::BTreeMap;

/// 迁移前的做法：宿主自己持有世界与工厂，按事件接线。
struct Legacy {
    world: mw_world::World,
    reg: Registry,
    factory: Factory,
}

impl Legacy {
    fn new() -> Self {
        let mut reg = Registry::new();
        register_machine_blocks(&mut reg).unwrap();
        let (items, recipes) = default_items().unwrap();
        let mut factory = Factory::new(Plant::new(
            Grid::new(GridSpec::default()),
            Box::new(FlowAllocator),
        ));
        Content::load(&items, &recipes, &reg)
            .unwrap()
            .install(&mut factory);
        Self {
            world: mw_world::World::new(),
            reg,
            factory,
        }
    }

    fn set(&mut self, now: u64, p: BlockPos, name: Option<&str>) {
        self.factory.tick_to(now).unwrap();
        if !self.world.is_loaded(p.chunk()) {
            self.world.insert_chunk(p.chunk(), Chunk::default());
            self.world.drain_events();
        }
        let id = name.map_or(AIR, |n| self.reg.lookup(n).unwrap());
        self.world.set_block(p, id);
        let events = self.world.drain_events();
        site::apply(&mut self.factory, &self.world, &events);
    }

    fn levels(&mut self, now: u64) -> BTreeMap<BlockPos, u64> {
        self.factory.tick_to(now).unwrap();
        self.factory
            .power
            .energy_levels(self.factory.plant.grid())
            .into_iter()
            .collect()
    }
}

fn runtime() -> World {
    let mut m = ModuleSet::new();
    m.add(BlockPowerModule);
    m.build(WorldConfig::default()).unwrap()
}

fn submit(w: &mut World, op: u64, body: &str) {
    let cmd = RawCmd {
        player: 1,
        op,
        target: BLOCK_POWER_ID.into(),
        expected_revision: w.snapshot::<PowerReading>().unwrap().0,
        payload: body.as_bytes().to_vec(),
    };
    w.submit(cmd).unwrap();
}

fn energy(w: &World) -> BTreeMap<BlockPos, u64> {
    w.snapshot::<PowerReading>().unwrap().1.energy.clone()
}

const SETUP: [(i32, &str); 4] = [
    (0, "base:solar_panel_t1"),
    (1, "base:cable"),
    (2, "base:battery"),
    (3, "base:generator"),
];

fn both() -> (Legacy, World) {
    let mut old = Legacy::new();
    let mut new = runtime();
    for (i, (x, name)) in SETUP.into_iter().enumerate() {
        old.set(0, BlockPos::new(coord(x), 0, 0), Some(name));
        submit(&mut new, i as u64 + 1, &format!("place {x} 0 0 {name}"));
    }
    let gen = BlockPos::new(3, 0, 0);
    let (items, _) = default_items().unwrap();
    let coal = items.id("coal").unwrap().0;
    assert_eq!(site::insert_fuel(&mut old.factory, gen, coal, 2), 2);
    submit(&mut new, 5, "fuel 3 0 0 base:coal 2");
    (old, new)
}

#[test]
fn the_same_operations_give_the_same_readings_before_and_after() {
    let (mut old, mut new) = both();
    let mut at = 0;
    for t in [1_000, 20_000, 60_000, 141_000] {
        new.advance(t - at).unwrap();
        at = t;
        assert_eq!(old.levels(t), energy(&new), "t = {t}");
    }
    // Rewire: the cable goes at 141 s; both sides must agree 10 s later.
    old.set(at, BlockPos::new(1, 0, 0), None);
    submit(&mut new, 6, "remove 1 0 0");
    new.advance(10_000).unwrap();
    assert_eq!(old.levels(at + 10_000), energy(&new));
}

#[test]
fn slicing_does_not_change_the_comparison() {
    let (mut old, mut fine) = both();
    for _ in 0..141 {
        fine.advance(1_000).unwrap();
    }
    let (_, mut coarse) = both();
    coarse.advance(141_000).unwrap();
    assert_eq!(energy(&fine), energy(&coarse));
    assert_eq!(old.levels(141_000), energy(&fine));
}

/// A save written before the migration: 39 s of the setup above, version 1.
/// Values are what the pre-migration host produced for the same run.
fn old_save(now: u64, energy: &BTreeMap<BlockPos, u64>) -> Vec<u8> {
    let mut w = mw_runtime::Writer::new();
    w.u64(now).u32(SETUP.len() as u32);
    for (x, name) in SETUP {
        let p = BlockPos::new(coord(x), 0, 0);
        w.pos(p).str(name).u64(energy.get(&p).copied().unwrap_or(0));
    }
    w.finish()
}

#[test]
fn a_save_from_before_the_migration_resumes_like_an_unbroken_run() {
    let (mut old, mut unbroken) = both();
    // What the old host held at 39 s, read from the old path.
    let held = old.levels(39_000);
    assert!(held[&BlockPos::new(3, 0, 0)] > 0);
    // A real save of the same world supplies the runtime's own bookkeeping; the
    // power domain is then replaced by the bytes the old host wrote (version 1).
    unbroken.advance(39_000).unwrap();
    let mut store = MemoryStore::default();
    unbroken.save(&mut store).unwrap();
    let mut framed = mw_runtime::Writer::new();
    framed.u32(1).bytes(&old_save(39_000, &held));
    store
        .write_state(&BLOCK_POWER_ID.replace(':', "-"), &framed.finish())
        .unwrap();
    let mut resumed = runtime();
    resumed.load(&mut store).unwrap();
    assert_eq!(energy(&resumed), held, "stock state is read back unchanged");
    assert_eq!(energy(&unbroken), held);
    unbroken.advance(100_000).unwrap();
    resumed.advance(100_000).unwrap();
    assert_eq!(energy(&resumed), energy(&unbroken));
    assert_eq!(old.levels(139_000), energy(&resumed));
}

#[test]
fn loading_and_editing_a_chunk_registers_each_terminal_once() {
    let mut site = Legacy::new();
    let pos = BlockPos::new(-1, 9, 0);
    let bank = site.reg.lookup("base:battery").unwrap();
    site.world.insert_chunk(pos.chunk(), Chunk::default());
    site.world.set_block(pos, bank);
    let events = site.world.drain_events();
    site::apply(&mut site.factory, &site.world, &events);
    assert_eq!(site.factory.power.store_at(pos), Some(0));
    site.factory.plant.grid_mut().set_stored(0, 100);

    // Repeated loads during one batch must not recreate the battery or clear charge.
    for _ in 0..2 {
        let chunk = site.world.remove_chunk(pos.chunk()).unwrap();
        site.world.insert_chunk(pos.chunk(), chunk);
    }
    let events = site.world.drain_events();
    site::apply(&mut site.factory, &site.world, &events);
    assert_eq!(site.factory.power.store_at(pos), Some(0));
    assert_eq!(site.factory.plant.grid().stored(0), 100);
}

#[test]
fn loading_then_breaking_a_saved_machine_returns_parked_stock_once() {
    let mut site = Legacy::new();
    let pos = BlockPos::new(0, 3, -9);
    let machine = site
        .reg
        .register(mw_world::BlockDef::solid("base:fixture", 1))
        .unwrap();
    site.factory.machines.register(
        machine,
        mw_machine::MachineKind {
            tier: 1,
            slots: 1,
            width: 1,
            input_cap: 10,
            output_cap: 10,
            tanks_in: vec![],
            tanks_out: vec![],
        },
    );
    site.factory.machines.park(
        pos,
        mw_machine::MachineState {
            input: vec![mw_machine::SlotState {
                item: 7,
                count: 4,
                reserved: 0,
                cap: 10,
            }],
            output: vec![],
            order: None,
            choice: None,
            faces: 0,
            batches: vec![],
            next_seq: 0,
            energy_used: 0,
            warm_ms: 0,
            warm_odd: false,
            valve_open: false,
            tanks_in: vec![],
            tanks_out: vec![],
            reserved_out: vec![],
            turn: Default::default(),
        },
    );
    let mut chunk = Chunk::default();
    chunk.set(pos.local(), machine);
    site.world.insert_chunk(pos.chunk(), chunk);
    site.world.set_block(pos, AIR);
    let events = site.world.drain_events();
    let drops = site::apply(&mut site.factory, &site.world, &events);
    assert_eq!(drops.len(), 1);
    assert_eq!(drops[0].pos, pos);
    assert_eq!(drops[0].items, vec![(7, 4)]);
    assert!(site.factory.machines.parked().next().is_none());
    assert!(site.factory.machines.machine_at(pos).is_none());
}

#[test]
fn reloading_changed_terrain_reconciles_only_the_returning_devices() {
    let mut site = Legacy::new();
    let pos = BlockPos::new(15, 0, -1);
    let c = pos.chunk();
    site.world.insert_chunk(c, Chunk::default());
    let bank = site.reg.lookup("base:battery").unwrap();
    let generator = site.reg.lookup("base:generator").unwrap();
    // 同一批先放置再卸载，在重新载入的区块里电池已换成发电机。
    site.world.set_block(pos, bank);
    let mut chunk = site.world.remove_chunk(c).unwrap();
    chunk.set(pos.local(), generator);
    site.world.insert_chunk(c, chunk);
    let events = site.world.drain_events();
    site::apply(&mut site.factory, &site.world, &events);
    assert!(site.factory.power.store_at(pos).is_none());
    assert!(site.factory.power.source_at(pos).is_some());
    assert_eq!(
        site.factory.terminals_in(c).collect::<Vec<_>>(),
        [(pos, generator)]
    );

    // 再进入一片纯空气，不会留下虚假的电源。
    site.world.remove_chunk(c).unwrap();
    site.world.insert_chunk(c, Chunk::default());
    let events = site.world.drain_events();
    site::apply(&mut site.factory, &site.world, &events);
    assert!(site.factory.power.source_at(pos).is_none());
    assert_eq!(site.factory.terminals_in(c).count(), 0);
}
