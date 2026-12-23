//! 离原点很远时，刷怪落点、安静区、地面设施和存读档要和原点处一样（Issue #2474）。

use mw_mod_combat::host::{Cell, CombatHost, Ground};
use mw_mod_combat::{CombatModule, CombatSnapshot, COMBAT_ID};
use mw_runtime::{Coord, MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

/// 一片全黑的平地。
struct Flat;

impl Ground for Flat {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        Some(Cell {
            solid: p[1] < 64,
            liquid: false,
        })
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }
}

/// 水平偏移；64 位下再加测超出 32 位的位置。
fn far() -> Vec<Coord> {
    let blocks: &[i64] = if std::mem::size_of::<Coord>() > 4 {
        &[0, 2_147_487_744, 99_900_000_000, -99_900_000_000]
    } else {
        &[0, 1_000_000_000, -1_000_000_000]
    };
    blocks
        .iter()
        .filter_map(|&v| Coord::try_from(v).ok())
        .collect()
}

/// 落点相对玩家的偏移与种类。
fn spawn_near(off: Coord) -> ([Coord; 3], &'static str) {
    let mut host = CombatHost::new(7);
    let at = off as f64;
    let feet = [at + 0.5, 64.0, -at + 0.5];
    let plan = host
        .plan_spawn(100_000, 0, feet, &Flat)
        .expect("平地黑夜应能刷");
    host.set_quiet_zones(vec![([off, 64, -off], 24)]);
    assert!(host.plan_spawn(100_000, 0, feet, &Flat).is_none());
    let rel = [plan.feet[0] - off, plan.feet[1], plan.feet[2] + off];
    (rel, plan.kind)
}

#[test]
fn spawn_plan_and_quiet_zone_are_the_same_far_away() {
    let near = spawn_near(0);
    for off in far() {
        assert_eq!(spawn_near(off), near, "偏移 {off}");
    }
}

fn world() -> World {
    let mut set = ModuleSet::new();
    set.add(CombatModule);
    set.build(WorldConfig {
        seed: 17,
        ..Default::default()
    })
    .unwrap()
}

#[test]
fn ground_sites_keep_their_cells_through_reload() {
    for off in far() {
        let mut w = world();
        let cmds = [
            format!("barricade {off} 2 {}", -off),
            format!("siren {off} 3 {}", -off),
        ];
        for (op, line) in (1..).zip(cmds) {
            w.submit(RawCmd {
                target: COMBAT_ID.into(),
                player: 1,
                op,
                expected_revision: w.revision(COMBAT_ID).unwrap(),
                payload: line.into_bytes(),
            })
            .unwrap();
        }
        let mut store = MemoryStore::default();
        w.save(&mut store).unwrap();
        let mut next = world();
        next.load(&mut store).unwrap();
        assert_eq!(w.digest(), next.digest(), "偏移 {off}");
        let sites = &next.snapshot::<CombatSnapshot>().unwrap().1.later.sites;
        assert!(sites.barricades.contains_key(&[off, 2, -off]));
        assert!(sites.sirens.contains_key(&[off, 3, -off]));
    }
}
