//! 联机终端页之外的三种窗口内容：盘架、工艺卡编码终端和供料终端。

use crate::{disk_stack, VaultNet};
pub use cabinet::RemoteCabinet;
use mw_items::{ItemId, ItemRegistry};
use mw_save::{Reader, Writer};
use mw_vault::media::Medium;
use mw_vault_site::SLOTS;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

mod cabinet;

const MAX_NAME: usize = 64;
/// 一份供料终端内容最多带的组数。
const MAX_GROUPS: usize = 256;
/// 一组或一张卡最多带的条目数。
const MAX_PARTS: usize = 64;
const BLANK: &str = "vault_rcard_blank";

/// 盘架里的一张盘。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteDisk {
    /// 盘的物品登记键。
    pub item: String,
    /// 已用容量，物品按件、流体按毫升。
    pub used: u64,
    /// 总容量。
    pub cap: u64,
    /// 是否流体盘。
    pub fluid: bool,
}

/// 物品登记键与数量。
pub type Named = Vec<(String, u64)>;

/// 一张工艺卡。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteCard {
    /// 输入。
    pub inputs: Named,
    /// 产物。
    pub outputs: Named,
}

/// 供料终端上的一组。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteProvider {
    /// 装配台或供料口的位置。
    pub pos: [i32; 3],
    /// 组名用的方块名，由客户端换成显示名。
    pub block: String,
    /// 固定数量的卡位。
    pub cards: Vec<Option<RemoteCard>>,
}

/// 库存页以外的窗口。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemotePage {
    /// 盘架：固定数量的盘位。
    Drive(Vec<Option<RemoteDisk>>),
    /// 编码终端：网络里空白卡的数量。
    Encoder {
        /// 不含玩家背包里的。
        blanks: u64,
    },
    /// 供料终端。
    Providers(Vec<RemoteProvider>),
    /// 机柜。
    Cabinet(RemoteCabinet),
    /// 流体导出口。
    Port {
        /// 正在送的液体登记名；没指定为空。
        fluid: String,
        /// 指定的物品登记键；没指定为空。
        item: String,
    },
}

fn text(r: &mut Reader<'_>) -> Result<String, String> {
    let b = r.bytes()?;
    if b.len() > MAX_NAME * 2 {
        return Err("名称过长".into());
    }
    String::from_utf8(b.to_vec()).map_err(|e| e.to_string())
}

fn count(r: &mut Reader<'_>, max: usize) -> Result<usize, String> {
    let n = r.u32()? as usize;
    if n > max {
        return Err("库网窗口条目超限".into());
    }
    Ok(n)
}

fn put_named(w: &mut Writer, list: &Named) {
    w.u32(list.len().min(MAX_PARTS) as u32);
    for (name, n) in list.iter().take(MAX_PARTS) {
        w.bytes(name.as_bytes()).u64(*n);
    }
}

fn get_named(r: &mut Reader<'_>) -> Result<Named, String> {
    (0..count(r, MAX_PARTS)?)
        .map(|_| Ok((text(r)?, r.u64()?)))
        .collect()
}

impl RemotePage {
    pub(crate) fn write(&self, w: &mut Writer) {
        match self {
            Self::Cabinet(c) => c.write(w),
            Self::Port { fluid, item } => {
                w.u32(4).bytes(fluid.as_bytes()).bytes(item.as_bytes());
            }
            Self::Drive(disks) => {
                w.u32(0).u32(disks.len() as u32);
                for disk in disks {
                    w.u32(u32::from(disk.is_some()));
                    if let Some(d) = disk {
                        w.bytes(d.item.as_bytes())
                            .u64(d.used)
                            .u64(d.cap)
                            .u32(u32::from(d.fluid));
                    }
                }
            }
            Self::Encoder { blanks } => {
                w.u32(1).u64(*blanks);
            }
            Self::Providers(groups) => {
                w.u32(2).u32(groups.len().min(MAX_GROUPS) as u32);
                for g in groups.iter().take(MAX_GROUPS) {
                    for c in g.pos {
                        w.u32(c as u32);
                    }
                    w.bytes(g.block.as_bytes()).u32(g.cards.len() as u32);
                    for card in &g.cards {
                        w.u32(u32::from(card.is_some()));
                        if let Some(c) = card {
                            put_named(w, &c.inputs);
                            put_named(w, &c.outputs);
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(match r.u32()? {
            0 => Self::Drive(
                (0..count(r, MAX_PARTS)?)
                    .map(|_| {
                        if r.u32()? == 0 {
                            return Ok(None);
                        }
                        Ok(Some(RemoteDisk {
                            item: text(r)?,
                            used: r.u64()?,
                            cap: r.u64()?,
                            fluid: r.u32()? != 0,
                        }))
                    })
                    .collect::<Result<_, String>>()?,
            ),
            1 => Self::Encoder { blanks: r.u64()? },
            2 => {
                let mut groups = Vec::new();
                for _ in 0..count(r, MAX_GROUPS)? {
                    let pos = [r.u32()? as i32, r.u32()? as i32, r.u32()? as i32];
                    let block = text(r)?;
                    let mut cards = Vec::new();
                    for _ in 0..count(r, MAX_PARTS)? {
                        cards.push(match r.u32()? {
                            0 => None,
                            _ => Some(RemoteCard {
                                inputs: get_named(r)?,
                                outputs: get_named(r)?,
                            }),
                        });
                    }
                    groups.push(RemoteProvider { pos, block, cards });
                }
                Self::Providers(groups)
            }
            3 => Self::Cabinet(RemoteCabinet::read(r)?),
            4 => Self::Port {
                fluid: text(r)?,
                item: text(r)?,
            },
            _ => return Err("未知库网窗口".into()),
        })
    }
}

impl VaultNet {
    /// `pos` 处的方块对应哪种窗口；库存终端和别的方块为 `None`。
    /// 编码和供料终端要在线才有内容。
    pub fn remote_page(
        &mut self,
        pos: BlockPos,
        items: &ItemRegistry,
        world: &dyn BlockAccess,
        blocks: &dyn BlockRegistry,
    ) -> Option<RemotePage> {
        let block = world.block(pos).and_then(|id| blocks.def(id));
        if block.is_some_and(|d| d.name == crate::ports::EXPORT) {
            // 名称要工厂的液体表和物品表，由调用方填。
            return Some(RemotePage::Port {
                fluid: String::new(),
                item: String::new(),
            });
        }
        if self.is_rack(pos) {
            let disks = (0..SLOTS)
                .map(|i| {
                    let disk = self.stored().disk(pos, i)?;
                    let stack = disk_stack(items, disk)?;
                    Some(RemoteDisk {
                        item: items.get(stack.item).key.clone(),
                        used: disk.used(),
                        cap: disk.limits.total,
                        fluid: disk.medium == Medium::Fluid,
                    })
                })
                .collect();
            return Some(RemotePage::Drive(disks));
        }
        if let Some(view) = self.cabinet(pos) {
            let totals = self.cabinet_totals(pos);
            return Some(RemotePage::Cabinet(RemoteCabinet {
                slots: view.slots.iter().map(crate::slot_items).collect(),
                units: totals.units,
                order_slots: totals.slots,
                power: totals.power,
            }));
        }
        let name = &blocks.def(world.block(pos)?)?.name;
        if !self.site().online(pos) {
            return None;
        }
        match name.as_str() {
            "base:vault_term_card" => {
                let key = items.id(BLANK)?.0;
                let stock = self.stock(pos)?;
                let blanks = mw_vault::vault::Stock::total(&stock, Medium::Item, key);
                Some(RemotePage::Encoder { blanks })
            }
            "base:vault_term_feed" => Some(RemotePage::Providers(
                self.remote_providers(pos, items, world, blocks),
            )),
            _ => None,
        }
    }

    fn remote_providers(
        &mut self,
        pos: BlockPos,
        items: &ItemRegistry,
        world: &dyn BlockAccess,
        blocks: &dyn BlockRegistry,
    ) -> Vec<RemoteProvider> {
        let named = |list: Vec<(u32, u64)>| -> Named {
            list.into_iter()
                .filter(|(k, _)| (*k as usize) < items.len())
                .map(|(k, n)| (items.get(ItemId(k)).key.clone(), n))
                .collect()
        };
        self.providers_view(pos, items, world, blocks, &|block| block.to_owned())
            .into_iter()
            .map(|p| RemoteProvider {
                pos: [p.pos.x, p.pos.y, p.pos.z],
                block: p.name,
                cards: p
                    .cards
                    .into_iter()
                    .map(|c| {
                        c.map(|c| RemoteCard {
                            inputs: named(c.inputs),
                            outputs: named(c.outputs),
                        })
                    })
                    .collect(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
