//! 模拟距离冻结与恢复：范围外掉落物保持可见，暂停积分、老化与合并，恢复后继续。

use mw_coord::Coord;
use mw_drops::{DropEnv, DropLocation, Drops, Field};

struct Floor;

impl Field for Floor {
    fn solid(&self, cell: [Coord; 3]) -> bool {
        cell[1] <= 0
    }
    fn wet(&self, _cell: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _cell: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

#[test]
fn drops_outside_active_chunks_stay_visible_unaged_and_unmerged() {
    let mut drops = Drops::new();
    let far_pos = [160.5, 5.0, 0.5]; // chunk (10, 0, 0)
    let id1 = drops.spawn(far_pos, [0.0, 0.0, 0.0], 1, 2, 1.0).unwrap();
    let id2 = drops.spawn(far_pos, [0.0, 0.0, 0.0], 1, 3, 1.0).unwrap();
    let near_id = drops
        .spawn([0.5, 5.0, 0.5], [0.0, 0.0, 0.0], 1, 1, 1.0)
        .unwrap();

    let env = DropEnv::overworld(drops.params.gravity, drops.params.terminal);
    let ow = DropLocation::overworld();
    let only_origin = |c: [Coord; 3]| c[0] == 0 && c[2] == 0;

    for _ in 0..20 {
        drops.tick_in_chunks(&ow, 0.05, &env, &Floor, &|_| 64, &only_origin);
    }

    assert_eq!(drops.len(), 3, "超距掉落物不得被合并或清理");
    let d1 = drops.iter().find(|d| d.id == id1).unwrap();
    let d2 = drops.iter().find(|d| d.id == id2).unwrap();
    let dn = drops.iter().find(|d| d.id == near_id).unwrap();
    assert_eq!(d1.pos, far_pos);
    assert_eq!(d2.pos, far_pos);
    assert_eq!(d1.age, 0.0);
    assert_eq!(d2.age, 0.0);
    assert_eq!(d1.delay, 1.0);
    assert!(dn.pos[1] < 5.0, "模拟范围内掉落物应正常下落");

    // 恢复进入模拟范围后：应下落、老化、扣冷却并合并。
    drops.tick_in_chunks(&ow, 0.05, &env, &Floor, &|_| 64, &|_| true);
    assert_eq!(drops.len(), 2, "恢复后同格同类超距掉落物应合并");
    let merged = drops.iter().find(|d| d.id == id1 || d.id == id2).unwrap();
    assert_eq!(merged.count, 5);
    assert!(merged.pos[1] < 5.0);
    assert!(merged.age > 0.0);
}
