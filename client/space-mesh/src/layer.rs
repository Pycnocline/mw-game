//! 大环某一档精细程度的网格：弯好的面，以及等着重建的平地区块。
use crate::bend::{bend, split, Faces};
use crate::mirror::Mirror;
use mw_ring::RingShape;
use mw_scene::voxel::world_mesh::chunk_mesh_with;
use mw_scene::voxel::{ChunkMesh, MeshPart};
use mw_world::{BlockRegistry, ChunkMesher, ChunkPos, FaceCullMesher, LodMesher};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct Layer {
    /// 几格并成一格，1 为原样。
    step: i32,
    /// 刚改过的方块所在的平地区块，下一次就要重建。
    pub urgent: BTreeSet<ChunkPos>,
    /// 其余等着重建的平地区块，多半只是光照变了。
    pub pending: BTreeSet<ChunkPos>,
    /// 每个平地区块弯好的面，按空间里的区块分开。
    bent: BTreeMap<ChunkPos, BTreeMap<[i32; 3], Faces>>,
    /// 空间里的每个区块由哪些平地区块的面拼成。
    sources: BTreeMap<[i32; 3], BTreeSet<ChunkPos>>,
}

impl Layer {
    pub fn new(step: i32, pending: BTreeSet<ChunkPos>) -> Self {
        Self {
            step,
            urgent: BTreeSet::new(),
            pending,
            bent: BTreeMap::new(),
            sources: BTreeMap::new(),
        }
    }

    /// 有面的空间区块。
    pub fn keys(&self) -> impl Iterator<Item = &[i32; 3]> {
        self.sources.keys()
    }

    pub fn waiting(&self) -> usize {
        self.urgent.len() + self.pending.len()
    }

    /// 重建刚改过的，另外再重建至多 `limit` 个。返回要重新拼的空间区块。
    pub fn step(
        &mut self,
        limit: usize,
        shape: &RingShape,
        mirror: &Mirror,
        registry: &dyn BlockRegistry,
        slot: &dyn Fn(u32) -> u16,
    ) -> BTreeSet<[i32; 3]> {
        let mut touched = BTreeSet::new();
        let mut now = std::mem::take(&mut self.urgent);
        now.extend((0..limit).map_while(|_| self.pending.pop_first()));
        for chunk in now {
            let flat = if self.step == 1 {
                FaceCullMesher.mesh(&mirror.world, registry, chunk)
            } else {
                LodMesher::new(self.step).mesh(&mirror.world, registry, chunk)
            };
            let mut flat = chunk_mesh_with(&flat, chunk, 0, slot);
            if self.step > 1 {
                // 合并后的大面要切开才弯得过去。
                flat.opaque = split(&flat.opaque);
                flat.translucent = split(&flat.translucent);
            }
            let bent = bend(shape, &flat);
            let old = self.bent.remove(&chunk).unwrap_or_default();
            for key in old.keys().filter(|k| !bent.contains_key(*k)) {
                if let Some(from) = self.sources.get_mut(key) {
                    from.remove(&chunk);
                }
            }
            for key in bent.keys() {
                self.sources.entry(*key).or_default().insert(chunk);
            }
            touched.extend(old.into_keys().chain(bent.keys().copied()));
            self.bent.insert(chunk, bent);
        }
        touched
    }

    /// 拼出空间里的一个区块；已经没有面时返回 `None`。
    pub fn gather(&mut self, key: [i32; 3], revision: u64) -> Option<ChunkMesh> {
        let from = self.sources.get(&key).into_iter().flatten();
        let faces: Vec<&Faces> = from
            .filter_map(|chunk| self.bent.get(chunk)?.get(&key))
            .collect();
        if faces.is_empty() {
            self.sources.remove(&key);
            return None;
        }
        Some(ChunkMesh {
            key: key.map(i64::from),
            revision,
            opaque: join(faces.iter().map(|f| &f[0])),
            translucent: join(faces.iter().map(|f| &f[1])),
            // 渲染器只给主世界的灯算影子，坐标也按主世界；环上的灯光已经在顶点里。
            lamps: Vec::new(),
        })
    }
}

fn join<'a>(parts: impl Iterator<Item = &'a MeshPart>) -> MeshPart {
    let mut out = MeshPart::default();
    for part in parts {
        let base = out.vertices.len() as u32;
        out.vertices.extend_from_slice(&part.vertices);
        out.indices.extend(part.indices.iter().map(|i| base + i));
    }
    out
}
