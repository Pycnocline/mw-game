//! 暂存差量：对玩家体征的绝对写入，可编码。

use crate::codec::{read_rec, write_rec};
use crate::VitalsRec;
use mw_runtime::action::Stage;
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

/// 差量条目数上限，防止损坏数据撑爆内存。
const MAX_ENTRIES: u32 = 1 << 16;

/// 暂存差量，按玩家号分组，每项是写入后的完整记录。重复应用结果相同。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VitalsStage {
    pub(crate) recs: BTreeMap<u64, VitalsRec>,
}

impl VitalsStage {
    /// 被写入的玩家号，升序。
    pub fn players(&self) -> impl Iterator<Item = u64> + '_ {
        self.recs.keys().copied()
    }

    /// 暂存里某玩家的记录。
    pub fn get(&self, player: u64) -> Option<&VitalsRec> {
        self.recs.get(&player)
    }

    /// 暂存叠在 `base` 上的结果。
    pub(crate) fn overlaid(&self, player: u64, base: &VitalsRec) -> VitalsRec {
        self.recs.get(&player).copied().unwrap_or(*base)
    }

    pub(crate) fn record(&mut self, player: u64, rec: VitalsRec) {
        self.recs.insert(player, rec);
    }
}

impl Stage for VitalsStage {
    fn is_empty(&self) -> bool {
        self.recs.is_empty()
    }

    fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(self.recs.len() as u32);
        for (id, rec) in &self.recs {
            w.u64(*id);
            write_rec(&mut w, rec);
        }
        w.finish()
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let n = r.u32()?;
        if n > MAX_ENTRIES {
            return Err("差量条目过多".into());
        }
        let mut recs = BTreeMap::new();
        for _ in 0..n {
            let id = r.u64()?;
            if recs.insert(id, read_rec(&mut r)?).is_some() {
                return Err("差量中玩家重复".into());
            }
        }
        if !r.is_empty() {
            return Err("差量存在多余字节".into());
        }
        Ok(Self { recs })
    }
}
