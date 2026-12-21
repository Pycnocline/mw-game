//! 试验地块的分配记录：玩家到分配序号。序号按先后递增，重置地块不收回；
//! 序号到格坐标的换算归 `mw-ruins`，生成器不读本记录。
use crate::codec::Reader;
use std::collections::{BTreeMap, BTreeSet};

/// 分配记录的存档域名。
pub const PLOT_ALLOCATION_DOMAIN: &str = "pocket-plots";
/// 可分配的地块上限。待平衡。
pub const PLOT_LIMIT: u32 = 65_536;

/// 全部已分配地块。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlotAllocations {
    owners: BTreeMap<u64, u32>,
}

impl PlotAllocations {
    /// 玩家已有的地块序号。
    pub fn get(&self, player: u64) -> Option<u32> {
        self.owners.get(&player).copied()
    }

    /// 取玩家的地块，没有则分配下一个序号；地块用完返回 `None`。
    pub fn assign(&mut self, player: u64) -> Option<u32> {
        if let Some(n) = self.get(player) {
            return Some(n);
        }
        let n = u32::try_from(self.owners.len())
            .ok()
            .filter(|&n| n < PLOT_LIMIT)?;
        self.owners.insert(player, n);
        Some(n)
    }

    /// 已分配数量。
    pub fn len(&self) -> usize {
        self.owners.len()
    }

    /// 是否还没有任何分配。
    pub fn is_empty(&self) -> bool {
        self.owners.is_empty()
    }

    /// 编码：版本字节、数量、按玩家号排列的 `(玩家, 序号)`。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        b.extend((self.owners.len() as u64).to_le_bytes());
        for (player, n) in &self.owners {
            b.extend(player.to_le_bytes());
            b.extend(n.to_le_bytes());
        }
        b
    }

    /// 解码并核对：玩家与序号都不重复，序号恰好是 `0..数量`。
    pub fn decode(b: &[u8]) -> Result<Self, &'static str> {
        let mut r = Reader::new(b)?;
        let count = r.u64()?;
        if count > u64::from(PLOT_LIMIT) {
            return Err("地块分配数量超限");
        }
        let (mut owners, mut used) = (BTreeMap::new(), BTreeSet::new());
        for _ in 0..count {
            let (player, n) = (r.u64()?, r.u32()?);
            if u64::from(n) >= count || !used.insert(n) || owners.insert(player, n).is_some() {
                return Err("地块分配记录无效");
            }
        }
        r.end()?;
        Ok(Self { owners })
    }
}
