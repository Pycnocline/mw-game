//! 决策 0005 G3（建立基地）核心不变量验收测试：
//! 305s `/time set day` 隔离、工场批次不变量与创造/生存规则切换。

use mw_items::PlayerInv;
use mw_play::{
    DamageSource, FurnaceStack, Intensity, Mode, PackConfig, SharedFurnace, Survival, TimeOfDay,
    VoxelGame, FURNACE_FUEL_SLOT,
};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn sandbox(seed: i64) -> VoxelGame {
    VoxelGame::open_with_packs(
        &Default::default(),
        None,
        seed,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap()
}

fn settle(game: &mut VoxelGame) -> BlockPos {
    for _ in 0..300 {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let f = game.player().body.pos;
    BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    )
}

fn advance_to_ms(game: &mut VoxelGame, target_ms: u64) {
    while game.base_snapshot().now_ms < target_ms {
        let left = target_ms - game.base_snapshot().now_ms;
        let step = if left >= 500 {
            0.5
        } else if left >= 100 {
            0.1
        } else {
            0.001
        };
        game.frame(&FrameInput::default(), step);
    }
    assert_eq!(game.base_snapshot().now_ms, target_ms);
}

fn put(f: &SharedFurnace, slot: usize, item: u32, count: u32) {
    f.write().unwrap().set_slot(
        slot,
        Some(FurnaceStack::new(mw_items::ItemId(item), count)),
        64,
    );
}

#[test]
fn sandbox_time_set_day_at_305s_keeps_furnace_bit_for_bit_identical() {
    let mut g = sandbox(7);
    let pos = settle(&mut g);
    let stone = g.registry().lookup("base:stone").unwrap();
    let fblock = g.registry().lookup("base:furnace").unwrap();
    g.set_block(pos.offset([0, -1, 0]), stone).unwrap();
    g.set_block(pos, fblock).unwrap();
    let ore = g.items().id("copper_ore").unwrap().0;
    let coal = g.items().id("coal").unwrap().0;
    // 在 291s 装料，305s 时刚好烧了 14s（4 锭完成、第 5 锭 2000/3000ms、燃料余 18000ms）。
    advance_to_ms(&mut g, 291_000);
    let f = g.furnace_at(pos).unwrap();
    put(&f, 0, ore, 64);
    put(&f, FURNACE_FUEL_SLOT, coal, 4);
    advance_to_ms(&mut g, 305_000);
    let before = f.read().unwrap().clone();
    assert_eq!((before.progress_ms, before.fuel_left_ms), (2_000, 18_000));
    assert_eq!(before.output.map(|s| s.count), Some(4));

    g.set_time_of_day(TimeOfDay::Day);
    g.set_time_of_day(TimeOfDay::Midnight);
    g.set_time_hours(6.0);
    g.add_time_hours(12.0);
    assert_eq!(g.base_snapshot().now_ms, 305_000);
    assert_eq!(*f.read().unwrap(), before);
}

#[cfg(feature = "factory")]
#[test]
fn factory_and_furnace_at_305s_are_unaffected_by_time_set_day() {
    use mw_machine::MachineView;
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let base = settle(&mut g);
    let stone = g.registry().lookup("base:stone").unwrap();
    let (fpos, gpos, cpos, mpos) = (
        base,
        base.offset([2, 0, 0]),
        base.offset([3, 0, 0]),
        base.offset([4, 0, 0]),
    );
    for (p, name) in [
        (fpos, "base:furnace"),
        (gpos, "base:generator"),
        (cpos, "base:cable"),
        (mpos, "base:crusher"),
    ] {
        g.set_block(p.offset([0, -1, 0]), stone).unwrap();
        g.set_block(p, g.registry().lookup(name).unwrap()).unwrap();
    }
    g.frame(&FrameInput::default(), 0.016);
    let ore = g.items().id("copper_ore").unwrap().0;
    let coal = g.items().id("coal").unwrap().0;
    let ind = g.industry().unwrap();
    assert_eq!(ind.add_fuel(gpos, "coal", 32), 32);
    let inserted = ind
        .with_machine(mpos, |m| {
            m.input.insert(ore, 200);
            m.input.count(ore)
        })
        .unwrap();
    assert!(inserted >= 64);

    advance_to_ms(&mut g, 291_000);
    let f = g.furnace_at(fpos).unwrap();
    put(&f, 0, ore, 64);
    put(&f, FURNACE_FUEL_SLOT, coal, 4);
    advance_to_ms(&mut g, 305_000);

    let snap = |game: &mut VoxelGame| {
        game.industry()
            .unwrap()
            .read_machine(mpos, |m| {
                (
                    m.remaining_batches(),
                    m.batches(),
                    m.input.items(),
                    m.output.items(),
                )
            })
            .unwrap()
    };
    let furnace_before = f.read().unwrap().clone();
    assert_eq!(
        (furnace_before.progress_ms, furnace_before.fuel_left_ms),
        (2_000, 18_000)
    );
    let prod_before = g.production_snapshot();
    let machine_before = snap(&mut g);
    assert!(machine_before.0 > 0 && !machine_before.3.is_empty());

    g.set_time_of_day(TimeOfDay::Day);
    g.set_time_of_day(TimeOfDay::Midnight);
    g.set_time_of_day(TimeOfDay::Day);
    assert_eq!(g.base_snapshot().now_ms, 305_000);
    assert_eq!(*f.read().unwrap(), furnace_before);
    assert_eq!(g.production_snapshot(), prod_before);
    assert_eq!(snap(&mut g), machine_before);
}

#[test]
fn creative_mode_blocks_damage_and_hunger_loss_and_controls_flight() {
    let mut g = sandbox(7);
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    assert!(g.set_diet(Intensity::Standard, true));
    g.restore_hunger("standard 4");
    g.allow_flight(true);
    assert!(g.set_flying(true) && g.flying());
    let mut creative = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    g.frame_with(&FrameInput::default(), 0.016, &mut creative);
    assert!(g.apply_damage(DamageSource::Fall, 50).is_none());
    assert_eq!(g.vitals_view().health, g.vitals_view().max_health);
    assert_eq!(g.hunger_view().bar, g.hunger_view().max);
    g.allow_flight(false);
    assert!(!g.flying() && !g.set_flying(true));
    let mut survival = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.frame_with(&FrameInput::default(), 0.016, &mut survival);
    assert!(g.apply_damage(DamageSource::Fall, 6).is_some());
    assert_eq!(g.vitals_view().health, g.vitals_view().max_health - 6);
}
