//! 大环网格的增量更新：哪些区块要重建，重建后空间里的哪些区块跟着换。
use crate::bend::{bend, Faces};
use crate::mirror::Mirror;
use mw_ring::RingShape;
use mw_scene::voxel::world_mesh::chunk_mesh_with;
use mw_scene::voxel::{ChunkMesh, MeshPart};
use mw_space_store::Change;
use mw_world::{BlockId, BlockPos, BlockRegistry, ChunkMesher, ChunkPos, FaceCullMesher};
use std::collections::{BTreeMap, BTreeSet};

/// 渲染器要换掉的内容。
#[derive(Debug, Default)]
pub struct Update {
    /// 新网格，区块坐标以环心为原点。
    pub meshes: Vec<ChunkMesh>,
    /// 已经没有面的区块。
    pub gone: Vec<[i32; 3]>,
}

/// 一座大环的网格。
pub struct RingMesher {
    shape: RingShape,
    mirror: Mirror,
    /// 刚改过的方块所在的平地区块，下一次就要重建。
    urgent: BTreeSet<ChunkPos>,
    /// 其余等着重建的平地区块，多半只是光照变了。
    pending: BTreeSet<ChunkPos>,
    /// 每个平地区块弯好的面，按空间里的区块分开。
    bent: BTreeMap<ChunkPos, BTreeMap<[i32; 3], Faces>>,
    /// 空间里的每个区块由哪些平地区块的面拼成。
    sources: BTreeMap<[i32; 3], BTreeSet<ChunkPos>>,
    revision: u64,
    /// 渲染器丢掉了全部网格，下一次要整座重发。
    resend: bool,
}

impl RingMesher {
    /// 抄下空间里现有的方块（[`Space::cells`](mw_space_store::Space::cells)）并算好光照，网格留给
    /// [`RingMesher::step`] 分几次做。整座环要算几百毫秒，应放到后台线程；期间的变化攒着，
    /// 完成后交给 [`RingMesher::follow`]。
    ///
    /// `hull` 是表皮底下挖不动的硬壳，须是不透明的整块方块。
    #[must_use]
    pub fn new(
        shape: RingShape,
        cells: &[(BlockPos, BlockId)],
        hull: BlockId,
        registry: &dyn BlockRegistry,
    ) -> Self {
        let mut mirror = Mirror::new(&shape, cells, hull, registry);
        Self {
            urgent: BTreeSet::new(),
            pending: mirror.settle(registry),
            shape,
            mirror,
            bent: BTreeMap::new(),
            sources: BTreeMap::new(),
            revision: 0,
            resend: false,
        }
    }

    /// 跟上方块变化，变化取自 [`Space::take_changes`](mw_space_store::Space::take_changes)，要按发生先后给全。
    pub fn follow(&mut self, changes: &[Change], registry: &dyn BlockRegistry) {
        if changes.is_empty() {
            return;
        }
        self.mirror.follow(changes, registry);
        self.pending.extend(self.mirror.settle(registry));
        for change in changes {
            for chunk in self.mirror.beside(change.pos) {
                if self.pending.remove(&chunk) {
                    self.urgent.insert(chunk);
                }
            }
        }
    }

    /// 渲染器撤下了这座环，例如换了维度。下一次 [`RingMesher::step`] 会给出全部网格，不重算。
    pub fn resend(&mut self) {
        self.resend = true;
    }

    /// 还有多少个平地区块等着重建。
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.urgent.len() + self.pending.len()
    }

    /// 重建刚改过的区块，另外再重建至多 `limit` 个平地区块。改动当场看得见，远一些的光照
    /// 晚几次跟上。`slot` 把贴图编号换成渲染器的驻留槽位。
    pub fn step(
        &mut self,
        limit: usize,
        registry: &dyn BlockRegistry,
        slot: &dyn Fn(u32) -> u16,
    ) -> Update {
        let mut touched = BTreeSet::new();
        let mut now = std::mem::take(&mut self.urgent);
        now.extend((0..limit).map_while(|_| self.pending.pop_first()));
        for chunk in now {
            let flat = FaceCullMesher.mesh(&self.mirror.world, registry, chunk);
            let bent = bend(&self.shape, &chunk_mesh_with(&flat, chunk, 0, slot));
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
        if std::mem::take(&mut self.resend) {
            touched.extend(self.sources.keys().copied());
        }
        self.gather(touched)
    }

    fn gather(&mut self, keys: BTreeSet<[i32; 3]>) -> Update {
        let mut out = Update::default();
        if !keys.is_empty() {
            self.revision += 1;
        }
        for key in keys {
            let from = self.sources.get(&key).into_iter().flatten();
            let faces: Vec<&Faces> = from
                .filter_map(|chunk| self.bent.get(chunk)?.get(&key))
                .collect();
            if faces.is_empty() {
                self.sources.remove(&key);
                out.gone.push(key);
                continue;
            }
            out.meshes.push(ChunkMesh {
                key,
                revision: self.revision,
                opaque: join(faces.iter().map(|f| &f[0])),
                translucent: join(faces.iter().map(|f| &f[1])),
                // 渲染器只给主世界的灯算影子，坐标也按主世界；环上的灯光已经在顶点里。
                lamps: Vec::new(),
            });
        }
        out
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
