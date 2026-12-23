//! 生产流程图的数据：从目标物品或液体反推全部工序，同一种东西只出现一次。
//! 只读配方表，不改背包；排版和绘制由界面层做。

mod graph;

use std::collections::HashMap;

pub use graph::{Edge, Graph, Node};

use crate::recipe::RecipeRegistry;
use crate::stations::FluidRecipe;
use crate::{ItemId, ItemRegistry};

/// 流程里流动的东西。物品按件计，液体按毫升计。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Res {
    /// 物品，按物品编号指代。
    Item(ItemId),
    /// 液体，按液体标识指代。
    Fluid(String),
}

/// 某种东西的一种做法。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Way {
    /// 配方站标识；手搓和工作台照原样给出。
    pub station: String,
    /// 每做一次的投入：（资源编号，数量）。
    pub inputs: Vec<(usize, u64)>,
    /// 每做一次得到多少。
    pub out: u64,
}

/// 全部资源和做法的索引，建一次后反复出图。
#[derive(Debug, Default)]
pub struct FlowBook {
    res: Vec<Res>,
    ids: HashMap<Res, usize>,
    ways: Vec<Vec<Way>>,
    /// 默认做法；`None` 表示直接备料。
    default: Vec<Option<usize>>,
}

impl FlowBook {
    /// 由物品表、配方表和流体配方建立索引，建一次即可反复出图。
    pub fn new(items: &ItemRegistry, recipes: &RecipeRegistry, fluids: &[FluidRecipe]) -> Self {
        let mut book = Self::default();
        for r in recipes.all() {
            let inputs = r
                .ingredients()
                .iter()
                .map(|s| (book.intern(Res::Item(s.item)), u64::from(s.count)))
                .collect();
            let at = book.intern(Res::Item(r.output.item));
            book.ways[at].push(Way {
                station: r.station.clone(),
                inputs,
                out: u64::from(r.output.count.max(1)),
            });
        }
        for f in fluids {
            book.add_fluid(items, f);
        }
        book.pick_defaults();
        book
    }

    fn add_fluid(&mut self, items: &ItemRegistry, f: &FluidRecipe) {
        let mut inputs = Vec::new();
        for (key, n) in &f.items_in {
            let Some(id) = items.id(key) else { return };
            inputs.push((self.intern(Res::Item(id)), u64::from(*n)));
        }
        for (key, ml) in &f.fluids_in {
            inputs.push((self.intern(Res::Fluid(key.clone())), u64::from(*ml)));
        }
        let solid = f
            .items_out
            .iter()
            .filter_map(|(k, n)| items.id(k).map(|id| (Res::Item(id), *n)));
        let liquid = f
            .fluids_out
            .iter()
            .map(|(k, ml)| (Res::Fluid(k.clone()), *ml));
        for (res, out) in solid.chain(liquid).collect::<Vec<_>>() {
            let at = self.intern(res);
            self.ways[at].push(Way {
                station: f.station.clone(),
                inputs: inputs.clone(),
                out: u64::from(out.max(1)),
            });
        }
    }

    fn intern(&mut self, res: Res) -> usize {
        if let Some(&i) = self.ids.get(&res) {
            return i;
        }
        let i = self.res.len();
        self.ids.insert(res.clone(), i);
        self.res.push(res);
        self.ways.push(Vec::new());
        i
    }

    /// 拆包做法：一种东西拆回好几个，而它本身又只是由这几个压成的。
    /// 默认不走，否则煤和煤块这类互换配方分不出谁是原料。
    fn unpacks(&self, of: usize, way: &Way) -> bool {
        let [(from, _)] = way.inputs[..] else {
            return false;
        };
        way.out > 1
            && self.ways[from]
                .iter()
                .any(|w| matches!(w.inputs[..], [(i, _)] if i == of))
    }

    /// 默认走从原料数起层数最少的做法，这样默认图里不会有环。
    fn pick_defaults(&mut self) {
        let n = self.res.len();
        let mut depth: Vec<u32> = (0..n)
            .map(|i| if self.ways[i].is_empty() { 0 } else { u32::MAX })
            .collect();
        let mut pick = vec![None; n];
        loop {
            self.relax(&mut depth, &mut pick);
            // 还没定下来的都卡在环上：挑一个当原料打破它。只能由单一东西
            // 换回来的最像原料，没有这样的就取第一个。
            let stuck = |i: &usize| depth[*i] == u32::MAX;
            let simple = |i: &usize| self.ways[*i].iter().all(|w| w.inputs.len() == 1);
            let raw = (0..n)
                .filter(stuck)
                .find(simple)
                .or_else(|| (0..n).find(stuck));
            match raw {
                Some(i) => depth[i] = 0,
                None => break,
            }
        }
        self.default = pick;
    }

    fn relax(&self, depth: &mut [u32], pick: &mut [Option<usize>]) {
        let mut changed = true;
        while changed {
            changed = false;
            for i in 0..depth.len() {
                for (w, way) in self.ways[i].iter().enumerate() {
                    if self.unpacks(i, way) {
                        continue;
                    }
                    let below = way.inputs.iter().map(|&(k, _)| depth[k]).max();
                    let d = below.unwrap_or(0).saturating_add(1);
                    if d < depth[i] {
                        (depth[i], pick[i], changed) = (d, Some(w), true);
                    }
                }
            }
        }
    }

    /// 资源的编号；不在索引中时为 None。
    pub fn id(&self, res: &Res) -> Option<usize> {
        self.ids.get(res).copied()
    }

    /// 编号对应的资源，编号越界会 panic。
    pub fn res(&self, id: usize) -> &Res {
        &self.res[id]
    }

    /// 资源的全部做法，按登记顺序。
    pub fn ways(&self, id: usize) -> &[Way] {
        &self.ways[id]
    }

    /// 默认做法的下标；None 表示直接备料。
    pub fn default_way(&self, id: usize) -> Option<usize> {
        self.default[id]
    }

    /// 换到下一种做法；最后一种之后是“直接备料”。
    pub fn next_way(&self, id: usize, now: Option<usize>) -> Option<usize> {
        let next = now.map_or(0, |w| w + 1);
        (next < self.ways[id].len()).then_some(next)
    }
}
