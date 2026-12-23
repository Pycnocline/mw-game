//! 锅炉后期热度测试：100 秒升温、200 秒降温、奇数半毫秒存档与多调度一致性。
use mw_machine::{
    Factory, Inventory, ItemId, ItemNames, Machine, MachineKind, MachineView, MachinesSave, Mode,
    Plant, Recipe,
};
use mw_power::{FlowAllocator, Grid, GridSpec, PageExecutor, Port};
use mw_save::Persist;
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

struct Items(BTreeMap<ItemId, &'static str>);
impl ItemNames for Items {
    fn name(&self, id: ItemId) -> Option<String> {
        self.0.get(&id).map(|s| (*s).to_string())
    }
    fn id(&self, name: &str) -> Option<ItemId> {
        self.0.iter().find(|(_, &v)| v == name).map(|(&k, _)| k)
    }
}

struct Serial;
impl PageExecutor for Serial {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate() {
            f(i * size, page);
        }
    }
}

struct Threads(usize);
impl PageExecutor for Threads {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        if self.0 <= 1 || data.len() <= size {
            return Serial.for_each(data, size, f);
        }
        std::thread::scope(|s| {
            for (i, page) in data.chunks_mut(size).enumerate() {
                let start = i * size;
                let f = &f;
                s.spawn(move || f(start, page));
            }
        });
    }
}

fn new_factory() -> Factory {
    Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ))
}

fn boil_recipe(id: u32, fuel: ItemId, water: u32, steam: u32, duration_ms: u64) -> Recipe {
    Recipe {
        id,
        min_tier: 0,
        inputs: vec![(fuel, 1)],
        outputs: vec![],
        fluids: mw_machine::FluidIo {
            inputs: vec![(water, 100)],
            outputs: vec![(steam, 100)],
            source: false,
        },
        modes: vec![Mode {
            duration_ms,
            power: 0,
        }],
    }
}

fn make_world_with_chunk(c: ChunkPos) -> World {
    let mut w = World::new();
    w.insert_chunk(c, Chunk::filled(AIR));
    w.drain_events();
    w
}

#[test]
fn small_boiler_warms_up_cools_down_and_reheats_by_game_time() {
    let mut m = Machine::new(
        0,
        1,
        Port {
            node: 0,
            tier: 0,
            width: 1,
            seq: 0,
        },
        Inventory::new(10),
        Inventory::new(0),
    )
    .with_tanks(&[1000], &[1000])
    .with_warmup(100_000);
    m.tanks_in[0].write().unwrap().fill(1, 500).unwrap();
    m.input.insert(1, 2);
    let recipe = boil_recipe(1, 1, 1, 2, 60_000);
    let mut plant = Plant::new(Grid::new(GridSpec::default()), Box::new(FlowAllocator));
    let id = plant.add_machine(m);
    plant.machine_mut(id).set_order(recipe, 2, 0).unwrap();

    plant.advance_to(50_000).unwrap();
    assert_eq!(plant.machine(id).warm_ms(), 50_000);
    assert_eq!(plant.machine(id).heat_permille(), 500);
    assert!(!plant.machine(id).is_warm());
    assert_eq!(plant.machine(id).tanks_out[0].read().unwrap().amount(), 0);
    assert_eq!(plant.machine(id).batches()[0].progress_ms, 0);

    plant.advance_to(100_000).unwrap();
    assert_eq!(plant.machine(id).warm_ms(), 100_000);
    assert_eq!(plant.machine(id).heat_permille(), 1000);
    assert!(plant.machine(id).is_warm());
    assert_eq!(plant.machine(id).batches()[0].progress_ms, 0);

    // 满热后两批共 120 秒完成。
    plant.advance_to(219_999).unwrap();
    assert_eq!(plant.machine(id).tanks_out[0].read().unwrap().amount(), 100);
    plant.advance_to(220_000).unwrap();
    assert_eq!(plant.machine(id).tanks_out[0].read().unwrap().amount(), 200);

    // 停烧 100 秒：按 200 秒凉透计算，降温一半。
    plant.advance_to(320_000).unwrap();
    assert_eq!(plant.machine(id).warm_ms(), 50_000);
    assert_eq!(plant.machine(id).heat_permille(), 500);

    // 再停烧 100 秒：彻底凉透到 0。
    plant.advance_to(420_000).unwrap();
    assert_eq!(plant.machine(id).warm_ms(), 0);
    assert_eq!(plant.machine(id).heat_permille(), 0);
}

#[test]
fn boiler_heat_save_roundtrip_preserves_odd_half_ms() {
    let mut reg = Registry::new();
    let boiler = reg
        .register(BlockDef::solid("base:boiler_small_t0", 1))
        .unwrap();
    let names = Items(BTreeMap::from([(1, "log")]));
    let recipe = boil_recipe(1, 1, 1, 2, 18_000);
    let pos = BlockPos::new(0, 1, 0);

    let setup = || {
        let mut f = new_factory();
        f.machines.register(
            boiler,
            MachineKind {
                tier: 0,
                slots: 1,
                width: 1,
                input_cap: 16,
                output_cap: 0,
                tanks_in: vec![1000],
                tanks_out: vec![1000],
            },
        );
        f.machines.set_warmup(boiler, 100_000);
        let mut w = make_world_with_chunk(ChunkPos::new(0, 0, 0));
        w.set_block(pos, boiler);
        let ev = w.drain_events();
        f.on_events(&w, &ev);
        f
    };

    let mut f = setup();
    let id = f.machines.machine_at(pos).unwrap();
    {
        let mut m = f.plant.machine_mut(id);
        m.tanks_in[0].write().unwrap().fill(1, 500).unwrap();
        m.input.insert(1, 1);
        m.set_order(recipe.clone(), 1, 0).unwrap();
    }
    // 100_000 升温 + 18_000 烧完 + 1 毫秒停烧（奇数半毫秒！）。
    f.tick_to(118_001).unwrap();
    let state_before = f.plant.machine(id).capture();
    assert_eq!(state_before.warm_ms, 99_999);
    assert!(state_before.warm_odd);

    let bytes = MachinesSave {
        factory: &mut f,
        names: &names,
    }
    .save_state();

    let mut back = setup();
    MachinesSave {
        factory: &mut back,
        names: &names,
    }
    .load_state(&bytes)
    .unwrap();
    let back_id = back.machines.machine_at(pos).unwrap();
    assert_eq!(back.plant.machine(back_id).capture(), state_before);
}

#[test]
fn boiler_heat_matches_across_events_live_pages_and_parallel_executors() {
    let recipe = boil_recipe(1, 1, 1, 2, 18_000);
    let make_factory = || {
        let mut f = new_factory();
        let mut m = Machine::new(
            0,
            1,
            Port {
                node: 0,
                tier: 0,
                width: 1,
                seq: 0,
            },
            Inventory::new(10),
            Inventory::new(0),
        )
        .with_tanks(&[1000], &[1000])
        .with_warmup(100_000);
        m.tanks_in[0].write().unwrap().fill(1, 500).unwrap();
        m.input.insert(1, 1);
        m.set_order(recipe.clone(), 1, 0).unwrap();
        let id = f.plant.add_machine(m);
        (f, id)
    };
    let targets = [50_000, 100_000, 118_000, 118_001, 200_000, 318_000];
    let selector: Arc<mw_machine::OrderSelector> = Arc::new(|_, _| None);

    let (mut by_events, id_e) = make_factory();
    for &t in &targets {
        by_events.tick_to(t).unwrap();
    }
    let expected = by_events.plant.machine(id_e).capture();

    let (mut by_live_serial, id_ls) = make_factory();
    for &t in &targets {
        by_live_serial
            .tick_indexed(t, &Serial, &selector, |_| {})
            .unwrap();
    }
    assert_eq!(by_live_serial.plant.machine(id_ls).capture(), expected);

    let (mut by_live_threads, id_lt) = make_factory();
    for &t in &targets {
        by_live_threads
            .tick_indexed(t, &Threads(4), &selector, |_| {})
            .unwrap();
    }
    assert_eq!(by_live_threads.plant.machine(id_lt).capture(), expected);

    let (mut by_parallel, id_p) = make_factory();
    for &t in &targets {
        by_parallel.tick_parallel(t, &Threads(4), 1).unwrap();
    }
    assert_eq!(by_parallel.plant.machine(id_p).capture(), expected);

    let (mut single_jump, id_j) = make_factory();
    single_jump.tick_to(318_000).unwrap();
    assert_eq!(single_jump.plant.machine(id_j).capture(), expected);
}
