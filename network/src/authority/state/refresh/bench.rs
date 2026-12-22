//! 8,000 区块发布基准：同口径对比修复前全量重建与修复后脏集增量刷新。

use super::tests::{build_fixture, make_drop, place};
use super::*;
use crate::authority::publish::group_drops;
use std::time::{Duration, Instant};

const WARMUP_TICKS: usize = 5;
const BENCH_TICKS: usize = 20;
const BENCH_EDITS: usize = 5;

fn grid_positions() -> BTreeSet<ChunkPos> {
    let mut positions = BTreeSet::new();
    for x in 0..20 {
        for y in 0..20 {
            for z in 0..20 {
                positions.insert(ChunkPos::new(x, y, z));
            }
        }
    }
    positions
}

fn thousand_drops() -> Vec<mw_mod_drops::DropView> {
    (0..1000u64)
        .map(|i| {
            make_drop(
                i + 1,
                [
                    ((i % 20) as f32) * 16.0 + 2.0,
                    (((i / 400) % 20) as f32) * 16.0 + 1.0,
                    (((i / 20) % 20) as f32) * 16.0 + 2.0,
                ],
                0,
                1,
            )
        })
        .collect()
}

/// 复现 PR #1113 修复前的全量重建发布路径，仅用于基准对比。
fn full_rebuild_publications(st: &mut AuthorityState) -> Result<usize> {
    let cur_terrain = st.world.revision(TERRAIN_ID).unwrap_or(0);
    let cur_drops = st.world.revision(DROPS_ID).unwrap_or(0);
    if cur_terrain == st.last_terrain_rev && cur_drops == st.last_drops_rev {
        return Ok(0);
    }
    let rev = st.next_scene_rev;
    st.next_scene_rev = rev.checked_add(1).context("scene revision overflow")?;
    let terrain = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?
        .1;
    let drops = if st.drops_enabled {
        st.world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .map(|(_, s)| s.clone())
            .unwrap_or_default()
    } else {
        DropsSnapshot::default()
    };
    let mut by_chunk = group_drops(&drops, &st.items, st.explicit_items)?;
    let mut pubs = st
        .publications
        .write()
        .map_err(|_| anyhow!("publications unavailable"))?;
    let mut encoded = 0usize;
    for (&pos, chunk) in &terrain.chunks {
        let scene = Scene {
            pos,
            revision: rev,
            chunk: chunk.clone(),
            entities: by_chunk.remove(&pos).unwrap_or_default(),
            tones: None,
        };
        let next = encode_publication(
            pubs.get(&pos).map(Arc::as_ref),
            scene,
            &st.blocks,
            &st.items,
        )?;
        pubs.insert(pos, Arc::new(next));
        encoded += 1;
    }
    st.last_terrain_rev = cur_terrain;
    st.last_drops_rev = cur_drops;
    Ok(encoded)
}

fn run_bench<F>(label: &str, mut refresh: F)
where
    F: FnMut(&mut AuthorityState) -> Result<usize>,
{
    let (mut st, _) = build_fixture(&grid_positions(), thousand_drops());

    // 预热：1 次单格编辑 + WARMUP_TICKS 拍静止掉落物。
    place(&mut st, 0, 0, 0, 1);
    let _ = refresh(&mut st).unwrap();
    for _ in 0..WARMUP_TICKS {
        st.world.step().unwrap();
        let _ = refresh(&mut st).unwrap();
    }

    let mut total_edit = Duration::ZERO;
    let mut edit_encoded = 0usize;
    for i in 0..BENCH_EDITS {
        place(&mut st, 1, 2, 3 + i as i32, (i + 2) as u64);
        let t0 = Instant::now();
        edit_encoded += refresh(&mut st).unwrap();
        total_edit += t0.elapsed();
    }
    let avg_edit_ms = total_edit.as_secs_f64() * 1000.0 / BENCH_EDITS as f64;
    let avg_edit_encoded = edit_encoded as f64 / BENCH_EDITS as f64;

    let mut total_tick = Duration::ZERO;
    let mut tick_encoded = 0usize;
    for _ in 0..BENCH_TICKS {
        st.world.step().unwrap();
        let t = Instant::now();
        tick_encoded += refresh(&mut st).unwrap();
        total_tick += t.elapsed();
    }
    let avg_tick_ms = total_tick.as_secs_f64() * 1000.0 / BENCH_TICKS as f64;
    let avg_tick_encoded = tick_encoded as f64 / BENCH_TICKS as f64;
    println!(
        "{label}: chunks=8000 drops=1000 warmup={WARMUP_TICKS} \
         edit_1_block={avg_edit_ms:.3} ms (avg over {BENCH_EDITS} edits, encoded={avg_edit_encoded:.1}), \
         stationary_drop_tick={avg_tick_ms:.3} ms (avg over {BENCH_TICKS} ticks, encoded={avg_tick_encoded:.1})"
    );
}

#[test]
#[ignore]
fn baseline_full_rebuild_bench() {
    run_bench("BEFORE", full_rebuild_publications);
}

#[test]
#[ignore]
fn optimized_publish_bench() {
    run_bench("AFTER", refresh_publications);
}
