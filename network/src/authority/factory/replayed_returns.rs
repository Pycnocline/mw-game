//! 工厂退货每刻落地至多一堆。日志按掉落修订重做，队列只在落地提交成功后扣减。
//! 跨存档保留没落地的货物，尤其是满地时积压的整批及超过单堆上限的余量。

use super::FactoryHost;
use crate::authority::death_scatter::{table_index, DROP_CAP};
use crate::authority::factory_step::RETURN_WRITER;
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, ensure, Context, Result};
use mw_journal::Handoff;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_runtime::{action::ResKey, RawCmd};
use mw_save::{Reader, StateStore, Writer};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;

const QUEUE: &str = "authority-factory-returns";
const VERSION: u8 = 1;
const PILE: u32 = 64;

impl FactoryHost {
    /// 与工厂同批保存队列，空队列也写入，覆盖上一个存档边界的余量。
    pub(super) fn save_returns(&self, store: &mut dyn StateStore) -> Result<()> {
        let mut w = Writer::new();
        w.u8(VERSION).u32(self.pending.len().try_into()?);
        for &([x, y, z], ref key, count) in &self.pending {
            w.pos(BlockPos::new(x, y, z)).str(key).u32(count);
        }
        store.write_state(QUEUE, &w.finish())?;
        Ok(())
    }

    /// 旧存档没有退货域。新存档的队列须整份解码成功。
    pub(super) fn load_returns(&mut self, store: &mut dyn StateStore) -> Result<()> {
        let Some(bytes) = store.read_state(QUEUE)? else {
            return Ok(());
        };
        self.read_returns(&bytes)
            .map_err(|e| anyhow!("{QUEUE}: {e}"))
    }

    fn read_returns(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != VERSION {
            return Err("退货队列版本不匹配".into());
        }
        let mut pending = std::collections::VecDeque::new();
        for _ in 0..r.u32()? {
            let BlockPos { x, y, z } = r.pos()?;
            let key = r.str()?;
            let count = r.u32()?;
            if key.is_empty() || count == 0 {
                return Err("退货条目无效".into());
            }
            pending.push_back(([x, y, z], key.to_owned(), count));
        }
        if !r.is_empty() {
            return Err("退货队列尾部有多余字节".into());
        }
        self.pending = pending;
        self.return_skip = 0;
        Ok(())
    }
}

impl AuthorityState {
    /// 暂时无法表示的物品或坐标留在队中，不拦住后面的可用货物。
    fn pending_return(&mut self) -> Option<(usize, Vec<u8>)> {
        let host = self.factory.as_ref()?;
        let pending = &host.pending;
        let found = pending.iter().enumerate().skip(host.return_skip).find_map(
            |(index, (at, key, count))| {
                let item = table_index(self, &ResKey::plain(key.clone()))?;
                let [Some(x), Some(y), Some(z)] =
                    at.map(|v| i32::try_from(i64::from(v) * 1000 + 500).ok())
                else {
                    return None;
                };
                let pile = (*count).min(PILE);
                Some((
                    index,
                    format!("spawn {x} {y} {z} 0 0 0 {item} {pile} 0").into_bytes(),
                ))
            },
        );
        // 物品表本次开服内固定，队列只从尾部增加。无效前缀只扫描一次，读档时重新核对。
        let skip = found.as_ref().map_or(pending.len(), |r| r.0);
        self.factory.as_mut()?.return_skip = skip;
        found
    }

    /// 仅在掉落写入成功后使用。规划与提交之间同一维度的队列不会变。
    pub(in crate::authority) fn finish_return(&mut self, index: usize) {
        let pending = &mut self.factory.as_mut().unwrap().pending;
        if pending[index].2 > PILE {
            pending[index].2 -= PILE;
        } else {
            pending.remove(index);
        }
    }

    /// 同一毫秒内拆机后也可能有退货。先同步镜像，再核对重建出的落点、物品与数量。
    pub(in crate::authority) fn check_return(&mut self, payload: &[u8]) -> Result<usize> {
        self.sync_factory()?;
        let (index, expected) = self.pending_return().context("missing factory return")?;
        ensure!(payload == expected, "factory return disagrees with journal");
        Ok(index)
    }

    /// 落地先记交接日志，世界拒绝提交则作废该记录，下一刻再试。
    pub(in crate::authority) fn land_factory_drop(&mut self) -> Result<()> {
        if self
            .factory
            .as_ref()
            .is_none_or(|f| f.pending.len() == f.return_skip)
        {
            return Ok(());
        }
        let Some((rev, snap)) = self.world.snapshot_of::<DropsSnapshot>(DROPS_ID) else {
            return Ok(());
        };
        if snap.drop_count >= DROP_CAP {
            return Ok(());
        }
        let Some((index, payload)) = self.pending_return() else {
            return Ok(());
        };
        let (op, now) = (rev + 1, self.world.now_ms());
        let part = self.world_part(DROPS_ID, (RETURN_WRITER, op), &payload);
        let who = (PlayerId(RETURN_WRITER), OpId(op), now, Digest(0));
        let logged = self.log_parts(Ledger::Server, who, Handoff::Unbox, vec![part], &[])?;
        match self.world.submit(RawCmd {
            target: DROPS_ID.into(),
            player: RETURN_WRITER,
            op,
            expected_revision: rev,
            payload,
        }) {
            Ok(_) => self.finish_return(index),
            Err(e) => {
                self.void_logged(logged, who.0, who.1, now);
                eprintln!("mw-network: 工厂退回货物提交失败，下一刻重试：{e:?}");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
