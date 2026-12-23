//! 方块表认整机的检查。

use super::*;
use mw_world::Registry;

/// 整机：放下时按视线转向，每一格都认得主格，拆下来是同一台机器。
#[test]
fn whole_machines_turn_on_placing_and_know_their_cells() {
    let mut reg = Registry::new();
    mw_packs::register_machine_bodies(&mut reg).unwrap();
    let names: Vec<String> = (0..reg.len() as u32)
        .map(|i| reg.def(BlockId(i)).unwrap().name.clone())
        .collect();
    let items = mw_sandbox::builtin().unwrap().0;
    let t = BlockTable::build(&names, &items).unwrap();
    let press = t.id("base:press_t3").unwrap();
    let Some(Body::Home(cells)) = t.body(press) else {
        panic!("三档压板机应当占好几格");
    };
    assert_eq!(cells.len(), 21);
    for cell in cells.iter() {
        let fill = t.id(&mw_world::body::fill_name(cell.link)).unwrap();
        assert_eq!(t.body(fill), Some(Body::Fill(cell.link)));
        assert!(t.is_solid(fill));
    }
    let turned: std::collections::BTreeSet<u32> = (0..4)
        .filter_map(|look| t.placed(press, 2, look))
        .map(|id| id.0 - press.0)
        .collect();
    assert_eq!(turned, [0, 1, 2, 3].into());
}
