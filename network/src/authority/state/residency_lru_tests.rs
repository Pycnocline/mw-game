//! LRU 淘汰顺序、平局规则、不可淘汰保护与多维度驻留隔离验收测试。

use super::dim_slot::DimSlot;
use super::residency_tests::{build_state, center_feet, move_to, PLAYER};
use super::*;
use crate::authority::TerrainModule;
use crate::RequestError;
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_world::{Chunk, ChunkPos};
use mw_worldgen::dimension::DimensionId;
use std::sync::Arc;

#[test]
fn lru_eviction_order_and_distance_coord_tie_break() -> Result<()> {
    let mut st = build_state([1, 1])?;
    let spawn = ChunkPos::new(0, 0, 0);
    let a = ChunkPos::new(4, 0, 0);
    let b = ChunkPos::new(10, 0, 0);
    let c = ChunkPos::new(16, 0, 0);
    let away = ChunkPos::new(30, 0, 0);
    st.install_with_limit(spawn, Chunk::default(), 16, &[])?;

    // 按 A -> B -> C -> A 顺序访问，游戏时间依次推进：A(150)、C(100)、B(50)。
    move_to(&mut st, a);
    st.install_with_limit(a, Chunk::default(), 16, &st.active_centers())?;
    st.world.step().unwrap();
    move_to(&mut st, b);
    st.install_with_limit(b, Chunk::default(), 16, &st.active_centers())?;
    st.world.step().unwrap();
    move_to(&mut st, c);
    st.install_with_limit(c, Chunk::default(), 16, &st.active_centers())?;
    st.world.step().unwrap();
    move_to(&mut st, a);
    st.world.step().unwrap();
    move_to(&mut st, away);

    // 反向排列 VecDeque 验证淘汰目标不依赖插入顺序：最先淘汰 B（50），而非最早插入的 A（150）。
    st.resident = st.resident.iter().copied().rev().collect();
    let incoming = ChunkPos::new(31, 0, 0);
    st.install_with_limit(incoming, Chunk::default(), 4, &st.active_centers())?;
    assert!(!st.resident.contains(&b), "最久未用的 B 应最先淘汰");
    assert!(st.resident.contains(&a));
    assert!(st.resident.contains(&c));

    // 时间戳相同按距最近活跃中心距离平方最远淘汰。
    let d_far = ChunkPos::new(20, 0, 0);
    let d_near_pos = ChunkPos::new(25, 0, 0);
    let d_near_neg = ChunkPos::new(24, 0, 0);
    let mut st2 = build_state([1, 1])?;
    let center = ChunkPos::new(30, 0, 0);
    move_to(&mut st2, center);
    for p in [d_near_pos, d_far, d_near_neg] {
        st2.install_with_limit(p, Chunk::default(), 16, &st2.active_centers())?;
        st2.last_in_window.insert(p, 50);
    }
    st2.install_with_limit(center, Chunk::default(), 3, &st2.active_centers())?;
    assert!(!st2.resident.contains(&d_far), "同时间戳应先淘汰最远块");

    // 同时间同距离下无论 VecDeque 插入顺序如何，均按区块坐标升序淘汰。
    let e_hi = ChunkPos::new(10, 0, 0);
    let e_lo = ChunkPos::new(-10, 0, 0);
    for order in [[e_hi, e_lo], [e_lo, e_hi]] {
        let mut st3 = build_state([1, 1])?;
        move_to(&mut st3, ChunkPos::new(0, 0, 0));
        for p in order {
            st3.install_with_limit(p, Chunk::default(), 16, &st3.active_centers())?;
            st3.last_in_window.insert(p, 50);
        }
        st3.install_with_limit(
            ChunkPos::new(0, 0, 0),
            Chunk::default(),
            2,
            &st3.active_centers(),
        )?;
        assert!(
            !st3.resident.contains(&e_lo),
            "同时间同距离应按坐标升序淘汰"
        );
    }
    Ok(())
}

#[test]
fn dirty_exact_grant_and_force_loaded_are_protected() -> Result<()> {
    let mut st = build_state([1, 1])?;
    let spawn = ChunkPos::new(0, 0, 0);
    let dirty = ChunkPos::new(4, 0, 0);
    let forced = ChunkPos::new(8, 0, 0);
    let away = ChunkPos::new(24, 0, 0);
    for p in [spawn, dirty, forced] {
        st.install_with_limit(p, Chunk::default(), 16, &[])?;
    }
    st.dirty_chunks.insert(dirty);
    st.set_force_loaded(forced, true);
    move_to(&mut st, away);

    // 停放中但仍脏的块与出生块均停放，强制加载块保持活跃。
    assert!(!st.wildlife.is_loaded(spawn));
    assert!(!st.wildlife.is_loaded(dirty));
    assert!(st.wildlife.is_loaded(forced));

    // 全部常驻块均受保护时，淘汰返回 Busy。
    let err = st
        .install_with_limit(away, Chunk::default(), 3, &st.active_centers())
        .unwrap_err();
    assert_eq!(RequestError::of(&err), Some(RequestError::Busy));

    // 取消强制加载后立即停放并恢复可淘汰。
    st.set_force_loaded(forced, false);
    assert!(!st.wildlife.is_loaded(forced));
    st.install_with_limit(away, Chunk::default(), 3, &st.active_centers())?;
    assert!(!st.resident.contains(&forced));
    assert!(st.resident.contains(&spawn));
    assert!(st.resident.contains(&dirty));
    Ok(())
}

#[test]
fn dim_slot_isolates_residency_and_lru_timestamps() -> Result<()> {
    let mut st = build_state([1, 1])?;
    let deep = DimensionId::parse("expedition:deep").unwrap();
    st.dims.declare(deep.clone());
    st.dims.mount(deep.clone());
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*st.blocks).clone(), Default::default()));
    let deep_world = modules.build(WorldConfig::default()).unwrap();
    let deep_wildlife = Wildlife::open(
        &mut MemoryStore::default(),
        7,
        0,
        &BTreeSet::new(),
        Default::default(),
    )?;
    let slot = DimSlot::new(
        deep_world,
        Default::default(),
        super::super::chests::ChestHost::new(Arc::clone(st.chests.items())),
        deep_wildlife,
        Default::default(),
        None,
        Default::default(),
    );
    st.parked.insert(deep.clone(), slot);

    let p = ChunkPos::new(2, 0, 0);
    st.world.step().unwrap();
    move_to(&mut st, p);
    st.install_with_limit(p, Chunk::default(), 16, &st.active_centers())?;
    st.set_force_loaded(p, true);
    let main_ts = st.last_in_window.get(&p).copied();
    assert_eq!(main_ts, Some(st.world.now_ms()));

    // 切到额外维度后，主维度的驻留、时间戳与强制加载互不串扰。
    st.in_dim(&deep, |st| -> Result<()> {
        assert!(!st.is_resident(p));
        assert!(st.last_in_window.is_empty());
        assert!(!st.is_force_loaded(p));
        st.world.step().unwrap();
        st.world.step().unwrap();
        st.dims.switch(PLAYER, deep.clone()).unwrap();
        st.grants.track_position(PLAYER, center_feet(p));
        st.install_with_limit(p, Chunk::default(), 16, &st.active_centers())?;
        st.reconcile_residency();
        assert_eq!(st.last_in_window.get(&p).copied(), Some(st.world.now_ms()));
        assert!(st.wildlife.is_loaded(p));
        Ok(())
    })??;
    // 主维度记录保持原样，且玩家已切往 deep，主维度不因 deep 玩家坐标保持非强制块活跃。
    assert_eq!(st.last_in_window.get(&p).copied(), main_ts);
    assert!(st.is_force_loaded(p));
    assert!(!st
        .grants
        .in_active_window(p, |id| st.dims.current(id).dim == st.cur_dim));
    Ok(())
}
