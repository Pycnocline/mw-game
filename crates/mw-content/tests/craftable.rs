//! 把每条手工配方照样摆进合成格，确认玩家真的合得出来。

use mw_items::{Grid, ItemStack, Kind};

/// 照配方摆好的合成格。放不进工作台的返回 `None`。
fn arranged(kind: &Kind, small: bool) -> Option<Grid> {
    let side = if small { 2 } else { 3 };
    let mut grid = Grid::new(side, side);
    let cells: Vec<(usize, _)> = match kind {
        Kind::Shaped { w, h, cells } => {
            if *w > side || *h > side {
                return None;
            }
            let at = |(i, c): (usize, &Option<_>)| Some((i / w * side + i % w, (*c)?));
            cells.iter().enumerate().filter_map(at).collect()
        }
        Kind::Shapeless(list) => {
            if list.len() > side * side {
                return None;
            }
            list.iter().copied().enumerate().collect()
        }
        Kind::Process { .. } => return None,
    };
    for (i, item) in cells {
        grid.cells.set(i, Some(ItemStack::new(item, 1)));
    }
    Some(grid)
}

#[test]
fn every_hand_recipe_can_be_laid_out_and_crafted() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let mut bad = Vec::new();
    for r in recipes.all() {
        if !matches!(r.station.as_str(), "hand" | "workbench") {
            continue;
        }
        let got = arranged(&r.kind, r.station == "hand").map(|g| g.find(&recipes).cloned());
        match got {
            Some(Some(found)) if found.output.item == r.output.item => {}
            Some(Some(found)) => bad.push(format!("{} 摆出来却是 {}", r.id, found.id)),
            Some(None) => bad.push(format!(
                "{} 摆好了却合不出 {}",
                r.id,
                items.get(r.output.item).key
            )),
            None => bad.push(format!("{} 摆不进合成格：{:?}", r.id, r.kind)),
        }
    }
    assert!(bad.is_empty(), "玩家合不出来的配方：\n{}", bad.join("\n"));
}
