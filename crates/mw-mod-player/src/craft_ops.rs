//! 合成格取成品：按配方扣料、产出，规则与单机界面一致（`Grid::find` 匹配，
//! 随身 2×2 只用 3 列格里的左上四格）。账：原料 `Burn(Consume)`，成品 `Mint(Spawn)`。

use crate::rec::res_key;
use crate::PlayerCore;
use mw_items::player::GRID_SLOTS;
use mw_items::{Grid, ItemRegistry, ItemStack, RecipeRegistry};
use mw_runtime::{Ledger, Place, Reason, Reject};

/// 一次反复制作的上限，与界面一致。
const MAX_REPEAT: u32 = 64;

/// 做一份：每个非空格减一件，记原料与成品的账。
fn make_once(
    reg: &ItemRegistry,
    recipes: &RecipeRegistry,
    g: &mut Grid,
    player: u64,
    l: &mut Ledger,
) -> Option<ItemStack> {
    for i in 0..g.cells.len() {
        if let Some(s) = g.cells.get(i) {
            let key = res_key(reg, s.with_count(1));
            l.push(key.clone(), Place::Inventory(player), -1);
            l.push(key, Place::Burn(Reason::Consume), 1);
        }
    }
    let out = g.craft_once(recipes)?;
    let (key, n) = (res_key(reg, out), i64::from(out.count));
    l.push(key.clone(), Place::Mint(Reason::Spawn), -n);
    l.push(key, Place::Inventory(player), n);
    Some(out)
}

pub(crate) fn run(
    reg: &ItemRegistry,
    recipes: &RecipeRegistry,
    core: &mut PlayerCore,
    player: u64,
    (dim, mode): (u8, u8),
) -> Result<Ledger, Reject> {
    let dim = usize::from(dim);
    if !(2..=3).contains(&dim) || dim * dim > GRID_SLOTS || mode > 1 {
        return Err(Reject::Invalid("合成格参数无效"));
    }
    let p = core.active_mut();
    let mut g = p.grid_view(dim);
    let mut l = Ledger::default();
    let Some(out) = g.preview(recipes) else {
        return Err(Reject::Invalid("摆放没有对应配方"));
    };
    if mode == 0 {
        let fits = match p.cursor.0 {
            None => true,
            Some(c) => c.item == out.item && c.count + out.count <= reg.max_stack(c.item),
        };
        if !fits {
            return Err(Reject::Invalid("光标上放不下成品"));
        }
        let made = make_once(reg, recipes, &mut g, player, &mut l).ok_or(Reject::Missing)?;
        p.cursor.0 = Some(ItemStack {
            count: made.count + p.cursor.0.map_or(0, |c| c.count),
            ..made
        });
    } else {
        let mut n = 0;
        while let Some(out) = g.preview(recipes) {
            if n >= MAX_REPEAT || !p.inv.can_fit(reg, out) {
                break;
            }
            make_once(reg, recipes, &mut g, player, &mut l);
            p.inv.insert(reg, out);
            n += 1;
        }
        if n == 0 {
            return Err(Reject::Invalid("背包放不下成品"));
        }
    }
    p.set_grid_view(&g);
    Ok(l)
}
