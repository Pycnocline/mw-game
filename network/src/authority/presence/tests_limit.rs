//! 联机服务端水平边界校验、非法 `/tp` 与越界路标测试。

use super::*;
use crate::authority::srv_cmd::ServerCommand;
use crate::authority::TerrainModule;
use crate::dimension::DimScope;
use mw_runtime::{resolve_packs, MemoryStore, ModuleSet, WorldConfig, ENGINE_VERSION};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable, HORIZONTAL_LIMIT};
use std::sync::Arc;

#[test]
fn server_command_parsing_uses_unified_limit_and_rejects_bad_coords() {
    for bad in [
        "/tp 1e30 64 0",
        "/tp nan 64 0",
        "/tp inf 64 0",
        "/tp -inf 64 0",
        "/tp 1e309 64 0",
        "/tp 2147483647 64 0",
        "/tp -2147483648 64 0",
        "/setblock 99999999999999 64 0 base:stone",
        "/setblock nan 64 0 base:stone",
        "/setblock inf 64 0 base:stone",
    ] {
        assert!(
            ServerCommand::parse(bad).is_err(),
            "服务端应拒绝非法坐标命令：{bad}"
        );
    }

    let ok = ServerCommand::parse("/tp 40000000 64 0").expect("统一上限内应允许超过旧 3000 万");
    assert_eq!(
        ok,
        ServerCommand::Tp {
            pos: [40_000_000.0, 64.0, 0.0]
        }
    );
    let _ = HORIZONTAL_LIMIT;
}

#[test]
fn server_blocks_out_of_bounds_movement_teleport_and_waypoints() -> Result<()> {
    let ticket = [42; 32];
    let origin = ChunkPos::new(0, 0, 0);
    let mut ground = Chunk::default();
    ground.set(LocalPos::new(0, 0, 0), BlockId(1));
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new(
        (*names).clone(),
        [(origin, ground)].into(),
    ));
    let world = modules.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.grants
        .grant(hash_ticket(&ticket), PlayerId(1), 1, origin)?;
    let join = st.update_presence(&ticket, &DimScope::main(), PlayerMove::default())?;
    let start = join.pose.feet;

    // 越界 / 非有限移动请求不能改变权威位姿，也不得 panic。
    for (seq, bad_x) in [
        (1, 1e30_f32),
        (2, f32::NAN),
        (3, f32::INFINITY),
        (4, i32::MAX as f32),
    ] {
        let reply = st.update_presence(
            &ticket,
            &DimScope::main(),
            PlayerMove {
                lease: join.lease,
                sequence: seq,
                pose: Some(PlayerPose {
                    feet: [bad_x, start[1], start[2]],
                    ..join.pose
                }),
            },
        )?;
        assert_eq!(reply.pose.feet, start, "非法移动不应改变权威位姿：{bad_x}");
        assert!(!st.teleport_player(PlayerId(1), &ticket, [bad_x, start[1], start[2]]));
    }

    // 路标域在越界 / 非有限坐标下拒绝新增。
    let plan = resolve_packs(ENGINE_VERSION, &[mw_mod_waypoints::MANIFEST]).unwrap();
    let mut wp = crate::authority::waypoints::open(&plan, &mut MemoryStore::default())?
        .expect("waypoints host");
    st.waypoints = Some(wp);
    let _ = &mut st.waypoints;
    assert!(st.waypoints.is_some());
    wp = st.waypoints.take().unwrap();
    for bad in [
        [1e30_f32, 64.0, 0.0],
        [f32::NAN, 64.0, 0.0],
        [f32::INFINITY, 64.0, 0.0],
        [i32::MAX as f32, 64.0, 0.0],
    ] {
        // 通过公开的 waypoints::run 路径间接验证：直接把权威位姿设为越界会被拒绝。
        let before = wp.revision();
        wp.record_death(1, "base:overworld", bad);
        assert_eq!(wp.revision(), before, "越界死亡点不应写入：{bad:?}");
    }
    st.waypoints = Some(wp);
    if let Some(entry) = st.presence.0.get_mut(&PlayerId(1)) {
        entry.published = true;
        entry.pose.feet = [1e30_f32, 64.0, 0.0];
    }
    assert!(
        crate::authority::waypoints::run(&mut st, PlayerId(1), "add bad").is_err(),
        "权威位置越界时 /waypoint add 必须报错"
    );
    Ok(())
}

#[test]
fn speed_command_scales_both_identities_limits() {
    let budget = super::motion::Budget::new(0);
    // 100 毫秒走 8 格：原上限 22 过不去，四倍速可以。
    let far = [8., 0., 0.];
    assert!(budget
        .consume_capped(100, [0.; 3], far, false, 22.)
        .is_none());
    assert!(budget
        .consume_capped(100, [0.; 3], far, false, 88.)
        .is_some());
    // 创造身份的飞行上限一起放大。
    let fly = [80., 0., 0.];
    assert!(budget
        .consume_capped(100, [0.; 3], fly, true, 22.)
        .is_none());
    assert!(budget
        .consume_capped(100, [0.; 3], fly, true, 88.)
        .is_some());
}
