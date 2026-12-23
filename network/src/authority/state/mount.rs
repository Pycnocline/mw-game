//! 只有模拟线程能安装地形。未落盘的编辑及出生区块不能被淘汰。
use super::*;
use crate::authority::service::terrain::Work;
use crate::RequestError;
use mw_world::Chunk;

const BASE_RESIDENT: usize = 4096;
const MAX_RESIDENT_HARD: usize = 65_536;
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
        if self.is_resident(pos) {
            return Ok(());
        }
        let loader =
            self.loaders.get(&self.cur_dim).cloned().ok_or_else(|| {
                anyhow!("no chunk source for dimension {}", self.cur_dim.as_str())
            })?;
        self.install(pos, loader.load(pos)?)
    }

    /// 当前维度是否配置了按需加载的区块来源（区域模式）。
    pub(in crate::authority) fn has_chunk_loader(&self) -> bool {
        self.loaders.contains_key(&self.cur_dim)
    }

    /// 区块此刻是否常驻。
    pub(in crate::authority) fn is_resident(&self, pos: ChunkPos) -> bool {
        self.publications.read().unwrap().contains_key(&pos)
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

    #[cfg(test)]
    pub(super) fn resident_limit_for_test(&self, centers: &[ChunkPos]) -> usize {
        self.resident_limit(centers)
    }

    fn resident_limit(&self, centers: &[ChunkPos]) -> usize {
        let active = centers.len().max(self.presence.len());
        // 每人一整个开放范围：少于这个数时范围内的块全在用，走满后远处只会回“忙”。
        let [h, v] = self.grants.view_radius().map(|r| 2 * usize::from(r) + 1);
        BASE_RESIDENT
            .max(
                active
                    .saturating_mul(h * h * v)
                    .saturating_add(self.load_tickets.world_chunk_count())
                    .saturating_add(self.crew_held_count()),
            )
            .min(MAX_RESIDENT_HARD)
    }

    fn evict_candidate(&self, centers: &[ChunkPos], incoming: ChunkPos) -> Option<usize> {
        use std::cmp::Reverse;
        let dist_sq = |a: ChunkPos, b: ChunkPos| -> i64 {
            let (dx, dy, dz) = (
                i64::from(a.x) - i64::from(b.x),
                i64::from(a.y) - i64::from(b.y),
                i64::from(a.z) - i64::from(b.z),
            );
            dx * dx + dy * dy + dz * dz
        };
        let nearest_dist_sq = |p: ChunkPos| -> i64 {
            if centers.is_empty() {
                dist_sq(p, incoming)
            } else {
                centers.iter().map(|&c| dist_sq(p, c)).min().unwrap_or(0)
            }
        };
        // 常规淘汰按最久未在窗口内的游戏时间排序；平局依次按距最近活跃中心最远、区块坐标升序。
        // 达到硬上限且全部可淘汰块仍在窗口内时，兜底淘汰距活跃中心最远的干净非受保护块。
        // 未落盘脏块、精确授权/出生块与强制加载块在两条路径中均绝不淘汰。
        let dim = &self.cur_dim;
        let force_loaded = &self.force_loaded;
        let load_tickets = &self.load_tickets;
        let dims = &self.dims;
        self.grants.with_active_windows(
            |id| dims.current(id).dim == *dim,
            |is_in_window| {
                let mut lru = None;
                let mut fallback = None;
                for (i, &p) in self.resident.iter().enumerate() {
                    if self.dirty_chunks.contains(&p)
                        || self.grants.is_explicit_visible(p)
                        || force_loaded.contains(&p)
                        || load_tickets.is_protected(p)
                        || self.crew_holds(p)
                    {
                        continue;
                    }
                    let d = nearest_dist_sq(p);
                    let coord = (p.x, p.y, p.z);
                    if !is_in_window(p) {
                        let last = self.last_in_window.get(&p).copied().unwrap_or(0);
                        let key = (last, Reverse(d), coord);
                        if lru.is_none_or(|(best, _)| key < best) {
                            lru = Some((key, i));
                        }
                    } else {
                        let key = (Reverse(d), coord);
                        if fallback.is_none_or(|(best, _)| key < best) {
                            fallback = Some((key, i));
                        }
                    }
                }
                lru.map(|(_, i)| i).or_else(|| fallback.map(|(_, i)| i))
            },
        )
    }

    fn install(&mut self, pos: ChunkPos, chunk: Chunk) -> Result<()> {
        let centers = self.active_centers();
        let limit = self.resident_limit(&centers);
        self.install_with_limit(pos, chunk, limit, &centers)
    }

    pub(in crate::authority) fn install_with_limit(
        &mut self,
        pos: ChunkPos,
        chunk: Chunk,
        limit: usize,
        centers: &[ChunkPos],
    ) -> Result<()> {
        if self.publications.read().unwrap().contains_key(&pos) {
            if self.is_chunk_active(pos) {
                self.last_in_window.insert(pos, self.world.now_ms());
                self.wildlife.load(pos);
            }
            return Ok(());
        }
        if self.resident.len() >= limit {
            let i = self
                .evict_candidate(centers, pos)
                .ok_or(RequestError::Busy)?;
            let old = self.resident[i];
            self.update_resident(old, None)?;
            self.resident.remove(i);
            // 常规 LRU 候选离开窗口时已完成停放；仅硬上限兜底淘汰仍在活跃的块时需补停放。
            if self.wildlife.is_loaded(old) {
                self.wildlife.unload(old);
            }
            self.publications.write().unwrap().remove(&old);
            self.published_drops.remove(&old);
            self.publish_dirty.remove(&old);
            self.last_in_window.remove(&old);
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
        if self.is_chunk_active(pos) {
            self.last_in_window.insert(pos, self.world.now_ms());
            self.wildlife.load(pos);
        }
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
