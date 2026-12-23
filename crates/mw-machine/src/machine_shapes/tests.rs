//! 切片规则的检查。

use super::*;

#[test]
fn every_line_of_the_drawn_shapes_reads() {
    let drawn = sections(DRAWN);
    assert!(drawn.len() > 100);
    for (block, lines) in &drawn {
        for line in lines {
            assert!(parse(line).is_some(), "{block}: {line}");
        }
    }
}

fn cut(line: &str) -> BTreeMap<[i32; 3], Vec<Aabb>> {
    let mut out = BTreeMap::<_, Vec<_>>::new();
    parse(line)
        .unwrap()
        .pieces(|c, p| add(out.entry(c).or_default(), p));
    out
}

#[test]
fn a_straight_box_stays_exact_across_cells() {
    // 沿 y 拉伸，截面坐标依次是 z、x：东西 8..24，南北 2..4，高 4..20。
    let out = cut("s y b 4 20 3 16 1 8 0");
    assert_eq!(out.len(), 4);
    assert_eq!(out[&[0, 0, 0]], [Aabb::new([16, 8, 4], [32, 32, 8])]);
    assert_eq!(out[&[1, 1, 0]], [Aabb::new([0, 0, 4], [16, 8, 8])]);
}

#[test]
fn a_tank_is_round_and_a_ring_is_open_inside() {
    let tank = cut("s y d 0 16 24 24 24 0");
    assert_eq!(tank[&[1, 0, 1]], [Aabb::FULL], "正中一格是满的");
    let corner = &tank[&[0, 0, 0]];
    assert!(corner.iter().all(|b| b.min != [0, 0, 0]), "角上是空的");
    let ring = cut("s y d 14 16 24 24 24 20");
    assert!(!ring.contains_key(&[1, 0, 1]), "圈里没有东西");
    assert!(ring.values().flatten().all(|b| b.min[1] == 28));
}

#[test]
fn a_leaning_box_is_cut_into_steps() {
    let out = cut("s x b 0 16 16 16 12 1 45");
    let boxes: Vec<_> = out.values().flatten().collect();
    assert!(boxes.len() > 6);
    assert!(boxes.iter().all(|b| b.max[2] - b.min[2] <= 8));
}
