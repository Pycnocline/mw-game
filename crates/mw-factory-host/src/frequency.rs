//! 私人同频库存：每个维度一份，箱只登记入口。掉线窗口按游戏时钟过期。
//! 点击只访问目标坐标、玩家和频码，改码或拆箱只减入口数，不搬动库存。

mod save;
mod window;

pub use mw_mod_factory::frequency::{Hand, DATA_KEY, HAND};
pub use window::{held_pouch, FrequencyWindow};

use mw_items::{Inventory, ItemRegistry, ItemStack};
use mw_logistics::{logistics_misc_1::FREQ_CHEST_SLOTS, logistics_x_later::Pouch};
use mw_mod_factory::frequency::{Command, Operation, Visit, COST, FULL};
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, WorldEvent};
use std::collections::BTreeMap;

type Account = (u64, u16);
type Pos = [i32; 3];

// 先按区块排序，单次地形提交只需复核被改区块内登记过的入口。
fn entry_key(pos: Pos) -> (ChunkPos, Pos) {
    (BlockPos::new(pos[0], pos[1], pos[2]).chunk(), pos)
}

/// 窗口最多连续使用两分钟；断开连接或切走手持物不会留下永久授权。
const OPEN_MS: u64 = 120_000;

struct Stock {
    entries: usize,
    slots: Inventory,
}

impl Default for Stock {
    fn default() -> Self {
        Self {
            entries: 0,
            slots: Inventory::new(FREQ_CHEST_SLOTS),
        }
    }
}

pub(crate) struct Frequencies {
    block: Option<BlockId>,
    pairs: BTreeMap<(ChunkPos, Pos), Account>,
    stock: BTreeMap<Account, Stock>,
    opened: BTreeMap<u64, (Hand, u64)>,
}

impl Frequencies {
    pub(crate) fn new(reg: &Registry) -> Self {
        Self {
            block: reg.lookup("base:freq_chest"),
            pairs: BTreeMap::new(),
            stock: BTreeMap::new(),
            opened: BTreeMap::new(),
        }
    }

    pub(crate) fn is_chest(&self, id: BlockId) -> bool {
        self.block == Some(id)
    }

    fn pair(&mut self, pos: Pos, key: Account) {
        self.remove(pos);
        self.pairs.insert(entry_key(pos), key);
        self.stock.entry(key).or_default().entries += 1;
    }

    fn remove(&mut self, pos: Pos) {
        let Some(key) = self.pairs.remove(&entry_key(pos)) else {
            return;
        };
        let stock = self.stock.get_mut(&key).expect("同频入口对应库存");
        stock.entries -= 1;
        if stock.entries == 0 {
            if self
                .opened
                .get(&key.0)
                .is_some_and(|(h, _)| h.code == key.1)
            {
                self.opened.remove(&key.0);
            }
            if stock.slots.slots().iter().all(Option::is_none) {
                self.stock.remove(&key);
            }
        }
    }

    pub(crate) fn access(&self, player: u64, now: u64, hand: Hand) -> bool {
        self.opened
            .get(&player)
            .is_some_and(|&(h, end)| h == hand && now < end)
    }

    fn active(&self, key: Account) -> Option<&Stock> {
        self.stock.get(&key).filter(|s| s.entries > 0)
    }

    // 只复制一个 18 格容器。权威数据与日志复核共用一次纯试放，拒绝时不留下半笔。
    fn transfer(&self, key: Account, items: &ItemRegistry, op: Operation<'_>) -> Option<Inventory> {
        let (name, count) = match op {
            Operation::Put(k, n) | Operation::Take(k, n) => (k, n),
            _ => return None,
        };
        let id = items.id(name)?;
        if items.get(id).key != name {
            return None;
        }
        let mut slots = self.active(key)?.slots.clone();
        let ok = match op {
            Operation::Put(..) => slots.insert(items, ItemStack::new(id, count)).is_none(),
            _ => slots.remove(id, count),
        };
        ok.then_some(slots)
    }

    pub(crate) fn check(&self, v: Visit<'_>, items: &ItemRegistry) -> Option<u8> {
        let Command { code, op } = Command::parse(v.line)?;
        let key = (v.player, code);
        let mut pouch = Pouch::default();
        if !pouch.set_code(code) || v.charge > FULL {
            return None;
        }
        match op {
            Operation::Pair => {
                if v.pos == HAND
                    || self
                        .pairs
                        .get(&entry_key(v.pos))
                        .is_some_and(|k| k.0 != v.player)
                {
                    return None;
                }
            }
            Operation::Close => {
                if v.pos != HAND || self.opened.get(&v.player)?.0.code != code {
                    return None;
                }
            }
            Operation::Tune => {
                if v.pos != HAND {
                    return None;
                }
            }
            Operation::Open => {
                if v.pos != HAND {
                    return None;
                }
                self.active(key)?;
                pouch.charge(u32::from(v.charge));
                pouch.open(COST).ok()?;
                return u8::try_from(pouch.charge_left()).ok();
            }
            Operation::Put(..) | Operation::Take(..) => {
                let allowed = if v.pos == HAND {
                    self.access(
                        v.player,
                        v.now,
                        Hand {
                            code,
                            charge: v.charge,
                        },
                    )
                } else {
                    self.pairs.get(&entry_key(v.pos)) == Some(&key)
                };
                if !allowed {
                    return None;
                }
                self.transfer(key, items, op)?;
            }
        }
        Some(v.charge)
    }

    // 日志已经过授权。跨重启重放存取时窗口已关，只核对原账户、库存与件数。
    pub(crate) fn apply(&mut self, v: Visit<'_>, items: &ItemRegistry) -> Result<(), String> {
        let Command { code, op } = Command::parse(v.line).ok_or("同频差量损坏")?;
        let key = (v.player, code);
        match op {
            Operation::Pair => self.pair(v.pos, key),
            Operation::Tune | Operation::Close => {
                self.opened.remove(&v.player);
            }
            Operation::Open => {
                let charge = self.check(v, items).ok_or("同频袋不可用")?;
                self.opened.insert(
                    v.player,
                    (Hand { code, charge }, v.now.saturating_add(OPEN_MS)),
                );
            }
            Operation::Put(..) | Operation::Take(..) => {
                let slots = self.transfer(key, items, op).ok_or("同频库存与日志不符")?;
                self.stock.get_mut(&key).ok_or("同频库存不存在")?.slots = slots;
            }
        }
        Ok(())
    }
}

impl crate::FactoryState {
    /// 玩家真正离场或重放开袋日志时，不延续原会话的许可。
    pub fn close_frequency_window(&mut self, player: u64) {
        self.frequencies.opened.remove(&player);
    }

    /// 服务端地形提交后即刻核对配对，避免同刻的后续命令读到尚未更新的工厂镜像。
    /// 没有配对的区块不读取地形，区块未加载也不会删配对。
    pub fn reconcile_frequency_chunk<'a>(
        &mut self,
        pos: ChunkPos,
        load: impl FnOnce() -> Option<&'a Chunk>,
    ) {
        let f = &mut self.frequencies;
        if f.pairs.is_empty() {
            return;
        }
        let range = (pos, [i32::MIN; 3])..=(pos, [i32::MAX; 3]);
        let mut entries = f.pairs.range(range).peekable();
        if entries.peek().is_none() {
            return;
        }
        let Some(chunk) = load() else { return };
        let stale: Vec<_> = entries
            .filter_map(|(&(_, [x, y, z]), _)| {
                let block = chunk.get(BlockPos::new(x, y, z).local());
                (!f.is_chest(block)).then_some([x, y, z])
            })
            .collect();
        for entry in stale {
            f.remove(entry);
        }
    }

    /// 撤掉拆除的同频入口；卸载区块时仍保留配对。
    pub fn remove_frequency_entries(&mut self, events: &[WorldEvent]) {
        if self.frequencies.pairs.is_empty() {
            return;
        }
        for event in events {
            if let WorldEvent::BlockChanged { pos, old, .. } = *event {
                if self.frequencies.is_chest(old) {
                    self.frequencies.remove([pos.x, pos.y, pos.z]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;

impl crate::FactoryState {
    /// 写出管线、储罐与同频库存，失败的记进 `failed`。
    pub(crate) fn save_logistics(
        &mut self,
        store: &mut dyn mw_save::StateStore,
        failed: &mut Vec<String>,
    ) {
        failed.extend(self.conduits.save_state(store));
        failed.extend(self.tanks.save_state(store));
        if let Err(e) = self.frequencies.save(store, self.industry.items()) {
            failed.push(format!("同频库存：{e}"));
        }
    }
}
