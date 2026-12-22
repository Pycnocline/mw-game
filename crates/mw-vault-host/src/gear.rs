//! 盘和工艺卡的联机操作：插盘取盘、写卡、放卡取卡。
//!
//! 每个操作分两步：[`VaultNet::gear_bag`] 只读地核对并给出背包要交出和收到什么，
//! [`VaultNet::gear_apply`] 改库网。日志里记的是带上物品内容的操作，重放只靠它自己。

mod wire;

use crate::{card_stack, disk_stack, read_card, stack_disk, written_card, PatternDraft};
use crate::{RackUse, VaultNet, CARD_ENTRY};
use mw_items::{ItemData, ItemRegistry, ItemStack, RecipeRegistry};
use mw_vault::card::CardKind;
use mw_vault::media::Medium;
use mw_vault_site::{CARD_SLOTS, SLOTS};
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos};

const BLANK: &str = "vault_rcard_blank";

/// 在背包和库网之间搬的一件物品：登记键加附加数据。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Carried {
    /// 物品登记键。
    pub item: String,
    /// 附加数据，按键升序。
    pub data: Vec<(String, Vec<u8>)>,
}

impl Carried {
    /// 没有附加数据的物品。
    pub fn plain(item: &str) -> Self {
        Self {
            item: item.into(),
            data: Vec::new(),
        }
    }

    /// 从运行期物品堆取出内容。
    pub fn of(items: &ItemRegistry, stack: ItemStack) -> Self {
        let data = stack.data.and_then(|d| items.try_item_data(d));
        Self {
            item: items.get(stack.item).key.clone(),
            data: data.map_or_else(Vec::new, |m| {
                m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
            }),
        }
    }

    /// 还原为一件物品；物品不存在时为 `None`。
    pub fn stack(&self, items: &ItemRegistry) -> Option<ItemStack> {
        let data: ItemData = self.data.iter().cloned().collect();
        let mut out = ItemStack::new(items.id(&self.item)?, 1);
        out.data = items.intern_data(data);
        Some(out)
    }
}

/// 按物品登记键描述的编码摆放。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DraftNames {
    /// 加工模式。
    pub processing: bool,
    /// 九个输入格。
    pub inputs: [Option<(String, u32)>; 9],
    /// 加工模式的产物。
    pub outputs: [Option<(String, u32)>; 3],
}

impl DraftNames {
    fn resolve(&self, items: &ItemRegistry) -> Option<PatternDraft> {
        let cell = |c: &Option<(String, u32)>| match c {
            None => Some(None),
            Some((name, n)) => items.id(name).map(|id| Some((id.0, *n))),
        };
        let mut out = PatternDraft {
            processing: self.processing,
            ..PatternDraft::default()
        };
        for (to, from) in out.inputs.iter_mut().zip(&self.inputs) {
            *to = cell(from)?;
        }
        for (to, from) in out.outputs.iter_mut().zip(&self.outputs) {
            *to = cell(from)?;
        }
        Some(out)
    }
}

/// 盘和卡的操作。盘架操作作用在盘架格上，其余作用在终端格上。
///
/// 客户端只给背包格号；`disk`、`stack` 留空，由服务端按该格内容填写。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GearOp {
    /// 把背包第 `slot` 格的盘插进盘架。
    RackInsert {
        /// 主背包格序号。
        slot: u16,
        /// 盘的内容，服务端填写。
        disk: Carried,
    },
    /// 从盘架取出最后一张盘。
    RackEject,
    /// 写一张工艺卡。`blank` 是空白卡所在的背包格，没有则从网络里扣。
    CardWrite {
        /// 要写的摆放。
        draft: Box<DraftNames>,
        /// 空白卡所在的背包格。
        blank: Option<u16>,
    },
    /// 把背包第 `slot` 格的卡放进装配台或供料口的第 `card` 个卡位。
    CardInsert {
        /// 装配台或供料口的位置。
        provider: [i32; 3],
        /// 卡位序号。
        card: u8,
        /// 主背包格序号。
        slot: u16,
        /// 卡的内容，服务端填写。
        stack: Carried,
    },
    /// 取下一张卡。
    CardEject {
        /// 装配台或供料口的位置。
        provider: [i32; 3],
        /// 卡位序号。
        card: u8,
    },
}

/// 一次操作里背包的变化。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BagMove {
    /// 从第几格交出一件什么。
    pub take: Option<(u16, Carried)>,
    /// 收到一件什么。
    pub give: Option<Carried>,
}

/// 核对时要看的环境。
pub struct GearEnv<'a> {
    /// 物品表。
    pub items: &'a ItemRegistry,
    /// 合成配方。
    pub recipes: &'a RecipeRegistry,
    /// 方块世界。
    pub world: &'a dyn BlockAccess,
    /// 装配台的方块编号。
    pub assembler: Option<BlockId>,
    /// 供料口的方块编号。
    pub feed_port: Option<BlockId>,
}

fn at(p: [i32; 3]) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

impl VaultNet {
    /// `pos` 处存着会随方块丢下的东西：盘架里的盘、装配台与供料口里的卡、机柜里的部件。
    pub fn holds_items(&mut self, pos: BlockPos) -> bool {
        self.racks().disks_in(pos) > 0
            || self
                .providers
                .get(pos)
                .is_some_and(|p| p.cards.iter().any(Option::is_some))
            || self
                .cabinet(pos)
                .is_some_and(|c| c.slots.iter().any(|s| !crate::slot_items(s).is_empty()))
    }

    /// 库网方块所在的区块。服务端让它们常驻，没人走近时订单照样推进。
    pub fn chunks(&self) -> std::collections::BTreeSet<ChunkPos> {
        self.site().placed().map(|(pos, _)| pos.chunk()).collect()
    }

    /// 这个操作能否作用在 `pos` 上：盘架操作要是盘架，其余要是在线终端。
    pub fn gear_target(&mut self, pos: BlockPos, op: &GearOp) -> bool {
        match op {
            GearOp::RackInsert { .. } | GearOp::RackEject => self.is_rack(pos),
            _ => self.is_terminal(pos) && self.site().online(pos),
        }
    }

    fn top_disk(&mut self, pos: BlockPos) -> Option<&mw_vault_site::Disk> {
        let racks = self.racks();
        let slot = (0..SLOTS).rev().find(|&s| racks.disk(pos, s).is_some())?;
        racks.disk(pos, slot)
    }

    fn card_at(&mut self, term: BlockPos, provider: BlockPos, card: u8) -> Option<Option<&[u8]>> {
        if usize::from(card) >= CARD_SLOTS || !self.site().peers_of(term).contains(&provider) {
            return None;
        }
        let stored = self.providers.get(provider);
        Some(stored.and_then(|p| p.cards[usize::from(card)].as_deref()))
    }

    /// 核对操作并给出背包的变化；做不成时为 `None`，不改任何状态。
    pub fn gear_bag(&mut self, pos: BlockPos, op: &GearOp, env: &GearEnv<'_>) -> Option<BagMove> {
        if !self.gear_target(pos, op) {
            return None;
        }
        let items = env.items;
        let mut out = BagMove::default();
        match op {
            GearOp::RackInsert { slot, disk } => {
                stack_disk(items, disk.stack(items)?)?;
                if self.racks().disks_in(pos) >= SLOTS {
                    return None;
                }
                out.take = Some((*slot, disk.clone()));
            }
            GearOp::RackEject => {
                let stack = disk_stack(items, self.top_disk(pos)?)?;
                out.give = Some(Carried::of(items, stack));
            }
            GearOp::CardWrite { draft, blank } => {
                let draft = draft.resolve(items)?;
                let card = written_card(items, env.recipes, &draft)?;
                out.give = Some(Carried::of(items, card));
                match blank {
                    Some(slot) => out.take = Some((*slot, Carried::plain(BLANK))),
                    None => {
                        let key = items.id(BLANK)?.0;
                        let stock = self.stock(pos)?;
                        if mw_vault::vault::Stock::total(&stock, Medium::Item, key) == 0 {
                            return None;
                        }
                    }
                }
            }
            GearOp::CardInsert {
                provider,
                card,
                slot,
                stack,
            } => {
                let provider = at(*provider);
                if self.card_at(pos, provider, *card)?.is_some() {
                    return None;
                }
                let kind = read_card(items, stack.stack(items)?)?.kind;
                let fits = match kind {
                    CardKind::Process => env.feed_port,
                    CardKind::Assembly => env.assembler,
                };
                if fits.is_none() || env.world.block(provider) != fits {
                    return None;
                }
                out.take = Some((*slot, stack.clone()));
            }
            GearOp::CardEject { provider, card } => {
                let bytes = self.card_at(pos, at(*provider), *card)??.to_vec();
                out.give = Some(Carried::of(items, card_stack(items, bytes)?));
            }
        }
        Some(out)
    }

    /// 改库网一侧。返回 `false` 时库网没有变化。
    pub fn gear_apply(&mut self, pos: BlockPos, op: &GearOp, items: &ItemRegistry) -> bool {
        if !self.gear_target(pos, op) {
            return false;
        }
        match op {
            GearOp::RackInsert { disk, .. } => disk
                .stack(items)
                .is_some_and(|stack| self.use_rack(pos, Some(stack), items) == RackUse::Inserted),
            GearOp::RackEject => matches!(self.use_rack(pos, None, items), RackUse::Ejected(_)),
            GearOp::CardWrite { blank: Some(_), .. } => true,
            GearOp::CardWrite { blank: None, .. } => items
                .id(BLANK)
                .is_some_and(|id| matches!(self.take(pos, Medium::Item, id.0, 1, 1), Some(Ok(1)))),
            GearOp::CardInsert {
                provider,
                card,
                stack,
                ..
            } => {
                let provider = at(*provider);
                if self.card_at(pos, provider, *card) != Some(None) {
                    return false;
                }
                stack
                    .stack(items)
                    .and_then(|s| items.entry(s, CARD_ENTRY))
                    .is_some_and(|bytes| {
                        let slot = usize::from(*card);
                        self.providers.insert(provider, slot, bytes).is_ok()
                    })
            }
            GearOp::CardEject { provider, card } => {
                let provider = at(*provider);
                matches!(self.card_at(pos, provider, *card), Some(Some(_)))
                    && self.providers.take(provider, usize::from(*card)).is_some()
            }
        }
    }
}
