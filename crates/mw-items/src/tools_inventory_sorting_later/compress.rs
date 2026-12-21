//! 同类压缩与解压、合成格旋转。

use crate::grid::Grid;
use crate::inventory::Inventory;
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::recipe::{Kind, RecipeRegistry};

/// 一组可压缩的物品：`ratio` 个 `small` 压成 1 个 `big`，反向则 1 个解成 `ratio` 个。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compressible {
    /// 小件（如锭）。
    pub small: ItemId,
    /// 大件（如块）。
    pub big: ItemId,
    /// 压缩比，来自配方（9 个压 1 个）。
    pub ratio: u32,
}

/// 从配方里找出“n 个同种合成 1 个”的配方，作为压缩对；解压即其逆过程。
/// 有序配方要求全格同种，无序配方要求全部配料同种；n 至少为 2。
pub fn find_compressible(recipes: &RecipeRegistry) -> Vec<Compressible> {
    let mut out = Vec::new();
    for r in recipes.all() {
        if r.output.count != 1 {
            continue;
        }
        let list: Vec<ItemId> = match &r.kind {
            Kind::Shaped { cells, .. } if cells.iter().all(Option::is_some) => {
                cells.iter().flatten().copied().collect()
            }
            Kind::Shapeless(l) => l.clone(),
            _ => continue,
        };
        let Some(&small) = list.first() else { continue };
        if list.len() >= 2 && list.iter().all(|&i| i == small) && small != r.output.item {
            out.push(Compressible {
                small,
                big: r.output.item,
                ratio: list.len() as u32,
            });
        }
    }
    out
}

/// 在 `inv` 里尽量把 `from` 换成 `to`（`from_per` 个换 `to_per` 个），只换放得下的整份，
/// 余数不动，总价值不变。返回换了几份。
fn convert(
    reg: &ItemRegistry,
    inv: &mut Inventory,
    from: ItemId,
    from_per: u32,
    to: ItemStack,
) -> u32 {
    let mut done = 0;
    while inv.count(from) >= from_per {
        let mut trial = inv.clone();
        if !trial.remove(from, from_per) || trial.insert(reg, to).is_some() {
            break;
        }
        *inv = trial;
        done += 1;
    }
    done
}

/// 压缩：把背包里的小件每 `ratio` 个压成 1 个大件，放不下的整份保持原样，
/// 不足一份的余数不动。返回压出的大件数。
pub fn compress(reg: &ItemRegistry, inv: &mut Inventory, pair: Compressible) -> u32 {
    convert(
        reg,
        inv,
        pair.small,
        pair.ratio,
        ItemStack::new(pair.big, 1),
    )
}

/// 解压：把背包里的大件逐个解成 `ratio` 个小件，放不下就停在原样。返回解开的大件数。
pub fn decompress(reg: &ItemRegistry, inv: &mut Inventory, pair: Compressible) -> u32 {
    convert(
        reg,
        inv,
        pair.big,
        1,
        ItemStack::new(pair.small, pair.ratio),
    )
}

/// 把合成格内的摆放旋转 90 度（顺时针或逆时针）。只处理方格（2×2、3×3），
/// 非方格不动并返回假。格内物品数量随物品走。
pub fn rotate_grid(grid: &mut Grid, clockwise: bool) -> bool {
    if grid.w != grid.h {
        return false;
    }
    let n = grid.w;
    let old: Vec<Option<ItemStack>> = grid.cells.slots().to_vec();
    for y in 0..n {
        for x in 0..n {
            // 顺时针：新(x, y) 取自旧(y, n-1-x)；逆时针取自旧(n-1-y, x)。
            let (sx, sy) = if clockwise {
                (y, n - 1 - x)
            } else {
                (n - 1 - y, x)
            };
            grid.cells.set(y * n + x, old[sy * n + sx]);
        }
    }
    true
}
