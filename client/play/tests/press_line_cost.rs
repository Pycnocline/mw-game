//! 压板线的造价：整条线的总料对得上约定，每一件装配机都放得下、只由装配机装出。
#![cfg(feature = "factory")]

use mw_content::shard_items::{
    assembled_cost,
    press_line_balance::{CASING_PLATES, LINE_COST_MACHINES},
};
use mw_play::default_items;

/// 满配线的各件和台数。
const LINE: [(&str, u32); 5] = [
    ("press_t5", 1),
    ("mill_stand", 2),
    ("mill_furnace", 1),
    ("mill_cooling", 1),
    ("mill_coiler", 1),
];
/// 装配机每种料最多收几件（`shell_machines.json` 的 `input_cap`）。
const ASSEMBLER_CAP: u32 = 64;

#[test]
fn a_full_line_costs_forty_presses_and_every_piece_fits_the_assembler() {
    let (items, recipes) = default_items().unwrap();
    let (mut plates, mut gears, mut boards) = (0, 0, 0);
    for (key, pieces) in LINE {
        let makers = recipes.makers(items.id(key).unwrap());
        assert_eq!(makers.len(), 1, "{key} 应恰有一条配方");
        assert_eq!(makers[0].station, "assembler", "{key}");
        for s in makers[0].ingredients() {
            let n = s.count;
            assert!((1..=ASSEMBLER_CAP).contains(&n), "{key} 一种料要 {n} 件");
            let sum = match items.get(s.item).key.as_str() {
                "plate_titanium" => &mut plates,
                "gear_titanium" => &mut gears,
                "control_board_t5" => &mut boards,
                "casing_t5" => {
                    plates += n * CASING_PLATES * pieces;
                    continue;
                }
                other => panic!("{key} 多了配料 {other}"),
            };
            *sum += n * pieces;
        }
    }
    let one = assembled_cost(4);
    let want = [one.plates, one.gears, one.circuits].map(|n| n * LINE_COST_MACHINES);
    // 逐件向上取整，每种料最多多出件数那么多。
    for (got, want) in [plates, gears, boards].into_iter().zip(want) {
        assert!((want..want + 6).contains(&got), "{got} 对不上 {want}");
    }
}
