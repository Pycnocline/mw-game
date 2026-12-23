//! 锅炉后期世界输入测试：水面条件与昼夜条件在多调度下的一致性。
use mw_machine::{Factory, MachineKind, Mode, Plant, Recipe, WorldInput, DAYLIGHT_MS, DAY_MS};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

fn new_factory() -> Factory {
    Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ))
}

fn make_world_with_chunk(c: ChunkPos) -> World {
    let mut w = World::new();
    w.insert_chunk(c, Chunk::filled(AIR));
    w.drain_events();
    w
}

#[test]
fn water_intake_requires_adjacent_water_surface() {
    let mut reg = Registry::new();
    let pump = reg
        .register(BlockDef::solid("base:water_pump_t0", 1))
        .unwrap();
    let water = reg.register(BlockDef::solid("base:water", 2)).unwrap();
    let stone = reg.register(BlockDef::solid("base:stone", 3)).unwrap();
    let pos = BlockPos::new(2, 4, 2);

    let mut f = new_factory();
    f.power.register_liquid(water);
    f.machines.register(
        pump,
        MachineKind {
            tier: 0,
            slots: 1,
            width: 1,
            input_cap: 0,
            output_cap: 0,
            tanks_in: vec![],
            tanks_out: vec![2000],
        },
    );
    f.machines.set_world_input(pump, WorldInput::WaterSurface);
    let mut w = make_world_with_chunk(ChunkPos::new(0, 0, 0));
    w.set_block(pos, pump);
    let ev = w.drain_events();
    f.on_events(&w, &ev);
    let id = f.machines.machine_at(pos).unwrap();
    assert!(f.plant.machine(id).is_world_blocked());

    // 旁边放石头不算水面。
    w.set_block(pos.offset([1, 0, 0]), stone);
    let ev = w.drain_events();
    f.on_events(&w, &ev);
    assert!(f.plant.machine(id).is_world_blocked());

    // 旁边放水且上方是空气 -> 水面满足。
    w.set_block(pos.offset([1, 0, 0]), water);
    let ev = w.drain_events();
    f.on_events(&w, &ev);
    assert!(!f.plant.machine(id).is_world_blocked());

    // 上方也填满水 -> 淹没在水下不算水面。
    w.set_block(pos.offset([1, 1, 0]), water);
    let ev = w.drain_events();
    f.on_events(&w, &ev);
    assert!(f.plant.machine(id).is_world_blocked());

    // 泵坐在水面正上方（下方是水，上方是泵本身）-> 算水面。
    w.set_block(pos.offset([1, 0, 0]), AIR);
    w.set_block(pos.offset([1, 1, 0]), AIR);
    w.set_block(pos.offset([0, -1, 0]), water);
    let ev = w.drain_events();
    f.on_events(&w, &ev);
    assert!(!f.plant.machine(id).is_world_blocked());
}

#[test]
fn solar_still_respects_daylight_and_schedule_invariance() {
    let mut reg = Registry::new();
    let still = reg
        .register(BlockDef::solid("base:solar_still_t0", 1))
        .unwrap();
    let pos = BlockPos::new(0, 1, 0);
    let recipe = Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![],
        outputs: vec![],
        fluids: mw_machine::FluidIo {
            inputs: vec![],
            outputs: vec![(1, 100)],
            source: false,
        },
        modes: vec![Mode {
            duration_ms: 10_000,
            power: 0,
        }],
    };
    let setup = || {
        let mut f = new_factory();
        f.machines.register(
            still,
            MachineKind {
                tier: 0,
                slots: 1,
                width: 1,
                input_cap: 0,
                output_cap: 0,
                tanks_in: vec![],
                tanks_out: vec![20_000],
            },
        );
        f.machines.set_world_input(still, WorldInput::Daylight);
        let mut w = make_world_with_chunk(ChunkPos::new(0, 0, 0));
        w.set_block(pos, still);
        let ev = w.drain_events();
        f.on_events(&w, &ev);
        let id = f.machines.machine_at(pos).unwrap();
        f.plant
            .machine_mut(id)
            .set_order(recipe.clone(), 500, 0)
            .unwrap();
        (f, id)
    };

    let (mut a, id_a) = setup();
    a.tick_to(DAYLIGHT_MS).unwrap();
    assert_eq!(
        a.plant.machine(id_a).tanks_out[0].read().unwrap().amount(),
        7_200
    );
    a.tick_to(DAY_MS).unwrap();
    assert_eq!(
        a.plant.machine(id_a).tanks_out[0].read().unwrap().amount(),
        7_200
    );
    a.tick_to(DAY_MS * 2).unwrap();
    assert_eq!(
        a.plant.machine(id_a).tanks_out[0].read().unwrap().amount(),
        14_400
    );

    // 不对齐的步长推进两天，产出必须完全一致。
    let (mut b, id_b) = setup();
    let mut t = 0;
    while t < DAY_MS * 2 {
        t = (t + 37_000).min(DAY_MS * 2);
        b.tick_to(t).unwrap();
    }
    assert_eq!(
        b.plant.machine(id_b).tanks_out[0].read().unwrap().amount(),
        14_400
    );
}
