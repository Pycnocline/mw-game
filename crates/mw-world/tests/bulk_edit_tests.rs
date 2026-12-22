//! 成批改写与逐格改写留下同样的世界、事件和标记。

use mw_world::*;

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef::solid("base:brick", 2)).unwrap();
    let mut lamp = BlockDef::solid("base:lamp", 3);
    lamp.emission = 12;
    r.register(lamp).unwrap();
    r
}

const HOME: ChunkPos = ChunkPos::new(-1, 0, 0);

/// 周围 27 个区块都载入，中间是石头；一格有断面，一格不许替换。
fn world() -> World {
    let mut w = World::new();
    for dy in -1..=1 {
        for dz in -1..=1 {
            for dx in -1..=1 {
                let at = ChunkPos::new(HOME.x + dx, HOME.y + dy, HOME.z + dz);
                w.insert_chunk(at, Chunk::filled(BlockId(1)));
            }
        }
    }
    let o = HOME.origin();
    w.set_cut(o.offset([5, 5, 5]), 3);
    w.set_cut(o.offset([6, 5, 5]), 3);
    let kept = o.offset([7, 7, 7]);
    w.set_edit_check(move |p| p != kept);
    w.drain_events();
    w.take_dirty();
    w.take_light_dirty();
    w.take_modified();
    w
}

type Marks = (
    Vec<WorldEvent>,
    Vec<ChunkPos>,
    Vec<ChunkPos>,
    Vec<ChunkPos>,
    Vec<u8>,
);

fn marks(w: &mut World) -> Marks {
    let o = HOME.origin();
    let cuts = [5, 6].map(|x| w.cut_faces(o.offset([x, 5, 5])));
    (
        w.drain_events(),
        w.take_dirty(),
        w.take_light_dirty(),
        w.take_modified(),
        cuts.to_vec(),
    )
}

/// 同一份改动两种写法，逐项比较。返回成批写法改了几格与留下的标记。
fn compare(edits: &[(LocalPos, BlockId)]) -> (usize, Marks) {
    let reg = registry();
    let (mut one, mut many) = (world(), world());
    let before = [&one, &many].map(|w| w.light_revision(HOME));
    for &(p, id) in edits {
        let at = HOME.origin();
        let at = at.offset([p.x.into(), p.y.into(), p.z.into()]);
        one.set_block_with(at, id, &reg);
    }
    let changed = many.edit_chunk(HOME, edits, &reg);
    assert!(one.chunk(HOME) == many.chunk(HOME));
    let bumped = |w: &World, i: usize| w.light_revision(HOME) != before[i];
    assert_eq!(bumped(&one, 0), bumped(&many, 1));
    let (a, b) = (marks(&mut one), marks(&mut many));
    assert_eq!(a, b);
    assert_eq!(changed, b.0.len());
    (changed, b)
}

#[test]
fn digging_out_a_whole_chunk_matches_single_edits() {
    let all: Vec<_> = (0..CHUNK_VOLUME)
        .map(|i| (LocalPos::from_index(i), AIR))
        .collect();
    let (changed, marks) = compare(&all);
    assert_eq!(changed, CHUNK_VOLUME - 1, "不许替换的那格留着");
    assert_eq!(marks.1.len(), 27, "六面八角的邻居都要重建");
    assert_eq!(marks.2, [HOME]);
    assert_eq!(marks.4, [0, 0], "断面随方块一起清掉");
}

#[test]
fn inner_edits_leave_neighbours_and_light_alone() {
    // 石头换砖，光学属性不变；其中一格本来就是石头，它的断面要留着。
    let (changed, marks) = compare(&[
        (LocalPos::new(5, 5, 5), BlockId(2)),
        (LocalPos::new(6, 5, 5), BlockId(1)),
        (LocalPos::new(8, 8, 8), BlockId(2)),
    ]);
    assert_eq!(changed, 2);
    assert_eq!(marks.1, [HOME]);
    assert!(marks.2.is_empty());
    assert_eq!(marks.4, [0, 3]);
}

#[test]
fn each_edge_and_corner_reaches_the_same_neighbours() {
    for x in [0, 8, 15] {
        for y in [0, 8, 15] {
            for z in [0, 8, 15] {
                compare(&[(LocalPos::new(x, y, z), AIR)]);
            }
        }
    }
}

#[test]
fn light_is_marked_when_only_a_later_edit_changes_it() {
    let (_, marks) = compare(&[
        (LocalPos::new(1, 1, 1), BlockId(2)),
        (LocalPos::new(2, 1, 1), BlockId(3)),
        (LocalPos::new(2, 1, 1), BlockId(1)),
    ]);
    assert_eq!(marks.2, [HOME]);
}

#[test]
fn nothing_to_do_leaves_no_trace() {
    let reg = registry();
    let mut w = world();
    let same = [(LocalPos::new(1, 2, 3), BlockId(1))];
    assert_eq!(w.edit_chunk(HOME, &same, &reg), 0);
    assert_eq!(w.edit_chunk(ChunkPos::new(90, 0, 0), &same, &reg), 0);
    let kept = [(LocalPos::new(7, 7, 7), AIR)];
    assert_eq!(w.edit_chunk(HOME, &kept, &reg), 0);
    let left = marks(&mut w);
    assert!(left.0.is_empty() && left.1.is_empty() && left.3.is_empty());
}
