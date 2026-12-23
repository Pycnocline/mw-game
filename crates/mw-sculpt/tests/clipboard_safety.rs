//! 剪贴板旋转翻转、撤销重做、有状态方块保护与安全边界测试。

use mw_sculpt::{
    Clipboard, Direction, History, Pattern, Region, SculptError, SculptSession, SculptWorld,
    WorldAdapter,
};
use mw_world::{coord, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

struct TestWorld {
    reg: Registry,
    world: World,
    stone: BlockId,
    dirt: BlockId,
    brick: BlockId,
    chest: BlockId,
}

impl TestWorld {
    fn new(chunks: &[(i32, i32, i32)]) -> Self {
        let mut reg = Registry::new();
        let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let dirt = reg.register(BlockDef::solid("base:dirt", 2)).unwrap();
        let brick = reg.register(BlockDef::solid("base:brick", 3)).unwrap();
        let chest = reg
            .register(BlockDef {
                usable: true,
                ..BlockDef::solid("base:chest", 4)
            })
            .unwrap();
        let mut world = World::new();
        for &(x, y, z) in chunks {
            world.insert_chunk(
                ChunkPos::new(coord(x), coord(y), coord(z)),
                Chunk::filled(AIR),
            );
        }
        Self {
            reg,
            world,
            stone,
            dirt,
            brick,
            chest,
        }
    }
}

#[test]
fn clipboard_rotate_and_flip_preserve_asymmetric_offsets() {
    let mut tw = TestWorld::new(&[(0, 0, 0), (1, 0, 0), (-1, 0, 0), (0, 0, -1), (-1, 0, -1)]);
    // 锚点 (10, 0, 10)，选区相对锚点在 x: [1..=3], y: [0..=0], z: [2..=3]
    let anchor = BlockPos::new(10, 0, 10);
    let p_a = BlockPos::new(11, 0, 12); // rel (+1, 0, +2)
    let p_b = BlockPos::new(13, 0, 12); // rel (+3, 0, +2)
    let p_c = BlockPos::new(11, 0, 13); // rel (+1, 0, +3)
    tw.world.set_block(p_a, tw.stone);
    tw.world.set_block(p_b, tw.dirt);
    tw.world.set_block(p_c, tw.brick);

    let r = Region::from_corners(BlockPos::new(11, 0, 12), BlockPos::new(13, 0, 13));
    let mut clip = {
        let ad = WorldAdapter::new(&mut tw.world, &tw.reg);
        Clipboard::copy(&ad, r, anchor, 1000).unwrap()
    };
    let orig = clip.clone();
    assert_eq!(clip.size, [3, 1, 2]);
    assert_eq!(clip.offset, [1, 0, 2]);

    // 顺时针 90°: (dx, dz) -> (-dz, dx)
    clip.rotate_y(1);
    assert_eq!(clip.size, [2, 1, 3]);
    assert_eq!(clip.offset, [-3, 0, 1]);
    let edits = clip.plan_paste(BlockPos::new(0, 0, 0), true);
    let map: std::collections::HashMap<_, _> = edits.into_iter().collect();
    assert_eq!(map.get(&BlockPos::new(-2, 0, 1)), Some(&tw.stone));
    assert_eq!(map.get(&BlockPos::new(-2, 0, 3)), Some(&tw.dirt));
    assert_eq!(map.get(&BlockPos::new(-3, 0, 1)), Some(&tw.brick));

    clip.rotate_y(3);
    assert_eq!(clip, orig);

    // 东西翻转: (dx, dz) -> (-dx, dz)
    clip.flip(Direction::East);
    assert_eq!(clip.offset, [-3, 0, 2]);
    let edits = clip.plan_paste(BlockPos::new(0, 0, 0), true);
    let map: std::collections::HashMap<_, _> = edits.into_iter().collect();
    assert_eq!(map.get(&BlockPos::new(-1, 0, 2)), Some(&tw.stone));
    assert_eq!(map.get(&BlockPos::new(-3, 0, 2)), Some(&tw.dirt));
    assert_eq!(map.get(&BlockPos::new(-1, 0, 3)), Some(&tw.brick));

    clip.flip(Direction::West);
    assert_eq!(clip, orig);

    // 南北翻转: (dx, dz) -> (dx, -dz)
    clip.flip(Direction::South);
    assert_eq!(clip.offset, [1, 0, -3]);
    clip.flip(Direction::North);
    assert_eq!(clip, orig);
}

#[test]
fn cut_paste_rotate_flip_and_undo_redo() {
    let mut tw = TestWorld::new(&[(0, 0, 0)]);
    let mut s = SculptSession::new();
    let p1 = BlockPos::new(1, 0, 1);
    let p2 = BlockPos::new(2, 0, 1);
    tw.world.set_block(p1, tw.stone);
    tw.world.set_block(p2, tw.dirt);
    s.set_pos1(p1);
    s.set_pos2(p2);

    let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);
    let cut = s.exec_cut(&mut ad, p1).unwrap();
    assert_eq!(cut.changed, 2);
    assert_eq!(ad.block(p1), Some(AIR));
    assert_eq!(s.undo_len(), 1);

    s.exec_rotate(1).unwrap();
    let paste = s
        .exec_paste(&mut ad, BlockPos::new(6, 0, 6), false)
        .unwrap();
    assert_eq!(paste.changed, 2);
    assert_eq!(ad.block(BlockPos::new(6, 0, 6)), Some(tw.stone));
    assert_eq!(ad.block(BlockPos::new(6, 0, 7)), Some(tw.dirt));
    assert_eq!(s.undo_len(), 2);

    s.exec_undo(&mut ad, 1).unwrap();
    assert_eq!(ad.block(BlockPos::new(6, 0, 6)), Some(AIR));
    assert_eq!(s.undo_len(), 1);
    assert_eq!(s.redo_len(), 1);

    s.exec_redo(&mut ad, 1).unwrap();
    assert_eq!(ad.block(BlockPos::new(6, 0, 6)), Some(tw.stone));
    assert_eq!(s.undo_len(), 2);
    assert_eq!(s.redo_len(), 0);

    // 新编辑应清空 redo 栈
    s.exec_undo(&mut ad, 1).unwrap();
    assert_eq!(s.redo_len(), 1);
    s.exec_set(&mut ad, &Pattern::single(tw.brick)).unwrap();
    assert_eq!(s.redo_len(), 0);
}

#[test]
fn stateful_block_protection_and_edit_check() {
    let mut tw = TestWorld::new(&[(0, 0, 0)]);
    let chest_pos = BlockPos::new(1, 0, 1);
    let guarded_pos = BlockPos::new(2, 0, 1);
    tw.world.set_block(chest_pos, tw.chest);
    tw.world.set_block(guarded_pos, tw.dirt);
    tw.world.set_edit_check(move |p| p != guarded_pos);

    let mut s = SculptSession::new();
    s.set_pos1(BlockPos::new(0, 0, 1));
    s.set_pos2(BlockPos::new(3, 0, 1));

    let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);
    let sum = s.exec_set(&mut ad, &Pattern::single(tw.stone)).unwrap();
    assert_eq!(sum.changed, 2);
    assert_eq!(sum.skipped_stateful, 2);
    assert_eq!(ad.block(chest_pos), Some(tw.chest));
    assert_eq!(ad.block(guarded_pos), Some(tw.dirt));

    // 禁止以有状态方块为目标
    let err = s.exec_set(&mut ad, &Pattern::single(tw.chest)).unwrap_err();
    assert!(matches!(err, SculptError::StatefulBlock(_)));
    assert_eq!(ad.block(BlockPos::new(0, 0, 1)), Some(tw.stone));
}

#[test]
fn errors_for_unloaded_bounds_volume_and_empty_history() {
    let mut tw = TestWorld::new(&[(0, 0, 0)]);
    let mut s = SculptSession::with_max_cells(16);
    let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);

    assert_eq!(s.exec_undo(&mut ad, 1), Err(SculptError::EmptyHistory));
    assert_eq!(s.exec_rotate(1), Err(SculptError::NoClipboard));
    assert_eq!(
        s.exec_set(&mut ad, &Pattern::single(tw.stone)),
        Err(SculptError::NoSelection)
    );

    s.set_pos1(BlockPos::new(0, 0, 0));
    s.set_pos2(BlockPos::new(10, 10, 10));
    assert!(matches!(
        s.exec_set(&mut ad, &Pattern::single(tw.stone)),
        Err(SculptError::TooLarge { max: 16, .. })
    ));

    s.set_pos1(BlockPos::new(20, 0, 0));
    s.set_pos2(BlockPos::new(21, 0, 0));
    assert_eq!(
        s.exec_set(&mut ad, &Pattern::single(tw.stone)),
        Err(SculptError::UnloadedChunk(ChunkPos::new(1, 0, 0)))
    );

    s.set_pos1(BlockPos::new(0, 5000, 0));
    s.set_pos2(BlockPos::new(0, 5000, 0));
    assert_eq!(
        s.exec_set(&mut ad, &Pattern::single(tw.stone)),
        Err(SculptError::OutOfBounds)
    );

    // 历史深度上限
    let mut h = History::new(2);
    for i in 0..5 {
        h.push(mw_sculpt::EditRecord {
            label: format!("e{i}"),
            changes: vec![mw_sculpt::Change {
                pos: BlockPos::new(i, 0, 0),
                old: AIR,
                new: tw.stone,
            }],
        });
    }
    assert_eq!(h.undo_len(), 2);
}

#[test]
fn cut_skips_stateful_and_guarded_blocks_without_poisoning_clipboard() {
    let mut tw = TestWorld::new(&[(0, 0, 0)]);
    let (p_stone, p_chest, p_guarded, p_dirt) = (
        BlockPos::new(1, 0, 1),
        BlockPos::new(2, 0, 1),
        BlockPos::new(3, 0, 1),
        BlockPos::new(4, 0, 1),
    );
    tw.world.set_block(p_stone, tw.stone);
    tw.world.set_block(p_chest, tw.chest);
    tw.world.set_block(p_guarded, tw.brick);
    tw.world.set_block(p_dirt, tw.dirt);
    tw.world.set_edit_check(move |p| p != p_guarded);

    let mut s = SculptSession::new();
    s.set_pos1(p_stone);
    s.set_pos2(p_dirt);
    let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);

    let cut = s.exec_cut(&mut ad, p_stone).unwrap();
    assert_eq!((cut.changed, cut.skipped_stateful), (2, 2));
    assert_eq!(ad.block(p_stone), Some(AIR));
    assert_eq!(ad.block(p_chest), Some(tw.chest));
    assert_eq!(ad.block(p_guarded), Some(tw.brick));
    assert_eq!(ad.block(p_dirt), Some(AIR));
    let clip = s.clipboard().unwrap();
    assert_eq!(clip.cells, vec![tw.stone, AIR, AIR, tw.dirt]);

    let dst = BlockPos::new(1, 0, 5);
    let existing = dst.offset([1, 0, 0]);
    ad.apply_batch(&[(existing, tw.brick)]);
    // ignore_air = true 保留目标原有方块；false 写入空气且不报 StatefulBlock
    let p1 = s.exec_paste(&mut ad, dst, true).unwrap();
    assert_eq!(p1.changed, 2);
    assert_eq!(ad.block(dst), Some(tw.stone));
    assert_eq!(ad.block(existing), Some(tw.brick));
    assert_eq!(ad.block(dst.offset([3, 0, 0])), Some(tw.dirt));

    let p2 = s.exec_paste(&mut ad, dst, false).unwrap();
    assert_eq!(p2.changed, 1);
    assert_eq!(ad.block(existing), Some(AIR));
    assert_eq!(ad.block(dst.offset([2, 0, 0])), Some(AIR));

    // 对称撤销 / 重做（paste(false) -> paste(true) -> cut）
    s.exec_undo(&mut ad, 2).unwrap();
    assert_eq!(ad.block(dst), Some(AIR));
    assert_eq!(ad.block(existing), Some(tw.brick));
    assert_eq!(ad.block(dst.offset([3, 0, 0])), Some(AIR));
    s.exec_undo(&mut ad, 1).unwrap();
    assert_eq!(ad.block(p_stone), Some(tw.stone));
    assert_eq!(ad.block(p_chest), Some(tw.chest));
    assert_eq!(ad.block(p_guarded), Some(tw.brick));
    assert_eq!(ad.block(p_dirt), Some(tw.dirt));
    s.exec_redo(&mut ad, 1).unwrap();
    assert_eq!(ad.block(p_stone), Some(AIR));
    assert_eq!(ad.block(p_chest), Some(tw.chest));
    assert_eq!(ad.block(p_guarded), Some(tw.brick));
    assert_eq!(ad.block(p_dirt), Some(AIR));
    s.exec_redo(&mut ad, 2).unwrap();
    assert_eq!(ad.block(dst), Some(tw.stone));
    assert_eq!(ad.block(existing), Some(AIR));
    assert_eq!(ad.block(dst.offset([3, 0, 0])), Some(tw.dirt));
}
