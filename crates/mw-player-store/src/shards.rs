//! 已提交的索引是唯一选择依据。文件名带内容校验，允许相同代号在崩溃后重新使用。

use crate::{codec, PlayerError, PlayerState};
use mw_items::ItemRegistry;
use mw_save::{generation::SaveIo, Reader, SaveError, Writer};
use mw_session::{digest, PlayerId};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const DOMAIN: &str = "authority-players";
const MAX_PLAYERS: usize = 4096;

#[derive(Default)]
pub(crate) struct Index(BTreeMap<PlayerId, Entry>);

pub(crate) struct Entry {
    generation: u64,
    revision: u64,
    sum: u64,
    len: u32,
}

impl Entry {
    fn name(&self, id: PlayerId) -> String {
        format!("p.{}.{}.{:016x}.mwp", id.0, self.generation, self.sum)
    }

    fn checked(&self, io: &impl SaveIo, id: PlayerId) -> Result<Vec<u8>, SaveError> {
        let name = self.name(id);
        if io.len(&name)? != Some(u64::from(self.len)) {
            return Err(SaveError::Corrupt(format!("{name} 缺失或长度不符")));
        }
        let bytes = io.read(&name)?;
        if bytes.len() != self.len as usize || digest(&bytes).0 != self.sum {
            return Err(SaveError::Corrupt(format!("{name} 校验不符")));
        }
        Ok(bytes)
    }

    pub(crate) fn load(
        &self,
        io: &impl SaveIo,
        items: &ItemRegistry,
        id: PlayerId,
    ) -> Result<PlayerState, PlayerError> {
        let bytes = self.checked(io, id)?;
        let state = codec::decode(items, self.generation, &bytes).map_err(SaveError::Corrupt)?;
        if state.player != id || state.revision != self.revision {
            return Err(SaveError::Corrupt(format!("{} 身份或修订不符", self.name(id))).into());
        }
        Ok(state)
    }

    fn write(&self, io: &mut impl SaveIo, id: PlayerId, bytes: &[u8]) -> Result<(), SaveError> {
        let name = self.name(id);
        if io.len(&name)?.is_some() {
            // 前次可能在目录同步前失败。必须逐字节核对，不能凭摘要复用。
            if self.checked(io, id)? != bytes {
                return Err(SaveError::Corrupt(format!("{name} 同名异文")));
            }
            return io.fsync_file(&name);
        }
        let tmp = format!("{name}.tmp");
        io.write_file(&tmp, bytes)?;
        io.fsync_file(&tmp)?;
        io.rename(&tmp, &name)
    }
}

impl Index {
    pub(crate) fn get(&self, id: PlayerId) -> Option<&Entry> {
        self.0.get(&id)
    }

    pub(crate) fn prepare(
        mut self,
        io: &mut impl SaveIo,
        items: &ItemRegistry,
        generation: u64,
        states: &[PlayerState],
    ) -> Result<Option<Vec<u8>>, PlayerError> {
        if states.len() > MAX_PLAYERS {
            return Err(PlayerError::Invalid("玩家数超限".into()));
        }
        let mut seen = BTreeSet::new();
        let mut changed = false;
        for state in states {
            let id = state.player;
            if !seen.insert(id) {
                return Err(PlayerError::Conflict(id));
            }
            if let Some(old) = self.get(id) {
                if old.revision > state.revision {
                    return Err(PlayerError::Conflict(id));
                }
                // 已知损坏不能用新快照掩盖，也不能把旧分片当成新玩家覆盖。
                let prior = old.load(io, items, id)?;
                if old.revision == state.revision {
                    if prior == *state {
                        continue;
                    }
                    return Err(PlayerError::Conflict(id));
                }
            } else if self.0.len() == MAX_PLAYERS {
                return Err(PlayerError::Invalid("玩家数超限".into()));
            }
            let bytes = codec::encode(items, generation, state).map_err(PlayerError::Invalid)?;
            let entry = Entry {
                generation,
                revision: state.revision,
                sum: digest(&bytes).0,
                len: bytes.len() as u32,
            };
            entry.write(io, id, &bytes)?;
            self.0.insert(id, entry);
            changed = true;
        }
        if !changed {
            return Ok(None);
        }
        io.fsync_dir()?;
        Ok(Some(self.encode()))
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = Writer::new();
        out.str("MWPI").u32(1).u32(self.0.len() as u32);
        for (id, entry) in &self.0 {
            out.u64(id.0)
                .u64(entry.generation)
                .u64(entry.revision)
                .u64(entry.sum)
                .u32(entry.len);
        }
        out.finish()
    }

    pub(crate) fn decode(bytes: &[u8], world: u64) -> Result<Self, PlayerError> {
        let mut reader = Reader::new(bytes);
        let result = Self::parse(&mut reader).map_err(SaveError::Corrupt)?;
        // DirStore 在批次中可读到刚暂存的索引。拒绝在提交前把它作为基线重新打开。
        if result.0.values().any(|entry| entry.generation > world) {
            return Err(PlayerError::WrongBatch);
        }
        Ok(result)
    }

    fn parse(reader: &mut Reader<'_>) -> Result<Self, String> {
        if reader.str()? != "MWPI" || reader.u32()? != 1 {
            return Err("玩家索引格式不兼容".into());
        }
        let count = reader.u32()? as usize;
        if count > MAX_PLAYERS {
            return Err("玩家索引数量超限".into());
        }
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let id = PlayerId(reader.u64()?);
            let entry = Entry {
                generation: reader.u64()?,
                revision: reader.u64()?,
                sum: reader.u64()?,
                len: reader.u32()?,
            };
            if entry.generation == 0
                || !(1..=codec::MAX_BYTES).contains(&(entry.len as usize))
                || entries.insert(id, entry).is_some()
            {
                return Err("玩家索引条目无效或重复".into());
            }
        }
        if !reader.is_empty() {
            return Err("玩家索引含多余字节".into());
        }
        Ok(Self(entries))
    }
}

#[cfg(test)]
mod tests;
