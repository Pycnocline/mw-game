//! 格子读写与成批搬运。
mod common;
use common::{at, world, BOX, STONE};
use mw_space_store::{CarryError, Change, Moved, Place, Spaces, Wrap, LIMIT};
use mw_world::{BlockAccess, BlockPos, Coord, World, AIR};

fn cart(w: &mut World) -> Vec<BlockPos> {
    let cells = vec![at(3, 4, 5), at(4, 4, 5), at(5, 4, 5), at(4, 5, 5)];
    for p in &cells {
        w.set_block(*p, STONE);
    }
    w.set_block(at(4, 5, 5), BOX);
    w.set_cut(at(4, 5, 5), 0b101);
    w.drain_events();
    cells
}

fn all(w: &World) -> Vec<(BlockPos, u32, u8)> {
    let r = -16..32;
    r.clone()
        .flat_map(|x| {
            r.clone()
                .flat_map(move |y| (-16..32).map(move |z| at(x, y, z)))
        })
        .map(|p| (p, w.block_or_air(p).0, w.cut_faces(p)))
        .filter(|(_, b, _)| *b != 0)
        .collect()
}

#[test]
fn ring_cells_join_end_to_end() {
    let mut s = Spaces::new();
    let key = s.create(Wrap::new(480, 80));
    let ring = s.get_mut(key).unwrap();
    assert_eq!(ring.set(at(-1, 2, 80), STONE), Some(AIR));
    assert_eq!(ring.get(at(479, 2, 0)), STONE);
    assert_eq!(ring.block(at(959, 2, -80)), Some(STONE));
    let change = Change {
        pos: at(479, 2, 0),
        old: AIR,
        new: STONE,
    };
    assert_eq!(ring.take_changes(), [change]);
    // 缝边放一块，缝对面已有的区块也要重建。
    ring.take_dirty();
    ring.set(at(0, 2, 0), STONE);
    let dirty: Vec<Coord> = ring.take_dirty().iter().map(|c| c.x).collect();
    assert_eq!(dirty, [0, 29]);
    assert!(Wrap::new(470, 80).is_none() && Wrap::new(0, 80).is_none());
}

#[test]
fn lifting_then_landing_puts_everything_back() {
    let (mut w, mut s) = (world(), Spaces::new());
    let cells = cart(&mut w);
    let before = all(&w);
    let (key, moved) = s.lift(&mut w, &cells, at(4, 4, 5)).unwrap();
    assert!(all(&w).is_empty());
    let cart = s.get_mut(key).unwrap();
    assert_eq!(cart.cells().len(), 4);
    assert_eq!(
        (cart.get(at(0, 1, 0)), cart.cut_faces(at(0, 1, 0))),
        (BOX, 0b101)
    );
    assert!(moved.contains(&Moved {
        from: Place::World(at(4, 5, 5)),
        to: Place::Space(key, at(0, 1, 0)),
        block: BOX,
    }));
    let (_, back) = s.land(&mut w, key, at(4, 4, 5), |b| b == AIR).unwrap();
    assert_eq!(all(&w), before);
    assert!(s.get(key).is_none());
    assert_eq!(back.len(), 4);
    assert!(moved
        .iter()
        .all(|m| back.iter().any(|b| (b.from, b.to) == (m.to, m.from))));
}

#[test]
fn a_refused_move_changes_nothing() {
    let (mut w, mut s) = (world(), Spaces::new());
    let mut cells = cart(&mut w);
    let before = all(&w);
    cells.push(at(500, 0, 0));
    assert_eq!(
        s.lift(&mut w, &cells, at(0, 0, 0)).unwrap_err(),
        CarryError::Unloaded(at(500, 0, 0))
    );
    cells.pop();
    let far = at(4 + LIMIT + 1, 4, 5);
    assert!(matches!(
        s.lift(&mut w, &cells, far),
        Err(CarryError::OutOfRange(_))
    ));
    w.set_edit_check(|p| p != at(4, 5, 5));
    assert_eq!(
        s.lift(&mut w, &cells, at(0, 0, 0)).unwrap_err(),
        CarryError::Refused(at(4, 5, 5))
    );
    assert_eq!(
        s.lift(&mut w, &[at(9, 9, 9)], at(0, 0, 0)).unwrap_err(),
        CarryError::Nothing
    );
    assert_eq!(all(&w), before);
    assert!(w.drain_events().is_empty(), "被拒的搬运不留下事件");
    assert_eq!(s.iter().count(), 0);
}

#[test]
fn landing_on_something_is_refused_and_keeps_the_space() {
    let (mut w, mut s) = (world(), Spaces::new());
    let cells = cart(&mut w);
    let (key, _) = s.lift(&mut w, &cells, at(4, 4, 5)).unwrap();
    w.set_block(at(4, 5, 5), STONE);
    w.drain_events();
    let blocked = s.land(&mut w, key, at(4, 4, 5), |b| b == AIR);
    assert_eq!(blocked.err(), Some(CarryError::Occupied(at(4, 5, 5))));
    assert_eq!(s.get(key).unwrap().cells().len(), 4);
    assert!(w.drain_events().is_empty());
    let ring = s.create(Wrap::new(480, 80));
    let bent = s.land(&mut w, ring, at(0, 0, 0), |_| true);
    assert_eq!(bent.err(), Some(CarryError::Wrapped));
}

#[test]
fn splitting_keeps_coordinates_and_loses_nothing() {
    let (mut w, mut s) = (world(), Spaces::new());
    let cells = cart(&mut w);
    let (key, _) = s.lift(&mut w, &cells, at(4, 4, 5)).unwrap();
    let before = s.get(key).unwrap().cells();
    s.get_mut(key).unwrap().take_changes();
    let (piece, moved) = s
        .split(key, &[at(0, 1, 0), at(1, 0, 0), at(1, 0, 0), at(7, 7, 7)])
        .unwrap();
    assert_eq!(moved.len(), 2);
    assert_eq!(
        s.get(piece).unwrap().cells(),
        [(at(0, 1, 0), BOX), (at(1, 0, 0), STONE)]
    );
    assert_eq!(s.get(piece).unwrap().cut_faces(at(0, 1, 0)), 0b101);
    assert_eq!(s.get_mut(key).unwrap().take_changes().len(), 2);
    let mut after = s.get(key).unwrap().cells();
    after.extend(s.get(piece).unwrap().cells());
    after.sort_by_key(|(p, _)| *p);
    assert_eq!(after, before);
}
