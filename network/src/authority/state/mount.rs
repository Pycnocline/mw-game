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
        let result = if self.work.needed(&st.grants) {
            self.loaded.and_then(|chunk| st.install(pos, chunk))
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
