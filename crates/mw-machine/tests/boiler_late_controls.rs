//! 受控泄压阀手动/信号控制、存档往返与昼夜跨边界暂存测试。
use mw_machine::{
    Block, Factory, ItemId, ItemNames, MachineKind, MachineView, MachinesSave, Mode, Plant, Recipe,
    Status, WorldInput, DAYLIGHT_MS, DAY_MS,
};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_save::Persist;
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

struct NoNames;
impl ItemNames for NoNames {
    fn name(&self, _: ItemId) -> Option<String> {
        None
    }
    fn id(&self, _: &str) -> Option<ItemId> {
        None
    }
}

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
fn relief_valve_manual_and_signal_control_and_save_roundtrip() {
    let mut reg = Registry::new();
    let valve = reg
        .register(BlockDef::solid("base:steam_relief_valve_t0", 1))
        .unwrap();
    let pos = BlockPos::new(1, 2, 1);
    let recipe = Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![],
        outputs: vec![],
        fluids: mw_machine::FluidIo {
            inputs: vec![(1, 1000)],
            outputs: vec![],
            source: false,
        },
        modes: vec![Mode {
            duration_ms: 2_000,
            power: 0,
        }],
    };
    let setup = || {
        let mut f = new_factory();
        f.machines.register(
            valve,
            MachineKind {
                tier: 0,
                slots: 1,
                width: 1,
                input_cap: 0,
                output_cap: 0,
                tanks_in: vec![4000],
                tanks_out: vec![],
            },
        );
        f.machines.set_controlled(valve, true);
        let mut w = make_world_with_chunk(ChunkPos::new(0, 0, 0));
        w.set_block(pos, valve);
        let ev = w.drain_events();
        f.on_events(&w, &ev);
        f
    };

    let mut f = setup();
    let id = f.machines.machine_at(pos).unwrap();
    {
        let mut m = f.plant.machine_mut(id);
        m.tanks_in[0].write().unwrap().fill(1, 4000).unwrap();
        m.set_order(recipe.clone(), 10, 0).unwrap();
    }
    assert!(f.is_valve_at(pos));
    assert_eq!(f.valve_open(pos), Some(false));

    // 默认关闭：十秒一滴不放。
    f.tick_to(10_000).unwrap();
    assert_eq!(
        f.plant.machine(id).tanks_in[0].read().unwrap().amount(),
        4000
    );

    // 手动打开：2 秒放完第一批 1000 mL，同刻第二批开工并预扣 1000 mL（罐内余 2000 mL）。
    assert_eq!(f.toggle_valve(pos), Some(true));
    assert_eq!(f.valve_open(pos), Some(true));
    f.tick_to(12_000).unwrap();
    assert_eq!(
        f.plant.machine(id).tanks_in[0].read().unwrap().amount(),
        2000
    );

    // 存档/读档保留手动开启状态。
    let bytes = MachinesSave {
        factory: &mut f,
        names: &NoNames,
    }
    .save_state();
    let mut back = setup();
    MachinesSave {
        factory: &mut back,
        names: &NoNames,
    }
    .load_state(&bytes)
    .unwrap();
    assert_eq!(back.valve_open(pos), Some(true));

    // 信号强制关闭优先于手动开启：第二批停在原处，不再继续抽水。
    let probe = f.machine_probe(id).unwrap();
    probe.set_signal_open(Some(false));
    assert_eq!(f.valve_open(pos), Some(false));
    f.tick_to(20_000).unwrap();
    assert_eq!(
        f.plant.machine(id).tanks_in[0].read().unwrap().amount(),
        2000
    );
    assert_eq!(f.plant.machine(id).batches()[0].progress_ms, 0);

    // 手动关闭后，信号强制开启仍能打开放汽：第二批放完、第三批开工预扣（余 1000 mL）。
    f.set_valve_open(pos, false);
    probe.set_signal_open(Some(true));
    assert_eq!(f.valve_open(pos), Some(true));
    assert!(probe.is_open());
    f.tick_to(22_000).unwrap();
    assert_eq!(
        f.plant.machine(id).tanks_in[0].read().unwrap().amount(),
        1000
    );

    // 清除信号后回退到手动关闭状态：第三批停在原处。
    probe.set_signal_open(None);
    assert_eq!(f.valve_open(pos), Some(false));
    assert!(!probe.is_open());
    f.tick_to(30_000).unwrap();
    assert_eq!(
        f.plant.machine(id).tanks_in[0].read().unwrap().amount(),
        1000
    );

    // 开关件暂停（set_paused）同样能关掉手动打开的阀。
    f.set_valve_open(pos, true);
    probe.set_paused(true);
    f.tick_to(34_000).unwrap();
    assert_eq!(
        f.plant.machine(id).tanks_in[0].read().unwrap().amount(),
        1000
    );
    probe.set_paused(false);
    f.tick_to(36_000).unwrap();
    assert_eq!(f.plant.machine(id).tanks_in[0].read().unwrap().amount(), 0);
}

#[test]
fn solar_still_pauses_mid_batch_at_dusk_and_resumes_at_dawn() {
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
            tanks_out: vec![2000],
        },
    );
    f.machines.set_world_input(still, WorldInput::Daylight);
    let mut w = make_world_with_chunk(ChunkPos::new(0, 0, 0));
    w.set_block(pos, still);
    let ev = w.drain_events();
    f.on_events(&w, &ev);
    let id = f.machines.machine_at(pos).unwrap();

    // 在黄昏前 5 秒开工。
    f.tick_to(DAYLIGHT_MS - 5_000).unwrap();
    f.plant.machine_mut(id).set_order(recipe, 1, 0).unwrap();
    f.tick_to(DAYLIGHT_MS + 60_000).unwrap();
    assert_eq!(f.plant.machine(id).tanks_out[0].read().unwrap().amount(), 0);
    assert_eq!(
        mw_machine::MachineView::status(&*f.plant.machine(id)),
        Status::Idle(Block::Switched)
    );
    assert_eq!(f.plant.machine(id).batches()[0].progress_ms, 5_000);

    // 黎明后再走 5 秒恰好完成。
    f.tick_to(DAY_MS + 4_999).unwrap();
    assert_eq!(f.plant.machine(id).tanks_out[0].read().unwrap().amount(), 0);
    f.tick_to(DAY_MS + 5_000).unwrap();
    assert_eq!(
        f.plant.machine(id).tanks_out[0].read().unwrap().amount(),
        100
    );
}
