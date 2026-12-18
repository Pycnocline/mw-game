use crate::*;
use std::collections::{BTreeSet, VecDeque};

struct Edge(i64);
impl HeightSource for Edge {
    fn surface(&self, _: i64, x: i64, z: i64) -> i64 {
        if (x, z) == (31, 40) {
            70 + self.0
        } else {
            70
        }
    }
}

#[test]
fn anchors_filter_height_and_slope() {
    let anchor = |h: &dyn HeightSource, c| {
        anchor_in_cell(&RuinConfig::default(), &FixedRolls(7), h, 0, c, c)
    };
    for (cell, x) in [(0, 31), (-1, -97)] {
        assert_eq!(
            anchor(&Flat(70), cell),
            Some(Anchor {
                x,
                z: x,
                surface: 70
            })
        );
        assert_eq!(anchor(&Flat(63), cell), None);
    }
    assert!(anchor(&Edge(6), 0).is_some());
    assert_eq!(anchor(&Edge(7), 0), None);
    assert_eq!(anchor(&Edge(-7), 0), None);
}

#[test]
fn four_floors_and_hidden_paths() {
    for (i, l) in sample().layers.iter().enumerate() {
        assert_eq!(l.arrival, 4 - i as u8);
        assert_eq!(l.stair, [Some(3), Some(2), Some(1), None][i]);
        assert_eq!(l.chests, [[0, 2], [0, 4], [0, 4], [8, 0]][i]);
        assert_eq!(l.door, (i > 0).then_some(i as u8));
        assert_eq!(l.hidden, (i > 0).then_some((5, 8)));
        assert!(l.opened.is_empty());
    }
    let open = plan_ruin(sample().anchor, &FixedRolls(0), 0, 0);
    assert!(open
        .layers
        .iter()
        .all(|l| l.opened.len() == 4 && l.hidden.is_none()));
}

#[test]
fn geometry_and_exact_counts() {
    use RuinBlock::*;
    let p = sample();
    let at = |x, y, z| ruin_block_at(&p, &FixedRolls(7), x, y, z);
    let mut doors = [0; 3];
    let mut chests = [0; 4];
    let mut markers = [0; 3];
    let mut hidden = 0;
    for x in 21..=41 {
        for z in 21..=41 {
            for y in 45..=74 {
                let b = at(x, y, z);
                if !(22..=40).contains(&x) || !(22..=40).contains(&z) || !(46..=73).contains(&y) {
                    assert_eq!(b, None);
                }
                match b {
                    Some(Door(n)) => {
                        let i = n as usize - 1;
                        assert_eq!(y, [61, 56, 51][i]);
                        let (cx, cz) = [(25, 31), (37, 25), (31, 25)][i];
                        assert!(x.abs_diff(cx) <= 1 && z.abs_diff(cz) <= 1);
                        doors[i] += 1;
                    }
                    Some(Chest) => {
                        chests[[62, 57, 52, 47].iter().position(|&h| y == h).unwrap()] += 1;
                    }
                    Some(Marker) => markers[(y - 71) as usize] += 1,
                    Some(HiddenDoor) => {
                        assert_eq!((x, z), (37, 34));
                        hidden += 1;
                    }
                    _ => {}
                }
            }
        }
    }
    assert_eq!(
        (doors, chests, markers, hidden),
        ([9; 3], [2; 4], [8; 3], 6)
    );
    for y in 66..=73 {
        assert_eq!(at(31, y, 31), Some(Air));
    }
    for y in 57..=60 {
        assert_eq!(at(22, y, 22), Some(Pillar));
    }
    for y in [56, 61] {
        assert_eq!(at(22, y, 22), Some(Floor));
    }
    assert_eq!(at(28, 62, 25), Some(Air));
    assert_eq!(at(28, 63, 25), Some(Air));
    assert!(matches!(at(28, 64, 25), Some(Brick | BrickCracked)));
}

// 门洞两格高。到达房到箱子旁的每一步都必须有头部空间。
fn connected(p: &RuinPlan, r: &dyn Rolls, l: &LayerPlan) {
    let center = |room: u8| {
        (
            p.anchor.x + 6 * (i64::from(room % 3) - 1),
            p.anchor.z + 6 * (i64::from(room / 3) - 1),
        )
    };
    let y = p.anchor.surface - 3 - i64::from(l.k) * 5;
    let mut queue = VecDeque::from([center(l.arrival)]);
    let mut seen = BTreeSet::new();
    while let Some((x, z)) = queue.pop_front() {
        if !seen.insert((x, z)) {
            continue;
        }
        for (x, z) in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
            if (y..=y + 1).all(|h| {
                matches!(
                    ruin_block_at(p, r, x, h, z),
                    Some(RuinBlock::Air | RuinBlock::Stair)
                )
            }) {
                queue.push_back((x, z));
            }
        }
    }
    if let Some(room) = l.stair {
        assert!(seen.contains(&center(room)));
    }
    for room in l.chests {
        let (x, z) = center(room);
        assert!(seen.contains(&(x + 1, z)));
        assert_eq!(ruin_block_at(p, r, x, y, z), Some(RuinBlock::Chest));
    }
}

#[test]
fn reachable_without_hidden_doors() {
    for seed in 1..=50 {
        let r = SeededRolls { seed };
        for cx in -2..=2 {
            for cz in -2..=2 {
                if let Some(a) = anchor_in_cell(&RuinConfig::default(), &r, &Flat(70), seed, cx, cz)
                {
                    let p = plan_ruin(a, &r, cx, cz);
                    for layer in &p.layers {
                        connected(&p, &r, layer);
                    }
                }
            }
        }
    }
}
