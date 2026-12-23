//! 压板线排得对不对：四个朝向、一到三台机架、缺件、反向、未载入，以及对准时接在哪。

use mw_machine::machine_bodies::{hulls, register_hulls};
use mw_machine::press_line::{Found, Line, Part, Parts, LINE_RUNS, MAX_LENGTH, PRESS};
use mw_world::body::turned;
use mw_world::state::{Aabb, UNITS};
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};

const START: BlockPos = BlockPos::new(8, 4, 8);
const FURNACE: &str = "base:mill_furnace";
const STAND: &str = "base:mill_stand";
const COOLING: &str = "base:mill_cooling";
const COILER: &str = "base:mill_coiler";

fn world() -> (Registry, World, Parts) {
    let mut reg = Registry::new();
    register_hulls(&mut reg).unwrap();
    let mut world = World::new();
    for x in -6..=6 {
        for z in -6..=6 {
            world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
        }
    }
    let parts = Parts::new(&reg);
    (reg, world, parts)
}

fn id(reg: &Registry, name: &str, turn: u8) -> BlockId {
    BlockId(reg.lookup(name).unwrap().0 + u32::from(turn))
}

fn length(reg: &Registry, parts: &Parts, name: &str) -> i32 {
    parts.of(id(reg, name, 0)).unwrap().0.length()
}

/// 从加热炉起首尾相接排开，返回每台的主格。
fn row(reg: &Registry, world: &mut World, names: &[&str], turn: u8) -> Vec<BlockPos> {
    let parts = Parts::new(reg);
    let mut west = 0;
    let mut homes = Vec::new();
    for name in names {
        let long = length(reg, &parts, name);
        let along = west + long / 2 - 10;
        let at = START.offset(turned([along, 0, 0], turn));
        world.set_block(at, id(reg, name, turn));
        homes.push(at);
        west += long;
    }
    homes
}

fn line(parts: &Parts, w: &World, at: BlockPos) -> Line {
    match parts.line(w, at) {
        Found::Line(line) => line,
        other => panic!("{at:?} 应当成线：{other:?}"),
    }
}

#[test]
fn every_length_forms_in_every_direction_and_is_seen_from_every_part() {
    for turn in 0..4 {
        for (stands, main) in [(1, 0), (2, 0), (2, 1), (3, 0), (3, 1), (3, 2)] {
            let (reg, mut w, parts) = world();
            let mut names = vec![FURNACE];
            names.extend((0..stands).map(|k| if k == main { PRESS } else { STAND }));
            names.extend([COOLING, COILER]);
            let homes = row(&reg, &mut w, &names, turn);
            for &home in &homes {
                let line = line(&parts, &w, home);
                assert_eq!(line.press(), homes[usize::from(main) + 1]);
                assert_eq!((line.start, line.stands, line.turn), (START, stands, turn));
                assert_eq!(line.pieces().map(|p| p.1).collect::<Vec<_>>(), homes);
                assert_eq!(line.runs(), LINE_RUNS[usize::from(stands) - 1]);
                assert_eq!(line.length(), 50 + 6 * i32::from(stands));
                assert!(line.length() <= MAX_LENGTH);
            }
        }
    }
}

#[test]
fn wrong_rows_do_not_form() {
    let bad: [&[&str]; 7] = [
        &[PRESS],
        &[FURNACE, PRESS, COOLING],
        &[FURNACE, PRESS, COILER],
        &[FURNACE, STAND, COOLING, COILER],
        &[FURNACE, PRESS, PRESS, COOLING, COILER],
        &[FURNACE, PRESS, STAND, STAND, STAND, COOLING, COILER],
        &[COILER, COOLING, PRESS, FURNACE],
    ];
    for names in bad {
        let (reg, mut w, parts) = world();
        for home in row(&reg, &mut w, names, 0) {
            assert_eq!(parts.line(&w, home), Found::Broken, "{names:?}");
        }
    }
    // 有一台转了向也不算。
    let (reg, mut w, parts) = world();
    let homes = row(&reg, &mut w, &[FURNACE, PRESS, COOLING, COILER], 0);
    w.set_block(homes[3], id(&reg, COILER, 2));
    assert_eq!(parts.line(&w, homes[1]), Found::Broken);
}

#[test]
fn a_row_cut_by_an_unloaded_chunk_is_undecided() {
    let (reg, mut w, parts) = world();
    let homes = row(&reg, &mut w, &[FURNACE, PRESS, COOLING, COILER], 0);
    w.remove_chunk(homes[3].chunk());
    assert_eq!(parts.line(&w, homes[1]), Found::Unloaded);
}

/// 每次都对着加热炉放下一件，一件件接出整条线；朝向不对、顺序不对的不接。
#[test]
fn aiming_at_any_piece_puts_the_next_one_at_the_open_end() {
    for turn in 0..4 {
        let (reg, mut w, parts) = world();
        w.set_block(START, id(&reg, FURNACE, turn));
        assert_eq!(parts.joins_at(&w, START, id(&reg, COILER, turn)), None);
        assert_eq!(
            parts.joins_at(&w, START, id(&reg, PRESS, (turn + 1) % 4)),
            None
        );
        for name in [STAND, PRESS, STAND, COOLING, COILER] {
            let block = id(&reg, name, turn);
            let at = parts.joins_at(&w, START, block).unwrap();
            assert_eq!(w.block(at), Some(AIR));
            w.set_block(at, block);
        }
        assert_eq!(line(&parts, &w, START).stands, 3);
        // 反过来，从卷取机往回接也行。
        let (reg, mut w, parts) = world();
        w.set_block(START, id(&reg, COILER, turn));
        for name in [COOLING, PRESS, FURNACE] {
            let block = id(&reg, name, turn);
            let at = parts.joins_at(&w, START, block).unwrap();
            w.set_block(at, block);
        }
        assert_eq!(line(&parts, &w, START).stands, 1);
    }
}

/// 每台机器的图都读得出来；压板线各件沿线的长度和它占的格子一致，图里的格子填满两头，紧挨着放不留缝也不重叠。
#[test]
fn pieces_are_as_long_as_the_cells_they_take() {
    let (reg, _, parts) = world();
    for hull in hulls() {
        // 图要读得出来，并且四边占满尺寸：画面按尺寸转向，占格浅了，朝南放就会错开。
        let mut cells = hull.cells();
        cells.push([0; 3]);
        for k in 0..3 {
            let far = cells.iter().map(|c| c[k] + hull.home()[k]).max();
            assert_eq!(far, Some(hull.size[k] - 1), "{} 的图", hull.block);
        }
        let block = reg.lookup(&format!("base:{}", hull.block));
        let Some(part) = block.and_then(|b| parts.of(b)) else {
            continue;
        };
        assert_eq!(part.0.length(), hull.size[0]);
        let cells = hull.cells();
        assert!(cells.len() > 200, "{} 只有 {} 格", hull.block, cells.len());
        let ends = |f: fn(i32, i32) -> i32, i: i32| cells.iter().map(|c| c[0]).fold(i, f);
        assert_eq!(ends(i32::max, 0) - ends(i32::min, 0) + 1, hull.size[0]);
        // 走道：前沿两格宽，离地两格，从头通到尾，头顶至少三格空着。
        for x in 0..hull.size[0] {
            let at = |y, z| [x - hull.size[0] / 2, y, z];
            for z in 0..2 {
                assert!(cells.contains(&at(1, z)), "{} 的走道缺了一格", hull.block);
                // 护栏很薄，贴着外沿和线的两头；别的东西都不许伸进走道。
                let shape = reg.def(block.unwrap()).unwrap().hull.as_ref().unwrap();
                let thin = UNITS / 4;
                let rail = |b: &Aabb| {
                    z == 0 && b.max[2] <= thin
                        || x == 0 && b.max[0] <= thin
                        || x == hull.size[0] - 1 && b.min[0] >= UNITS - thin
                };
                for y in 2..5 {
                    let clear = shape.solid(at(y, z)).iter().all(rail);
                    assert!(clear, "{} 挡住走道 {x} {y} {z}", hull.block);
                }
            }
        }
    }
    assert_eq!(parts.of(id(&reg, PRESS, 3)), Some((Part::Press, 3)));
}
