//! 服务端载具掉落物离开边界、消失迁出与单机/联机速度交接一致性测试。

use super::block_table::BlockTable;
use super::drop_field::ServerDropField;
use super::drop_space::{plan_pickup, ServerSpaceDrops};
use super::drop_space_exit::release_drop_to_outer;
use super::pack_wire;
use super::state::AuthorityState;
use super::terrain::TerrainModule;
use mw_mod_drops::{release_to_outer_vel, DropLocation, DropsSnapshot, DROPS_ID};
use mw_motion::{Pose, Quat};
use mw_runtime::{ModuleSet, PackPlan, RawCmd, WorldConfig};
use mw_session::PlayerId;
use mw_space_store::SpaceKey;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, Registry, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

fn make_state(floor_y: i32) -> AuthorityState {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    reg.register(BlockDef::solid(mw_factory_host::VACUUM_BLOCK, 1))
        .unwrap();
    let names = Arc::new(NameTable::from_registry(&reg));
    let items_reg = mw_sandbox::builtin().unwrap().0;
    let table = Arc::new(BlockTable::build(names.names(), &items_reg).unwrap());
    let items = Arc::new(NameTable::from_names(vec!["stone".into()]));
    let stone = reg.lookup("base:stone").unwrap();
    let mut chunk = Chunk::filled(AIR);
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(BlockPos::new(x, floor_y, z).local(), stone);
        }
    }
    let field = ServerDropField::with_table(Arc::clone(&table));
    let space_drops = ServerSpaceDrops::default();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let plan = PackPlan {
        ordered: Vec::new(),
    };
    pack_wire::add_drops_with_field(
        &mut set,
        Some(&plan),
        &names,
        None,
        Arc::new(field.clone()),
        Arc::new(space_drops.clone()),
        mw_mod_drops::SimGate::default(),
    );
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let pub_map = Arc::new(std::sync::RwLock::new(BTreeMap::new()));
    let mut st = AuthorityState::for_test(world, names, items, pub_map, BTreeMap::new());
    st.block_table = table;
    st.drop_field = field;
    st.space_drops = space_drops;
    st.sync_drop_fields();
    st
}

#[test]
fn release_drop_to_outer_matches_release_to_outer_vel_with_spin() {
    let pose = Pose {
        at: [10.0, 6.0, 20.0],
        turn: Quat::about([0.0, 1.0, 0.0], std::f64::consts::FRAC_PI_2),
        velocity: [4.0, 0.0, -1.0],
        spin: [0.0, 0.5, 0.0],
    };
    let local_pos = [2.0f32, 1.5, 0.0];
    let local_vel = [1.0f32, -2.0, 0.0];
    let (out_pos, out_vel) = release_drop_to_outer(local_pos, local_vel, pose);

    let expected_pos = pose.point_out(local_pos.map(f64::from));
    let expected_vel = release_to_outer_vel(
        pose.way_out(local_vel.map(f64::from)),
        pose.surface_velocity(expected_pos),
    );
    for i in 0..3 {
        assert!((out_pos[i] - expected_pos[i] as f32).abs() < 1e-5);
        assert!((out_vel[i] - expected_vel[i] as f32).abs() < 1e-5);
    }
}

#[test]
fn orphaned_space_drop_evacuates_to_overworld_and_is_pickable() {
    let mut st = make_state(4);
    let rev = st.world.revision(DROPS_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: rev,
            payload: b"spawn_in 3500 7000 3500 0 0 0 0 4 0 base:overworld 1 42 space:42".to_vec(),
        })
        .unwrap();

    // 空间 42 不存在于 `st.decks.spaces` 时，步进后应自动迁回主世界。
    st.step_world().unwrap();
    let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    assert_eq!(snap.drops.len(), 1);
    assert_eq!(snap.location_of(0), DropLocation::overworld());
    assert_eq!(snap.drops[0].count, 4);

    // 迁回后继续推进会落在真实地面（y = 5.125）。
    for _ in 0..30 {
        st.step_world().unwrap();
    }
    let landed = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    assert!(
        (landed.drops[0].pos[1] - 5.125).abs() < 0.2,
        "expected landing on floor top 5.125, got {}",
        landed.drops[0].pos[1]
    );

    // 主世界玩家可以拾取该掉落物。
    let p = PlayerId(10);
    st.admit_player(p, None, [3.5, 5.0, 3.5], 0);
    st.stand_for_test(p, [3.5, 5.0, 3.5]);
    let mut expect = Vec::new();
    plan_pickup(&st, p, 0, 0, &mut expect)
        .expect("overworld player should be able to pick up evacuated drop");
}

#[test]
fn evacuate_spaces_payload_preserves_all_drops_with_pose_handoff() {
    let mut st = make_state(4);
    let rev = st.world.revision(DROPS_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: rev,
            payload: concat!(
                "spawn_in 1000 1500 2000 500 0 0 0 3 0 base:overworld 1 7 space:7\n",
                "spawn_in 2000 1500 3000 0 1000 0 0 5 0 base:overworld 1 7 space:7"
            )
            .as_bytes()
            .to_vec(),
        })
        .unwrap();
    let pose = Pose {
        at: [10.0, 5.0, 20.0],
        turn: Quat::IDENTITY,
        velocity: [2.0, 0.0, -1.0],
        spin: [0.0; 3],
    };
    let payload = st
        .evacuate_spaces_payload(&[(SpaceKey(7), Some(pose))])
        .expect("应生成迁出载荷");
    let (_, _, _, _) = st.drops_evacuate_part(1, Some(2), &payload);
    let rev = st.world.revision(DROPS_ID).unwrap();
    st.submit_drops_part((1, 2, rev), payload).unwrap();

    let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    assert_eq!(snap.drops.len(), 2);
    assert_eq!(snap.location_of(0), DropLocation::overworld());
    assert_eq!(snap.location_of(1), DropLocation::overworld());
    assert_eq!(snap.drops[0].pos, [11.0, 6.5, 22.0]);
    assert_eq!(snap.drops[0].vel, [2.5, 0.0, -1.0]);
    assert_eq!(snap.drops[0].count, 3);
    assert_eq!(snap.drops[1].pos, [12.0, 6.5, 23.0]);
    assert_eq!(snap.drops[1].vel, [2.0, 1.0, -1.0]);
    assert_eq!(snap.drops[1].count, 5);
}

#[test]
fn merge_evacuate_combines_spawn_and_evacuate_atomically_for_last_block_dig() {
    let mut st = make_state(4);
    let rev = st.world.revision(DROPS_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: rev,
            payload: b"spawn_in 500 1500 500 0 0 0 0 2 0 base:overworld 1 11 space:11".to_vec(),
        })
        .unwrap();
    let pose = Pose {
        at: [20.0, 6.0, 30.0],
        turn: Quat::IDENTITY,
        velocity: [3.0, 0.0, 0.0],
        spin: [0.0; 3],
    };
    let spawn = Some(b"spawn 20500 6500 30500 0 0 0 0 1 400".to_vec());
    let merged = super::exec_deck_drops::merge_evacuate(
        &st,
        spawn,
        &[SpaceKey(11)],
        &[(SpaceKey(11), pose)],
    )
    .expect("应合并挖掘掉落与载具消失迁出载荷");
    let rev = st.world.revision(DROPS_ID).unwrap();
    st.submit_drops_part((1, 2, rev), merged).unwrap();
    let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    assert_eq!(snap.drops.len(), 2);
    assert_eq!(snap.location_of(0), DropLocation::overworld());
    assert_eq!(snap.location_of(1), DropLocation::overworld());
    assert_eq!(snap.drops[0].pos, [20.5, 7.5, 30.5]);
    assert_eq!(snap.drops[0].vel, [3.0, 0.0, 0.0]);
    assert_eq!(snap.drops[1].pos, [20.5, 6.5, 30.5]);
}
