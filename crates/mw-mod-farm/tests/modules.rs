//! 温室模块：生长加速缩短阶段（两个即减半）、收获模块把工效从 116 提到 136、换控制器拆下模块、读档一致。
use mw_mod_farm::{FarmModule, FarmSnapshot, FARM_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn world() -> World {
    ModuleSet::new()
        .add(FarmModule)
        .build(WorldConfig::default())
        .unwrap()
}
fn submit(w: &mut World, op: u64, line: &str) -> bool {
    let c = RawCmd {
        target: FARM_ID.into(),
        expected_revision: w.snapshot::<FarmSnapshot>().unwrap().0,
        op,
        player: 2,
        payload: line.as_bytes().to_vec(),
    };
    w.submit(c).is_ok()
}
fn view(w: &World) -> &FarmSnapshot {
    w.snapshot::<FarmSnapshot>().unwrap().1
}

/// 种下 64 株小麦，返回第一次收获的时刻（秒）与件数。
fn first_harvest(w: &mut World) -> (u64, u64) {
    assert!(submit(w, 100, "supply 1000 1000000"));
    assert!(submit(w, 101, "greenhouse 0 base:crop_wheat 64"));
    for second in 1..100_000 {
        w.advance(1000).unwrap();
        let n: u64 = view(w).outputs.values().sum();
        if n > 0 {
            return (second, n);
        }
    }
    panic!("一直没有收获");
}

#[test]
fn two_growth_modules_halve_the_time() {
    let (base, _) = first_harvest(&mut world());
    let mut w = world();
    assert!(submit(&mut w, 1, "gh_module add growth"));
    assert!(submit(&mut w, 2, "gh_module add growth"));
    assert!(!submit(&mut w, 3, "gh_module add growth"), "至多 2 个");
    assert_eq!(view(&w).power_w, 32 + 16);
    let (fast, _) = first_harvest(&mut w);
    assert!(fast.abs_diff(base / 2) <= 2, "{fast} 应约为 {base} 的一半");
}

#[test]
fn harvest_module_needs_tier_four_and_adds_twenty_points() {
    let mut low = world();
    assert!(!submit(&mut low, 1, "gh_module add harvest"));
    let mut plain = world();
    assert!(submit(&mut plain, 1, "controller 4"));
    let (_, without) = first_harvest(&mut plain);
    let mut w = world();
    assert!(submit(&mut w, 1, "controller 4"));
    assert!(submit(&mut w, 2, "gh_module add harvest"));
    let (_, with) = first_harvest(&mut w);
    // 野生性状结实 2：工效 116%，加模块 136%。
    assert!(
        (with * 116).abs_diff(without * 136) <= 136,
        "{with} 对 {without}"
    );
}

#[test]
fn switching_controller_removes_modules_and_reload_keeps_them() {
    let mut w = world();
    assert!(submit(&mut w, 1, "gh_module add growth"));
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut r = world();
    r.load(&mut store).unwrap();
    assert_eq!(view(&r).modules.growth, 1);
    assert!(submit(&mut r, 2, "controller 4"));
    assert_eq!(view(&r).modules.growth, 0);
    assert!(!submit(&mut r, 3, "gh_module remove growth"));
}
