//! 结构有一部分区块不在场时何时重查、何时保持；范围盒盖住每一格。

use mw_structure::array_blueprint::{array_block_names, array_blueprint_json};
use mw_structure::{
    Blueprint, Cell, Check, Facing, Shape, Slot, StructureEvent, Structures, Telescope,
};
use mw_world::{
    BlockAccess, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};

/// 控制器在 (15,1,1)，外壳伸进东边的区块，另有一格外壳在自己这边。
const SPLIT: &str = r#"{"id":"split","controllers":["base:ctl"],"cells":[
  {"at":[1,0,0],"blocks":["base:shell"]},{"at":[0,1,0],"blocks":["base:shell"]}]}"#;
const AT: BlockPos = BlockPos::new(15, 1, 1);
const HERE: ChunkPos = ChunkPos::new(0, 0, 0);
const EAST: ChunkPos = ChunkPos::new(1, 0, 0);
const FAR: ChunkPos = ChunkPos::new(9, 0, 0);

fn built() -> (World, Registry, Structures) {
    let mut reg = Registry::new();
    for (i, n) in ["base:ctl", "base:shell"].iter().enumerate() {
        reg.register(BlockDef::solid(n, i as u32 + 1)).unwrap();
    }
    let mut world = World::new();
    world.insert_chunk(HERE, Chunk::filled(AIR));
    world.insert_chunk(EAST, Chunk::filled(AIR));
    let shell = reg.lookup("base:shell").unwrap();
    world.set_block(AT, reg.lookup("base:ctl").unwrap());
    world.set_block(AT.offset([1, 0, 0]), shell);
    world.set_block(AT.offset([0, 1, 0]), shell);
    let mut s = Structures::default();
    s.add_blueprint(Blueprint::from_json(SPLIT, &reg).unwrap());
    s.on_chunks_loaded(&world, &[HERE, EAST]);
    assert!(formed(&s));
    (world, reg, s)
}

fn formed(s: &Structures) -> bool {
    matches!(s.state(AT), Some(Check::Formed(_)))
}

#[test]
fn a_deferred_chunk_is_looked_at_on_the_next_load() {
    let (mut w, _, mut s) = built();
    let chunk = w.remove_chunk(EAST).unwrap();
    s.defer_chunk(EAST);
    assert!(formed(&s), "记下不等于重查");
    w.insert_chunk(FAR, Chunk::filled(AIR));
    let out = s.on_chunk_loaded(&w, FAR);
    assert!(matches!(&out[..], [StructureEvent::Broken { .. }]));
    w.insert_chunk(EAST, chunk);
    s.defer_chunk(EAST);
    let out = s.on_chunk_loaded(&w, FAR);
    assert!(matches!(&out[..], [StructureEvent::Formed { .. }]));
}

#[test]
fn a_structure_keeps_its_result_while_the_controllers_chunk_is_away() {
    let (mut w, _, mut s) = built();
    let chunk = w.remove_chunk(HERE).unwrap();
    s.defer_chunk(HERE);
    w.insert_chunk(FAR, Chunk::filled(AIR));
    assert_eq!(s.on_chunk_loaded(&w, FAR), []);
    assert_eq!(s.on_chunk_loaded(&w, EAST), []);
    assert!(formed(&s));
    w.insert_chunk(HERE, chunk);
    assert_eq!(s.on_chunk_loaded(&w, HERE), []);
    // 在外面被清空后回来：控制器没了就不再跟踪。
    w.insert_chunk(HERE, Chunk::filled(AIR));
    assert_eq!(
        s.on_chunk_loaded(&w, HERE),
        [StructureEvent::Removed { controller: AT }]
    );
}

/// 流出时记住的结构继续算成形；在场的一格对不上才算散架，回来的区块以真实方块为准。
#[test]
fn an_unloaded_half_counts_as_what_was_last_there() {
    let (mut w, reg, mut s) = built();
    let shell = reg.lookup("base:shell").unwrap();
    let chunk = w.remove_chunk(EAST).unwrap();
    w.drain_events();
    s.on_chunk_unloaded(&w, EAST);
    assert!(s.remembers(EAST) && !s.remembers(HERE));
    assert_eq!(s.view(&w).block(AT.offset([1, 0, 0])), Some(shell));
    assert_eq!(
        s.view(&w).block(AT.offset([2, 0, 0])),
        None,
        "不猜没用到的格子"
    );
    w.insert_chunk(FAR, Chunk::filled(AIR));
    assert_eq!(s.on_chunk_loaded(&w, FAR), []);
    // 在场的一格拆掉再放回。
    for (block, whole) in [(AIR, false), (shell, true)] {
        w.set_block(AT.offset([0, 1, 0]), block);
        let events = w.drain_events();
        s.on_events(&w, &events);
        assert_eq!(formed(&s), whole);
    }
    // 回来时那一格已经没了。
    w.insert_chunk(EAST, Chunk::filled(AIR));
    let out = s.on_chunk_loaded(&w, EAST);
    assert!(matches!(&out[..], [StructureEvent::Broken { .. }]));
    assert!(!s.remembers(EAST));
    w.insert_chunk(EAST, chunk);
    s.on_chunk_loaded(&w, EAST);
    assert!(formed(&s));
}

/// 读档时一个区块都不在场：按存下的形状接回，对不上的不接。
#[test]
fn saved_shapes_are_recalled_before_any_chunk_loads() {
    let (w, reg, s) = built();
    let shapes: Vec<Shape> = s.shapes().collect();
    assert_eq!(shapes.len(), 1);
    let empty = || {
        let mut s = Structures::default();
        s.add_blueprint(Blueprint::from_json(SPLIT, &reg).unwrap());
        s
    };
    let read = |hole: Option<BlockPos>| {
        let w = &w;
        move |cells: &[BlockPos]| {
            let block = |&p: &BlockPos| if Some(p) == hole { None } else { w.block(p) };
            Ok::<_, ()>(cells.iter().map(block).collect())
        }
    };
    let mut back = empty();
    let ctl = reg.lookup("base:ctl").unwrap();
    assert_eq!(back.recall(&shapes, read(None)), Ok(vec![(AT, ctl)]));
    assert_eq!(back.state(AT), s.state(AT));
    assert_eq!((back.formed_count(), back.tracked_count()), (1, 1));
    // 区块真的来了，结果不变，也不再靠记忆。
    assert_eq!(back.on_chunks_loaded(&w, &[HERE, EAST]), []);
    assert!(!back.remembers(HERE) && !back.remembers(EAST));

    let mut lost = empty();
    assert_eq!(
        lost.recall(&shapes, read(Some(AT.offset([1, 0, 0])))),
        Ok(vec![])
    );
    assert_eq!(lost.formed_count(), 0);
    let mut wrong = empty();
    let long = [Shape {
        segments: 9,
        ..shapes[0]
    }];
    assert_eq!(wrong.recall(&long, read(None)), Ok(vec![]));
    assert_eq!(wrong.tracked_count(), 0);
}

/// 可空的格子落在从没改过、所以没存的区块里：按空处理，照样接回；必需的部件缺了不行。
#[test]
fn an_unsaved_chunk_counts_as_empty_when_shapes_are_recalled() {
    let (mut w, reg, _) = built();
    let json = SPLIT.replace(
        r#"[1,0,0],"blocks":["base:shell"]"#,
        r#"[1,0,0],"blocks":["base:shell"],"optional":true"#,
    );
    let open = || {
        let mut s = Structures::default();
        s.add_blueprint(Blueprint::from_json(&json, &reg).unwrap());
        s
    };
    w.set_block(AT.offset([1, 0, 0]), AIR);
    let mut s = open();
    s.on_chunks_loaded(&w, &[HERE, EAST]);
    assert!(formed(&s));
    let shapes: Vec<Shape> = s.shapes().collect();
    let read = |cells: &[BlockPos]| {
        let saved = |&p: &BlockPos| (p.chunk() == HERE).then(|| w.block(p)).flatten();
        Ok::<_, ()>(cells.iter().map(saved).collect())
    };
    let mut back = open();
    assert_eq!(back.recall(&shapes, read).unwrap().len(), 1);
    assert_eq!(back.state(AT), s.state(AT));
}

/// 逐朝向、逐长度展开全部格，独立核对范围盒没有漏。
fn assert_covered(bp: &Blueprint) {
    for facing in Facing::ALL {
        let b = bp.bounds(facing);
        let mut cells: Vec<[i32; 3]> = vec![[0; 3]];
        cells.extend(bp.cells.iter().map(|c| c.at));
        if let Some(t) = &bp.telescope {
            for n in t.min as i32..=t.max as i32 {
                let at = |c: &Cell, k: i32| std::array::from_fn(|i| c.at[i] + t.step[i] * k);
                for k in 0..n {
                    cells.extend(t.cells.iter().map(|c| at(c, k)));
                }
                cells.extend(t.tail.iter().map(|c| at(c, n)));
            }
        }
        for v in cells.into_iter().map(|v| facing.rotate(v)) {
            let inside = (0..3).all(|i| (b.min[i]..=b.max[i]).contains(&v[i]));
            assert!(inside, "{} {facing:?} {v:?} 不在 {b:?}", bp.id);
        }
    }
}

#[test]
fn bounds_cover_every_cell_at_every_length() {
    let mut reg = Registry::new();
    for name in array_block_names() {
        reg.register(BlockDef::solid(&name, 1)).unwrap();
    }
    assert_covered(&Blueprint::from_json(&array_blueprint_json(), &reg).unwrap());
    let cell = |at| Cell {
        at,
        slot: Slot::Shell {
            allowed: vec![],
            optional: false,
        },
    };
    for (min, max) in [(0, 0), (0, 5), (1, 1), (3, 9)] {
        for step in [[1, 0, 0], [0, -2, 0], [-1, 1, 3], [0, 0, 0]] {
            assert_covered(&Blueprint {
                id: format!("{min}-{max} {step:?}"),
                controllers: vec![],
                cells: vec![cell([0, -1, 0])],
                telescope: Some(Telescope {
                    step,
                    cells: vec![cell([2, 0, 0]), cell([-4, 0, 1])],
                    tail: vec![cell([7, 1, -6])],
                    min,
                    max,
                }),
            });
        }
    }
}
