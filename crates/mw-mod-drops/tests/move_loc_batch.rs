//! 多行 `move_loc` 原子迁出命令测试：保留稳定编号、件数与冷却，可一次把整车掉落迁回主世界。

use mw_mod_drops::{DropLocation, DropsModule, DropsSnapshot, DROPS_ID};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};

#[test]
fn multiline_move_loc_evacuates_all_drops_atomically() {
    let mut set = ModuleSet::new();
    set.add(DropsModule);
    let mut world = set
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let rev = world.revision(DROPS_ID).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: rev,
            payload: concat!(
                "spawn_in 1500 1200 2500 500 0 0 1 3 400 base:overworld 1 9 space:9\n",
                "spawn_in 3500 1200 2500 0 1000 0 2 5 200 base:overworld 1 9 space:9"
            )
            .as_bytes()
            .to_vec(),
        })
        .unwrap();

    let rev = world.revision(DROPS_ID).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 2,
            expected_revision: rev,
            payload: concat!(
                "move_loc 0 11500 6200 22500 2500 0 0 base:overworld 0 base:world\n",
                "move_loc 1 13500 6200 22500 2000 1000 0 base:overworld 0 base:world"
            )
            .as_bytes()
            .to_vec(),
        })
        .unwrap();

    let snap = world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    assert_eq!(snap.drops.len(), 2);
    assert_eq!(snap.location_of(0), DropLocation::overworld());
    assert_eq!(snap.location_of(1), DropLocation::overworld());
    assert_eq!(snap.drops[0].pos, [11.5, 6.2, 22.5]);
    assert_eq!(snap.drops[0].vel, [2.5, 0.0, 0.0]);
    assert_eq!(snap.drops[0].count, 3);
    assert_eq!(snap.drops[1].pos, [13.5, 6.2, 22.5]);
    assert_eq!(snap.drops[1].vel, [2.0, 1.0, 0.0]);
    assert_eq!(snap.drops[1].count, 5);
}

#[test]
fn multiline_move_loc_rejects_missing_id_without_partial_mutation() {
    let mut set = ModuleSet::new();
    set.add(DropsModule);
    let mut world = set
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let rev = world.revision(DROPS_ID).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: rev,
            payload: b"spawn_in 1500 1200 2500 0 0 0 1 3 0 base:overworld 1 9 space:9".to_vec(),
        })
        .unwrap();

    let rev = world.revision(DROPS_ID).unwrap();
    let err = world.submit(RawCmd {
        target: DROPS_ID.into(),
        player: 1,
        op: 2,
        expected_revision: rev,
        payload: concat!(
            "move_loc 0 11500 6200 22500 0 0 0 base:overworld 0 base:world\n",
            "move_loc 999 13500 6200 22500 0 0 0 base:overworld 0 base:world"
        )
        .as_bytes()
        .to_vec(),
    });
    assert!(err.is_err(), "missing id in batch must be rejected");
    let snap = world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    assert_eq!(
        snap.location_of(0),
        DropLocation::in_space("base:overworld", 9)
    );
    assert_eq!(snap.drops[0].pos, [1.5, 1.2, 2.5]);
}
