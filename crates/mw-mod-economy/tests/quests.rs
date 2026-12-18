//! 验证命令去重、快照、跨线程分段时间和禁用恢复。
use mw_mod_economy::{EconomyModule, EconomySnapshot, ECONOMY_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(EconomyModule)
        .build(WorldConfig {
            threads,
            ..Default::default()
        })
        .unwrap()
}
fn run(w: &mut World, player: u64, op: u64, cmd: &str) -> bool {
    let c = RawCmd {
        target: ECONOMY_ID.into(),
        player,
        op,
        expected_revision: w.snapshot::<EconomySnapshot>().unwrap().0,
        payload: cmd.as_bytes().to_vec(),
    };
    let Ok(r) = w.submit(c.clone()) else {
        return false;
    };
    assert_eq!(w.submit(c).unwrap(), r);
    true
}
fn snap(w: &World) -> &EconomySnapshot {
    w.snapshot::<EconomySnapshot>().unwrap().1
}
fn compare(commands: &[(u64, &str)], split: u64, end: u64) -> World {
    let mut first: Option<World> = None;
    for threads in [1, 2, 4, 8] {
        let mut w = world(threads);
        for (i, &(player, cmd)) in commands.iter().enumerate() {
            assert!(run(&mut w, player, i as u64 + 1, cmd), "{cmd}");
        }
        if threads == 1 {
            w.advance(end).unwrap();
        } else {
            w.advance(split).unwrap();
            let mut store = MemoryStore::default();
            w.save(&mut store).unwrap();
            let mut off = ModuleSet::new()
                .add(EconomyModule)
                .disable(ECONOMY_ID)
                .build(WorldConfig::default())
                .unwrap();
            off.load(&mut store).unwrap();
            off.save(&mut store).unwrap();
            off.step().unwrap();
            let mut b = world(threads);
            b.load(&mut store).unwrap();
            assert_eq!(w.digest(), b.digest());
            b.advance(end - split).unwrap();
            w = b;
        }
        if let Some(reference) = &first {
            assert_eq!(w.digest(), reference.digest());
        } else {
            first = Some(w);
        }
    }
    first.unwrap()
}

#[test]
fn team_rewards_with_personal_bags_and_daily_exchange() {
    let mut w = compare(
        &[
            (0, "observe 1 1 place base:crusher"),
            (0, "observe 2 1 obtain base:torch"),
            (1, "claim crusher"),
            (1, "claim torch"),
            (1, "open 1 0"),
            (1, "buy wire 1"),
            (1, "help base:crusher"),
        ],
        500000,
        1200000,
    );
    assert_eq!(snap(&w).trophies.len(), 1);
    assert_eq!(snap(&w).goals["torch"], (1, Some(1), true));
    assert_eq!(snap(&w).day, 1);
    let p = &snap(&w).players[&1];
    assert_eq!(p.coins, 2);
    assert_eq!(p.bought["wire"], 0);
    assert_eq!(p.inbox["wire"], 32);
    assert_eq!(p.inbox.len(), 2);
    assert_eq!(p.help, mw_economy::Help::Guide("base:guide_crusher".into()));
    let before = p.inbox.clone();
    assert!(run(&mut w, 1, 8, "open 1 0"));
    assert_eq!(snap(&w).players[&1].inbox, before);
    let digest = w.digest();
    assert!(!run(&mut w, 2, 9, "open 1 0"));
    assert!(!run(&mut w, 2, 10, "claim torch"));
    assert!(!run(
        &mut w,
        1,
        11,
        "observe 3 1 deliver base:steel_plate 100"
    ));
    assert_eq!(w.digest(), digest);
}
#[test]
fn repeated_observations_and_claims_do_not_duplicate_rewards() {
    let mut w = compare(
        &[
            (0, "observe 22 1 deliver base:steel_plate 40"),
            (0, "observe 22 1 deliver base:steel_plate 40"),
            (0, "observe 23 1 cancel"),
            (0, "observe 24 1 obtain base:torch"),
            (1, "claim torch"),
        ],
        100,
        200,
    );
    assert_eq!(snap(&w).goals["plates"], (40, None, false));
    assert!(!run(&mut w, 1, 6, "claim plates"));
    assert!(run(
        &mut w,
        0,
        7,
        "observe 25 2 deliver base:steel_plate 60"
    ));
    assert!(run(&mut w, 1, 8, "claim plates"));
    assert!(!run(&mut w, 2, 9, "claim plates"));
    assert!(run(&mut w, 1, 10, "open 1 0"));
    assert_eq!(snap(&w).players[&1].coins, 5);
    assert_eq!(snap(&w).players[&1].inbox.len(), 1);
}
#[test]
fn permission_does_not_depend_on_payload() {
    let mut w = world(1);
    for (i, cmd) in [
        "reward 1 1",
        "stage_set 1 2",
        "day_set 2",
        "bag_issue 1 1 2",
        "milestone first 10 1",
        "observe 1 1 obtain base:torch",
        "energy 1 1",
        "finish 1 1",
    ]
    .iter()
    .enumerate()
    {
        assert!(!run(&mut w, 1, i as u64 + 1, cmd));
    }
    assert!(run(&mut w, 0, 11, "bag_issue 100 2 1"));
    assert!(!run(&mut w, 0, 12, "bag_issue 100 1 1"));
    assert!(!run(&mut w, 1, 13, "bag_open 2 1 0 1"));
    assert!(run(&mut w, 2, 14, "bag_open 2 1 0 1"));
    assert!(run(&mut w, 2, 15, "open 1 0"));
    assert_eq!(snap(&w).total_bags_opened, 1);
    assert_eq!(snap(&w).players[&2].inbox.len(), 1);
}
