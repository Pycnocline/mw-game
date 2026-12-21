//! 把查询目标整理成页签和当前页的卡片。手搓与工作台合并成一个“合成”页签，
//! 每种设备一个页签，设备的物品配方和流体配方放在一起。

use mw_items::lookup::{availability, how_to_make, used_for};
use mw_items::{FluidRecipe, Inventory, ItemId, ItemStack, Kind, Recipe, StationBook};

use super::{RecipeWindow, Target, PER_PAGE};
use crate::Data;

/// 合成页签的内部标识。
pub(crate) const CRAFTING: &str = "crafting";

/// 卡片里的一格。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    Empty,
    Item {
        stack: ItemStack,
        /// 背包里不够。
        missing: bool,
    },
    Fluid {
        key: String,
        ml: u32,
    },
}

/// 一张配方卡。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// 物品配方的标识；流体配方没有。
    pub recipe: Option<String>,
    /// 合成配方是 3×3 按位置排好；加工配方是依次排列的投入。
    pub inputs: Vec<Cell>,
    pub outputs: Vec<Cell>,
    pub shapeless: bool,
    /// 耗时（游戏毫秒）和整批能量。
    pub process: Option<(u32, u32)>,
    /// 材料是否齐；流体配方不判断。
    pub craftable: Option<bool>,
}

/// 当前页。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    /// 页签：配方站标识或合成页签。
    pub categories: Vec<String>,
    pub category: usize,
    pub page: usize,
    pub pages: usize,
    pub cards: Vec<Card>,
}

impl Page {
    pub(crate) fn station(&self) -> &str {
        self.categories
            .get(self.category)
            .map_or("", String::as_str)
    }
}

enum Entry<'a> {
    Items(&'a Recipe),
    Fluid(&'a FluidRecipe),
}

impl Entry<'_> {
    fn category(&self) -> &str {
        match self {
            Entry::Items(r) if r.is_grid() => CRAFTING,
            Entry::Items(r) => &r.station,
            Entry::Fluid(f) => &f.station,
        }
    }
}

fn entries<'a>(
    target: &Target,
    data: &Data<'a>,
    inv: &Inventory,
    book: &'a StationBook,
) -> Vec<Entry<'a>> {
    let fluids = book.fluids().iter();
    match target {
        Target::Item { item, uses } => {
            let found = if *uses {
                used_for(data.recipes, *item, inv)
            } else {
                how_to_make(data.recipes, *item, inv)
            };
            let key = &data.items.get(*item).key;
            let side = |f: &'a FluidRecipe| if *uses { &f.items_in } else { &f.items_out };
            found
                .into_iter()
                .map(|(r, _)| Entry::Items(r))
                .chain(
                    fluids
                        .filter(|f| side(f).iter().any(|(k, _)| k == key))
                        .map(Entry::Fluid),
                )
                .collect()
        }
        Target::Fluid { key, uses } => fluids
            .filter(|f| {
                let side = if *uses { &f.fluids_in } else { &f.fluids_out };
                side.iter().any(|(k, _)| k == key)
            })
            .map(Entry::Fluid)
            .collect(),
        Target::AllFluids => fluids.map(Entry::Fluid).collect(),
    }
}

fn card(entry: &Entry, data: &Data, inv: &Inventory) -> Card {
    match entry {
        Entry::Items(r) => item_card(r, inv),
        Entry::Fluid(f) => fluid_card(f, data),
    }
}

fn item_card(r: &Recipe, inv: &Inventory) -> Card {
    let avail = availability(r, inv);
    let cell = |stack: ItemStack| Cell::Item {
        stack,
        missing: avail.missing.iter().any(|m| m.item == stack.item),
    };
    let one = |i: ItemId| cell(ItemStack::new(i, 1));
    let (inputs, shapeless, process) = match &r.kind {
        Kind::Shaped { w, cells, .. } => {
            let mut grid = vec![Cell::Empty; 9];
            for (i, c) in cells.iter().enumerate() {
                let at = (i / w) * 3 + i % w;
                if let (Some(item), Some(slot)) = (c, grid.get_mut(at)) {
                    *slot = one(*item);
                }
            }
            (grid, false, None)
        }
        Kind::Shapeless(items) => {
            let mut grid: Vec<Cell> = items.iter().map(|&i| one(i)).collect();
            grid.resize(9, Cell::Empty);
            (grid, true, None)
        }
        Kind::Process {
            inputs,
            time_ms,
            energy,
        } => (
            inputs.iter().map(|&s| cell(s)).collect(),
            false,
            Some((*time_ms, *energy)),
        ),
    };
    Card {
        recipe: Some(r.id.clone()),
        inputs,
        outputs: vec![Cell::Item {
            stack: r.output,
            missing: false,
        }],
        shapeless,
        process,
        craftable: Some(avail.craftable),
    }
}

fn fluid_card(f: &FluidRecipe, data: &Data) -> Card {
    let side = |items: &[(String, u32)], fluids: &[(String, u32)]| {
        let items = items.iter().filter_map(|(k, n)| {
            data.items.id(k).map(|id| Cell::Item {
                stack: ItemStack::new(id, *n),
                missing: false,
            })
        });
        let fluids = fluids.iter().map(|(k, ml)| Cell::Fluid {
            key: k.clone(),
            ml: *ml,
        });
        items.chain(fluids).collect::<Vec<_>>()
    };
    Card {
        recipe: None,
        inputs: side(&f.items_in, &f.fluids_in),
        outputs: side(&f.items_out, &f.fluids_out),
        shapeless: false,
        process: Some((f.time_ms, f.energy)),
        craftable: None,
    }
}

impl RecipeWindow {
    /// 当前页；窗口没开时为 `None`。`data` 的配方表应已按范围过滤。
    pub fn page(&self, data: &Data, inv: &Inventory, book: &StationBook) -> Option<Page> {
        let v = self.view.as_ref()?;
        let all = entries(&v.target, data, inv, book);
        let mut categories: Vec<String> = Vec::new();
        for e in &all {
            if !categories.iter().any(|c| c == e.category()) {
                categories.push(e.category().to_owned());
            }
        }
        // 合成排第一，其余按标识。
        categories.sort_by_key(|c| (c != CRAFTING, c.clone()));
        let category = v.category.min(categories.len().saturating_sub(1));
        let here: Vec<&Entry> = all
            .iter()
            .filter(|e| categories.get(category).is_some_and(|c| c == e.category()))
            .collect();
        let pages = here.len().div_ceil(PER_PAGE);
        let page = v.page.min(pages.saturating_sub(1));
        let cards = here
            .iter()
            .skip(page * PER_PAGE)
            .take(PER_PAGE)
            .map(|e| card(e, data, inv))
            .collect();
        Some(Page {
            categories,
            category,
            page,
            pages,
            cards,
        })
    }
}
