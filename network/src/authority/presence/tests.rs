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
    // 别人手里的东西按服务端背包告知，只在变化时发。
    st.players.admit(PlayerId(2), None, [0.; 3], 0);
    st.players.give(PlayerId(2), "stone", 1, 0)?;
    let lease = st.presence.0[&PlayerId(1)].lease;
    let report = |st: &mut AuthorityState, sequence| {
        let pose = Some(st.presence.0[&PlayerId(1)].pose);
        let input = PlayerMove {
            lease,
            sequence,
            pose,
        };
        st.update_presence(&a, &DimScope::main(), input)
    };
    assert_eq!(report(&mut st, 2)?.held, Some(vec![(2, "stone".into())]));
    assert_eq!(report(&mut st, 3)?.held, None);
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

fn state_with_regional_grant(
    ticket: [u8; 32],
    player: u64,
) -> Result<(AuthorityState, tempfile::TempDir)> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("access");
    let mut key = String::new();
    use std::fmt::Write;
    for b in hash_ticket(&ticket) {
        write!(key, "{b:02x}")?;
    }
    std::fs::write(
        &file,
        format!("revision 1\n{key} {player} 1 0 0 0\nregion {player} edit -32 -8 -32 32 8 32\n"),
    )?;
    let (_, grants) = crate::authority::AuthorityGrants::from_access_file(&file)?;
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
    st.save_dir = dir.path().join("world");
    let mut reg = mw_world::Registry::new();
    let _ = reg.register(mw_world::BlockDef::solid("base:stone", 1));
    mw_save::DirStore::create(&st.save_dir, &reg, mw_save::WorldMeta::default())?;
    st.grants = grants;
    Ok((st, dir))
}

#[test]
fn lease_zero_tracks_position_immediately_for_regional_grants() -> Result<()> {
    let ticket = [21; 32];
    let (mut st, _dir) = state_with_regional_grant(ticket, 1)?;
    let neighbor = ChunkPos::new(1, 0, 0);
    assert!(st.grants.authorize(&ticket, neighbor).is_none());
    let join = st.update_presence(&ticket, &DimScope::main(), PlayerMove::default())?;
    assert_eq!(join.sequence, 0);
    assert!(
        st.grants.authorize(&ticket, neighbor).is_some(),
        "lease == 0 首登后出生点周边视距块应立即可授权"
    );
    assert!(st.grants.in_use(neighbor));
    Ok(())
}

#[test]
fn aborted_landing_approach_expires_and_releases_in_use() -> Result<()> {
    let ticket = [22; 32];
    let (mut st, _dir) = state_with_regional_grant(ticket, 1)?;
    let remembered = [195.5, 66.0, -189.5];
    let near_remembered = ChunkPos::new(13, 4, -12);
    st.ensure_player(PlayerId(1), &ticket, 0)?;
    st.players
        .change_dimension(PlayerId(1), st.cur_dim.as_str(), Some(remembered));
    assert!(!st.grants.in_use(near_remembered));

    // 模拟仅完成 fetch_spawn 后直接断线，未建立位姿租约。
    super::super::spawn::prepare_landing(&mut st, &ticket);
    assert!(st.grants.in_use(near_remembered));

    // 超时前仍保留着陆视距，供正常客户端拉取碰撞块。
    st.expire_players();
    assert!(st.grants.in_use(near_remembered));

    // 超过 APPROACH_LEASE_MS 后自动回收，不永久占用 in_use。
    st.started -= std::time::Duration::from_millis(APPROACH_LEASE_MS + 100);
    st.expire_players();
    assert!(
        !st.grants.in_use(near_remembered),
        "未建租约的着陆窗口超时后必须释放 in_use"
    );
    Ok(())
}

#[test]
fn low_food_tightens_server_horizontal_speed_cap() -> Result<()> {
    let ticket = [42; 32];
    let (mut st, _dir) = state_with_regional_grant(ticket, 1)?;
    st.diets
        .state
        .insert(1, mw_mod_diet::PlayerDiet::from_text("standard 6").unwrap());
    assert!(st.diets.sprint_blocked(1));
    let join = st.update_presence(&ticket, &DimScope::main(), PlayerMove::default())?;
    let step = |seq, dx: f32| PlayerPath {
        lease: join.lease,
        turn: 0,
        unsettled: false,
        steps: vec![mw_wire::PathStep {
            sequence: seq,
            age_ms: 0,
            pose: PlayerPose {
                feet: [join.pose.feet[0] + dx, join.pose.feet[1], join.pose.feet[2]],
                ..join.pose
            },
        }],
    };
    // 初始 0.1 s 额度：低饱食上限 5.8 m/s，走 1.0 m 被拒（不采纳），走 0.4 m 允许。
    let rejected = st.follow_path(&ticket, &DimScope::main(), &step(1, 1.0))?;
    assert_eq!(rejected.sequence, 0, "低饱食时拒绝疾跑速度步");
    let turn = rejected.turn;
    let ok = st.follow_path(
        &ticket,
        &DimScope::main(),
        &PlayerPath {
            turn,
            ..step(2, 0.4)
        },
    )?;
    assert_eq!(ok.sequence, 2, "低饱食时正常步行速度可通过");
    Ok(())
}
