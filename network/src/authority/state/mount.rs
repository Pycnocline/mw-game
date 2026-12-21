//! 只有模拟线程能安装地形。未落盘的编辑及出生区块不能被淘汰。
use super::*;
use crate::authority::service::terrain::Work;
use crate::RequestError;
use mw_world::Chunk;

const MAX_RESIDENT: usize = 4096;
pub(in crate::authority) struct Mount {
    pub work: Work,
    pub loaded: Result<Chunk>,
}

impl Mount {
    pub(in crate::authority) fn apply(self, st: &mut AuthorityState) {
        let pos = self.work.pos;
        let dim = self.work.dim.clone();
        let result = if self.work.needed(&st.grants) {
            self.loaded
                .and_then(|chunk| st.in_dim(&dim, |st| st.install(pos, chunk))?)
        } else {
            Err(RequestError::Rejected.into())
        };
        self.work.finish(|w| {
            let res = if st.grants.authorize(&w.ticket, pos).is_none() {
                Err(RequestError::Rejected.into())
            } else {
                match &result {
                    Ok(()) => Ok(()),
                    Err(e) => Err(RequestError::of(e)
                        .unwrap_or(RequestError::TerrainUnreadable)
                        .into()),
                }
            };
            let _ = w.result.send(res);
        });
    }
}

impl AuthorityState {
    /// 区块还没驻留就从该维度的区块来源载入并安装。重放日志时补载未驻留的区块。
    pub(in crate::authority) fn ensure_resident(&mut self, pos: ChunkPos) -> Result<()> {
        if self.publications.read().unwrap().contains_key(&pos) {
            return Ok(());
        }
        let loader =
            self.loaders.get(&self.cur_dim).cloned().ok_or_else(|| {
                anyhow!("no chunk source for dimension {}", self.cur_dim.as_str())
            })?;
        self.install(pos, loader.load(pos)?)
    }

    /// 同 [`Self::ensure_resident`]，一批区块共用一次存档打开。返回成功登记的个数，
    /// 读不出的区块只记一行，不挡其余的。
    pub(in crate::authority) fn ensure_resident_many(
        &mut self,
        list: &[ChunkPos],
        mut progress: impl FnMut(&mut Self, usize),
    ) -> Result<usize> {
        let loader =
            self.loaders.get(&self.cur_dim).cloned().ok_or_else(|| {
                anyhow!("no chunk source for dimension {}", self.cur_dim.as_str())
            })?;
        let mut store = loader.open_store()?;
        let mut loaded = 0;
        for (i, pos) in list.iter().enumerate() {
            if self.publications.read().unwrap().contains_key(pos) {
                loaded += 1;
                continue;
            }
            match loader
                .load_in(&mut store, *pos)
                .and_then(|chunk| self.install(*pos, chunk))
            {
                Ok(()) => loaded += 1,
                Err(e) => eprintln!("mw-network: 区块 {pos:?} 没能登记为常驻：{e}"),
            }
            progress(self, i + 1);
        }
        Ok(loaded)
    }

    fn install(&mut self, pos: ChunkPos, chunk: Chunk) -> Result<()> {
        if self.publications.read().unwrap().contains_key(&pos) {
            return Ok(());
        }
        if self.resident.len() >= MAX_RESIDENT {
            let i = self
                .resident
                .iter()
                .position(|p| !self.dirty_chunks.contains(p) && !self.grants.in_use(*p))
                .ok_or(RequestError::Busy)?;
            let old = self.resident[i];
            self.update_resident(old, None)?;
            self.resident.remove(i);
            self.wildlife.unload(old);
            self.publications.write().unwrap().remove(&old);
            self.published_drops.remove(&old);
            self.publish_dirty.remove(&old);
        }
        self.update_resident(pos, Some(chunk))?;
        self.resident.push_back(pos);
        self.publish_dirty.insert(pos);
        // 新驻留块中的静止掉落也必须首帧出现。
        self.last_drops_rev = self.world.revision(DROPS_ID).unwrap_or(0).wrapping_sub(1);
        if let Err(e) = refresh_publications(self) {
            self.update_resident(pos, None)?;
            self.resident.pop_back();
            self.publish_dirty.remove(&pos);
            return Err(e);
        }
        self.wildlife.load(pos);
        Ok(())
    }
    fn update_resident(&mut self, p: ChunkPos, chunk: Option<Chunk>) -> Result<()> {
        let mut payload = vec![u8::from(chunk.is_some())];
        for v in [p.x, p.y, p.z] {
            payload.extend(v.to_le_bytes());
        }
        if let Some(c) = chunk {
            for (_, id) in c.iter() {
                payload.extend(id.0.to_le_bytes());
            }
        }
        self.world
            .install_host_result(TERRAIN_ID, payload)
            .map_err(|e| anyhow!("terrain mount: {e:?}"))?;
        Ok(())
    }
}
