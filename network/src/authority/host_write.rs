//! 宿主系统（物理、爆炸、工程单位）成批改地形与散落掉落的唯一入口：先落交接日志，再提交世界。
//!
//! 日志按修订核对重放。宿主写入不进日志的话，崩溃前玩家随后放的每一格都会因修订对不上而拒绝开服；
//! 掉落若比地形多活过一次崩溃，物品就凭空多出来，所以两者走同一本日志，地形在前。

use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::bulk::{encode, ChunkEdits, HOST_WRITER};
use super::terrain::TERRAIN_ID;
use anyhow::{Context, Result};
use mw_journal::Handoff;
use mw_mod_containers::ContainersStage;
use mw_mod_drops::{DropLocation, DROPS_ID};
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_vault_host::VaultOp;

impl AuthorityState {
    /// 落地一批改动并标脏区块。世界拒收时返回 `false`，状态不变；日志写不进去则报错。
    pub(super) fn land_bulk(&mut self, edits: &ChunkEdits) -> Result<bool> {
        self.land_bulk_with(edits, ContainersStage::default())
    }

    /// 同 [`Self::land_bulk`]，并在同一条日志里提交箱子的变化：挖出的进箱、填方的料出箱，
    /// 崩溃恢复后要么都算数要么都不算。
    pub(super) fn land_bulk_with(
        &mut self,
        edits: &ChunkEdits,
        boxes: ContainersStage,
    ) -> Result<bool> {
        self.land_bulk_drawing(edits, boxes, None)
    }

    /// 同 [`Self::land_bulk_with`]，并从库网终端取料。取料操作由调用方按现货核对过，必须做得成。
    pub(super) fn land_bulk_drawing(
        &mut self,
        edits: &ChunkEdits,
        boxes: ContainersStage,
        net: Option<&([i32; 3], VaultOp)>,
    ) -> Result<bool> {
        let done = self.land_host(TERRAIN_ID, HOST_WRITER, encode(edits), boxes, net)?;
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
        self.land_host(DROPS_ID, writer, payload, ContainersStage::default(), None)
    }

    /// 在空间 `space` 里的 `pos` 这一格散落一堆，跟着空间走。
    pub(super) fn land_scatter_in(
        &mut self,
        writer: u64,
        (space, pos): (u32, [i32; 3]),
        (item, count): (u32, u32),
    ) -> Result<bool> {
        let [x, y, z] = pos.map(|v| i64::from(v) * 1000 + 500);
        let loc = DropLocation::in_space(self.cur_dim.as_str(), space);
        let (dim, frame) = (&loc.dim, &loc.frame);
        let line = format!("spawn_in {x} {y} {z} 0 0 0 {item} {count} 400 {dim} 1 {space} {frame}");
        let payload = line.into_bytes();
        self.land_host(DROPS_ID, writer, payload, ContainersStage::default(), None)
    }

    /// 经交接日志提交宿主侧掉落域写入（如掉落物离开载具或空间消失迁出）。
    pub(super) fn land_drops_host(&mut self, writer: u64, payload: Vec<u8>) -> Result<bool> {
        self.land_host(DROPS_ID, writer, payload, ContainersStage::default(), None)
    }

    fn land_host(
        &mut self,
        domain: &str,
        writer: u64,
        payload: Vec<u8>,
        boxes: ContainersStage,
        net: Option<&([i32; 3], VaultOp)>,
    ) -> Result<bool> {
        let rev = self.world.revision(domain).context("host write domain")?;
        let (op, now) = (rev + 1, self.world.now_ms());
        let mut parts = vec![self.world_part(domain, (writer, op), &payload)];
        parts.extend(self.chest_part(&boxes));
        parts.extend(net.and_then(|(at, op)| self.vault_part(*at, op)));
        let who = (PlayerId(writer), OpId(op), now, Digest(0));
        let logged = self.log_parts(Ledger::Server, who, Handoff::None, parts, &[])?;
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
        // 世界写入已成功，箱子的提交不可失败。
        self.chests.commit(boxes, now);
        if let Some((at, op)) = net {
            let host = self.factory.as_mut();
            if !host.is_some_and(|f| f.vault_apply(*at, op)) {
                eprintln!("mw-network: 库网没能取出已核对的料：{op:?}");
            }
        }
        Ok(true)
    }
}
