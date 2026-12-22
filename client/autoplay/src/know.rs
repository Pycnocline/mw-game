//! 物品从哪来：把方块掉落、合成、烧炼、浇铸和机器配方并成一张表，并给每样东西估一个用时，
//! 选做法时取最省的。只读注册表，不认识世界和玩家。

use crate::foundry;
use crate::sources::{cast_ways, dig_ways, recipe_ways};
use mw_items::ItemRegistry;
use mw_play::VoxelGame;
use mw_world::{BlockId, ToolKind};
use std::collections::{BTreeMap, BTreeSet};

/// 一种拿到物品的办法。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum How {
    /// 挖这种方块；要求的工具类别与等级，没有门槛为 `None`。
    Dig(BlockId, Option<(ToolKind, u8)>),
    /// 随身或工作台合成，值是配方标识。
    Grid(String),
    /// 熔炉烧炼，值是配方标识。
    Smelt(String),
    /// 砂床浇铸，值是铸模套数的下标。
    Cast(usize),
    /// 机器加工，值是工位名与配方标识。
    Machine(String, String),
    /// 熔铸线：化料的机器、浇铸的机器，再加化的是哪种料。做法里排在第一的就是它，后面的是底坯。
    Melt(String, String, String),
}

/// 一条做法。
#[derive(Clone, Debug)]
pub struct Way {
    /// 办法。
    pub how: How,
    /// 一份要的料。
    pub inputs: Vec<(String, u32)>,
    /// 一份出几件。
    pub out: u32,
    /// 除去备料以外的估计用时，秒。
    pub secs: f64,
}

impl Way {
    /// 要用的工位物品；手工和挖掘没有。
    pub fn station(&self) -> Option<&str> {
        match &self.how {
            How::Smelt(_) => Some("furnace"),
            How::Cast(_) => Some("casting_bed"),
            How::Machine(s, _) | How::Melt(_, s, _) => Some(s),
            How::Dig(..) | How::Grid(_) => None,
        }
    }

    /// 做它要不要用到 `item`，当料或当工位都算。
    pub fn needs(&self, item: &str) -> bool {
        let melter = matches!(&self.how, How::Melt(from, ..) if from == item);
        melter || self.station() == Some(item) || self.inputs.iter().any(|(k, _)| k == item)
    }
}

/// 做不到时记的用时。
const NEVER: f64 = f64::INFINITY;

/// 物品来源总表。
pub struct Book {
    ways: BTreeMap<String, Vec<Way>>,
    cost: BTreeMap<String, f64>,
    /// 已经有了的工位。
    owned: BTreeSet<String>,
}

impl Book {
    /// 按这一局的方块表、物品表和配方表建表。
    pub fn new(game: &VoxelGame) -> Self {
        let items = game.items();
        let mut ways: BTreeMap<String, Vec<Way>> = BTreeMap::new();
        dig_ways(game, items, &mut ways);
        recipe_ways(items, game.recipes(), &mut ways);
        cast_ways(&mut ways);
        foundry::ways(&mut ways);
        let mut book = Self {
            ways,
            cost: BTreeMap::new(),
            owned: BTreeSet::new(),
        };
        book.price(items);
        book
    }

    /// 有了一台工位，从此用它不再算置办的价。
    pub fn own(&mut self, items: &ItemRegistry, station: &str) {
        if self.owned.insert(station.to_owned()) {
            self.cost.clear();
            self.price(items);
        }
    }

    /// 这条做法出的东西。
    pub fn product(&self, w: &Way) -> Option<String> {
        self.ways
            .iter()
            .find(|(_, l)| l.iter().any(|x| x.how == w.how))
            .map(|(k, _)| k.clone())
    }

    /// 这样东西的全部做法。
    pub fn ways(&self, item: &str) -> &[Way] {
        self.ways.get(item).map_or(&[], Vec::as_slice)
    }

    /// 估计从头拿到一件要多久，秒；拿不到为无穷大。
    pub fn cost(&self, item: &str) -> f64 {
        self.cost.get(item).copied().unwrap_or(NEVER)
    }

    /// 做法的总估价，按一件算。
    pub fn way_cost(&self, items: &ItemRegistry, w: &Way) -> f64 {
        let parts: f64 = w
            .inputs
            .iter()
            .map(|(k, n)| self.cost(k) * f64::from(*n))
            .sum();
        (parts + w.secs) / f64::from(w.out.max(1)) + self.gate(items, w)
    }

    /// 工具和工位的门槛：拿不到就做不了，拿得到只摊一点点。
    fn gate(&self, items: &ItemRegistry, w: &Way) -> f64 {
        let need = match &w.how {
            How::Dig(_, Some((kind, tier))) if *tier > 0 => self
                .tools(items, *kind, *tier)
                .first()
                .map_or(NEVER, |k| self.cost(k)),
            How::Dig(..) => 0.0,
            How::Grid(_) => 0.0,
            How::Smelt(_) => self.cost("furnace"),
            How::Cast(_) => self.cost("casting_bed"),
            How::Machine(station, _) => self.cost(station),
            How::Melt(from, to, _) => foundry::parts(from, to)
                .iter()
                .map(|(k, n)| self.cost(k) * f64::from(*n))
                .sum(),
        };
        // 还没有的机器要先置办，摊进几件里；工具和已有的只摊一点点。
        let new = matches!(w.how, How::Machine(..) | How::Melt(..))
            && w.station().is_some_and(|s| !self.owned.contains(s));
        need * if new { 0.3 } else { 0.01 }
    }

    /// 够格的工具，从省到贵。
    pub fn tools(&self, items: &ItemRegistry, kind: ToolKind, tier: u8) -> Vec<String> {
        let mut out: Vec<String> = items
            .ids()
            .map(|i| items.get(i))
            .filter(|d| {
                d.tool
                    .is_some_and(|t| same_kind(t.kind, kind) && t.tier >= tier)
            })
            .map(|d| d.key.clone())
            .filter(|k| self.cost(k).is_finite())
            .collect();
        out.sort_by(|a, b| self.cost(a).total_cmp(&self.cost(b)));
        out
    }

    /// 反复松弛到不再变便宜。
    fn price(&mut self, items: &ItemRegistry) {
        for _ in 0..200 {
            let mut moved = false;
            let keys: Vec<String> = self.ways.keys().cloned().collect();
            for key in keys {
                let best = self.ways[&key]
                    .iter()
                    .map(|w| self.way_cost(items, w))
                    .fold(NEVER, f64::min);
                if best < self.cost(&key) - 1e-6 {
                    self.cost.insert(key, best);
                    moved = true;
                }
            }
            if !moved {
                return;
            }
        }
    }
}

/// 物品表与方块表各有一份工具类别，按意思对上。
pub fn same_kind(a: mw_items::ToolKind, b: ToolKind) -> bool {
    use mw_items::ToolKind as I;
    matches!(
        (a, b),
        (I::Pickaxe, ToolKind::Pickaxe)
            | (I::Axe, ToolKind::Axe)
            | (I::Shovel, ToolKind::Shovel)
            | (I::Shears, ToolKind::Shears)
    )
}
