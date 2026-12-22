//! 放置前置条件：取服务端的规则来源，以及谁能摆炸药；被拒时用系统公告告诉玩家缺什么。

use super::state::AuthorityState;
use anyhow::{bail, Result};
use mw_mod_blast::{CHARGE_BLOCK, CHARGE_LIT_BLOCK};
use mw_session::PlayerId;
use mw_world::BlockId;

impl AuthorityState {
    /// 当前放置规则的副本；没装工厂线或玩法包时为 `None`，即不设限。
    pub(super) fn place_rules(&self) -> Option<mw_packs::PlaceRules> {
        self.factory.as_ref().and_then(|f| f.place_rules()).cloned()
    }

    /// 放置被前置条件挡下时发一条系统公告。研究是全队共享的，公开无妨。
    pub(super) fn notice_blocked(&mut self, why: &str) {
        let _ = self.chat.system_notice(format!("放置被拒绝：{why}"));
    }

    /// 要放下的方块里有炸药时，按服务器的炸药开关核对；点着的炸药只能点出来，不能直接摆。
    pub(super) fn gate_charges(
        &mut self,
        player: PlayerId,
        placed: &[([i32; 3], BlockId)],
    ) -> Result<()> {
        for name in [CHARGE_LIT_BLOCK, CHARGE_BLOCK] {
            let id = self.block_table.id(name);
            if id.is_some() && placed.iter().any(|&(_, b)| Some(b) == id) {
                self.gate_charge_name(player, name)?;
            }
        }
        Ok(())
    }

    /// 同一条规则，按方块全名核对；管理命令直接写方块时走这里。
    pub(super) fn gate_charge_name(&mut self, player: PlayerId, name: &str) -> Result<()> {
        let why = match name {
            CHARGE_LIT_BLOCK => Some("点着的炸药不能直接摆放"),
            CHARGE_BLOCK => self.blast_denied(player),
            _ => None,
        };
        if let Some(why) = why {
            self.notice_blocked(why);
            bail!("rejected: {why}");
        }
        Ok(())
    }
}
