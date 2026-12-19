#![cfg(all(feature = "factory", feature = "vault"))]
//! 迁移前后同一操作序列。以可观察的工业、装卸、库网和散货数量为摘要。
mod common;

use common::{game_where, place_pump, pump_pos, run, water_in_tank};
use mw_items::ItemStack;
use mw_play::{disk_for, ChestStack};
use mw_world::BlockRegistry;

#[test]
fn repeat_sandbox_operations() {
    let (mut g, seed) = game_where(|f| f == Some("water"));
    let p = place_pump(&mut g);
    let origin = pump_pos(&g).offset([0, 4, 0]);
    let at = |x| origin.offset([x, 0, 0]);
    for (i, name) in [
        "vault_rack",
        "vault_line_light",
        "vault_term",
        "chest",
        "tank",
        "generator",
        "cable",
        "crusher",
        "pipe_t0",
        "pipe_t0",
        "crusher",
        "battery",
    ]
    .into_iter()
    .enumerate()
    {
        let id = g.registry().lookup(&format!("base:{name}")).unwrap();
        g.set_block(at(i as i32), id).unwrap();
    }
    run(&mut g, 5);
    let ore = g.items().id("copper_ore").unwrap();
    let dust = g.items().id("copper_dust").unwrap();
    let mut disk = disk_for("vault_disk_2").unwrap();
    disk.insert(ore.0, 321);
    g.vault().unwrap().racks().insert(at(0), 3, disk).unwrap();
    g.chest_at(at(3))
        .unwrap()
        .write()
        .unwrap()
        .give(ChestStack {
            item: ore.0,
            count: 40,
        });
    g.tank_at(at(4))
        .unwrap()
        .write()
        .unwrap()
        .fill(1, 700)
        .unwrap();
    assert_eq!(g.industry().unwrap().add_fuel(at(5), "coal", 5), 5);
    g.industry()
        .unwrap()
        .with_machine(at(7), |m| m.input.insert(ore.0, 4))
        .unwrap();
    for _ in 0..1600 {
        g.frame(&Default::default(), 0.016);
    }
    g.drop_item([0.5, 80.0, 0.5], ItemStack::new(ore, 7), 64, 5.0);
    let onsite = g
        .industry()
        .unwrap()
        .with_machine(at(7), |m| m.output.count(dust.0))
        .unwrap();
    let pipes = g.industry().unwrap().pipes().in_transit();
    let delivered = g
        .industry()
        .unwrap()
        .with_machine(at(10), |m| m.input.count(dust.0))
        .unwrap();
    let water = water_in_tank(&mut g, p);
    let online = g.vault().unwrap().verdict(at(2)).unwrap().online();
    let stock = g
        .vault()
        .unwrap()
        .racks()
        .disk(at(0), 3)
        .unwrap()
        .count(ore.0);
    let chest = g.chest_at(at(3)).unwrap().read().unwrap().total();
    let tank = g
        .tank_at(at(4))
        .unwrap()
        .read()
        .unwrap()
        .contents()
        .unwrap()
        .1;
    let loose = g
        .loose_items()
        .filter(|d| d.item == ore.0)
        .map(|d| d.count)
        .sum::<u32>();
    println!("seed={seed} pump={water} network={online}/{stock} chest={chest} tank={tank} copper={onsite}/{pipes}/{delivered} loose={loose}");
    assert_eq!((seed, water, onsite, pipes, delivered), (7, 3437, 0, 0, 6));
    assert_eq!((online, stock, chest, tank, loose), (true, 321, 40, 700, 7));
    assert_eq!(onsite + pipes + delivered, 6);
    assert!((800..=4000).contains(&water));
}

mod desktop_runtime;
