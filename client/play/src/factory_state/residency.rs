//! 只记工厂已观察到的方块位置和接入次序。恢复时从同一代地形读取实际方块，
//! 不把存档中的临时编号、世界时间或库存当作第二份权威状态。
use mw_machine::{Factory, ResidentKind};
use mw_save::{DirStore, Reader, StateStore, Writer};
use mw_world::{BlockPos, World, WorldEvent, AIR};
use std::collections::BTreeSet;

const DOMAIN: &str = "factory_sites";
const VERSION: u8 = 1;
const WIRE: u8 = 0;
const DEVICE: u8 = 1;
const POWER: u8 = 2;
const PANEL: u8 = 3;

pub(super) fn save(factory: &Factory, store: &mut dyn StateStore) -> Result<(), String> {
    // 只有代文件布局能保证索引、地形、在制和电量原子提交。
    if !store.immutable_generations() {
        return Ok(());
    }
    let mut out = Writer::new();
    let mut count = 0u32;
    out.u8(VERSION).u64(factory.plant.now_ms()).u32(0);
    for (pos, kind) in factory.resident_cells() {
        count = count.checked_add(1).ok_or("工场位置过多")?;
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
    // 回填数量，避免为了计数而再次排序全部端子。
    let mut bytes = out.finish();
    bytes[9..13].copy_from_slice(&count.to_le_bytes());
    store
        .write_state(DOMAIN, &bytes)
        .map_err(|e| format!("{DOMAIN}：{e}"))
}

struct Index {
    at: u64,
    positions: Vec<BlockPos>,
    kinds: Vec<u8>,
    shades: Vec<(BlockPos, u64)>,
}

impl Index {
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let version = r.u8()?;
        if version != VERSION {
            return Err(format!("不支持的工场位置索引版本 {version}"));
        }
        let mut index = Self {
            at: r.u64()?,
            positions: Vec::new(),
            kinds: Vec::new(),
            shades: Vec::new(),
        };
        let count = r.u32()? as usize;
        if count > (bytes.len() - 13) / 13 {
            return Err("工场位置索引记录不足".into());
        }
        let mut seen = BTreeSet::new();
        for _ in 0..count {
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
        if !r.is_empty() {
            return Err("工场位置索引包含多余数据".into());
        }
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
    pub(super) fn read(
        store: &DirStore,
        factory: &Factory,
        ready: bool,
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
        let index = Index::decode(&bytes)?;
        drop(bytes);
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
mod tests {
    use super::*;

    #[test]
    fn rejects_future_version_invalid_kind_repeated_cells_and_truncation() {
        let p = BlockPos::new(-16, 65, 0);
        let mut w = Writer::new();
        w.u8(VERSION).u64(77).u32(1).pos(p).u8(PANEL).u64(1 << 63);
        let bytes = w.finish();
        let index = Index::decode(&bytes).unwrap();
        assert_eq!(index.at, 77);
        assert_eq!(index.shades, [(p, 1 << 63)]);
        for n in 0..bytes.len() {
            assert!(Index::decode(&bytes[..n]).is_err());
        }
        assert!(Index::decode(&[bytes.as_slice(), &[1]].concat()).is_err());
        assert!(Index::decode(&w.u8(VERSION).u64(0).u32(u32::MAX).finish()).is_err());
        assert!(Index::decode(&[VERSION + 1]).is_err());
        assert!(Index::decode(&w.u8(VERSION).u64(77).u32(1).pos(p).u8(4).finish()).is_err());
        assert!(Index::decode(
            &w.u8(VERSION)
                .u64(77)
                .u32(2)
                .pos(p)
                .u8(WIRE)
                .pos(p)
                .u8(DEVICE)
                .finish()
        )
        .is_err());
    }
}
