//! 模拟距离冻结与恢复：范围外畜栏暂停推进并保留脏标记，重新进入后继续推进。

use super::*;
use mw_runtime::local::Interval;
use mw_runtime::Coord;
use mw_world::{ChunkPos, WorldEvent};

struct DummyPasture {
    loaded: bool,
}

impl PastureHost for DummyPasture {
    fn loaded(&self, _: PenPos) -> bool {
        self.loaded
    }
    fn seed(&self) -> u64 {
        42
    }
    fn cell(&self, _: PenPos) -> Option<Cell> {
        Some(Cell::Grass)
    }
    fn strays(&self) -> Vec<Stray> {
        Vec::new()
    }
    fn spawn(&mut self, _: &str, _: [Coord; 3]) -> Option<u64> {
        None
    }
    fn drop_item(&mut self, _: PenPos, _: &str, _: u32) {}
    fn auto_collect(&self) -> bool {
        false
    }
}

#[test]
fn frozen_pen_skips_step_until_reentering_active_range() {
    let pos = [0, 0, 0];
    let mut host = HusbandryHost::new();
    let mut world = DummyPasture { loaded: true };
    assert_eq!(host.feed(pos, 0, &mut world), TroughUse::Fed);

    let events = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
    assert!(
        !host.step_in(0, &events, Interval { from: 0, to: 0 }, &mut world, &|_| {
            false
        })
    );
    // 注意 step_in 在没有活跃脏块且 time.to > time.from 时仍返回 true，但不推进范围外畜栏。
    let before = host.save();
    host.step_in(
        60_000,
        &[],
        Interval {
            from: 0,
            to: 60_000,
        },
        &mut world,
        &|_| false,
    );
    assert_eq!(host.save(), before, "冻结期间畜栏状态不得变化");

    assert!(host.step_in(
        60_000,
        &[],
        Interval {
            from: 60_000,
            to: 120_000,
        },
        &mut world,
        &|c| c == ChunkPos::new(0, 0, 0),
    ));
}
