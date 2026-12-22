//! 在运行中的世界上原地读入一份没有自动化域的存档，旧的运输图不能留下来。
use super::live::observer;
use mw_mod_automation::{AutomationSnapshot, Connected, Route, AUTOMATION_ID as A};
use mw_mod_logistics::{LogisticsModule, LOGISTICS_ID as L};
use mw_runtime::{BlockPos, MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn world(automation: bool) -> World {
    let mut set = ModuleSet::new();
    set.add(LogisticsModule);
    if automation {
        set.add(Connected(observer));
    }
    set.build(WorldConfig::default()).unwrap()
}

fn run(w: &mut World, first: u64, commands: &[(&str, &str)]) {
    for (op, (target, text)) in (first..).zip(commands) {
        w.submit(RawCmd {
            target: (*target).into(),
            player: 1,
            op,
            expected_revision: w.revision(target).unwrap(),
            payload: text.as_bytes().to_vec(),
        })
        .unwrap_or_else(|e| panic!("{text} {e:?}"));
    }
}

#[test]
fn loading_a_save_without_automation_drops_the_old_lanes() {
    let chests = [
        (L, "chest_add 0 0 0 1 64"),
        (L, "chest_add 1 0 0 1 64"),
        (L, "chest_add 2 0 0 1 64"),
    ];
    let mut w = world(true);
    run(&mut w, 1, &chests);
    run(
        &mut w,
        4,
        &[
            (L, "link_item 0 0 0 2 0 0 1 1"),
            (A, "place 0 1 0 1 1"),
            (A, "watch 0 1 0 base:coal 5"),
            (A, "bind 0 1 0 base:coal 3 0 0 0 2 0 0 4"),
        ],
    );
    w.advance(2000).unwrap();
    let route = |w: &World, x| {
        let (_, desks) = w.snapshot::<AutomationSnapshot>().unwrap();
        desks[&BlockPos::new(x, 1, 0)].route.clone()
    };
    assert!(matches!(route(&w, 0), Route::Ready { .. }));

    // 另一个世界没有线路，物流修订号却正好相同。
    let mut other = world(false);
    run(&mut other, 1, &chests);
    run(&mut other, 4, &[(L, "tag_set 0 0 0 1")]);
    assert_eq!(w.revision(L), other.revision(L));
    let mut store = MemoryStore::default();
    other.save(&mut store).unwrap();
    w.load(&mut store).unwrap();
    run(
        &mut w,
        100,
        &[
            (A, "place 1 1 0 1 1"),
            (A, "watch 1 1 0 base:iron 5"),
            (A, "bind 1 1 0 base:iron 9 0 0 0 2 0 0 4"),
        ],
    );
    w.advance(3000).unwrap();
    assert_eq!(route(&w, 0), Route::Unreachable);
    assert_eq!(route(&w, 1), Route::Unreachable);
}
