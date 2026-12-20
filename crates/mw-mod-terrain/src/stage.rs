//! 暂存差量：格子的绝对写入。

use crate::BlockPos;
use mw_runtime::Writer;
use mw_world::BlockId;
use std::collections::BTreeMap;

/// “位置 := 方块”的绝对写入集合，按位置升序，同一位置后写覆盖先写。
///
/// 编码：`u32 条数`，每条 `i32 x, i32 y, i32 z, u32 方块编号`，小端，位置严格升序。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerrainStage {
    sets: BTreeMap<BlockPos, BlockId>,
}

impl TerrainStage {
    /// 暂存一次写入。
    pub fn set(&mut self, pos: BlockPos, block: BlockId) {
        self.sets.insert(pos, block);
    }

    /// 本差量里某格的写入，供后一次 `apply` 叠加判断。
    pub fn get(&self, pos: BlockPos) -> Option<BlockId> {
        self.sets.get(&pos).copied()
    }

    /// 按位置升序遍历全部写入。
    pub fn iter(&self) -> impl Iterator<Item = (BlockPos, BlockId)> + '_ {
        self.sets.iter().map(|(p, b)| (*p, *b))
    }

    /// 写入条数。
    pub fn len(&self) -> usize {
        self.sets.len()
    }

    /// 是否没有任何写入。
    pub fn is_empty(&self) -> bool {
        self.sets.is_empty()
    }
}

impl mw_runtime::action::Stage for TerrainStage {
    fn is_empty(&self) -> bool {
        self.sets.is_empty()
    }

    fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(self.sets.len() as u32);
        for (p, b) in &self.sets {
            w.i32(p[0]).i32(p[1]).i32(p[2]).u32(b.0);
        }
        w.finish()
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = mw_runtime::Reader::new(bytes);
        let n = r.u32()?;
        let mut stage = Self::default();
        let mut prev: Option<BlockPos> = None;
        for _ in 0..n {
            let p = [r.i32()?, r.i32()?, r.i32()?];
            if prev.is_some_and(|q| q >= p) {
                return Err("地形差量位置未严格升序".into());
            }
            prev = Some(p);
            stage.sets.insert(p, BlockId(r.u32()?));
        }
        if !r.is_empty() {
            return Err("地形差量存在多余字节".into());
        }
        Ok(stage)
    }
}
