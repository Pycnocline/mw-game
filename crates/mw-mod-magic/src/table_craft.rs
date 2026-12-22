//! 注谐台上的物品：配方表、底座摆放与稳定度、成品出口。
//!
//! 第一件放上去的是主材；之后的副材按放入顺序占副底座 1、5、2、6、3、7、4、8，
//! 所以连着放两件相同的就成一对。稳定度按 `mw-magic::stability` 计算。配方是暂定值，待平衡。

use mw_magic::{stability, Essence, Spectrum, MAX_SIDE};

/// 一条注谐配方。
pub struct InfusionRecipe {
    /// 产物（不带 `base:`），也是 `infuse` 命令的参数。
    pub id: &'static str,
    /// 主材。
    pub main: &'static str,
    /// 副材与件数。
    pub sides: &'static [(&'static str, usize)],
    /// 要求的稳定度。
    pub stability: i32,
    /// 谐质清单。
    pub need: &'static [(Essence, u32)],
}

/// 全部注谐配方。
pub const INFUSION_RECIPES: &[InfusionRecipe] = &[
    InfusionRecipe {
        id: "resonance_crystal",
        main: "quartz",
        sides: &[("glass", 2)],
        stability: 50,
        need: &[(Essence::Tough, 10), (Essence::Cast, 10)],
    },
    InfusionRecipe {
        id: "harmony_alloy_ingot",
        main: "ingot_steel",
        sides: &[("resonance_crystal", 2), ("glass", 2)],
        stability: 60,
        need: &[(Essence::Tough, 12), (Essence::Cast, 12)],
    },
    InfusionRecipe {
        id: "charm_reach",
        main: "resonance_crystal",
        sides: &[("rod_bronze", 2)],
        stability: 50,
        need: &[(Essence::Tough, 8), (Essence::Cast, 8)],
    },
    InfusionRecipe {
        id: "charm_nourish",
        main: "resonance_crystal",
        sides: &[("herb_extract", 2)],
        stability: 50,
        need: &[(Essence::Tough, 8), (Essence::Flow, 8)],
    },
];

/// 台上最多放几件：主材加八个副底座。
const MAX_ITEMS: usize = 1 + MAX_SIDE;
/// 第 n 件副材占哪个底座（0 起）。
const SEATS: [usize; MAX_SIDE] = [0, 4, 1, 5, 2, 6, 3, 7];

/// 所有配方用到的物品，按出现顺序去重。
pub fn recipe_ingredients() -> Vec<&'static str> {
    let mut out: Vec<&str> = Vec::new();
    for r in INFUSION_RECIPES {
        for item in std::iter::once(r.main).chain(r.sides.iter().map(|s| s.0)) {
            if !out.contains(&item) {
                out.push(item);
            }
        }
    }
    out
}

/// 台上还能放几件这种物品。
pub(crate) fn room(items: &[String], item: &str) -> u64 {
    if recipe_ingredients().contains(&item) {
        (MAX_ITEMS - items.len()) as u64
    } else {
        0
    }
}

/// 这组物品按放入顺序摆开后的稳定度与不成对底座号。
pub fn stability_of(items: &[String], required: i32) -> mw_magic::Stability {
    let mut side: [Option<&str>; MAX_SIDE] = [None; MAX_SIDE];
    for (item, seat) in items.iter().skip(1).zip(SEATS) {
        side[seat] = Some(item.as_str());
    }
    stability(&side, required)
}

/// 台面状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Bench {
    pub items: Vec<String>,
    out: std::collections::BTreeMap<String, u32>,
    /// 正在注谐的产物。
    product: Option<&'static str>,
}

fn product(id: &str) -> Option<&'static str> {
    INFUSION_RECIPES.iter().find(|r| r.id == id).map(|r| r.id)
}

impl Bench {
    pub(crate) fn put(&mut self, item: &str, n: u32) -> Result<(), String> {
        if n == 0 || u64::from(n) > room(&self.items, item) {
            return Err("底座放不下，或没有配方用得上它".into());
        }
        self.items.extend((0..n).map(|_| item.to_owned()));
        Ok(())
    }

    pub(crate) fn clear(&mut self) {
        for item in std::mem::take(&mut self.items) {
            *self.out.entry(item).or_default() += 1;
        }
    }

    pub(crate) fn unload(&mut self, item: &str, n: u32) -> Result<(), String> {
        let have = self.out.get_mut(item).ok_or("没有这种物品")?;
        *have = have.checked_sub(n).ok_or("没有这么多")?;
        if *have == 0 {
            self.out.remove(item);
        }
        Ok(())
    }

    /// 核对台上物品与稳定度，扣下材料并返回谐质清单；不合要求时什么都不动。
    pub(crate) fn begin(&mut self, id: &str) -> Result<Spectrum, String> {
        let r = INFUSION_RECIPES
            .iter()
            .find(|r| r.id == id)
            .ok_or("未知配方")?;
        let mut sides: Vec<&str> = self.items.iter().skip(1).map(String::as_str).collect();
        sides.sort_unstable();
        let mut want: Vec<&str> = r
            .sides
            .iter()
            .flat_map(|&(i, n)| std::iter::repeat_n(i, n))
            .collect();
        want.sort_unstable();
        if self.items.first().map(String::as_str) != Some(r.main) || sides != want {
            return Err("台上的物品与配方不符".into());
        }
        let st = stability_of(&self.items, r.stability);
        if !st.ok() {
            return Err(format!(
                "稳定度差 {}，不成对的底座：{:?}",
                st.deficit(),
                st.unpaired
            ));
        }
        self.items.clear();
        self.product = product(r.id);
        Ok(Spectrum::new(r.need))
    }

    /// 到齐后把产物放进出口；手动 `start` 的注谐没有产物，返回 `false` 等 `collect`。
    pub(crate) fn finish(&mut self) -> bool {
        let Some(p) = self.product.take() else {
            return false;
        };
        *self.out.entry(p.to_owned()).or_default() += 1;
        true
    }

    pub(crate) fn out(&self) -> Vec<(String, u32)> {
        self.out.iter().map(|(i, n)| (i.clone(), *n)).collect()
    }

    /// 一段文本：`主副材,…;物品=件数,…;产物`。
    pub(crate) fn encode_into(&self, bytes: &mut Vec<u8>) {
        let out: Vec<String> = self.out.iter().map(|(i, n)| format!("{i}={n}")).collect();
        let text = format!(
            "{};{};{}",
            self.items.join(","),
            out.join(","),
            self.product.unwrap_or("")
        );
        bytes.extend(text.as_bytes());
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "注谐台物品存档无效";
        let text = std::str::from_utf8(bytes).map_err(|_| BAD)?;
        let [items, out, made] = text.split(';').collect::<Vec<_>>()[..] else {
            return Err(BAD.into());
        };
        let mut bench = Bench::default();
        for item in items.split(',').filter(|s| !s.is_empty()) {
            bench.put(item, 1)?;
        }
        for pair in out.split(',').filter(|s| !s.is_empty()) {
            let (item, n) = pair.split_once('=').ok_or(BAD)?;
            let n = n.parse().map_err(|_| BAD)?;
            bench.out.insert(item.to_owned(), n);
        }
        if !made.is_empty() {
            bench.product = Some(product(made).ok_or(BAD)?);
        }
        Ok(bench)
    }
}
