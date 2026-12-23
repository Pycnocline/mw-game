//! 体素世界里的生存规则：方块与物品的对应、放置消耗、拆除掉落。
//!
//! 背包本身属于调用方（界面持有），这里只借用一次。方块和物品按名字对应：
//! 物品 `stone` 对应方块 `base:stone`，不同名的写在 `mw_sandbox::mapping::RENAMED`，
//! 石头掉圆石等掉落改写在 `mw_sandbox::mapping::DROP_OVERRIDES`，服务端与单机共用。

use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv};
use mw_world::{BlockId, BlockRegistry};
use std::collections::{HashMap, HashSet};

/// 游戏模式。生存里放置消耗物品、拆除掉落；创造里放置不消耗、拆除没有掉落。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Survival,
    Creative,
}

impl Mode {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Survival => "play.mode.survival",
            Self::Creative => "play.mode.creative",
        }
    }

    pub fn label(self) -> String {
        crate::i18n::tr(self.label_key())
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::Creative => "creative",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        [Self::Survival, Self::Creative]
            .into_iter()
            .find(|m| m.key() == key)
    }

    pub fn other(self) -> Self {
        match self {
            Self::Survival => Self::Creative,
            Self::Creative => Self::Survival,
        }
    }
}

/// 方块与物品的双向对应，建局时按两张表生成。
#[derive(Clone, Debug, Default)]
pub struct Bindings {
    to_item: HashMap<BlockId, ItemId>,
    to_block: HashMap<ItemId, BlockId>,
    drops: HashMap<BlockId, ItemId>,
    no_drop: HashSet<BlockId>,
    shears_only: HashSet<BlockId>,
}

impl Bindings {
    pub fn new(blocks: &dyn BlockRegistry, items: &ItemRegistry) -> Self {
        let mut b = Self::default();
        for id in items.ids() {
            let key = &items.get(id).key;
            if let Some(block) = blocks.lookup(&format!("base:{key}")) {
                b.to_item.insert(block, id);
                b.to_block.insert(id, block);
            }
            // 门类的“开”状态拆了掉本名物品，但不能直接放置。
            if let Some(open) = blocks.lookup(&format!("base:{key}{}", mw_mod_blocks::OPEN_SUFFIX))
            {
                b.to_item.insert(open, id);
            }
        }
        // 谜题导线的朝向变体与通电灯拆了掉本名物品，但不能直接放置。
        for name in mw_mod_blocks::puzzles::state_blocks() {
            let base = mw_mod_blocks::puzzles::state_base(&name).and_then(|n| blocks.lookup(&n));
            let item = base.and_then(|id| b.to_item.get(&id).copied());
            if let (Some(state), Some(item)) = (blocks.lookup(&name), item) {
                b.to_item.insert(state, item);
            }
        }
        // 通电或按下的电路方块拆了掉本体物品。
        for piece in mw_circuit::Piece::all() {
            let name = piece.name();
            let item = mw_sandbox::mapping::item_for_block(items, &name);
            let item = item.and_then(|key| items.id(&key));
            if let (Some(block), Some(item)) = (blocks.lookup(&name), item) {
                b.to_item.entry(block).or_insert(item);
            }
        }
        for (block, item, place) in mw_sandbox::mapping::RENAMED {
            if let (Some(block), Some(item)) = (blocks.lookup(block), items.id(item)) {
                b.to_item.insert(block, item);
                if place {
                    b.to_block.insert(item, block);
                }
            }
        }
        // 染色线缆不是单独的物品，拆了掉没染色的那种。
        #[cfg(feature = "vault")]
        for i in 0..blocks.len() {
            let block = BlockId(i as u32);
            let Some(def) = blocks.def(block) else {
                continue;
            };
            let base = mw_vault::channels::line_color(&def.name).filter(|&(_, c)| c != 0);
            let item = base.and_then(|(n, _)| blocks.lookup(n));
            if let Some(&item) = item.and_then(|id| b.to_item.get(&id)) {
                b.to_item.insert(block, item);
            }
        }
        // 农耕作物的各生长阶段方块拆了动态结算，中键取块统一给出对应种子，且不能当方块直接放。
        #[cfg(feature = "farm")]
        for crop in &mw_mod_farm::host::FIELD_CROPS {
            let Some(seed) = items.id(crop.seed) else {
                continue;
            };
            for block in crop.blocks.iter().filter_map(|n| blocks.lookup(n)) {
                b.to_item.entry(block).or_insert(seed);
            }
        }
        // 采过的浆果丛没有自己的物品，取块归到结果的那一种。
        #[cfg(feature = "farm")]
        if let (Some(block), Some(item)) = (
            blocks.lookup(mw_mod_farm::host::BERRY_BUSH_PICKED),
            items.id("wild_berry_bush"),
        ) {
            b.to_item.entry(block).or_insert(item);
        }
        #[cfg(feature = "farm")]
        if let (Some(block), Some(item)) = (
            blocks.lookup(mw_mod_farm::host::CROP_STICK_BLOCK),
            items.id(mw_mod_farm::host::CROP_STICK),
        ) {
            b.to_item.entry(block).or_insert(item);
        }
        // 设备部件的发光变体（`_ready`、`_lit`）按本名物品处理，放在状态族展开之前以便朝向变体一并继承。
        for i in 0..blocks.len() {
            let block = BlockId(i as u32);
            let Some(def) = blocks.def(block) else {
                continue;
            };
            let base = mw_world::glow::base_name(&def.name);
            if base == def.name {
                continue;
            }
            if let Some(&item) = blocks.lookup(base).and_then(|id| b.to_item.get(&id)) {
                b.to_item.entry(block).or_insert(item);
            }
        }
        // 状态族里的每个变体（贴墙的火把）拆了都掉同一个物品。
        let bound: Vec<_> = b.to_item.iter().map(|(&k, &v)| (k, v)).collect();
        for (block, item) in bound {
            for i in 0..blocks.state(block).map_or(0, |s| s.kind.variants()) {
                if let Some(v) = blocks.variant(block, i) {
                    b.to_item.entry(v).or_insert(item);
                }
            }
        }
        for (block, item) in mw_sandbox::mapping::DROP_OVERRIDES {
            if let (Some(block), Some(item)) = (blocks.lookup(block), items.id(item)) {
                b.drops.insert(block, item);
            }
        }
        for name in mw_sandbox::mapping::NO_DROP_BLOCKS {
            if let Some(block) = blocks.lookup(name) {
                b.no_drop.insert(block);
            }
        }
        for name in mw_sandbox::mapping::SHEARS_HARVEST {
            if let Some(block) = blocks.lookup(name) {
                b.shears_only.insert(block);
            }
        }
        b
    }

    /// 拆掉这个方块对应的物品（显示名、中键取块用）。没有对应物品的方块返回 `None`。
    pub fn item_of(&self, block: BlockId) -> Option<ItemId> {
        self.to_item.get(&block).copied()
    }

    /// 生存模式破坏这个方块时掉落的物品；显式无掉落或需剪刀完整回收返回 `None`，未单独配置时退回 [`Self::item_of`]。
    pub fn drop_of(&self, block: BlockId) -> Option<ItemId> {
        if self.no_drop.contains(&block) || self.shears_only.contains(&block) {
            return None;
        }
        self.drops
            .get(&block)
            .copied()
            .or_else(|| self.item_of(block))
    }

    /// 手持这个物品能放下的方块。
    pub fn block_of(&self, item: ItemId) -> Option<BlockId> {
        self.to_block.get(&item).copied()
    }

    /// 创造模式的初始背包：空的。方块从创造物品栏（按 E）里取，切换模式不会往背包里塞东西。
    pub fn creative_kit(&self, items: &ItemRegistry, _blocks: &dyn BlockRegistry) -> PlayerInv {
        let mut p = PlayerInv::new();
        p.sync(items);
        p
    }
}

/// 一次调用里借用的玩家物品与规则。
pub struct Survival<'a> {
    pub inv: &'a mut PlayerInv,
    pub items: &'a ItemRegistry,
    pub mode: Mode,
}

/// 放方块用的是哪只手。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Main,
    Off,
}

impl Survival<'_> {
    /// 重借本帧背包，复用物品表且不克隆库存。
    pub(crate) fn borrow_frame(&mut self) -> Survival<'_> {
        Survival {
            inv: self.inv,
            items: self.items,
            mode: self.mode,
        }
    }

    /// 右键放置用的方块和手：主手能放就用主手，否则在主手未持有专用右键物品时试副手。
    pub fn placing(&self, bindings: &Bindings) -> Option<(BlockId, Hand)> {
        if let Some(b) = self.held_block(bindings) {
            return Some((b, Hand::Main));
        }
        if let Some(held) = self.inv.held().filter(|h| h.count > 0) {
            let def = self.items.get(held.item);
            if def.food.is_some()
                || matches!(
                    def.key.as_str(),
                    "bucket"
                        | "bucket_water"
                        | "bucket_lava"
                        | "flow_tool"
                        | "labeler"
                        | "route_remote_orderer"
                        | "dispatch_disk"
                )
            {
                return None;
            }
        }
        let b = bindings.block_of(self.inv.off_held()?.item)?;
        Some((b, Hand::Off))
    }

    /// 放置成功后从放置用的那只手扣一件。创造模式不扣。
    pub fn consume_from(&mut self, hand: Hand) {
        match hand {
            Hand::Main => self.consume_placed(),
            Hand::Off if self.mode == Mode::Survival => {
                self.inv.off.take_from(0, 1);
            }
            Hand::Off => {}
        }
    }

    /// 手持格里能放下的方块。
    pub fn held_block(&self, bindings: &Bindings) -> Option<BlockId> {
        bindings.block_of(self.inv.held()?.item)
    }

    /// 放置成功后扣一件。创造模式不扣。
    pub fn consume_placed(&mut self) {
        if self.mode == Mode::Survival {
            self.inv.inv.take_from(self.inv.selected, 1);
        }
    }

    /// 机器还出的物品或界面退还的物品，收进背包，放不下的原样返回。
    pub fn give_all(&mut self, stacks: impl IntoIterator<Item = ItemStack>) -> Vec<ItemStack> {
        stacks
            .into_iter()
            .filter_map(|s| self.inv.give(self.items, s))
            .collect()
    }
}
