//! 停留留存规则（`DwellTracker`）与 `World::mark_modified` 单元测试。

use mw_coord::coord;
use mw_world::{Chunk, ChunkPos, DwellTracker, World, DEFAULT_DWELL_MS, DWELL_MAX_ENTRIES};

const MAIN: &str = "base:overworld";
const OTHER: &str = "base:nether";

#[test]
fn retains_all_27_chunks_at_threshold_and_not_before() {
    let mut tracker = DwellTracker::new(DEFAULT_DWELL_MS);
    let center = ChunkPos::new(1, 2, 3);

    // 累计 119 秒：不留存。
    let newly = tracker.advance(MAIN, &[center], 119_000);
    assert!(newly.is_empty());
    assert_eq!(tracker.pending_len(), 27);
    assert_eq!(tracker.retained_len(), 0);
    assert_eq!(tracker.pending_ms(MAIN, center), Some(119_000));
    assert!(!tracker.is_retained(MAIN, center));

    // 再累计 999 毫秒（共 119.999 秒）：仍不留存。
    assert!(tracker.advance(MAIN, &[center], 999).is_empty());
    assert_eq!(tracker.retained_len(), 0);

    // 最后 1 毫秒（共 120.000 秒）：3×3×3 共 27 块全部留存。
    let newly = tracker.advance(MAIN, &[center], 1);
    assert_eq!(newly.len(), 27);
    assert_eq!(tracker.pending_len(), 0);
    assert_eq!(tracker.retained_len(), 27);
    for dy in -1..=1 {
        for dz in -1..=1 {
            for dx in -1..=1 {
                let p = ChunkPos::new(center.x + dx, center.y + dy, center.z + dz);
                assert!(tracker.is_retained(MAIN, p));
                assert!(newly.contains(&p));
            }
        }
    }

    // 再次推进不会重复上报已留存区块。
    assert!(tracker.advance(MAIN, &[center], 5_000).is_empty());
    assert_eq!(tracker.retained_len(), 27);
}

#[test]
fn paused_and_disabled_do_not_advance() {
    let mut tracker = DwellTracker::new(DEFAULT_DWELL_MS);
    let c = ChunkPos::new(0, 0, 0);
    assert!(tracker.advance(MAIN, &[c], 0).is_empty());
    assert_eq!(tracker.pending_len(), 0);

    tracker.advance(MAIN, &[c], 5_000);
    assert!(tracker.advance(MAIN, &[c], 0).is_empty());
    assert_eq!(tracker.pending_ms(MAIN, c), Some(5_000));

    let mut disabled = DwellTracker::new(0);
    assert!(disabled.advance(MAIN, &[c], 500_000).is_empty());
    assert_eq!(disabled.pending_len(), 0);
    assert_eq!(disabled.retained_len(), 0);
}

#[test]
fn overlapping_players_count_once_per_game_time_step() {
    let mut tracker = DwellTracker::new(DEFAULT_DWELL_MS);
    let p1 = ChunkPos::new(0, 0, 0);
    let p2 = ChunkPos::new(1, 0, 0);
    assert!(tracker.advance(MAIN, &[p1, p2], 10_000).is_empty());
    // 两名玩家共同覆盖 (0,0,0) 与 (1,0,0)，累计时间仍为 10 秒而非 20 秒。
    assert_eq!(tracker.pending_ms(MAIN, p1), Some(10_000));
    assert_eq!(tracker.pending_ms(MAIN, p2), Some(10_000));
    // 非重叠边缘区块同样为 10 秒。
    assert_eq!(
        tracker.pending_ms(MAIN, ChunkPos::new(-1, 0, 0)),
        Some(10_000)
    );
    assert_eq!(
        tracker.pending_ms(MAIN, ChunkPos::new(2, 0, 0)),
        Some(10_000)
    );
}

#[test]
fn hz_20_and_hz_60_produce_identical_retention() {
    let c = ChunkPos::new(4, 1, -2);
    let mut t20 = DwellTracker::new(DEFAULT_DWELL_MS);
    let mut t60 = DwellTracker::new(DEFAULT_DWELL_MS);

    let mut r20 = Vec::new();
    for step in 0..(120 * 20) {
        let got = t20.advance(MAIN, &[c], 50);
        if !got.is_empty() {
            r20.push(((step + 1) * 50, got));
        }
    }

    // 模拟 60 Hz 整数毫秒累加（每 3 帧 17+17+16 = 50 ms，无浮点误差）。
    let mut elapsed = 0u64;
    let mut r60 = Vec::new();
    for step in 0..(120 * 60) {
        let dt = if step % 3 == 2 { 16 } else { 17 };
        elapsed += dt;
        let got = t60.advance(MAIN, &[c], dt);
        if !got.is_empty() {
            r60.push((elapsed, got));
        }
    }

    assert_eq!(r20, r60);
    assert_eq!(r20.len(), 1);
    assert_eq!(r20[0].0, DEFAULT_DWELL_MS);
}

#[test]
fn lru_evicts_oldest_pending_beyond_8192_and_persists_across_unload() {
    assert_eq!(DWELL_MAX_ENTRIES, 8_192);
    let mut tracker = DwellTracker::new(DEFAULT_DWELL_MS);
    // 先访问 (0,0,0) 一带（27 块）。
    let first = ChunkPos::new(0, 0, 0);
    tracker.advance(MAIN, &[first], 5_000);
    assert_eq!(tracker.pending_ms(MAIN, first), Some(5_000));

    // 随后推进足够多互不重叠的 3×3×3 区块，总量远超 8192。
    let batch_count = (DWELL_MAX_ENTRIES / 27) + 10;
    for i in 1..=batch_count {
        let far = ChunkPos::new(coord(i as i32 * 4), 0, 0);
        tracker.advance(MAIN, &[far], 1_000);
    }
    assert_eq!(tracker.pending_len(), DWELL_MAX_ENTRIES);
    // 最久未访问的 first 已被 LRU 淘汰，重新访问从 0 重新计。
    assert_eq!(tracker.pending_ms(MAIN, first), None);
    let newest = ChunkPos::new(coord(batch_count as i32 * 4), 0, 0);
    assert_eq!(tracker.pending_ms(MAIN, newest), Some(1_000));
}

#[test]
fn dimensions_are_isolated_and_clear_resets() {
    let mut tracker = DwellTracker::new(10_000);
    let c = ChunkPos::new(0, 0, 0);
    assert!(tracker.advance(MAIN, &[c], 6_000).is_empty());
    assert_eq!(tracker.pending_ms(MAIN, c), Some(6_000));
    assert_eq!(tracker.pending_ms(OTHER, c), None);

    assert!(tracker.advance(OTHER, &[c], 4_000).is_empty());
    assert_eq!(tracker.pending_ms(MAIN, c), Some(6_000));
    assert_eq!(tracker.pending_ms(OTHER, c), Some(4_000));

    let got = tracker.advance(MAIN, &[c], 4_000);
    assert_eq!(got.len(), 27);
    assert!(tracker.is_retained(MAIN, c));
    assert!(!tracker.is_retained(OTHER, c));

    tracker.clear();
    assert_eq!(tracker.pending_len(), 0);
    assert_eq!(tracker.retained_len(), 0);
    assert_eq!(tracker.pending_ms(OTHER, c), None);
    assert!(!tracker.is_retained(MAIN, c));
}

#[test]
fn unloaded_chunk_stays_pending_until_loaded_and_mark_modified_has_no_side_effects() {
    let mut tracker = DwellTracker::new(10_000);
    let c = ChunkPos::new(2, 0, 0);
    assert!(tracker
        .advance_loaded(MAIN, &[c], 10_000, |_| false)
        .is_empty());
    assert!(!tracker.is_retained(MAIN, c));
    assert_eq!(tracker.pending_ms(MAIN, c), Some(10_000));

    let got = tracker.advance_loaded(MAIN, &[c], 1_000, |p| p == c);
    assert_eq!(got, vec![c]);
    assert!(tracker.is_retained(MAIN, c));
    assert!(!tracker.is_retained(MAIN, ChunkPos::new(3, 0, 0)));

    let mut world = World::new();
    assert!(!world.mark_modified(c));
    world.insert_chunk(c, Chunk::default());
    // 清空 insert_chunk 产生的事件与脏标记，单独核对 mark_modified 的副作用。
    let _ = world.drain_events();
    let _ = world.take_dirty();
    assert!(!world.is_modified(c));

    assert!(world.mark_modified(c));
    assert!(world.is_modified(c));
    assert!(world.pending_events().is_empty());
    assert!(world.take_dirty().is_empty());
    assert_eq!(world.take_modified(), vec![c]);
    assert!(!world.is_modified(c));
}
