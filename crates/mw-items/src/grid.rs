use crate::inventory::Inventory;
use crate::item::{ItemRegistry, ItemStack};
use crate::recipe::{Kind, Recipe, RecipeRegistry};

/// 合成格。随身是 2×2，工作台是 3×3。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    /// 列数。
    pub w: usize,
    /// 行数。
    pub h: usize,
    /// 格子内容，行优先，共 w×h 格。
    pub cells: Inventory,
}

impl Grid {
    /// 创建 w×h 的空合成格。
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            cells: Inventory::new(w * h),
        }
    }

    /// 非空格的外包围盒内的物品，按行优先排列。
    fn trimmed(&self) -> Option<(usize, usize, Vec<Option<crate::ItemId>>)> {
        let filled: Vec<(usize, usize)> = (0..self.cells.len())
            .filter(|&i| self.cells.get(i).is_some())
            .map(|i| (i % self.w, i / self.w))
            .collect();
        let (x0, x1) = (
            filled.iter().map(|p| p.0).min()?,
            filled.iter().map(|p| p.0).max()?,
        );
        let (y0, y1) = (
            filled.iter().map(|p| p.1).min()?,
            filled.iter().map(|p| p.1).max()?,
        );
        let mut out = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                out.push(self.cells.get(y * self.w + x).map(|s| s.item));
            }
        }
        Some((x1 - x0 + 1, y1 - y0 + 1, out))
    }

    /// 把格子里同一种物品平均分到所有已有物品的格子里，余数给靠前的格子。
    /// 摆了不同物品、或不足两格时不动。
    pub fn spread(&mut self) {
        let cells: Vec<usize> = (0..self.cells.len())
            .filter(|&i| self.cells.get(i).is_some())
            .collect();
        let Some(first) = cells.first().and_then(|&i| self.cells.get(i)) else {
            return;
        };
        let same = cells
            .iter()
            .all(|&i| self.cells.get(i).is_some_and(|s| s.item == first.item));
        if cells.len() < 2 || !same {
            return;
        }
        let total: u32 = cells
            .iter()
            .filter_map(|&i| self.cells.get(i))
            .map(|s| s.count)
            .sum();
        let n = cells.len() as u32;
        for (k, &i) in cells.iter().enumerate() {
            if let Some(mut s) = self.cells.get(i) {
                s.count = total / n + u32::from((k as u32) < total % n);
                self.cells.set(i, Some(s));
            }
        }
    }

    /// 当前摆放能做出什么。同时匹配时取注册顺序靠前的配方。
    /// 随身格（任一边不足 3）只匹配 `hand` 配方；3×3 及以上工作台匹配 `hand` 与 `workbench` 配方。
    pub fn find<'a>(&self, recipes: &'a RecipeRegistry) -> Option<&'a Recipe> {
        let (w, h, cells) = self.trimmed()?;
        let is_workbench = self.w >= 3 && self.h >= 3;
        recipes.all().iter().find(|r| {
            let station_ok = r.station == "hand" || (is_workbench && r.station == "workbench");
            station_ok
                && match &r.kind {
                    Kind::Shaped {
                        w: rw,
                        h: rh,
                        cells: rc,
                    } => *rw == w && *rh == h && (*rc == cells || *rc == mirror(w, &cells)),
                    Kind::Shapeless(list) => {
                        let mut want = list.clone();
                        let have: Vec<_> = cells.iter().flatten().copied().collect();
                        have.len() == want.len()
                            && have.iter().all(|i| {
                                want.iter()
                                    .position(|x| x == i)
                                    .map(|p| want.swap_remove(p))
                                    .is_some()
                            })
                    }
                    Kind::Process { .. } => false,
                }
        })
    }

    /// 当前摆放能做出的成品，不消耗材料；做不出时为 None。
    pub fn preview(&self, recipes: &RecipeRegistry) -> Option<ItemStack> {
        self.find(recipes).map(|r| r.output)
    }

    /// 取走一份成品：每个非空格减一件，返回成品。
    pub fn craft_once(&mut self, recipes: &RecipeRegistry) -> Option<ItemStack> {
        let out = self.find(recipes)?.output;
        for i in 0..self.cells.len() {
            self.cells.take_from(i, 1);
        }
        Some(out)
    }

    /// Shift 点成品：反复制作直到背包放不下或材料用完，返回制作次数。
    pub fn craft_all_into(
        &mut self,
        reg: &ItemRegistry,
        recipes: &RecipeRegistry,
        inv: &mut Inventory,
    ) -> u32 {
        let mut n = 0;
        while let Some(out) = self.preview(recipes) {
            if n >= 64 || !inv.can_fit(reg, out) {
                break;
            }
            self.craft_once(recipes);
            inv.insert(reg, out);
            n += 1;
        }
        n
    }
}

fn mirror(w: usize, cells: &[Option<crate::ItemId>]) -> Vec<Option<crate::ItemId>> {
    cells
        .chunks(w)
        .flat_map(|row| row.iter().rev().copied())
        .collect()
}
