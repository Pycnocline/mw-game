//! 宿主系统（物理、爆炸）成批改地形与散落掉落的唯一入口：先落交接日志，再提交世界。
//!
//! 日志按修订核对重放。宿主写入不进日志的话，崩溃前玩家随后放的每一格都会因修订对不上而拒绝开服；
//! 掉落若比地形多活过一次崩溃，物品就凭空多出来，所以两者走同一本日志，地形在前。

use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::bulk::{encode, ChunkEdits, HOST_WRITER};
use super::terrain::TERRAIN_ID;
use anyhow::{Context, Result};
use mw_journal::Handoff;
use mw_mod_drops::DROPS_ID;
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};

impl AuthorityState {
    /// 落地一批改动并标脏区块。世界拒收时返回 `false`，状态不变；日志写不进去则报错。
    pub(super) fn land_bulk(&mut self, edits: &ChunkEdits) -> Result<bool> {
        let done = self.land_host(TERRAIN_ID, HOST_WRITER, encode(edits))?;
        if done {
            for &pos in edits.keys() {
                self.mark_chunk_dirty(pos);
            }
        }
        Ok(done)
    }

    /// 在 `pos` 这一格散落 `count` 件世界物品表里的 `item`。
    pub(super) fn land_scatter(
        &mut self,
        writer: u64,
        pos: [i32; 3],
        (item, count): (u32, u32),
    ) -> Result<bool> {
        let [x, y, z] = pos.map(|v| i64::from(v) * 1000 + 500);
        let payload = format!("scatter {x} {y} {z} {item} {count} 0").into_bytes();
        self.land_host(DROPS_ID, writer, payload)
    }

    fn land_host(&mut self, domain: &str, writer: u64, payload: Vec<u8>) -> Result<bool> {
        let rev = self.world.revision(domain).context("host write domain")?;
        let (op, now) = (rev + 1, self.world.now_ms());
        let part = self.world_part(domain, (writer, op), &payload);
        let who = (PlayerId(writer), OpId(op), now, Digest(0));
        let logged = self.log_parts(Ledger::Server, who, Handoff::None, vec![part], &[])?;
        let sent = self.world.submit(RawCmd {
            target: domain.into(),
            player: writer,
            op,
            expected_revision: rev,
            payload,
        });
        if let Err(e) = sent {
            self.void_logged(logged, who.0, who.1, now);
            eprintln!("mw-network: 宿主写入 {domain} 被拒：{e:?}");
            return Ok(false);
        }
        Ok(true)
    }
}
