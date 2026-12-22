//! 成形结构的形状随档保存，读档后跨区块的设备不必等区块全部载入就接着运转。
//!
//! 只记控制器位置、朝向与段数；方块从同一代地形读取，不存第二份，与 `residency` 的做法一致。
//! 没有这个域的旧存档按原来的流程等区块载入。

use crate::FactoryState;
use mw_mod_structure::{Facing, Shape, StructureSite};
use mw_save::{DirStore, Reader, StateStore, Writer};
use mw_world::{BlockId, BlockPos, WorldEvent, AIR};

const DOMAIN: &str = "factory_structures";
const VERSION: u8 = 1;
/// 每条记录的字节数：位置十二字节、朝向一字节、段数四字节。
const RECORD: usize = 17;

fn encode(shapes: &[Shape]) -> Vec<u8> {
    let mut out = Writer::new();
    out.u8(VERSION).u32(shapes.len() as u32);
    for s in shapes {
        let facing = Facing::ALL.iter().position(|&f| f == s.facing).unwrap_or(0);
        out.pos(s.controller).u8(facing as u8).u32(s.segments);
    }
    out.finish()
}

fn decode(bytes: &[u8]) -> Result<Vec<Shape>, String> {
    let mut r = Reader::new(bytes);
    let version = r.u8()?;
    if version != VERSION {
        return Err(format!("不支持的结构形状版本 {version}"));
    }
    let count = r.u32()? as usize;
    if count > bytes.len() / RECORD {
        return Err("结构形状记录不足".into());
    }
    let mut out: Vec<Shape> = Vec::with_capacity(count);
    for _ in 0..count {
        let controller = r.pos()?;
        let facing = Facing::ALL.get(usize::from(r.u8()?)).copied();
        out.push(Shape {
            controller,
            facing: facing.ok_or("未知的结构朝向")?,
            segments: r.u32()?,
        });
    }
    if !r.is_empty() || out.windows(2).any(|w| w[0].controller >= w[1].controller) {
        return Err("结构形状存档无效".into());
    }
    Ok(out)
}

pub(crate) fn save(site: &StructureSite, store: &mut dyn StateStore) -> Result<(), String> {
    // 只有代文件布局能保证形状与地形原子提交。
    if !store.immutable_generations() {
        return Ok(());
    }
    let shapes: Vec<Shape> = site.shapes().collect();
    store
        .write_state(DOMAIN, &encode(&shapes))
        .map_err(|e| format!("{DOMAIN}：{e}"))
}

/// 按存档接回成形结构，返回控制器与它的方块。读不出时报告原因，结构等区块载入后照常识别。
pub(crate) fn recall(site: &mut StructureSite, store: &DirStore) -> Vec<(BlockPos, BlockId)> {
    let mut read = || -> Result<_, String> {
        if !store.is_generational() {
            return Ok(Vec::new());
        }
        let bytes = store
            .read_state_checked(DOMAIN)
            .map_err(|e| e.to_string())?;
        let shapes = bytes.map_or_else(|| Ok(Vec::new()), |b| decode(&b))?;
        site.recall(&shapes, |cells| store.read_saved_cells(cells))
            .map_err(|e| e.to_string())
    };
    read().unwrap_or_else(|e| {
        eprintln!("存档里的结构形状读不出，已跳过：{e}");
        Vec::new()
    })
}

impl FactoryState {
    /// 设备状态都读回之后，让接回来的结构马上接手，不等控制器的区块载入。
    pub(crate) fn resume_structures(&mut self) {
        let events: Vec<WorldEvent> = std::mem::take(&mut self.recalled)
            .into_iter()
            .map(|(pos, new)| WorldEvent::BlockChanged { pos, old: AIR, new })
            .collect();
        if !events.is_empty() {
            self.wire_structures(&mw_world::World::new(), &events);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_round_trip_and_bad_bytes_are_refused() {
        let shape = |x, facing, segments| Shape {
            controller: BlockPos::new(x, -65, 7),
            facing,
            segments,
        };
        let shapes = [shape(-16, Facing::West, 0), shape(3, Facing::East, 64)];
        let bytes = encode(&shapes);
        assert_eq!(decode(&bytes).unwrap(), shapes);
        for n in 0..bytes.len() {
            assert!(decode(&bytes[..n]).is_err());
        }
        assert!(decode(&[bytes.as_slice(), &[0]].concat()).is_err());
        assert!(decode(&encode(&[shapes[1], shapes[0]])).is_err());
        assert!(decode(&encode(&[shapes[0], shapes[0]])).is_err());
        assert!(decode(&[VERSION + 1, 0, 0, 0, 0]).is_err());
    }
}
