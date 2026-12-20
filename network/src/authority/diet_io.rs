//! 饮食分片的读取与随世界批次预写。
//!
//! 每名玩家一个状态域 `authority-diet-<玩家号>`（版本 1），另有索引域 `authority-diet-index`
//! 列出已有分片的玩家，二者与世界、玩家分片、体征、容器同一批次提交。
//!
//! 分片：`u8 版本 · u64 玩家号 · u64 稳定修订 · 饮食文本`，文本是 `PlayerDiet::text` 的无损形式
//! （强度、饱腹值，带营养与用餐历史时附 `v1:` 扩展），读回由 `PlayerDiet::from_text` 校验。
//! 索引：`u8 版本 · u32 个数 · 玩家号 u64 × 个数`（升序、不重复）。
//! 缺失的域（旧存档、没有人吃过）按新玩家默认；索引或分片损坏、索引里有而分片缺失，
//! 一律拒绝开服，不当作新玩家。

use super::diet::{DietHost, Shard};
use anyhow::{anyhow, ensure, Result};
use mw_items::ItemRegistry;
use mw_mod_diet::{DietRead, Intensity, PlayerDiet};
use mw_runtime::{Reader, StateStore, Writer};
use std::collections::BTreeMap;

const VERSION: u8 = 1;
const INDEX_DOMAIN: &str = "authority-diet-index";
const MAX_SHARDS: u32 = 4096;

fn shard_domain(player: u64) -> String {
    format!("authority-diet-{player}")
}

fn encode_shard(player: u64, rev: u64, diet: &PlayerDiet) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(VERSION).u64(player).u64(rev);
    w.bytes(diet.text().as_bytes()).finish()
}

fn decode_shard(player: u64, bytes: &[u8]) -> Result<Shard> {
    let bad = |e: String| anyhow!("饮食分片 {player} 损坏：{e}");
    let mut r = Reader::new(bytes);
    ensure!(
        r.u8().map_err(bad)? == VERSION,
        "饮食分片 {player} 版本不支持"
    );
    ensure!(
        r.u64().map_err(bad)? == player,
        "饮食分片 {player} 玩家号不符"
    );
    let rev = r.u64().map_err(bad)?;
    let text = std::str::from_utf8(r.bytes().map_err(bad)?)
        .map_err(|_| anyhow!("饮食分片 {player} 文本不是 UTF-8"))?;
    ensure!(r.is_empty(), "饮食分片 {player} 有多余字节");
    let diet = PlayerDiet::from_text(text).ok_or_else(|| anyhow!("饮食分片 {player} 损坏"))?;
    Ok(Shard { diet, rev })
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
    let bad = |e: String| anyhow!("饮食索引损坏：{e}");
    let mut r = Reader::new(bytes);
    ensure!(r.u8().map_err(bad)? == VERSION, "饮食索引版本不支持");
    let n = r.u32().map_err(bad)?;
    ensure!(n <= MAX_SHARDS, "饮食索引过长");
    let ids = (0..n)
        .map(|_| r.u64().map_err(bad))
        .collect::<Result<Vec<_>>>()?;
    ensure!(r.is_empty(), "饮食索引有多余字节");
    ensure!(ids.windows(2).all(|w| w[0] < w[1]), "饮食索引未升序");
    Ok(ids)
}

impl DietHost {
    /// 读索引与全部已登记分片。没有索引按空处理；其余任何异常都报错。
    pub(super) fn load(
        store: &mut dyn StateStore,
        items: &ItemRegistry,
        level: Intensity,
    ) -> Result<Self> {
        let Some(bytes) = store.read_state(INDEX_DOMAIN)? else {
            return Ok(Self::new(items, level, BTreeMap::new()));
        };
        let mut shards = BTreeMap::new();
        for id in decode_index(&bytes)? {
            let bytes = store
                .read_state(&shard_domain(id))?
                .ok_or_else(|| anyhow!("饮食分片 {id} 已登记但缺失"))?;
            shards.insert(id, decode_shard(id, &bytes)?);
        }
        Ok(Self::new(items, level, shards))
    }

    /// 在世界批次内预写脏玩家的分片，有新玩家时重写索引。返回批次成功后要登记的 `(玩家, 本进程修订)`。
    pub(super) fn stage_save(&self, store: &mut dyn StateStore) -> Result<Vec<(u64, u64)>> {
        let dirty: Vec<(u64, u64)> = self
            .present
            .iter()
            .copied()
            .filter(|id| self.saved.get(id) != Some(&self.state.rev(*id)))
            .map(|id| (id, self.state.rev(id)))
            .collect();
        for &(id, _) in &dirty {
            let diet = self.get(id).ok_or_else(|| anyhow!("diet missing"))?;
            store.write_state(
                &shard_domain(id),
                &encode_shard(id, self.stable_rev(id), diet),
            )?;
        }
        if dirty.iter().any(|(id, _)| !self.indexed.contains(id)) {
            let mut all = self.indexed.clone();
            all.extend(dirty.iter().map(|(id, _)| *id));
            ensure!(all.len() as u32 <= MAX_SHARDS, "饮食分片过多");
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

    fn items() -> ItemRegistry {
        mw_sandbox::builtin().unwrap().0
    }

    #[test]
    fn missing_is_default_and_corrupt_shards_or_index_are_refused() {
        let mut store = MemoryStore::default();
        let reg = items();
        let none = DietHost::load(&mut store, &reg, Intensity::Standard).unwrap();
        assert!(none.stored.is_empty());
        let mut host = DietHost::new(&reg, Intensity::Standard, BTreeMap::new());
        host.admit(5);
        assert_eq!(host.get(5).unwrap().level(), Intensity::Standard);
        // 干净的新玩家不落盘；改过之后才写分片与索引。
        assert!(host.stage_save(&mut store).unwrap().is_empty());
        host.state
            .insert(5, PlayerDiet::from_text("standard 7").unwrap());
        host.state.set_creative(5, false);
        host.saved.insert(5, u64::MAX);
        let saved = host.stage_save(&mut store).unwrap();
        assert_eq!(saved, vec![(5, 0)]);
        let back = DietHost::load(&mut store, &reg, Intensity::Relaxed).unwrap();
        assert_eq!(back.stored[&5].diet.bar(), 7);
        assert_eq!(back.stored[&5].rev, 0);
        store.write_state(&shard_domain(5), b"junk").unwrap();
        assert!(DietHost::load(&mut store, &reg, Intensity::Relaxed).is_err());
        let mut store = MemoryStore::default();
        store
            .write_state(INDEX_DOMAIN, &encode_index([9u64].into_iter()))
            .unwrap();
        assert!(DietHost::load(&mut store, &reg, Intensity::Relaxed).is_err());
        store.write_state(INDEX_DOMAIN, b"\x01\x05").unwrap();
        assert!(DietHost::load(&mut store, &reg, Intensity::Relaxed).is_err());
    }
}
