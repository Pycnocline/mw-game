//! 并行熔炉接线：控制器本身是一台熔炉机器，结构成形时让它一批吞下几千到几十万件
//! （[`mw_machine::Machine::set_bulk`]），不成形时就是一台普通熔炉。进出料、供电、存批次都走机器本身，
//! 这里只记哪些控制器成形过、几档，好让读档后区块还没载入时照样成批。

use mw_machine::Factory;
use mw_structure::bulk_furnace_blueprint::{
    bulk_furnace_blueprint_json, BULK_FURNACES, BULK_FURNACE_CASING,
};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent};
use std::collections::BTreeMap;

/// 三档并行熔炉一批最多几份（暂定）。
pub const BULK_FURNACE_RUNS: [u32; 3] = [4_096, 32_768, 262_144];
const VERSION: u8 = 1;

/// 全部并行熔炉。
#[derive(Debug, Default)]
pub struct BulkFurnaceSite {
    controllers: [Option<BlockId>; 3],
    /// 成形的控制器位置与档位下标。
    formed: BTreeMap<BlockPos, u8>,
}

impl BulkFurnaceSite {
    /// 按方块表解析控制器编号。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            controllers: BULK_FURNACES.map(|k| blocks.lookup(k)),
            formed: BTreeMap::new(),
        }
    }

    /// 结构蓝图；方块表缺控制器或机壳时不装。
    pub fn blueprint(blocks: &dyn BlockRegistry) -> Option<String> {
        BULK_FURNACES
            .iter()
            .chain([&BULK_FURNACE_CASING])
            .all(|k| blocks.lookup(k).is_some())
            .then(bulk_furnace_blueprint_json)
    }

    /// 某个控制器当前一批最多几份；没成形返回 `None`。
    pub fn runs(&self, pos: BlockPos) -> Option<u32> {
        self.formed
            .get(&pos)
            .map(|&t| BULK_FURNACE_RUNS[usize::from(t)])
    }

    /// 在结构复检完成后更新。`controllers` 是跟踪器认得的全部控制器，`formed` 回答是否成形。
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
        controllers: impl Iterator<Item = BlockPos>,
        formed: impl Fn(BlockPos) -> bool,
    ) {
        if events.is_empty() || self.controllers.iter().all(Option::is_none) {
            return;
        }
        for event in events {
            if let WorldEvent::BlockChanged { pos, old, new } = *event {
                if old != new && self.tier_of(old).is_some() {
                    self.formed.remove(&pos);
                }
            }
        }
        for pos in controllers {
            let Some(tier) = world.block(pos).and_then(|b| self.tier_of(b)) else {
                continue;
            };
            if formed(pos) {
                self.formed.insert(pos, tier);
            } else if self.formed.remove(&pos).is_some() {
                set(factory, pos, 1);
            }
        }
        self.relink(factory);
    }

    /// 把上限写给机器；机器晚于结构或存档出现时靠它补上。
    pub fn relink(&self, factory: &mut Factory) {
        for (&pos, &tier) in &self.formed {
            set(factory, pos, BULK_FURNACE_RUNS[usize::from(tier)]);
        }
    }

    fn tier_of(&self, block: BlockId) -> Option<u8> {
        let at = self.controllers.iter().position(|&c| c == Some(block))?;
        u8::try_from(at).ok()
    }

    /// 存档字节：版本、个数、每个控制器的坐标与档位。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.formed.len() as u32).to_le_bytes());
        for (pos, &tier) in &self.formed {
            for v in [pos.x, pos.y, pos.z] {
                out.extend(v.to_le_bytes());
            }
            out.push(tier);
        }
        out
    }

    /// 读回存档。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (&version, rest) = bytes.split_first().ok_or("并行熔炉状态为空")?;
        if version != VERSION || rest.len() < 4 {
            return Err("并行熔炉状态版本不对".into());
        }
        let (count, body) = rest.split_at(4);
        let count = u32::from_le_bytes([count[0], count[1], count[2], count[3]]) as usize;
        if count.checked_mul(13) != Some(body.len()) {
            return Err("并行熔炉状态长度不对".into());
        }
        self.formed.clear();
        for row in body.chunks_exact(13) {
            let int = |i: usize| i32::from_le_bytes([row[i], row[i + 1], row[i + 2], row[i + 3]]);
            if usize::from(row[12]) >= BULK_FURNACE_RUNS.len() {
                return Err("并行熔炉档位不对".into());
            }
            self.formed
                .insert(BlockPos::new(int(0), int(4), int(8)), row[12]);
        }
        Ok(())
    }
}

fn set(factory: &mut Factory, pos: BlockPos, runs: u32) {
    let Some(id) = factory.machines.machine_at(pos) else {
        return;
    };
    if factory.plant.machine(id).bulk() != runs {
        factory.plant.machine_mut(id).set_bulk(runs);
    }
}
