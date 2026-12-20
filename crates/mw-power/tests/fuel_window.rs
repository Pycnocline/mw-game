//! 固定授权只复用出力证明。燃料事件、扣减及供给凭据必须服从当前电网。
#[allow(dead_code)]
mod common;
use common::{free, load, store};
use mw_power::{Allocation, ChargeMode, FuelWindow, Grid, GridSpec, Source, SourceKind};
use std::sync::Arc;

fn tanks(middle: SourceKind) -> Grid {
    let mut grid = Grid::new(GridSpec {
        nodes: 3,
        sources: [SourceKind::Fuel, middle, SourceKind::Fuel]
            .into_iter()
            .enumerate()
            .map(|(node, kind)| Source {
                kind,
                ..free(node, 1, 1, 0, 1, 30)
            })
            .collect(),
        ..GridSpec::default()
    });
    // 即使中间一台为外部供电，也放入可辨认的余额，验证不会误扣。
    for (i, held) in [150, 150, 57].into_iter().enumerate() {
        grid.add_fuel(i, held);
    }
    if middle == SourceKind::Free {
        grid.set_free_output(1, 30);
    }
    grid
}

fn grant(grid: &Grid) -> Arc<Allocation> {
    Arc::new(grid.dispatch(&[0, 1, 2].map(|i| load(i, i, 1, 1, 10))))
}

fn balances(grid: &Grid) -> [u64; 3] {
    [0, 1, 2].map(|i| grid.fuel(i))
}

#[test]
fn a_cloned_grid_can_share_tokens_but_reach_an_earlier_fuel_event() {
    let mut short = tanks(SourceKind::Fuel);
    let mut long = short.clone();
    long.add_fuel(2, 93);
    let flow = grant(&long);
    let mut window = FuelWindow::default();
    assert!(window.try_advance(&mut long, &flow, 5));
    assert_eq!(balances(&long), [100; 3]);
    assert!(short.same_layout(&long.layout_token()));
    assert!(short.same_supply(&long.supply_token()));

    // 仅末台在第 5 毫秒碰到事件。前两台也不能先行扣款。
    assert_eq!(short.next_event_ms(&flow), Some(5));
    assert!(!window.try_advance(&mut short, &flow, 5));
    assert_eq!(balances(&short), [150, 150, 57]);
    assert!(short.same_supply(&long.supply_token()));

    let mut reference = short.clone();
    for dt in [0, 2, 1, 1] {
        let before = short.supply_token();
        let other = reference.supply_token();
        reference.advance(&flow, dt);
        assert!(window.try_advance(&mut short, &flow, dt));
        assert_eq!(balances(&short), balances(&reference));
        assert_eq!(short.same_supply(&before), reference.same_supply(&other));
    }
    assert_eq!(balances(&short), [110, 110, 17]);
}

#[test]
fn changing_either_layout_or_allocation_invalidates_uniform_draw() {
    let mut grid = tanks(SourceKind::Fuel);
    let mut window = FuelWindow::default();
    let mut flow = grant(&grid);
    assert!(window.try_advance(&mut grid, &flow, 1));
    let mut mixed = tanks(SourceKind::Free);
    assert!(window.try_advance(&mut mixed, &flow, 1));
    assert_eq!(balances(&mixed), [140, 150, 47]);

    assert!(window.try_advance(&mut grid, &flow, 1));
    grid.add_fuel(2, 100);
    let loads = [
        load(0, 0, 1, 1, 10),
        load(1, 1, 1, 1, 4),
        load(2, 2, 1, 1, 10),
    ];
    *Arc::make_mut(&mut flow) = grid.dispatch(&loads);
    assert!(window.try_advance(&mut grid, &flow, 2));
    assert_eq!(balances(&grid), [110, 122, 117]);
}

#[test]
fn overflow_and_storage_leave_all_balances_untouched() {
    let mut grid = tanks(SourceKind::Fuel);
    let mut window = FuelWindow::default();
    let flow = grant(&grid);
    assert!(!window.try_advance(&mut grid, &flow, u64::MAX));
    grid.add_store(store(0, 1, 1, 1, 1, ChargeMode::FreeOnly));
    grid.set_stored(0, 80);
    let flow = grant(&grid);
    assert!(!window.try_advance(&mut grid, &flow, 1));
    assert_eq!(balances(&grid), [150, 150, 57]);
    assert_eq!(grid.stored(0), 80);
}
