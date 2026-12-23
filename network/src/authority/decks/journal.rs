//! 载具的方块变化进交接日志：地形少了的方块和载具多了的方块写在同一条记录里，
//! 崩溃重开后要么都在地上，要么都在车上。姿态不进日志，重放出来的载具停在出发时的位置。
use super::works::Work;
use super::Decks;
use crate::authority::handoff::Ledger;
use crate::authority::handoff_hook::Part;
use crate::authority::state::{qualify, split_qualified, AuthorityState};
use crate::authority::terrain::bulk::{encode, ChunkEdits, HOST_WRITER};
use crate::authority::terrain::TERRAIN_ID;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_journal::Handoff;
use mw_runtime::RawCmd;
use mw_save::{Reader, Writer};
use mw_session::{Digest, OpId, PlayerId};
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos, BlockRegistry};

/// 日志与存档里的域名。域里只有一个 `u64` 修订，方块在附着空间自己的域里。
pub(in crate::authority) const DECKS_DOMAIN: &str = "authority-decks";

/// 一辆载具的一次变化。
#[derive(Debug, PartialEq)]
pub(super) enum Delta {
    /// 新出现，或整个换掉。
    Put(SpaceKey, Vec<u8>, Vec<(BlockPos, BlockId)>),
    /// 改了几格。
    Set(SpaceKey, Vec<(BlockPos, BlockId)>),
    /// 没了。
    Remove(SpaceKey),
    /// 一座大环第一次被改，附它的摆放；铺面照规则重算。
    Ring(SpaceKey, Vec<u8>),
    /// 放下一座现成的花园大环，附它的摆放；铺面和花草照规则重算，不逐格记。
    Garden(SpaceKey, Vec<u8>),
    /// 机器、电力设备和储罐的内容搬到哪、倒掉哪些。
    Works(Vec<Work>),
}

fn put_cells(w: &mut Writer, cells: &[(BlockPos, BlockId)]) {
    w.u32(cells.len() as u32);
    for (p, b) in cells {
        w.i32(p.x).i32(p.y).i32(p.z).u32(b.0);
    }
}

fn read_cells(r: &mut Reader<'_>) -> Result<Vec<(BlockPos, BlockId)>, String> {
    let n = r.u32()?;
    (0..n)
        .map(|_| {
            let at = BlockPos::new(r.i32()?, r.i32()?, r.i32()?);
            Ok((at, BlockId(r.u32()?)))
        })
        .collect()
}

pub(super) fn encode_deltas(deltas: &[Delta]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(deltas.len() as u32);
    for d in deltas {
        match d {
            Delta::Put(key, note, cells) => {
                w.u8(0).u32(key.0).bytes(note);
                put_cells(&mut w, cells);
            }
            Delta::Set(key, cells) => {
                w.u8(1).u32(key.0);
                put_cells(&mut w, cells);
            }
            Delta::Remove(key) => {
                w.u8(2).u32(key.0);
            }
            Delta::Ring(key, note) => {
                w.u8(3).u32(key.0).bytes(note);
            }
            Delta::Garden(key, note) => {
                w.u8(5).u32(key.0).bytes(note);
            }
            Delta::Works(works) => {
                w.u8(4).u32(works.len() as u32);
                works.iter().for_each(|work| work.write(&mut w));
            }
        }
    }
    w.finish()
}

pub(super) fn decode_deltas(bytes: &[u8]) -> Result<Vec<Delta>, String> {
    let mut r = Reader::new(bytes);
    let mut out = Vec::new();
    for _ in 0..r.u32()? {
        let (tag, n) = (r.u8()?, r.u32()?);
        let key = SpaceKey(n);
        out.push(match tag {
            0 => {
                let note = r.bytes()?.to_vec();
                Delta::Put(key, note, read_cells(&mut r)?)
            }
            1 => Delta::Set(key, read_cells(&mut r)?),
            2 => Delta::Remove(key),
            3 => Delta::Ring(key, r.bytes()?.to_vec()),
            4 => Delta::Works(
                (0..n)
                    .map(|_| Work::read(&mut r))
                    .collect::<Result<_, _>>()?,
            ),
            5 => Delta::Garden(key, r.bytes()?.to_vec()),
            _ => return Err("载具变化的种类不认识".into()),
        });
    }
    if r.is_empty() {
        Ok(out)
    } else {
        Err("载具变化之后还有多余的字节".into())
    }
}

/// 谁的命令引起的变化，连同回执。
pub(in crate::authority) type Cause<'a> = ((PlayerId, OpId, Digest), &'a [u8]);

impl AuthorityState {
    /// 载具已经改好，把它和对应的地形改动一起记进日志，再改地形。`extra` 是同一条命令引起的背包和
    /// 箱子变化，记在同一条里，由调用方随后生效。
    ///
    /// 地形改动涉及的区块必须都已载入；走到这里还被拒收就是程序错了，报错停下，不留半边。
    pub(in crate::authority) fn commit_decks(
        &mut self,
        cause: Option<Cause<'_>>,
        edits: &ChunkEdits,
        extra: Vec<Part>,
    ) -> Result<()> {
        let _ = self.commit_decks_logged(cause, edits, extra)?;
        Ok(())
    }

    pub(in crate::authority) fn commit_decks_logged(
        &mut self,
        cause: Option<Cause<'_>>,
        edits: &ChunkEdits,
        extra: Vec<Part>,
    ) -> Result<super::super::handoff_hook::Logged> {
        let deltas = self.decks.take_deltas();
        if deltas.is_empty() && edits.is_empty() && extra.is_empty() {
            return Ok(self.empty_logged());
        }
        let rev = self.world.revision(TERRAIN_ID).context("terrain domain")?;
        let payload = encode(edits);
        let pre = self.decks.rev;
        let mut parts = vec![Part {
            name: qualify(DECKS_DOMAIN, &self.cur_dim),
            pre,
            post: pre + 1,
            stage: encode_deltas(&deltas),
        }];
        parts.extend(extra);
        if !edits.is_empty() {
            parts.push(self.world_part(TERRAIN_ID, (HOST_WRITER, rev + 1), &payload));
        }
        let now = self.world.now_ms();
        let (ledger, who, receipt) = match cause {
            Some(((player, op, digest), receipt)) => {
                (Ledger::Command, (player, op, now, digest), receipt)
            }
            None => {
                let who = (PlayerId(HOST_WRITER), OpId(rev + 1), now, Digest(0));
                (Ledger::Server, who, &[][..])
            }
        };
        let logged = self.log_parts(ledger, who, Handoff::None, parts, receipt)?;
        self.decks.rev = pre + 1;
        if edits.is_empty() {
            return Ok(logged);
        }
        let sent = self.world.submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: HOST_WRITER,
            op: rev + 1,
            expected_revision: rev,
            payload,
        });
        if let Err(e) = sent {
            bail!("载具已改而地形拒收：{e:?}");
        }
        for &pos in edits.keys() {
            self.mark_chunk_dirty(pos);
        }
        Ok(logged)
    }

    /// 丢弃指定空间的待提交方块变化并回退修订（提交失败回退原格后使用）。
    pub(in crate::authority) fn rollback_space_edit(&mut self, key: SpaceKey, prev_rev: u64) {
        self.decks.rev = prev_rev;
        if let Some(space) = self.decks.spaces.get_mut(key) {
            space.take_changes();
        }
    }
}

/// 重放一条。只改方块，车队在开服后第一次推进时再认领。
pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    name: &str,
    bytes: &[u8],
    post: u64,
) -> Result<()> {
    let (_, dim) = split_qualified(name)?;
    let deltas = decode_deltas(bytes).map_err(|e| anyhow!("vehicles: {e}"))?;
    st.in_dim(&dim, |st| {
        for d in &deltas {
            if let Delta::Works(works) = d {
                st.redo_works(works)?;
            }
        }
        let blocks = crate::save_read::block_registry(st.block_names.iter().map(String::as_str))?;
        let decks = &mut st.decks;
        ensure!(decks.rev + 1 == post, "vehicle replay out of order");
        decks.apply(deltas, &blocks)?;
        decks.rev = post;
        Ok(())
    })?
}

/// 重放时用来核对的修订。
pub(in crate::authority) fn current_rev(st: &mut AuthorityState, name: &str) -> Result<u64> {
    let (_, dim) = split_qualified(name)?;
    st.in_dim(&dim, |st| st.decks.rev)
}

impl Decks {
    pub(super) fn apply(&mut self, deltas: Vec<Delta>, blocks: &dyn BlockRegistry) -> Result<()> {
        for d in deltas {
            if let Delta::Put(key, ..) | Delta::Remove(key) = &d {
                self.running.touch(*key);
            }
            match d {
                Delta::Put(key, note, cells) => self.spaces.restore(key, &cells, note),
                Delta::Set(key, cells) => {
                    if let Some(space) = self.spaces.get_mut(key) {
                        let spots = cells.iter().map(|(at, _)| space.normalize(*at));
                        self.running.touch_cells(key, spots);
                        for (at, block) in cells {
                            space.set(at, block);
                        }
                        if space.wrap().is_some() {
                            space.take_changes();
                        }
                    }
                }
                // 现成大环拆掉时也记这一条，环的登记要一起忘掉。
                Delta::Remove(key) => self.forget_ring(key),
                Delta::Garden(key, note) => self.replay_garden(key, note, blocks)?,
                Delta::Ring(key, note) => self.replay_ring(key, note, blocks)?,
                // 归工厂，`redo` 里已经搬过。
                Delta::Works(_) => {}
            }
        }
        self.forget_yard();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_factory_host::Current;

    #[test]
    fn deltas_survive_the_round_trip_and_bad_bytes_are_refused() {
        let at = BlockPos::new(-3, 7, 200);
        let deltas = vec![
            Delta::Put(SpaceKey(4), b"note".to_vec(), vec![(at, BlockId(9))]),
            Delta::Set(SpaceKey(4), vec![(at, BlockId(0))]),
            Delta::Remove(SpaceKey(2)),
            Delta::Ring(SpaceKey(7), b"ring".to_vec()),
            Delta::Garden(SpaceKey(8), b"ring".to_vec()),
            Delta::Works(vec![
                Work::Haul(mw_factory_host::Haul {
                    from: at,
                    to: at.offset([1, 0, 0]),
                    turn: 3,
                }),
                Work::Discard(at),
                Work::Current(Current::Meet(at, at.offset([2, 0, 0]))),
                Work::Current(Current::Part(at)),
                Work::Current(Current::Motor(at, 30)),
            ]),
        ];
        let bytes = encode_deltas(&deltas);
        assert_eq!(decode_deltas(&bytes).unwrap(), deltas);
        assert!(decode_deltas(&bytes[..bytes.len() - 1]).is_err());
        assert!(decode_deltas(&[bytes, vec![0]].concat()).is_err());
    }
}
