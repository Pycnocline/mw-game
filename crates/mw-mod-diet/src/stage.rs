//! 暂存差量与提交：每个玩家一条绝对写入，写的是完整的玩家饮食状态。

use crate::{Diets, PlayerDiet};
use mw_runtime::action::Stage;
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

const VERSION: u8 = 1;

/// 饮食域的暂存差量，可编码。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DietStage {
    pub(crate) writes: BTreeMap<u64, PlayerDiet>,
}

impl DietStage {
    /// 该玩家被写入的完整状态。
    pub fn write(&self, player: u64) -> Option<&PlayerDiet> {
        self.writes.get(&player)
    }
    /// 全部写入，按玩家号升序。
    pub fn writes(&self) -> impl Iterator<Item = (&u64, &PlayerDiet)> {
        self.writes.iter()
    }
}

impl Stage for DietStage {
    fn is_empty(&self) -> bool {
        self.writes.is_empty()
    }

    fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(VERSION).u32(self.writes.len() as u32);
        for (player, diet) in &self.writes {
            w.u64(*player).bytes(&diet.save());
        }
        w.finish()
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != VERSION {
            return Err("不支持的暂存差量版本".into());
        }
        let mut stage = Self::default();
        for _ in 0..r.u32()? {
            let player = r.u64()?;
            let diet = PlayerDiet::load(r.bytes()?)?;
            if stage.writes.insert(player, diet).is_some() {
                return Err(format!("重复玩家 {player}"));
            }
        }
        if !r.is_empty() {
            return Err("暂存差量尾部有多余字节".into());
        }
        Ok(stage)
    }
}

/// 提交暂存差量，对已核对的修订不可失败。每个被写的玩家修订加一。
pub fn commit(state: &mut Diets, stage: DietStage, _now_ms: u64) {
    for (player, diet) in stage.writes {
        state.players.insert(player, diet);
        let rev = state.revs.entry(player).or_insert(0);
        *rev = rev.saturating_add(1);
    }
}
