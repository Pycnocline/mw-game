//! 只记工厂已观察到的方块位置和接入次序。恢复时从同一代地形读取实际方块，
//! 不把存档中的临时编号、世界时间或库存当作第二份权威状态。
//!
//! 分页存：机器和电力设备按接入次序每 [`RUN`] 条一页，电缆按空间分页。没变的页不重写，
//! 每次保存必写的只有记着时刻的目录。拆掉较早接入的设备会让同类里排在它后面的页都重写。
use mw_machine::{Factory, ResidentKind};
use mw_save::paged::{is_page_directory, read_paged_with, write_paged, PageLedger};
use mw_save::paged_entries::page_of;
use mw_save::{DirStore, Reader, StateStore, Writer};
use mw_world::{BlockPos, World, WorldEvent, AIR};
use std::collections::{BTreeMap, BTreeSet};

const DOMAIN: &str = "factory_sites";
const VERSION: u8 = 2;
const WIRE: u8 = 0;
const DEVICE: u8 = 1;
const POWER: u8 = 2;
const PANEL: u8 = 3;

/// 按接入次序分页时每页的记录数。
const RUN: u64 = 1024;
/// 页键最高位区分三类。页按键升序读回，正好是机器、电力设备、电缆的恢复次序。
const POWER_PAGES: u64 = 1 << 62;
/// 电缆页键的低 63 位取自空间页键，它用满了 63 位。
const WIRE_PAGES: u64 = 1 << 63;

fn page_bytes(factory: &Factory) -> BTreeMap<u64, Vec<u8>> {
    let mut pages: BTreeMap<u64, Writer> = BTreeMap::new();
    let (mut machines, mut power) = (0u64, 0u64);
    for (pos, kind) in factory.resident_cells() {
        let key = match kind {
            ResidentKind::Machine => {
                machines += 1;
                (machines - 1) / RUN
            }
            ResidentKind::Power => {
                power += 1;
                POWER_PAGES | ((power - 1) / RUN)
            }
            ResidentKind::Cable => WIRE_PAGES | page_of(pos),
        };
        let out = pages.entry(key).or_default();
        out.pos(pos);
        match kind {
            ResidentKind::Cable => out.u8(WIRE),
            ResidentKind::Machine => out.u8(DEVICE),
            ResidentKind::Power => match factory.panel_shade(pos) {
                Some(mask) => out.u8(PANEL).u64(mask),
                None => out.u8(POWER),
            },
        };
    }
    pages
        .into_iter()
        .map(|(k, mut w)| (k, w.finish()))
        .collect()
}

/// 页修订取内容摘要，内容不变就不重写。
fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

pub(super) fn save(
    factory: &Factory,
    store: &mut dyn StateStore,
    ledger: &mut PageLedger,
) -> Result<(), String> {
    // 只有代文件布局能保证索引、地形、在制和电量原子提交。
    if !store.immutable_generations() {
        return Ok(());
    }
    let mut pages = page_bytes(factory);
    let revs: Vec<(u64, u64)> = pages.iter().map(|(k, b)| (*k, digest(b))).collect();
    let mut root = Writer::new();
    root.u8(VERSION).u64(factory.plant.now_ms());
    let opened = store.begin_group();
    let written = write_paged(store, DOMAIN, &root.finish(), &revs, ledger, &mut |key| {
        pages.remove(&key).expect("只为列出的页取一次内容")
    });
    let ended = store.end_group(opened, written.is_ok());
    written
        .map(|_| ())
        .and(ended)
        .map_err(|e| format!("{DOMAIN}：{e}"))
}

#[derive(Debug, Default)]
struct Index {
    at: u64,
    positions: Vec<BlockPos>,
    kinds: Vec<u8>,
    shades: Vec<(BlockPos, u64)>,
}

impl Index {
    fn decode<'a>(root: &[u8], pages: impl Iterator<Item = &'a [u8]>) -> Result<Self, String> {
        let mut r = Reader::new(root);
        let version = r.u8()?;
        if version != VERSION {
            return Err(format!("不支持的工场位置索引版本 {version}"));
        }
        let mut index = Self {
            at: r.u64()?,
            ..Self::default()
        };
        if !r.is_empty() {
            return Err("工场位置索引包含多余数据".into());
        }
        let mut seen = BTreeSet::new();
        for page in pages {
            let mut r = Reader::new(page);
            while !r.is_empty() {
                let pos = r.pos()?;
                if !seen.insert(pos) {
                    return Err("工场位置索引重复".into());
                }
                let kind = r.u8()?;
                match kind {
                    WIRE | DEVICE | POWER => {}
                    PANEL => index.shades.push((pos, r.u64()?)),
                    _ => return Err("未知的工场方块类别".into()),
                }
                index.positions.push(pos);
                index.kinds.push(kind);
            }
        }
        // 电缆按坐标次序重建，空间页的次序和它不同。
        let wires = index.kinds.iter().position(|k| *k == WIRE);
        let wires = wires.unwrap_or(index.kinds.len());
        if index.kinds[wires..].iter().any(|k| *k != WIRE) {
            return Err("工场位置索引次序不对".into());
        }
        index.positions[wires..].sort_unstable();
        Ok(index)
    }
}

/// 时钟和状态域校验完成前不向工厂注入任何事件。
pub(super) struct Pending {
    at: u64,
    events: Vec<WorldEvent>,
    shades: Vec<(BlockPos, u64)>,
}

impl Pending {
    /// `ledger` 记下读到的页，下次保存时没变的页不必重写。
    pub(super) fn read(
        store: &DirStore,
        factory: &Factory,
        ready: bool,
        ledger: &mut PageLedger,
    ) -> Result<Option<Self>, String> {
        if !store.is_generational() {
            return Ok(None);
        }
        let Some(bytes) = store
            .read_state_checked(DOMAIN)
            .map_err(|e| e.to_string())?
        else {
            return Ok(None);
        };
        // 旧写法不认，按没有索引处理：设备在首次装载时照常登记。
        if !is_page_directory(&bytes) {
            return Ok(None);
        }
        let saved = read_paged_with(&mut |name| store.read_state_checked(name), DOMAIN, &bytes)
            .map_err(|e| e.to_string())?;
        let index = Index::decode(&saved.root, saved.pages.iter().map(|p| p.2.as_slice()))?;
        *ledger = saved.ledger;
        // 仍先拒绝未来版本，避免其它域降级恢复时覆盖尚不认识的索引。
        if !ready || index.positions.is_empty() || store.domain_file_name("runtime_local").is_none()
        {
            return Ok(None);
        }
        let blocks = store
            .read_saved_cells(&index.positions)
            .map_err(|e| e.to_string())?;
        let mut events = Vec::with_capacity(blocks.len());
        for ((pos, kind), block) in index.positions.into_iter().zip(index.kinds).zip(blocks) {
            // 兼容旧程序曾经重存或当前配置缺失方块的情况。不能凭一条过时的记录创建机器。
            let Some(new) = block else { continue };
            let matches = match kind {
                WIRE => factory.cables.is_cable(new),
                DEVICE => factory.machines.is_machine(new),
                POWER | PANEL => factory.power.is_terminal(new),
                _ => unreachable!(),
            };
            if matches {
                events.push(WorldEvent::BlockChanged { pos, old: AIR, new });
            }
        }
        Ok(Some(Self {
            at: index.at,
            events,
            shades: index.shades,
        }))
    }

    pub(super) fn install(self, factory: &mut Factory) {
        // 旧程序重存后可能仍保留未知域。时间不一致时继续走首次装载设备的兼容路径。
        if factory.plant.now_ms() != self.at || self.events.is_empty() {
            return;
        }
        // 此时只有停放的库存、电量和批次。一次建网，不跑 tick，也不生成区块。
        let drops = factory.on_events(&World::new(), &self.events);
        debug_assert!(drops.is_empty());
        for (pos, mask) in self.shades {
            factory.restore_panel_shade(pos, mask);
        }
    }
}

#[cfg(test)]
mod tests;
