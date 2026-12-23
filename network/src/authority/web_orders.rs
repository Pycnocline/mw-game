//! 网页对库网下单：与终端命令同一个操作、同一套宿主规则和重放记录。
//!
//! 网页不在游戏里，所以不核对触达；改为核对 `web` 权限、区块写授权和容器锁。

use super::handoff::Ledger;
use super::state::AuthorityState;
use crate::web::WebReceipt;
use anyhow::{anyhow, bail, Result};
use mw_journal::Handoff;
use mw_session::{Digest, OpId, PlayerId};
use mw_vault_host::VaultOp;
use mw_world::BlockPos;

use super::grants::CommandPerm;
use super::web_exec::chunk_of;

impl AuthorityState {
    fn web_may_use(&self, player: PlayerId, pos: [i32; 3]) -> bool {
        self.grants.has_command(player, CommandPerm::Web)
            && self.grants.may_edit(player, chunk_of(pos))
            && self.chests.containers.locks.allows(pos, player.0)
    }

    /// 先写交接日志（带网页回执），再让库网执行；被拒时日志作废，状态不变。
    pub(super) fn web_vault(
        &mut self,
        player: PlayerId,
        pos: [i32; 3],
        op: &VaultOp,
        receipt: &WebReceipt,
    ) -> Result<()> {
        if !self.web_may_use(player, pos) {
            bail!("no_access");
        }
        let host = self
            .factory
            .as_mut()
            .ok_or_else(|| anyhow!("not_supported"))?;
        if !host.vault_ready(pos, op) {
            bail!("terminal_offline");
        }
        let part = self
            .vault_part(pos, op)
            .ok_or_else(|| anyhow!("not_supported"))?;
        let (now, web_op) = (self.world.now_ms(), self.next_web_op());
        let who = (player, OpId(web_op), now, Digest(0));
        let logged = self.log_parts(
            Ledger::Web,
            who,
            Handoff::None,
            vec![part],
            &receipt.encode(),
        )?;
        let host = self
            .factory
            .as_mut()
            .ok_or_else(|| anyhow!("not_supported"))?;
        if !host.vault_apply(pos, op) {
            self.void_logged(logged, player, OpId(web_op), now);
            bail!("refused");
        }
        Ok(())
    }

    /// 给正在看下单页的账户收集它能用的终端。
    pub(super) fn publish_web_orders(&mut self) {
        let Some(shared) = self.srv_world.web.as_ref().map(|w| w.shared().clone()) else {
            return;
        };
        for account in shared.orders().wanted() {
            let player = PlayerId(account);
            let terminals = self
                .factory
                .as_ref()
                .map(|f| f.vault_terminals())
                .unwrap_or_default();
            let mut out = Vec::new();
            for pos in terminals {
                if !self.web_may_use(player, pos) {
                    continue;
                }
                let chests = &mut self.chests.containers;
                let Some(host) = self.factory.as_mut() else {
                    break;
                };
                let external = host.vault_external(pos, chests).1;
                let at = BlockPos::new(pos[0], pos[1], pos[2]);
                out.extend(host.vault_web_view(at, &external));
            }
            shared.orders().publish(account, out);
        }
    }
}
