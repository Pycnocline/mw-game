//! 体征分片的读取与随世界批次预写。
//!
//! 每名玩家一个状态域 `authority-vitals-<玩家号>`（版本 1），另有索引域 `authority-vitals-index`
//! 列出已有分片的玩家，二者与世界、玩家分片、容器同一批次提交。
//!
//! 分片：`u8 版本 · u64 玩家号 · u64 稳定修订 · u8 有无通知 [· 25 字节通知] · u32 长度 · 体征记录`，
//! 体征记录用 `mw-mod-vitals` 自己的存档编码（单玩家状态），读回时由它校验死亡标志、
//! 残余毫秒与遗物标记。索引：`u8 版本 · u32 个数 · 玩家号 u64 × 个数`（升序、不重复）。
//! 缺失的域（旧存档、没有人死过）按新玩家默认；索引或分片损坏、索引里有而分片缺失，
//! 一律拒绝开服，不当作新玩家。

use super::death_query::{DeathNotice, DEATH_NOTICE_LEN};
use super::vitals::{Shard, VitalsHost};
use anyhow::{anyhow, bail, ensure, Result};
use mw_mod_vitals::{VitalsConfig, VitalsState, VitalsSystem};
use mw_runtime::{Reader, StateStore, System, Writer};
use std::collections::BTreeMap;

const VERSION: u8 = 1;
const INDEX_DOMAIN: &str = "authority-vitals-index";
const MAX_SHARDS: u32 = 4096;

fn shard_domain(player: u64) -> String {
    format!("authority-vitals-{player}")
}

fn encode_shard(player: u64, rev: u64, host: &VitalsHost) -> Result<Vec<u8>> {
    let rec = *host.rec(player).ok_or_else(|| anyhow!("vitals missing"))?;
    let mut one = VitalsState::new(host.state.config().clone());
    one.insert(player, rec, 0);
    let body = VitalsSystem::with_state(one).save();
    let mut w = Writer::new();
    w.u8(VERSION).u64(player).u64(rev);
    match host.notice(player) {
        Some(n) => {
            w.u8(1);
            for b in n.encode() {
                w.u8(b);
            }
        }
        None => {
            w.u8(0);
        }
    }
    Ok(w.bytes(&body).finish())
}

fn decode_shard(cfg: &VitalsConfig, player: u64, bytes: &[u8]) -> Result<Shard> {
    let bad = |e: String| anyhow!("体征分片 {player} 损坏：{e}");
    let mut r = Reader::new(bytes);
    ensure!(
        r.u8().map_err(bad)? == VERSION,
        "体征分片 {player} 版本不支持"
    );
    ensure!(
        r.u64().map_err(bad)? == player,
        "体征分片 {player} 玩家号不符"
    );
    let rev = r.u64().map_err(bad)?;
    let notice = match r.u8().map_err(bad)? {
        0 => None,
        1 => {
            let mut raw = [0u8; DEATH_NOTICE_LEN];
            for b in &mut raw {
                *b = r.u8().map_err(bad)?;
            }
            Some(DeathNotice::decode(&raw).map_err(|e| anyhow!("体征分片 {player} 通知：{e}"))?)
        }
        _ => bail!("体征分片 {player} 通知标志无效"),
    };
    let body = r.bytes().map_err(bad)?;
    ensure!(r.is_empty(), "体征分片 {player} 有多余字节");
    let sys = VitalsSystem::new(cfg.clone())
        .restore(1, body)
        .map_err(|e| anyhow!("体征分片 {player} 损坏：{e}"))?;
    ensure!(sys.state().len() == 1, "体征分片 {player} 玩家数不符");
    let rec = *sys
        .state()
        .rec(player)
        .ok_or_else(|| anyhow!("体征分片 {player} 缺记录"))?;
    ensure!(
        notice.is_none_or(|n| n.seq <= rec.death_seq),
        "体征分片 {player} 通知序号超前"
    );
    Ok(Shard { rec, rev, notice })
}

fn encode_index(ids: impl ExactSizeIterator<Item = u64>) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(VERSION).u32(ids.len() as u32);
    for id in ids {
        w.u64(id);
    }
    w.finish()
}

fn decode_index(bytes: &[u8]) -> Result<Vec<u64>> {
    let bad = |e: String| anyhow!("体征索引损坏：{e}");
    let mut r = Reader::new(bytes);
    ensure!(r.u8().map_err(bad)? == VERSION, "体征索引版本不支持");
    let n = r.u32().map_err(bad)?;
    ensure!(n <= MAX_SHARDS, "体征索引过长");
    let ids = (0..n)
        .map(|_| r.u64().map_err(bad))
        .collect::<Result<Vec<_>>>()?;
    ensure!(r.is_empty(), "体征索引有多余字节");
    ensure!(ids.windows(2).all(|w| w[0] < w[1]), "体征索引未升序");
    Ok(ids)
}

impl VitalsHost {
    /// 读索引与全部已登记分片。没有索引按空处理；其余任何异常都报错。
    pub(super) fn load(store: &mut dyn StateStore) -> Result<Self> {
        let cfg = VitalsConfig::default();
        let Some(bytes) = store.read_state(INDEX_DOMAIN)? else {
            return Ok(Self::new(BTreeMap::new()));
        };
        let mut shards = BTreeMap::new();
        for id in decode_index(&bytes)? {
            let bytes = store
                .read_state(&shard_domain(id))?
                .ok_or_else(|| anyhow!("体征分片 {id} 已登记但缺失"))?;
            shards.insert(id, decode_shard(&cfg, id, &bytes)?);
        }
        Ok(Self::new(shards))
    }

    /// 在世界批次内预写脏玩家的分片，有新玩家时重写索引。返回批次成功后要登记的 `(玩家, 本进程修订)`。
    pub(super) fn stage_save(&self, store: &mut dyn StateStore) -> Result<Vec<(u64, u64)>> {
        let dirty: Vec<(u64, u64)> = self
            .state
            .ids()
            .filter(|id| self.saved.get(id) != Some(&self.state.rev(*id)))
            .map(|id| (id, self.state.rev(id)))
            .collect();
        for &(id, _) in &dirty {
            let bytes = encode_shard(id, self.stable_rev(id), self)?;
            store.write_state(&shard_domain(id), &bytes)?;
        }
        if dirty.iter().any(|(id, _)| !self.indexed.contains(id)) {
            let mut all = self.indexed.clone();
            all.extend(dirty.iter().map(|(id, _)| *id));
            ensure!(all.len() as u32 <= MAX_SHARDS, "体征分片过多");
            store.write_state(INDEX_DOMAIN, &encode_index(all.into_iter()))?;
        }
        Ok(dirty)
    }

    /// 批次成功后登记已存修订与新增的分片。
    pub(super) fn mark_saved(&mut self, saved: &[(u64, u64)]) {
        for &(id, rev) in saved {
            self.saved.insert(id, rev);
            self.indexed.insert(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_runtime::MemoryStore;

    #[test]
    fn missing_is_default_and_corrupt_shards_or_index_are_refused() {
        let mut store = MemoryStore::default();
        assert!(VitalsHost::load(&mut store).unwrap().stored.is_empty());
        let mut host = VitalsHost::default();
        host.admit(5, 0);
        let rev = host.state.rev(5);
        host.saved.insert(5, 0);
        let saved = host.stage_save(&mut store).unwrap();
        assert_eq!(saved, vec![(5, rev)]);
        let back = VitalsHost::load(&mut store).unwrap();
        assert_eq!(back.stored[&5].rev, 1);
        assert_eq!(back.stored[&5].rec, *host.rec(5).unwrap());
        store.write_state(&shard_domain(5), b"junk").unwrap();
        assert!(VitalsHost::load(&mut store).is_err(), "损坏分片拒绝开服");
        let mut store = MemoryStore::default();
        store
            .write_state(INDEX_DOMAIN, &encode_index([9u64].into_iter()))
            .unwrap();
        assert!(VitalsHost::load(&mut store).is_err(), "索引有而分片缺失");
        store.write_state(INDEX_DOMAIN, b"\x01\x05").unwrap();
        assert!(VitalsHost::load(&mut store).is_err(), "损坏索引拒绝开服");
    }
}
