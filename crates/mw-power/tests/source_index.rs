//! 同一分配重复推进、写时复制、在稀疏与密集分配之间切换。
#[allow(dead_code)]
mod common;
use common::*;
use mw_power::*;
use std::sync::Arc;

#[test]
fn index_tracks_the_actual_grant_and_never_skips_leaking_stores() {
    const N: usize = 1024;
    let mut fuel = free(0, 3, 1, 0, 0, 100);
    fuel.kind = SourceKind::Fuel;
    let mut grid = Grid::new(GridSpec {
        nodes: 1,
        sources: vec![fuel; N],
        stores: vec![store(0, 1, 1, 20, 1, ChargeMode::Any)],
        ..GridSpec::default()
    });
    for i in 0..N {
        grid.add_fuel(i, 128 + i as u64);
    }
    grid.set_stored(0, 1200);
    let mut reference = grid.clone();
    let mut index = SourceIndex::default();
    let mut flow = Arc::new(Allocation {
        source_out: vec![0; N],
        store_in: vec![0],
        store_out: vec![2],
        ..Allocation::default()
    });
    for n in [0, 1, N / 4, N / 4 + 1, N, 3] {
        let grant = Arc::make_mut(&mut flow);
        grant.source_out.fill(0);
        grant.source_out[N - n..].fill(4);
        for _ in 0..3 {
            assert_eq!(
                index.next_event_ms(&grid, &flow),
                reference.next_event_ms(&flow)
            );
            index.advance(&mut grid, &flow, 1);
            reference.advance(&flow, 1);
            assert_eq!(grid.stored(0), reference.stored(0));
            for i in 0..N {
                assert_eq!(grid.fuel(i), reference.fuel(i));
            }
        }
    }
}
