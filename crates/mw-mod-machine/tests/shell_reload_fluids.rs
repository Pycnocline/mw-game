//! 流体设备存档往返：输出罐里已有的流体读档后原样保留，读档后继续推进与不存档的一致。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, Machine};
use mw_mod_machine::Workshop;
use mw_runtime::MemoryStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const NOON_MS: u64 = 200_000;

/// 三档光伏、三档电缆、被测机器依次相邻。
fn place(device: &str) -> (Workshop, BlockPos) {
    build(device, None)
}

/// 同 [`place`]；给出存档时先把时钟推到存档时刻并读档，再放方块，读档前多登记一个方块以改变编号。
fn build(device: &str, saved: Option<(u64, &mut MemoryStore)>) -> (Workshop, BlockPos) {
    let mut reg = Registry::new();
    if saved.is_some() {
        reg.register(mw_world::BlockDef::solid("test:before_machines", 0))
            .unwrap();
    }
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    match saved {
        Some((time, store)) => {
            shop.advance(time).unwrap();
            assert!(shop.load_blocks(store).is_empty());
        }
        None => shop.advance(NOON_MS).unwrap(),
    }
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    // 电网档位取首个终端的档位，机器要与电源同档；光伏并联两块，够带电解槽与空分机。
    let tier = device.rsplit('t').next().unwrap();
    for (pos, name) in [
        (BlockPos::new(0, 1, 1), format!("base:solar_panel_t{tier}")),
        (BlockPos::new(1, 1, 1), format!("base:cable_t{tier}")),
        (BlockPos::new(2, 1, 1), device.to_owned()),
        (BlockPos::new(1, 1, 2), format!("base:solar_panel_t{tier}")),
        (BlockPos::new(1, 1, 0), format!("base:solar_panel_t{tier}")),
        (BlockPos::new(1, 2, 1), format!("base:solar_panel_t{tier}")),
    ] {
        world.set_block(pos, reg.lookup(&name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    let spot = BlockPos::new(2, 1, 1);
    assert!(shop.is_machine(spot), "{device} 放下后应登记为机器");
    (shop, spot)
}

fn fill(shop: &mut Workshop, spot: BlockPos, tank: usize, fluid: &str, ml: u32) {
    let id = shop.fluid_id(fluid).unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[tank].write().unwrap().fill(id, ml).unwrap();
    })
    .unwrap();
}

fn reload_keeps(device: &str, fluid: Option<(&str, u32)>) {
    let (mut shop, spot) = place(device);
    if let Some((f, ml)) = fluid {
        fill(&mut shop, spot, 0, f, ml);
    }
    shop.advance(6_000).unwrap();
    let snap = |s: &Workshop| s.read_machine(spot, Machine::capture).unwrap();
    let before = snap(&shop);
    assert!(
        before.tanks_out.iter().any(Option::is_some),
        "{device} 存档时输出罐应有流体"
    );
    let mut store = MemoryStore::default();
    assert!(shop.save_blocks(&mut store).is_empty());
    let (mut restored, spot2) = build(device, Some((shop.now_ms(), &mut store)));
    assert_eq!(spot, spot2);
    assert_eq!(before, snap(&restored), "{device} 读档后状态应一致");
    shop.advance(20_000).unwrap();
    restored.advance(20_000).unwrap();
    assert_eq!(
        snap(&shop),
        snap(&restored),
        "{device} 读档后继续推进应一致"
    );
}

#[test]
fn electrolyzers_keep_their_output_tanks_across_a_save() {
    for t in 1..=3 {
        reload_keeps(
            &format!("base:electrolyzer_t{t}"),
            Some(("water", 1000 << (t - 1))),
        );
    }
}

#[test]
fn air_separators_keep_their_output_tanks_across_a_save() {
    reload_keeps("base:air_separator_t2", None);
    reload_keeps("base:air_separator_t3", None);
}
