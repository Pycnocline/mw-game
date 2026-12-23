//! 分组和配套名额：谁挨着谁、一台柜子带几个、缺了说缺哪样、关着的不算。

use mw_plant_parts::{Module, Piece, Rigs, Role, Span, STATIONS_PER_MODULE};
use mw_world::{coord, BlockPos};
use std::collections::BTreeSet;

const WIRED: &[Module] = &[Module::Control, Module::Power];

fn p(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(y), coord(z))
}

fn station(tag: usize, needs: &[Module]) -> Piece<'_> {
    Piece {
        span: Span::default(),
        role: Role::Station { tag, needs },
    }
}

fn module(kind: Module) -> Piece<'static> {
    Piece {
        span: Span::default(),
        role: Role::Module(kind),
    }
}

/// 一排工位，后面一排是柜子。
fn row(stations: i32) -> Vec<(BlockPos, Piece<'static>)> {
    let row = (0..stations).map(|x| (p(x, 0, 0), station(7, WIRED)));
    let cabinets = [
        (p(0, 0, 1), module(Module::Control)),
        (p(1, 0, 1), module(Module::Power)),
    ];
    row.chain(cabinets).collect()
}

#[test]
fn one_set_serves_a_fixed_number_and_the_rest_wait_by_position() {
    let rigs = Rigs::assemble(row(STATIONS_PER_MODULE as i32 + 1), &BTreeSet::new());
    assert_eq!(rigs.ready().len(), STATIONS_PER_MODULE);
    assert!(rigs.ready().values().all(|&tag| tag == 7));
    let last = p(STATIONS_PER_MODULE as i32, 0, 0);
    let rig = rigs.of(last).unwrap();
    assert_eq!(rig.lacking.keys().copied().collect::<Vec<_>>(), [last]);
    assert_eq!(rigs.lacking(), WIRED.iter().copied().collect());
}

#[test]
fn a_switched_off_cabinet_serves_nobody() {
    let off = BTreeSet::from([p(0, 0, 1)]);
    let rigs = Rigs::assemble(row(2), &off);
    assert!(rigs.ready().is_empty());
    assert!(rigs.switched_off());
    assert_eq!(rigs.lacking(), [Module::Control].into());
}

#[test]
fn a_whole_machine_keeps_to_itself() {
    let mut pieces = row(1);
    // 整机夹在工位和另一个工位中间，不替它们搭桥。
    pieces.push((p(-1, 0, 0), station(1, &[])));
    pieces.push((p(-2, 0, 0), station(2, WIRED)));
    let rigs = Rigs::assemble(pieces, &BTreeSet::new());
    assert_eq!(rigs.of(p(-1, 0, 0)).unwrap().stations.len(), 1);
    assert_eq!(rigs.of(p(0, 0, 0)).unwrap().stations.len(), 1);
    let ready: Vec<_> = rigs.ready().into_values().collect();
    assert_eq!(ready, [1, 7]);
}

#[test]
fn the_order_pieces_are_given_in_does_not_matter() {
    let mut turned = row(6);
    turned.reverse();
    let (a, b) = (
        Rigs::assemble(row(6), &BTreeSet::new()),
        Rigs::assemble(turned, &BTreeSet::new()),
    );
    assert_eq!(a.ready(), b.ready());
    assert_eq!(a.of(p(5, 0, 0)), b.of(p(5, 0, 0)));
}
