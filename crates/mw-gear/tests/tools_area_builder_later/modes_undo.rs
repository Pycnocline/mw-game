//! 卷尺、测绘桩、移动、铺线、机器配置与撤销的玩法验收。

use super::*;
use mw_gear::tools_area_builder_later::modes::*;
use mw_gear::tools_area_builder_later::undo::*;
use std::collections::BTreeMap;

#[test]
fn measure_tape_reads_distance_and_volume() {
    let e = entry("base:measure_tape");
    assert_eq!(e["fields"]["places_blocks"], false);
    assert_eq!(e["fields"]["consumed"], false);
    let m = measure([2, 5, 3], [-3, 9, 3]);
    assert_eq!(m.distance, [5, 4, 0]);
    assert_eq!(m.size, [6, 5, 1]);
    assert_eq!(m.volume, 30);
    assert_eq!(e["fields"]["dotted_line_ms"], DOTTED_LINE_MS);
    assert!(dotted_line_visible(1_000, 60_999));
    assert!(!dotted_line_visible(1_000, 61_000));
}

#[test]
fn stakes_become_selection() {
    assert!(stake_selection(&[[0, 0, 0]]).is_none());
    assert!(stake_selection(&[[0, 0, 0], [1, 1, 1], [2, 2, 2]]).is_none());
    let r = stake_selection(&[[9, 0, 9], [0, 4, 0]]).unwrap();
    assert_eq!((r.min, r.max, r.volume()), ([0, 0, 0], [9, 4, 9], 500));
}

#[test]
fn move_counts_both_sides() {
    let r = Region::from_corners([0, 0, 0], [3, 3, 3]);
    let p = plan_move(r, [10, 0, 0], 5);
    assert_eq!((p.operations, p.energy, p.undo_records), (128, 640, 2));
    assert_eq!(p.to, Region::from_corners([10, 0, 0], [13, 3, 3]));
}

#[test]
fn route_picks_corner_shapes_and_stops_when_short() {
    let path = [[0, 0, 0], [3, 0, 0], [3, 0, 2]];
    let full = plan_route(&path, 100, 10).unwrap();
    assert_eq!(full.placed.len(), 6);
    let shapes: Vec<Shape> = full.placed.iter().map(|c| c.shape).collect();
    assert_eq!(
        shapes,
        [
            Shape::End,
            Shape::Straight,
            Shape::Straight,
            Shape::Corner,
            Shape::Straight,
            Shape::End
        ]
    );
    assert_eq!((full.stopped_at, full.energy), (None, 60));
    let short = plan_route(&path, 2, 10).unwrap();
    assert_eq!(
        (short.placed.len(), short.stopped_at, short.energy),
        (2, Some([2, 0, 0]), 20)
    );
    assert!(plan_route(&[[0, 0, 0], [1, 1, 0]], 9, 10).is_none());
}

#[test]
fn copy_paste_keeps_config_only() {
    let m = Machine {
        config: MachineConfig {
            faces: [1, 2, 0, 0, 3, 0],
            tier: 2,
            filter: vec!["base:iron".into()],
        },
        inventory: 40,
        progress: 700,
        reserved: 8,
    };
    let before = m.clone();
    let p = paste_config(&copy_config(&m));
    assert_eq!(p.config, m.config);
    assert_eq!((p.inventory, p.progress, p.reserved), (0, 0, 0));
    assert_eq!(m, before);
}

/// 测试用世界：格子方块与版本。
#[derive(Default)]
struct World {
    cells: BTreeMap<Cell, (u32, u32)>,
}

impl World {
    fn set(&mut self, log: &mut Vec<Vec<Change>>, ops: &[(Cell, u32)]) {
        let mut rec = Vec::new();
        for &(cell, after) in ops {
            let (before, v) = self.cells.get(&cell).copied().unwrap_or((0, 0));
            rec.push(Change {
                cell,
                before,
                after,
                version_before: v,
                version_after: v + 1,
            });
            self.cells.insert(cell, (after, v + 1));
        }
        log.push(rec);
    }
    fn ver(&self, c: Cell) -> u32 {
        self.cells.get(&c).map_or(0, |x| x.1)
    }
    fn block(&self, c: Cell) -> u32 {
        self.cells.get(&c).map_or(0, |x| x.0)
    }
}

#[test]
fn undo_keeps_five_and_restores_in_reverse() {
    let (a, b) = ([0, 0, 0], [1, 0, 0]);
    let mut w = World::default();
    let mut recs = Vec::new();
    w.set(&mut recs, &[(a, 1)]); // 第 1 次
    w.set(&mut recs, &[(b, 2)]);
    w.set(&mut recs, &[(a, 3)]);
    w.set(&mut recs, &[(b, 4)]);
    w.set(&mut recs, &[(a, 5)]);
    w.set(&mut recs, &[(a, 6)]); // 最后两次同一格
    let mut log = UndoLog::default();
    for r in recs {
        log.push(r);
    }
    assert_eq!(log.len(), UNDO_DEPTH);
    for _ in 0..5 {
        for c in log.undo(|c| w.ver(c)).unwrap() {
            w.cells.insert(c.cell, (c.before, c.version_before));
        }
    }
    // 回到第 1 次之后的布局。
    assert_eq!((w.block(a), w.block(b)), (1, 0));
    assert_eq!(log.undo(|c| w.ver(c)), Err(UndoError::Nothing));
}

#[test]
fn undo_refuses_on_version_mismatch_and_keeps_record() {
    let c = [4, 4, 4];
    let mut w = World::default();
    let mut recs = Vec::new();
    w.set(&mut recs, &[(c, 7)]);
    let mut log = UndoLog::default();
    log.push(recs.remove(0));
    // 别人又在原格放了同种方块：版本变了。
    w.cells.insert(c, (7, 5));
    assert_eq!(log.undo(|x| w.ver(x)), Err(UndoError::Conflict { cell: c }));
    assert_eq!(log.len(), 1);
    // 空改动不入账。
    log.push(Vec::new());
    assert_eq!(log.len(), 1);
}

#[test]
fn data_entries_match_description() {
    assert_eq!(
        entry("base:ui_area_mode_move")["fields"]["counts_undo_both"],
        true
    );
    assert_eq!(
        entry("base:ui_area_mode_route")["fields"]["stops_when_short"],
        "current_position"
    );
    assert_eq!(
        entry("base:area_link")["fields"]["without_link"],
        "backpack_only"
    );
    assert_eq!(
        entry("base:surveyor_stake")["fields"]["dotted_frame_between_two"],
        true
    );
}
