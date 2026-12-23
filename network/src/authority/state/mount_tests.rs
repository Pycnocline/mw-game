//! 多人常驻区块预算扩展与上限兜底淘汰回归测试。

use super::*;
use crate::authority::{hash_ticket, AuthorityGrants, TerrainModule};
use crate::RequestError;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::PlayerId;
use mw_world::{Chunk, ChunkPos, NameTable};
use std::fs;
use std::sync::Arc;

fn make_state_with_regional_players(players: &[(u64, [u8; 32])]) -> Result<AuthorityState> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("access");
    let mut text = String::from("revision 1\n");
    for &(id, ticket) in players {
        use std::fmt::Write;
        for b in hash_ticket(&ticket) {
            write!(text, "{b:02x}")?;
        }
        writeln!(text, " {id} 1 0 0 0")?;
        writeln!(text, "region {id} edit -32 -8 -32 32 8 32")?;
    }
    fs::write(&file, text)?;
    let (_, grants) = AuthorityGrants::from_access_file(&file)?;
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*names).clone(), Default::default()));
    let world = modules.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.grants = grants;
    for pos in st.grants.positions() {
        st.load_tickets.protect_spawn_chunk(pos);
    }
    // 出生块预驻留一次，与真实开服一致。
    st.install_with_limit(ChunkPos::new(0, 0, 0), Chunk::default(), 4096, &[])?;
    Ok(st)
}

#[test]
fn two_distant_players_mount_over_4096_chunks_without_busy() -> Result<()> {
    let mut st = make_state_with_regional_players(&[(1, [1; 32]), (2, [2; 32])])?;
    let c1 = ChunkPos::new(0, 4, 0);
    let c2 = ChunkPos::new(12, 4, -12);
    st.grants.track_position(PlayerId(1), [8.0, 66.0, 8.0]);
    st.grants.track_position(PlayerId(2), [195.0, 66.0, -189.0]);
    let centers = st.grants.active_centers();
    assert_eq!(centers.len(), 2);

    // 在两名玩家各自的 (±8, ±4, ±8) 窗口内合计挂载超过 4,096 个互不重叠区块。
    let mut mounted = BTreeSet::new();
    for center in [c1, c2] {
        for dx in -8..=8 {
            for dy in -4..=4 {
                for dz in -8..=8 {
                    let pos = ChunkPos::new(center.x + dx, center.y + dy, center.z + dz);
                    if !mounted.insert(pos) {
                        continue;
                    }
                    let limit = st.resident_limit_for_test(&centers);
                    st.install_with_limit(pos, Chunk::default(), limit, &centers)?;
                    if mounted.len() >= 4500 {
                        break;
                    }
                }
                if mounted.len() >= 4500 {
                    break;
                }
            }
            if mounted.len() >= 4500 {
                break;
            }
        }
        if mounted.len() >= 4500 {
            break;
        }
    }
    assert!(mounted.len() >= 4500);
    assert!(st.resident.len() >= 4500);
    Ok(())
}

#[test]
fn hard_cap_fallback_evicts_farthest_clean_and_preserves_dirty_and_spawn() -> Result<()> {
    let mut st = make_state_with_regional_players(&[(1, [1; 32])])?;
    st.grants.track_position(PlayerId(1), [8.0, 8.0, 8.0]);
    let centers = st.grants.active_centers();
    let spawn = ChunkPos::new(0, 0, 0);
    let dirty = ChunkPos::new(8, 0, 0);
    let near = ChunkPos::new(1, 0, 0);
    let far = ChunkPos::new(7, 3, 7);
    let incoming = ChunkPos::new(2, 0, 0);

    for pos in [dirty, near, far] {
        st.install_with_limit(pos, Chunk::default(), 16, &centers)?;
    }
    st.dirty_chunks.insert(dirty);
    assert_eq!(st.resident.len(), 4);

    // 上限为 4 且全部 4 块都处于玩家窗口内：兜底淘汰最远的干净非出生块 `far`。
    st.install_with_limit(incoming, Chunk::default(), 4, &centers)?;
    assert_eq!(st.resident.len(), 4);
    assert!(!st.resident.contains(&far), "最远的干净非出生块应被淘汰");
    assert!(st.resident.contains(&spawn), "出生区块不得被淘汰");
    assert!(st.resident.contains(&dirty), "未落盘脏块不得被淘汰");
    assert!(st.resident.contains(&near), "近处块应保留");
    assert!(st.resident.contains(&incoming), "新块应挂载成功");

    // 当全部常驻块都为出生块或未落盘脏块时，仍须返回 Busy 保护编辑。
    st.dirty_chunks.insert(near);
    st.dirty_chunks.insert(incoming);
    let err = st
        .install_with_limit(ChunkPos::new(3, 0, 0), Chunk::default(), 4, &centers)
        .unwrap_err();
    assert_eq!(RequestError::of(&err), Some(RequestError::Busy));
    Ok(())
}

#[test]
fn one_player_can_fill_the_whole_default_view() -> Result<()> {
    let mut st = make_state_with_regional_players(&[(1, [1; 32])])?;
    st.grants.track_position(PlayerId(1), [8.0, 8.0, 8.0]);
    let centers = st.grants.active_centers();
    let [h, v] = st.grants.view_radius().map(usize::from);
    let window = (2 * h + 1) * (2 * h + 1) * (2 * v + 1);
    assert_eq!(
        st.resident_limit_for_test(&centers),
        window + st.load_tickets.world_chunk_count()
    );
    // 开服者收窄范围时不低于原来的底数。
    st.grants.set_view_radius([4, 2]);
    assert_eq!(st.resident_limit_for_test(&centers), 4096);
    Ok(())
}
