//! 菜肴分组模块共用的配方类型与查询、做菜函数，以宏展开到各分组里。

/// 后期菜肴三组共用的类型与函数；表格 `INGREDIENTS`、`EXTRA_PROVIDES`、`RECIPES` 由各模块给出。
macro_rules! cls_dish_book {
    () => {
        use std::collections::BTreeSet;
        use $crate::{compose, ComposeError, Dish, DishTemplate, Fill, Ingredient, Slot, PROVIDES};

        /// 一道菜的登记配方。
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Recipe {
            /// 菜肴物品标识。
            pub id: &'static str,
            /// 菜肴显示名。
            pub name: &'static str,
            /// 做法，如“冲”“蛋糕”“串”。
            pub craft: &'static str,
            /// 所需工序，按先后排列。
            pub processes: &'static [&'static str],
            /// 食材标识与份数。
            pub parts: &'static [(&'static str, u8)],
            /// 可选配料标识与最多份数；不加也能做，加了只改变食谱图鉴里的记法。
            pub optional: &'static [(&'static str, u8)],
            /// 是否还要加水；水不计饱足与营养，水量待设计。
            pub water: bool,
        }

        #[allow(clippy::too_many_arguments)]
        const fn r(
            id: &'static str,
            name: &'static str,
            craft: (&'static str, &'static [&'static str]),
            parts: &'static [(&'static str, u8)],
            optional: &'static [(&'static str, u8)],
            water: bool,
        ) -> Recipe {
            Recipe {
                id,
                name,
                craft: craft.0,
                processes: craft.1,
                parts,
                optional,
                water,
            }
        }

        /// 按物品标识查配方。
        pub fn recipe(id: &str) -> Option<&'static Recipe> {
            RECIPES.iter().find(|r| r.id == id)
        }

        /// 按物品标识取食材；只含本组用到的食材，均可入菜。
        pub fn ingredient(id: &str) -> Option<Ingredient> {
            let &(id, label, category, satiety) = INGREDIENTS.iter().find(|i| i.0 == id)?;
            Some(Ingredient {
                id: id.into(),
                label: label.into(),
                category,
                satiety,
                fillable: true,
            })
        }

        fn fill_of(id: &str) -> Option<Fill> {
            Some(ingredient(id)?.category.map_or(Fill::Any, Fill::Cat))
        }

        /// 把配方转成 `DishTemplate`：每种食材一个固定份数的槽位，可选配料排在最后，可不放。
        pub fn template(r: &Recipe) -> Option<DishTemplate> {
            let mut slots = Vec::new();
            for &(id, n) in r.parts {
                slots.push(Slot {
                    fill: fill_of(id)?,
                    min: n,
                    max: n,
                });
            }
            for &(id, n) in r.optional {
                slots.push(Slot {
                    fill: fill_of(id)?,
                    min: 0,
                    max: n,
                });
            }
            Some(DishTemplate {
                key: r.id.into(),
                processes: r.processes.iter().map(|p| (*p).into()).collect(),
                slots,
                name: r.name.into(),
                name_empty: None,
            })
        }

        /// 做菜失败的原因。
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum CookError {
            /// 没有这个配方。
            UnknownRecipe(String),
            /// 这个配方不接受该可选配料。
            NotOptional(String),
            /// 食材与模板不符。
            Compose(ComposeError),
        }

        /// 按配方标识用登记的食材和份数做一道菜，饱足值与类别由 `compose` 得出。
        pub fn cook(id: &str) -> Result<Dish, CookError> {
            cook_with(id, &[])
        }

        /// 同 `cook`，另加若干份可选配料（每个标识一份）；不在配方可选表里的配料被拒绝。
        pub fn cook_with(id: &str, extras: &[&str]) -> Result<Dish, CookError> {
            let unknown = || CookError::UnknownRecipe(id.into());
            let r = recipe(id).ok_or_else(unknown)?;
            let t = template(r).ok_or_else(unknown)?;
            let mut picked = Vec::new();
            for p in r.parts {
                picked.push((ingredient(p.0).ok_or_else(unknown)?, usize::from(p.1)));
            }
            for o in r.optional {
                let n = extras.iter().filter(|e| **e == o.0).count();
                picked.push((ingredient(o.0).ok_or_else(unknown)?, n));
            }
            if let Some(bad) = extras
                .iter()
                .find(|e| !r.optional.iter().any(|o| o.0 == **e))
            {
                return Err(CookError::NotOptional((*bad).into()));
            }
            let picks: Vec<Vec<&Ingredient>> = picked.iter().map(|(i, n)| vec![i; *n]).collect();
            compose(&t, &picks).map_err(CookError::Compose)
        }

        fn provides() -> impl Iterator<Item = &'static (&'static str, &'static [&'static str])> {
            PROVIDES.iter().chain(EXTRA_PROVIDES)
        }

        /// 只提供单一工序的手工炊具标识；多工序的电灶不算。
        pub fn machine_for(process: &str) -> Option<&'static str> {
            provides()
                .find(|(_, p)| p.len() == 1 && p[0] == process)
                .map(|(id, _)| *id)
        }

        /// 配方所需的手工炊具，按工序先后排列。
        pub fn machines_needed(r: &Recipe) -> Vec<&'static str> {
            r.processes.iter().filter_map(|p| machine_for(p)).collect()
        }

        /// 手上这些炊具凑不出的工序；为空即可开做。
        pub fn missing_for(r: &Recipe, machines: &[&str]) -> Vec<String> {
            let have: BTreeSet<&str> = provides()
                .filter(|(id, _)| machines.contains(id))
                .flat_map(|(_, p)| p.iter().copied())
                .collect();
            r.processes
                .iter()
                .filter(|p| !have.contains(**p))
                .map(|p| (*p).to_owned())
                .collect()
        }
    };
}

/// 园艺与菜肴 2 至 4 组共用的类型与函数；表格 `INGREDIENTS`、`RECIPES` 由各模块给出。
macro_rules! garden_dish_book {
    () => {
        use std::collections::BTreeSet;
        use $crate::{
            compose, missing_processes, ComposeError, Dish, DishTemplate, Fill, Ingredient, Slot,
            PROVIDES,
        };

        /// 一道菜的登记配方。
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Recipe {
            /// 菜肴物品标识。
            pub id: &'static str,
            /// 菜肴显示名。
            pub name: &'static str,
            /// 做法：炖、煎、饼、饮、酱。
            pub craft: &'static str,
            /// 所需工序，按先后排列。
            pub processes: &'static [&'static str],
            /// 食材标识与份数。
            pub parts: &'static [(&'static str, u8)],
        }

        const fn r(
            id: &'static str,
            name: &'static str,
            craft: (&'static str, &'static [&'static str]),
            parts: &'static [(&'static str, u8)],
        ) -> Recipe {
            Recipe {
                id,
                name,
                craft: craft.0,
                processes: craft.1,
                parts,
            }
        }

        /// 按物品标识查配方。
        pub fn recipe(id: &str) -> Option<&'static Recipe> {
            RECIPES.iter().find(|r| r.id == id)
        }

        /// 按物品标识取食材；只含本组用到的食材，均可入菜。
        pub fn ingredient(id: &str) -> Option<Ingredient> {
            let &(id, label, cat, satiety) = INGREDIENTS.iter().find(|i| i.0 == id)?;
            Some(Ingredient {
                id: id.into(),
                label: label.into(),
                category: Some(cat),
                satiety,
                fillable: true,
            })
        }

        /// 把配方转成 `DishTemplate`：每种食材一个固定份数的槽位，类别取食材类别。
        pub fn template(r: &Recipe) -> Option<DishTemplate> {
            let mut slots = Vec::new();
            for &(id, n) in r.parts {
                let cat = ingredient(id)?.category?;
                slots.push(Slot {
                    fill: Fill::Cat(cat),
                    min: n,
                    max: n,
                });
            }
            Some(DishTemplate {
                key: r.id.into(),
                processes: r.processes.iter().map(|p| (*p).into()).collect(),
                slots,
                name: r.name.into(),
                name_empty: None,
            })
        }

        /// 做菜失败的原因。
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum CookError {
            /// 没有这个配方。
            UnknownRecipe(String),
            /// 食材与模板不符。
            Compose(ComposeError),
        }

        /// 按配方标识用登记的食材和份数做一道菜，饱足值与类别由 `compose` 得出。
        pub fn cook(id: &str) -> Result<Dish, CookError> {
            let unknown = || CookError::UnknownRecipe(id.into());
            let r = recipe(id).ok_or_else(unknown)?;
            let t = template(r).ok_or_else(unknown)?;
            let items: Vec<Ingredient> = r.parts.iter().filter_map(|p| ingredient(p.0)).collect();
            let picks: Vec<Vec<&Ingredient>> = r
                .parts
                .iter()
                .zip(&items)
                .map(|(p, i)| vec![i; usize::from(p.1)])
                .collect();
            compose(&t, &picks).map_err(CookError::Compose)
        }

        /// 只提供单一工序的手工炊具标识；多工序的电灶不算。
        pub fn machine_for(process: &str) -> Option<&'static str> {
            PROVIDES
                .iter()
                .find(|(_, p)| p.len() == 1 && p[0] == process)
                .map(|(id, _)| *id)
        }

        /// 配方所需的手工炊具，按工序先后排列。
        pub fn machines_needed(r: &Recipe) -> Vec<&'static str> {
            r.processes.iter().filter_map(|p| machine_for(p)).collect()
        }

        /// 手上这些炊具凑不出的工序；为空即可开做。
        pub fn missing_for(r: &Recipe, machines: &[&str]) -> Vec<String> {
            let have: BTreeSet<String> = PROVIDES
                .iter()
                .filter(|(id, _)| machines.contains(id))
                .flat_map(|(_, p)| p.iter().map(|s| (*s).to_owned()))
                .collect();
            let t = DishTemplate {
                key: String::new(),
                processes: r.processes.iter().map(|p| (*p).into()).collect(),
                slots: Vec::new(),
                name: String::new(),
                name_empty: None,
            };
            missing_processes(&t, &have)
        }
    };
}
