//! 逐对参照实现。包括跨 64 堆分组的尾项换入、非零附加数据与细小浮点距离。

use mw_coord::Coord;
use mw_drops::{Drops, Field, ItemDrop};

struct Clear;
impl Field for Clear {
    fn solid(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.; 2]
    }
}

type Pile = (ItemDrop, u32);

fn limit(item: u32) -> u32 {
    [1, 9, 16, 64][item as usize % 4]
}

fn exhaustive(mut rows: Vec<Pile>, radius: f32) -> Vec<Pile> {
    let mut i = 0;
    while i < rows.len() {
        let mut j = i + 1;
        while j < rows.len() {
            let ((a, x), (b, y)) = (rows[i], rows[j]);
            let distance: f32 = (0..3).map(|k| (a.pos[k] - b.pos[k]).powi(2)).sum();
            let n = limit(a.item).saturating_sub(a.count).min(b.count);
            if a.item == b.item && x == y && distance <= radius * radius && n > 0 {
                rows[i].0.count += n;
                rows[i].0.delay = a.delay.max(b.delay);
                rows[i].0.age = a.age.min(b.age);
                if n == b.count {
                    rows.swap_remove(j);
                    continue;
                }
                rows[j].0.count -= n;
            }
            j += 1;
        }
        i += 1;
    }
    rows
}

fn check(rows: Vec<Pile>, radius: f32) {
    let mut actual = Drops::new();
    let mut expected = Drops::new();
    let next = rows.len() as u64 + 1;
    actual.params.merge_radius = radius;
    actual.load(rows.clone(), next).unwrap();
    actual.tick(0., &Clear, &limit);
    let wanted = exhaustive(rows, radius);
    expected.load(wanted, next).unwrap();
    assert_eq!(actual.to_bytes(), expected.to_bytes());
}

fn pile(i: usize, x: f32, item: u32) -> ItemDrop {
    ItemDrop {
        id: i as u64 + 1,
        pos: [x, 1., 0.],
        vel: [0.; 3],
        age: (i % 7) as f32,
        delay: (i % 9) as f32 * 0.125,
        item,
        count: 1,
    }
}

#[test]
fn repeated_tail_moves_change_both_item_and_location_in_one_word() {
    let mut rows: Vec<_> = (0..260).map(|i| (pile(i, i as f32 * 8., 2), 0)).collect();
    rows[0] = (pile(0, -0.5, 3), 1);
    rows[63] = (pile(63, 0.25, 3), 1);
    rows[259] = (pile(259, -1.25, 3), 1);
    // 尾项换入已扫过的页以后，仍可吸收下一页同键的堆，不能沿用旧位置的位图。
    rows[258] = (pile(258, 21.5, 17), 2);
    rows[129] = (pile(129, 21.45, 17), 2);
    rows[128] = (pile(128, 21.45, 17), 3);
    check(rows, 0.75);
}

#[test]
fn different_counts_keys_and_distances_keep_identical_save_bytes() {
    let mut seed = 1637u64;
    let mut draw = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as u32
    };
    for n in [0, 1, 63, 64, 65, 127, 128, 129, 191, 192, 255, 512, 768] {
        for radius in [0., 0.5, 0.75, 0.99999, 1., 2.5] {
            let rows = (0..n)
                .map(|i| {
                    let mut d = pile(i, (draw() % 91) as f32 / 8. - 6., draw() % 6);
                    d.pos[1] = (draw() % 9) as f32 * 0.25;
                    d.pos[2] = (draw() % 5) as f32 * 0.125;
                    d.count = 1 + draw() % 9;
                    (d, draw() % 3)
                })
                .collect();
            check(rows, radius);
        }
    }
}

#[test]
fn partial_then_complete_take_preserves_unrelated_data() {
    let mut d = Drops::new();
    let a = d.spawn_with([0.; 3], [0.; 3], 2, 4, 6, 0.).unwrap();
    let b = d.spawn_with([0.; 3], [0.; 3], 2, 6, 5, 0.).unwrap();
    assert_eq!(d.take(a, 3), 3);
    assert_eq!(d.data_of(a), 4);
    assert_eq!(d.take(a, 9), 3);
    assert_eq!(d.data_of(a), 0);
    assert_eq!(d.data_of(b), 6);
    let mut back = Drops::new();
    back.restore(&d.to_bytes()).unwrap();
    assert_eq!(back.data_of(b), 6);
}
