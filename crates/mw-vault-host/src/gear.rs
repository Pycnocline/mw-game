//! 盘、工艺卡和机柜的联机操作：插盘取盘、写卡、放卡取卡、机柜插拔。
//!
//! 每个操作分两步：[`VaultNet::gear_bag`] 只读地核对并给出背包要交出和收到什么，
//! [`VaultNet::gear_apply`] 改库网。日志里记的是带上物品内容的操作，重放只靠它自己。

mod cabinet;
mod carried;
mod draft;
mod wire;

pub use carried::Carried;
pub use draft::DraftNames;

use crate::{card_stack, disk_stack, read_card, stack_disk, written_card};
use crate::{VaultNet, CARD_ENTRY};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_vault::card::CardKind;
use mw_vault::media::Medium;
use mw_vault_site::{CARD_SLOTS, SLOTS};
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos};

const BLANK: &str = "vault_rcard_blank";

/// 盘、卡和机柜的操作。盘架与机柜操作作用在那一格上，其余作用在终端格上。
///
/// 客户端只给背包格号；`disk`、`stack` 留空，由服务端按该格内容填写。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GearOp {
    /// 把背包第 `slot` 格的盘插进盘架。
    RackInsert {
        /// 主背包格序号。
        slot: u16,
        /// 插进哪个盘位。
        bay: u8,
        /// 盘的内容，服务端填写。
        disk: Carried,
    },
    /// 从盘架的一个盘位取出盘。
    RackEject {
        /// 盘位序号。
        bay: u8,
    },
    /// 指定物品巨库收哪一种，空为取消。
    BulkLock {
        /// 物品登记键。
        item: Option<String>,
    },
    /// 切换物品巨库的超量销毁。
    BulkVoid,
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
    /// 点机柜的一个插槽：手上的部件装得进就装，否则把插槽拆空。
    CabinetClick {
        /// 整柜自下而上的插槽序号。
        socket: u8,
        /// 手上物品所在的背包格。
        slot: Option<u16>,
        /// 手上物品的内容，服务端填写；空名表示空手。
        part: Carried,
    },
    /// 流体导出口换下一种要送的液体。
    PortFluid,
    /// 拿着一种物品右键导出口：指定它，已经指定的就取消。
    PortItem {
        /// 物品登记键。
        item: String,
    },
}

/// 一次操作里背包的变化。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BagMove {
    /// 从第几格交出一件什么。
    pub take: Option<(u16, Carried)>,
    /// 收到些什么，每项一件。
    pub give: Vec<Carried>,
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
        let racks = self.racks();
        let stored = if racks.is_bulk(pos) {
            racks.disk(pos, 0).is_some_and(|d| d.used() > 0)
        } else {
            racks.disks_in(pos) > 0
        };
        stored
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
            GearOp::RackInsert { .. } | GearOp::RackEject { .. } => self.is_rack(pos),
            GearOp::BulkLock { .. } | GearOp::BulkVoid => self.is_item_bulk(pos),
            GearOp::CabinetClick { .. } => self.cabinet(pos).is_some(),
            GearOp::PortFluid => self.is_port(pos),
            GearOp::PortItem { .. } => self.is_port(pos) || self.is_signal(pos),
            _ => self.is_terminal(pos) && self.site().online(pos),
        }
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
            GearOp::RackInsert { slot, bay, disk } => {
                stack_disk(items, disk.stack(items)?)?;
                let bay = usize::from(*bay);
                if bay >= SLOTS || self.racks().disk(pos, bay).is_some() {
                    return None;
                }
                out.take = Some((*slot, disk.clone()));
            }
            GearOp::RackEject { bay } => {
                let stack = disk_stack(items, self.racks().disk(pos, usize::from(*bay))?)?;
                out.give.push(Carried::of(items, stack));
            }
            GearOp::BulkLock { item } => {
                if let Some(name) = item {
                    items.id(name)?;
                }
            }
            GearOp::CardWrite { draft, blank } => {
                let draft = draft.resolve(items)?;
                let card = written_card(items, env.recipes, &draft)?;
                out.give.push(Carried::of(items, card));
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
                out.give.push(Carried::of(items, card_stack(items, bytes)?));
            }
            GearOp::BulkVoid | GearOp::PortFluid => {}
            GearOp::PortItem { item } => {
                items.id(item)?;
            }
            GearOp::CabinetClick { socket, slot, part } => {
                return self.cabinet_bag(pos, usize::from(*socket), *slot, part, items);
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
            GearOp::RackInsert { bay, disk, .. } => {
                let bay = usize::from(*bay);
                if bay >= SLOTS || self.racks().disk(pos, bay).is_some() {
                    return false;
                }
                disk.stack(items)
                    .and_then(|stack| stack_disk(items, stack))
                    .is_some_and(|d| self.racks().insert(pos, bay, d).is_ok())
            }
            GearOp::RackEject { bay } => self.racks().eject(pos, usize::from(*bay)).is_some(),
            GearOp::BulkLock { item } => {
                let key = item.as_deref().map(|name| items.id(name).map(|i| i.0));
                key != Some(None) && self.bulk_lock(pos, key.flatten())
            }
            GearOp::BulkVoid => self.bulk_toggle_void(pos),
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
            GearOp::CabinetClick { socket, part, .. } => {
                self.cabinet_click(pos, usize::from(*socket), part, items)
            }
            GearOp::PortFluid => self.next_port_fluid(pos).is_some(),
            GearOp::PortItem { item } => items.id(item).is_some_and(|id| {
                let name = match self.is_signal(pos) {
                    true => crate::signal_port::SIGNAL_BLOCK,
                    false => crate::ports::EXPORT,
                };
                self.use_port(pos, name, Some(id)) != crate::PortUse::Nothing
            }),
        }
    }
}
