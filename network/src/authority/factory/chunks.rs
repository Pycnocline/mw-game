//! 工厂镜像同步与占用的区块清单：存档边界写出，开服时先登记为常驻，工厂才不会因为没人走近而停转，
//! 也不会与崩溃重放对不上账（见 `docs/design/foundation/tick-input-log.md` 第 9 节）。

use super::{FactoryHost, TerrainSnapshot};
use anyhow::{anyhow, bail, Result};
use mw_save::StateStore;
use mw_world::{BlockPos, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 清单的存档域名；额外维度写在各自的维度命名空间里。
pub(super) const CHUNKS_STATE: &str = "authority-factory-chunks";
const VERSION: u8 = 1;

fn encode(list: &BTreeSet<ChunkPos>) -> Vec<u8> {
    let mut out = vec![VERSION];
    out.extend((list.len() as u32).to_le_bytes());
    for p in list {
        for v in [p.x, p.y, p.z] {
            out.extend(v.to_le_bytes());
        }
    }
    out
}

fn decode(bytes: &[u8]) -> Result<Vec<ChunkPos>> {
    let (&version, rest) = bytes.split_first().ok_or_else(|| anyhow!("空清单"))?;
    if version != VERSION {
        bail!("不支持的清单版本 {version}");
    }
    let (count, body) = rest
        .split_first_chunk::<4>()
        .ok_or_else(|| anyhow!("清单缺少条数"))?;
    let count = u32::from_le_bytes(*count) as usize;
    if body.len() != count.checked_mul(12).ok_or_else(|| anyhow!("条数过大"))? {
        bail!("清单长度与条数不符");
    }
    Ok(body
        .chunks_exact(12)
        .map(|c| {
            let v = |i: usize| i32::from_le_bytes(c[i * 4..i * 4 + 4].try_into().unwrap());
            ChunkPos::new(v(0), v(1), v(2))
        })
        .collect())
}

/// 读存档里的清单：没有这个域（单机存档、旧服务端存档）为 `None`，损坏拒绝开服。
pub(super) fn load(store: &mut dyn StateStore) -> Result<Option<Vec<ChunkPos>>> {
    match store.read_state(CHUNKS_STATE)? {
        Some(bytes) => decode(&bytes)
            .map(Some)
            .map_err(|e| anyhow!("{CHUNKS_STATE} 存档域损坏：{e}")),
        None => Ok(None),
    }
}

/// 存档里区域文件的坐标：目录里 `r.X.Y.Z[.代].mwr` 的文件。
fn region_files(dir: &std::path::Path) -> Vec<[i32; 3]> {
    let mut out = BTreeSet::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let parts: Vec<_> = name.split('.').collect();
        if parts.len() < 5 || parts[0] != "r" || parts.last() != Some(&"mwr") {
            continue;
        }
        if let (Ok(x), Ok(y), Ok(z)) = (parts[1].parse(), parts[2].parse(), parts[3].parse()) {
            out.insert([x, y, z]);
        }
    }
    out.into_iter().collect()
}

impl FactoryHost {
    /// 把快照里的新区块与已变区块同步进镜像，再处理产生的方块事件。
    pub(super) fn sync(&mut self, snap: &TerrainSnapshot, revs: &BTreeMap<[i32; 3], u64>) {
        for (&pos, chunk) in &snap.chunks {
            let rev = revs.get(&[pos.x, pos.y, pos.z]).copied().unwrap_or(0);
            if self.mirror.chunk(pos).is_none() {
                self.mirror.insert_chunk(pos, chunk.clone());
            } else if self.seen.get(&pos) != Some(&rev) {
                for x in 0..CHUNK_SIZE as u8 {
                    for y in 0..CHUNK_SIZE as u8 {
                        for z in 0..CHUNK_SIZE as u8 {
                            let local = LocalPos::new(x, y, z);
                            let new = chunk.get(local);
                            let at = BlockPos::new(
                                pos.x * CHUNK_SIZE + i32::from(x),
                                pos.y * CHUNK_SIZE + i32::from(y),
                                pos.z * CHUNK_SIZE + i32::from(z),
                            );
                            if self.mirror.chunk(pos).is_some_and(|c| c.get(local) != new) {
                                self.mirror.set_block(at, new);
                            }
                        }
                    }
                }
            }
            self.seen.insert(pos, rev);
        }
    }

    /// 存档里没有区块清单时（单机存档第一次交给服务端）扫一遍区域文件，找出含工厂方块的区块。
    /// 只看调色板，不逐格扫描；读不出的区块跳过，不挡开服。
    pub(super) fn scan_saved(&self, store: &mut mw_save::DirStore) -> Vec<ChunkPos> {
        use mw_save::ChunkStore;
        let is_container = |id| self.containers.is_container_block(id);
        let mut out = Vec::new();
        for r in region_files(store.dir()) {
            for (dx, dy, dz) in region_offsets() {
                let pos = ChunkPos::new(r[0] * 8 + dx, r[1] * 8 + dy, r[2] * 8 + dz);
                if let Ok(Some(chunk)) = store.get(pos) {
                    if self.state.chunk_has_factory(&chunk, &is_container) {
                        out.push(pos);
                    }
                }
            }
        }
        out
    }
}

/// 一个区域里的 8×8×8 个区块偏移。
fn region_offsets() -> impl Iterator<Item = (i32, i32, i32)> {
    (0..8).flat_map(|x| (0..8).flat_map(move |y| (0..8).map(move |z| (x, y, z))))
}

impl FactoryHost {
    /// 把当前含工厂方块的区块清单写进当前批次。
    pub(super) fn save_chunks(&self, store: &mut dyn StateStore) -> Result<()> {
        let mut list = self
            .state
            .factory_chunks(&self.mirror, &|id| self.containers.is_container_block(id));
        // 新放置的吸物箱可能在区块镜像下次同步前就遇到保存。
        list.extend(
            self.state
                .vacuum
                .positions()
                .map(|[x, y, z]| mw_world::BlockPos::new(x, y, z).chunk()),
        );
        list.extend(self.vault_chunks().into_iter().flatten());
        store.write_state(CHUNKS_STATE, &encode(&list))?;
        Ok(())
    }

    /// 开服时从存档读到的清单，只取一次。
    pub(in crate::authority) fn take_resume(&mut self) -> Vec<ChunkPos> {
        std::mem::take(&mut self.resume)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_round_trips_and_rejects_damage() {
        let list: BTreeSet<_> = [ChunkPos::new(-3, 0, 7), ChunkPos::new(1, 2, 3)].into();
        let bytes = encode(&list);
        assert_eq!(
            decode(&bytes).unwrap(),
            list.iter().copied().collect::<Vec<_>>()
        );
        for n in 0..bytes.len() {
            assert!(decode(&bytes[..n]).is_err(), "截到 {n} 字节");
        }
        assert!(decode(&[bytes.as_slice(), &[0]].concat()).is_err());
        assert!(decode(&[VERSION + 1, 0, 0, 0, 0]).is_err());
    }
}
