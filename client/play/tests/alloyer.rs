#![cfg(feature = "factory")]
//! 合金炉接进运转：期望值由 `alloy_recipes` 的表手算。
//! 青铜 3 铜锭 + 1 锡锭 得 4 青铜锭（4000 毫秒）；琥珀金 1 金锭 + 1 银锭 得 2 琥珀金锭（4000 毫秒）。

use mw_play::Industry;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn run(device: &str, tier: u8, inputs: &[(&str, u32)], secs: f32, out: &str) -> u32 {
    let (items, _) = mw_content::default_items().unwrap();
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let mut ind = Industry::new(&reg).unwrap();
    ind.tick(150.0);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let at = |x| BlockPos::new(x, 1, 1);
    for (x, name) in [
        (0, format!("base:solar_panel_t{}", tier.max(2))),
        (1, format!("base:cable_t{}", tier.max(2))),
        (2, device.to_owned()),
    ] {
        world.set_block(at(x), reg.lookup(&name).unwrap());
    }
    let events = world.drain_events();
    assert!(ind.apply(&world, &events).is_empty());
    assert!(ind.is_machine(at(2)), "{device} 应是机器");
    for (k, n) in inputs {
        let key = items.id(k).unwrap().0;
        ind.with_machine(at(2), |m| mw_machine::ItemIo::insert(m, key, *n))
            .unwrap();
    }
    ind.tick(secs);
    let id = items.id(out).unwrap().0;
    ind.with_machine(at(2), |m| m.output.count(id)).unwrap()
}

#[test]
fn alloyer_makes_bronze_from_copper_and_tin() {
    let got = run(
        "base:alloyer_t2",
        2,
        &[("copper_ingot", 3), ("ingot_tin", 1)],
        6.0,
        "ingot_bronze",
    );
    assert_eq!(got, 4);
}

#[test]
fn alloyer_makes_electrum_from_gold_and_silver() {
    let got = run(
        "base:alloyer_t3",
        3,
        &[("ingot_gold", 1), ("ingot_silver", 1)],
        6.0,
        "ingot_electrum",
    );
    assert_eq!(got, 2);
}

#[test]
fn alloyer_does_nothing_without_the_right_mix() {
    let got = run(
        "base:alloyer_t2",
        2,
        &[("copper_ingot", 3)],
        6.0,
        "ingot_bronze",
    );
    assert_eq!(got, 0);
}
