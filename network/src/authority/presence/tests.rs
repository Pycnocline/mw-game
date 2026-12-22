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
    let budget = Budget::new(0).consume(0, [0.; 3], [2., 0., 0.]).unwrap();
    assert!(budget.consume(0, [2., 0., 0.], [3., 0., 0.]).is_none());
    assert!(budget.consume(50, [2., 0., 0.], [3., 0., 0.]).is_some());
    assert!(budget
        .consume(60_000, [2., 0., 0.], [500., 0., 0.])
        .is_none());
}

#[test]
fn only_collision_boxes_block_movement() {
    // 编号即下标；水、草与打开的门不挡人，石头和关着的门挡人。
    let cases = [
        ("base:water", true),
        ("base:tall_grass", true),
        ("base:torch_floor", true),
        ("base:wooden_door_lower_open", true),
        ("base:stone", false),
        ("base:wooden_door_lower_closed", false),
    ];
    for (name, passable) in cases {
        let origin = ChunkPos::new(0, 0, 0);
        let mut chunk = Chunk::default();
        chunk.set(LocalPos::new(2, 1, 2), BlockId(1));
        let names = Arc::new(NameTable::from_names(vec!["base:air".into(), name.into()]));
        let mut modules = ModuleSet::new();
        modules.add(TerrainModule::new(
            (*names).clone(),
            [(origin, chunk)].into(),
        ));
        let world = modules.build(WorldConfig::default()).unwrap();
        let mut st = AuthorityState::for_test(
            world,
            names.clone(),
            names,
            Default::default(),
            Default::default(),
        );
        let ticket = [9; 32];
        st.grants
            .grant(hash_ticket(&ticket), PlayerId(1), 1, origin)
            .unwrap();
        // 沿 z 方向穿过该格；打开的门贴着 x 侧边框，走格子中线。
        assert_eq!(
            clear(&st, &ticket, [2.5, 1., 1.0], [2.5, 1., 4.0]),
            passable,
            "{name}"
        );
    }
}
