//! 工厂按 50 毫秒游戏时间一拍推进：停在哪些时刻、算出什么，都与画面帧率无关。
#![cfg(feature = "factory")]

mod common;
use common::{cfg, game_where, place_pump, pump_pos, run as settle, water_in_tank};
use mw_items::ItemStack;
use mw_play::{ProductionSnapshot, VoxelGame};
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 二分之一的整数次幂秒没有舍入，各种帧率能走到完全相同的时刻。
const RUN_SECS: f32 = 8.0;

fn pump_game() -> (VoxelGame, BlockPos) {
    let (mut g, _) = game_where(|f| f == Some("water"));
    let pump = place_pump(&mut g);
    (g, pump)
}

fn run(dt: f32) -> (ProductionSnapshot, u32) {
    let (mut g, pump) = pump_game();
    let start = g.global_time_ms();
    for _ in 0..(RUN_SECS / dt) as usize {
        g.frame(&Default::default(), dt);
    }
    assert_eq!(g.global_time_ms() - start, (RUN_SECS * 1000.0) as u64);
    let water = water_in_tank(&mut g, pump);
    (g.production_snapshot(), water)
}

#[test]
fn the_factory_only_stops_on_beats() {
    let (mut g, _) = pump_game();
    // 摆放时的零时长帧停在原处，先走过第一个拍点。
    g.frame(&Default::default(), 0.0625);
    let mut seen = Vec::new();
    for _ in 0..64 {
        g.frame(&Default::default(), 1.0 / 64.0);
        let s = g.production_snapshot();
        assert_eq!(s.fields.now_ms % 50, 0, "两拍之间工厂不动");
        assert!(s.now_ms - s.fields.now_ms < 50, "最多落后一拍");
        seen.push(s.fields.now_ms);
    }
    seen.dedup();
    assert!(
        seen.windows(2).all(|w| w[1] - w[0] == 50),
        "每拍都停：{seen:?}"
    );
}

#[test]
fn the_frame_rate_does_not_change_what_the_factory_makes() {
    let slow = run(1.0 / 16.0);
    assert!(slow.1 > 0, "抽水机要真的出水");
    for dt in [1.0 / 32.0, 1.0 / 128.0] {
        assert_eq!(run(dt), slow, "帧长 {dt} 秒");
    }
}

/// 一条管线从箱子到粉碎机（或反过来），走到 `ms` 时拆掉箱子并立刻存档。
/// 返回之后在机器、管线和地上一共还有多少矿。
fn ore_after_breaking_and_saving(chest_is_source: bool, ms: u64) -> u32 {
    let name = format!("mw-beat-{chest_is_source}-{ms}-{}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let mut g = VoxelGame::open(Some(dir.clone()), 7, cfg()).unwrap();
    settle(&mut g, 100);
    let start = pump_pos(&g).offset([0, 4, 0]);
    let at = |x| start.offset([x, 0, 0]);
    g.frame(
        &Default::default(),
        (50 - g.global_time_ms() % 50) as f32 / 1000.0,
    );
    let (chest, machine) = if chest_is_source { (0, 3) } else { (3, 0) };
    for (x, key) in [
        (chest, "base:chest"),
        (machine, "base:crusher"),
        (1, "base:pipe_t0"),
        (2, "base:pipe_t0"),
    ] {
        let id = g.registry().lookup(key).unwrap();
        g.set_block(at(x), id).unwrap();
    }
    g.frame(&Default::default(), 0.0);
    if !chest_is_source {
        assert!(g.set_arrow(at(2), at(3)));
        g.frame(&Default::default(), 0.0);
    }
    // 两拍之间存一次档，之后的货就在两拍之间起步和到达。
    g.frame(&Default::default(), 0.02);
    g.save().unwrap();
    let ore = g.items().id("copper_ore").unwrap();
    if chest_is_source {
        let chest = g.chest_at(at(chest)).unwrap();
        chest.write().unwrap().give(ItemStack::new(ore, 20));
    } else {
        let put = |m: &mut mw_machine::Machine| m.output.insert(ore.0, 20);
        g.industry()
            .unwrap()
            .with_machine(at(machine), put)
            .unwrap();
    }
    let end = g.global_time_ms() + ms;
    while g.global_time_ms() < end {
        let dt = (end - g.global_time_ms()).min(10);
        g.frame(&Default::default(), dt as f32 / 1000.0);
    }
    g.set_block(at(chest), AIR).unwrap();
    g.save().unwrap();
    let mut dropped = 0;
    for _ in 0..4 {
        let out = g.frame(&Default::default(), 0.05);
        let items = out.drops.iter().flat_map(|d| &d.items);
        dropped += items.map(|&(_, n)| n).sum::<u32>();
    }
    dropped += g.loose_items().map(|d| d.count).sum::<u32>();
    let ind = g.industry().unwrap();
    let count = |m: &mut mw_machine::Machine| m.input.count(ore.0) + m.output.count(ore.0);
    let left = ind.with_machine(at(machine), count).unwrap() + ind.pipes().in_transit();
    drop(g);
    let _ = std::fs::remove_dir_all(dir);
    left + dropped
}

#[test]
fn saving_right_after_a_chest_is_gone_keeps_every_item() {
    // 货在两拍之间起步和到达的时刻，先掉东西再补齐工厂时，这几个都会多出或少掉一批。
    for (chest_is_source, ms) in [(true, 1005), (true, 2010), (false, 2003), (false, 2025)] {
        let total = ore_after_breaking_and_saving(chest_is_source, ms);
        assert_eq!(total, 20, "箱子是起点：{chest_is_source}，第 {ms} 毫秒拆");
    }
}
