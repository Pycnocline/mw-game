//! 合成格取成品：按配方扣料产出，账守恒，拒绝不留痕。
mod basekit;

use basekit::*;
use mw_actions::{spec, Action, OpKind};
use mw_runtime::action::{Ledger, Reject};

fn run(w: &mut World, a: Action) -> Result<Ledger, Reject> {
    let req = w.request(ME, a);
    w.exec(&req).map(|o| o.ledger)
}

fn set_grid(w: &mut World, cells: &[(usize, &str, u32)]) {
    let mut core = w.players.core(ME).unwrap().clone();
    for &(i, item, n) in cells {
        let s = w.stack(item, n);
        core.active_mut().grid.set(i, Some(s));
    }
    w.players.insert(ME, core, 0);
}

fn grid_count(w: &World, i: usize) -> u32 {
    w.players
        .core(ME)
        .unwrap()
        .active()
        .grid
        .get(i)
        .map_or(0, |s| s.count)
}

#[test]
fn crafting_once_takes_one_of_each_cell_and_puts_the_product_on_the_cursor() {
    let mut w = World::new();
    w.join(ME, &[]);
    // 随身 2×2 只用 0、1、3、4：把两块圆石竖着摆在第 0、3 格。
    set_grid(&mut w, &[(0, "cobble", 3), (3, "cobble", 2)]);
    let l = run(&mut w, Action::Craft { dim: 2, mode: 0 }).unwrap();
    l.check_conservation(spec(OpKind::Craft).allowed).unwrap();
    assert_eq!((grid_count(&w, 0), grid_count(&w, 3)), (2, 1));
    assert_eq!(w.cursor(ME), Some(("stone".into(), 1)));
    // 光标上是别的东西：拒绝，状态不动。
    w.set_cursor(ME, "dirt", 1);
    let before = w.digest();
    assert!(run(&mut w, Action::Craft { dim: 2, mode: 0 }).is_err());
    assert_eq!(w.digest(), before);
}

#[test]
fn crafting_all_repeats_until_the_materials_run_out_and_keeps_the_ledger_balanced() {
    let mut w = World::new();
    w.join(ME, &[]);
    set_grid(&mut w, &[(0, "dirt", 3), (1, "cobble", 5)]);
    let l = run(&mut w, Action::Craft { dim: 2, mode: 1 }).unwrap();
    l.check_conservation(spec(OpKind::Craft).allowed).unwrap();
    assert_eq!((grid_count(&w, 0), grid_count(&w, 1)), (0, 2));
    assert_eq!(w.count_in_inv(ME, "slab"), 6);
}

#[test]
fn no_matching_recipe_or_bad_parameters_leave_no_trace() {
    let mut w = World::new();
    w.join(ME, &[]);
    set_grid(&mut w, &[(0, "stone", 1)]);
    let before = w.digest();
    for bad in [
        Action::Craft { dim: 2, mode: 0 },
        Action::Craft { dim: 4, mode: 0 },
        Action::Craft { dim: 2, mode: 2 },
    ] {
        assert!(run(&mut w, bad).is_err());
        assert_eq!(w.digest(), before);
    }
}

#[test]
fn cells_outside_the_two_by_two_are_not_part_of_the_hand_grid() {
    let mut w = World::new();
    w.join(ME, &[]);
    // 第 2 格在 3 列格里属于右上角，随身 2×2 不看它。
    set_grid(&mut w, &[(0, "cobble", 1), (2, "cobble", 1)]);
    assert!(run(&mut w, Action::Craft { dim: 2, mode: 0 }).is_err());
    assert_eq!(grid_count(&w, 2), 1);
}
