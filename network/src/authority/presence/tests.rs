//! 验证授权与视距取交集，过期租约不能复活，且移动预算不会被频繁轮询重置。
use super::*;
use crate::authority::TerrainModule;
use crate::dimension::{DimScope, DimensionId};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
use std::sync::Arc;

#[test]
fn authorization_range_and_lease_are_all_required() -> Result<()> {
    let a = [10; 32];
    let b = [11; 32];
    let origin = ChunkPos::new(0, 0, 0);
    let mut terrain = Chunk::default();
    terrain.set(LocalPos::new(0, 0, 0), BlockId(1));
    terrain.set(LocalPos::new(2, 1, 0), BlockId(1));
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new(
        (*names).clone(),
        [(origin, terrain)].into(),
    ));
    let world = modules.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    for (ticket, id) in [(a, 1), (b, 2)] {
        st.grants
            .grant(hash_ticket(&ticket), PlayerId(id), 1, origin)?;
        let join = st.update_presence(&ticket, &DimScope::main(), PlayerMove::default())?;
        st.update_presence(
            &ticket,
            &DimScope::main(),
            PlayerMove {
                lease: join.lease,
                sequence: 1,
                pose: Some(join.pose),
            },
        )?;
    }
    assert_eq!(st.visible(PlayerId(1), &a).len(), 1);
    // 同坐标但在另一个维度的玩家互不可见；回到同一维度后恢复。
    let deep = DimensionId::parse("expedition:deep").unwrap();
    st.dims.declare(deep.clone());
    st.dims.switch(PlayerId(2), deep).unwrap();
    assert!(st.visible(PlayerId(1), &a).is_empty());
    assert!(st.visible(PlayerId(2), &b).is_empty());
    st.dims.switch(PlayerId(2), DimensionId::main()).unwrap();
    assert_eq!(st.visible(PlayerId(1), &a).len(), 1);
    assert!(
        !clear(&st, &a, [0.5, 1., 0.5], [3.5, 1., 0.5]),
        "移动不能穿过中间的墙"
    );
    assert_eq!(chunk([-0.1, 1., 0.]), ChunkPos::new(-1, 0, 0));
    assert!(in_view(origin, ChunkPos::new(8, 4, -8)));
    assert!(!in_view(origin, ChunkPos::new(9, 0, 0)));
    assert!(!in_view(origin, ChunkPos::new(0, 5, 0)));
    st.started -= std::time::Duration::from_millis(LEASE_MS + 100);
    st.expire_players();
    assert!(st.presence.0.is_empty());
    assert!(st.player_position(PlayerId(1)).is_none());
    Ok(())
}

#[test]
fn only_simulation_time_restores_movement_budget() {
    let spend = |b: &Budget, ms, from, to| b.consume(ms, from, to, false);
    let budget = spend(&Budget::new(0), 0, [0.; 3], [2., 0., 0.]).unwrap();
    assert!(spend(&budget, 0, [2., 0., 0.], [3., 0., 0.]).is_none());
    assert!(spend(&budget, 50, [2., 0., 0.], [3., 0., 0.]).is_some());
    assert!(spend(&budget, 60_000, [2., 0., 0.], [500., 0., 0.]).is_none());
}

#[test]
fn creative_identity_may_fly_at_cruise_speed() {
    let budget = Budget::new(0);
    // 100 毫秒飞 20 格（200 格每秒），竖直同样。
    let to = [20., 20., 0.];
    assert!(budget.consume(100, [0.; 3], to, true).is_some());
    assert!(budget.consume(100, [0.; 3], to, false).is_none());
    assert!(budget.consume(100, [0.; 3], [90., 0., 0.], true).is_none());
}

#[test]
fn only_server_recorded_creative_players_keep_up_cruise_flight() -> Result<()> {
    let ticket = [12; 32];
    let origin = ChunkPos::new(0, 0, 0);
    // 只在出生点脚下放一格地面，前方全空。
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
    let at = |sequence, x: f32| PlayerMove {
        lease: join.lease,
        sequence,
        pose: Some(PlayerPose {
            feet: [x, join.pose.feet[1], join.pose.feet[2]],
            ..join.pose
        }),
    };
    // 模拟时间没走，只有初始额度 0.1 秒：普通身份走不了 10 格，创造身份走得了。
    let far = join.pose.feet[0] + 10.;
    let seen = st.update_presence(&ticket, &DimScope::main(), at(1, far))?;
    assert_eq!(seen.pose.feet, join.pose.feet);
    let mut core = mw_mod_player::PlayerCore::new(mw_mod_player::Pose {
        pos: [0.; 3],
        yaw: 0.,
        pitch: 0.,
    });
    core.mode = mw_mod_player::Mode::Creative;
    st.players.state.insert(1, core, 0);
    let seen = st.update_presence(&ticket, &DimScope::main(), at(2, far))?;
    assert_eq!(seen.pose.feet[0], far);
    Ok(())
}
