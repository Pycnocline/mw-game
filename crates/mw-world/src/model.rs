//! 整体模型层：把成形结构的一批方块当作一块整体蒙皮来画。
//!
//! 宿主（单机的游戏循环或联机客户端）按结构登记“哪些格属于一个整体”，网格生成时这些格
//! 不再逐格出面，而是在区块里按面合并成最大的矩形板，板上的贴图可以拉伸铺满整块（[`Fit::Stretch`]，
//! 整块板只有一张贴图，没有逐格接缝），也可以仍按格平铺（[`Fit::Tile`]，合并但外观不变）。
//! 光照与遮蔽照旧按格取，所以接缝处的明暗与逐格画法一致。只有不透明的整格方块参与蒙皮，
//! 其余方块（控制器、端口、玻璃等）照常逐格画，登记时不用挑。
//!
//! 本模块只产生顶点数据：[`ModelMesher`] 包住任意 [`ChunkMesher`]，没有登记任何格时原样转交。
//! 登记或撤销会改变若干区块的画法，[`ModelLayer::set`] 与 [`ModelLayer::remove`] 返回这些区块，
//! 调用方负责让它们重建网格。

use crate::block::BlockRegistry;
use crate::coords::{BlockPos, ChunkPos, Face};
use crate::face::{emit_quad, FaceInfo, Sampler};
use crate::finish::MeshDetail;
use crate::mesh::{ChunkMesh, ChunkMesher, MeshData};
use crate::model_ghost::GhostRegistry;
use crate::world::BlockAccess;
use crate::world::Light;
use crate::BlockId;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

/// 板上贴图的铺法。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// 合并成板，贴图仍按格平铺。
    #[default]
    Tile,
    /// 合并成板，贴图拉伸铺满整块板。需要专门画给整板的贴图。
    Stretch,
    /// 合并成板，四周是固定宽度的边框，中间拉伸（见 `model_frame`）。贴图外圈要画出边框。
    Frame,
}

#[derive(Default)]
pub(crate) struct ModelSet {
    pub(crate) by_chunk: BTreeMap<ChunkPos, BTreeSet<BlockPos>>,
    pub(crate) owners: BTreeMap<u64, Vec<BlockPos>>,
}

impl ModelSet {
    fn hides(&self, pos: BlockPos) -> bool {
        self.by_chunk
            .get(&pos.chunk())
            .is_some_and(|s| s.contains(&pos))
    }

    fn near(&self, chunk: ChunkPos) -> bool {
        self.by_chunk.contains_key(&chunk)
            || chunk
                .neighbors26()
                .iter()
                .any(|c| self.by_chunk.contains_key(c))
    }

    pub(crate) fn drop_owner(&mut self, owner: u64) -> BTreeSet<ChunkPos> {
        let mut touched = BTreeSet::new();
        for pos in self.owners.remove(&owner).unwrap_or_default() {
            let c = pos.chunk();
            touched.insert(c);
            if let Some(s) = self.by_chunk.get_mut(&c) {
                s.remove(&pos);
                if s.is_empty() {
                    self.by_chunk.remove(&c);
                }
            }
        }
        touched
    }
}

/// 整体模型的登记处，可克隆共享：网格线程读，游戏循环写。
#[derive(Clone, Default)]
pub struct ModelLayer {
    pub(crate) set: Arc<RwLock<ModelSet>>,
    fit: Fit,
    plates: Option<Arc<BTreeMap<BlockId, (BlockId, Fit)>>>,
}

impl ModelLayer {
    pub fn new(fit: Fit) -> Self {
        Self {
            set: Default::default(),
            fit,
            plates: None,
        }
    }

    /// 只让表里的方块参与蒙皮，板上用表里对应方块的贴图（专给整板画的外观）和各自的贴图铺法；
    /// 不在表里的方块（控制器、端口等）照常逐格画。不调用时所有不透明整格方块都参与，贴图用自己的，铺法用 `new` 给的。
    pub fn with_plates(mut self, plates: BTreeMap<BlockId, (BlockId, Fit)>) -> Self {
        self.plates = Some(Arc::new(plates));
        self
    }

    fn skinnable(&self, r: &dyn BlockRegistry, id: BlockId) -> bool {
        skinnable(r, id) && self.plates.as_ref().is_none_or(|p| p.contains_key(&id))
    }

    /// 登记（或替换）`owner` 的整体：`cells` 里的不透明整格方块改按整板画。
    /// 返回画法变了、需要重建网格的区块：新旧格所在区块及其相邻区块。
    pub fn set(&self, owner: u64, cells: &[BlockPos]) -> Vec<ChunkPos> {
        let mut g = self.set.write().unwrap_or_else(|e| e.into_inner());
        let mut touched = g.drop_owner(owner);
        for &pos in cells {
            touched.insert(pos.chunk());
            g.by_chunk.entry(pos.chunk()).or_default().insert(pos);
        }
        g.owners.insert(owner, cells.to_vec());
        spread(touched)
    }

    /// 撤销 `owner` 的整体，返回要重建网格的区块。
    pub fn remove(&self, owner: u64) -> Vec<ChunkPos> {
        let mut g = self.set.write().unwrap_or_else(|e| e.into_inner());
        spread(g.drop_owner(owner))
    }
}

fn spread(chunks: BTreeSet<ChunkPos>) -> Vec<ChunkPos> {
    let mut all = chunks.clone();
    for c in chunks {
        all.extend(c.neighbors26());
    }
    all.into_iter().collect()
}

/// 包住另一个网格生成器：登记过的整体先从逐格网格里拿掉，再补上合并的整板。
pub struct ModelMesher {
    inner: Arc<dyn ChunkMesher + Send + Sync>,
    layer: ModelLayer,
}

impl ModelMesher {
    pub fn new(inner: Arc<dyn ChunkMesher + Send + Sync>, layer: ModelLayer) -> Self {
        Self { inner, layer }
    }
}

/// 登记格读作这个编号：不出面，但像不透明方块一样遮住邻格的面，也就不会在板后面多画一层。
pub(crate) const GHOST: BlockId = BlockId(u32::MAX);

/// 把登记的整格方块读作 [`GHOST`]，逐格网格就不会为它们出面。
struct Hollow<'a> {
    inner: &'a dyn BlockAccess,
    registry: &'a dyn BlockRegistry,
    set: &'a ModelSet,
    layer: &'a ModelLayer,
}

impl BlockAccess for Hollow<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        let b = self.inner.block(pos)?;
        Some(
            if self.set.hides(pos) && self.layer.skinnable(self.registry, b) {
                GHOST
            } else {
                b
            },
        )
    }

    fn light(&self, pos: BlockPos) -> Light {
        self.inner.light(pos)
    }
}

fn skinnable(r: &dyn BlockRegistry, id: BlockId) -> bool {
    r.is_visible(id)
        && r.is_opaque(id)
        && !r.is_translucent(id)
        && !r.is_partial(id)
        && r.fluid(id).is_none()
}

impl ChunkMesher for ModelMesher {
    fn mesh_detail(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
        detail: MeshDetail,
    ) -> ChunkMesh {
        let set = self.layer.set.read().unwrap_or_else(|e| e.into_inner());
        if !set.near(chunk) {
            return self.inner.mesh_detail(world, registry, chunk, detail);
        }
        let (inner, layer, set) = (world, &self.layer, &*set);
        let hollow = Hollow {
            inner,
            registry,
            set,
            layer,
        };
        let ghost = GhostRegistry(registry);
        let mut out = self.inner.mesh_detail(&hollow, &ghost, chunk, detail);
        if let Some(cells) = set.by_chunk.get(&chunk) {
            skin(world, registry, chunk, cells, &self.layer, &mut out.opaque);
        }
        out
    }
}

/// 一块板的面属性，键是（面下标，层，板内行）。
type Plates = BTreeMap<(usize, i32, i32), BTreeMap<i32, (FaceInfo, Fit)>>;

fn skin(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    chunk: ChunkPos,
    cells: &BTreeSet<BlockPos>,
    layer: &ModelLayer,
    out: &mut MeshData,
) {
    let s = Sampler::new(world, registry, chunk);
    let origin = chunk.origin();
    let mut plates = Plates::new();
    for &pos in cells {
        let id = s.block(pos);
        if !layer.skinnable(registry, id) {
            continue;
        }
        let (look, fit) = layer
            .plates
            .as_ref()
            .and_then(|p| p.get(&id))
            .copied()
            .unwrap_or((id, layer.fit));
        let at = [pos.x - origin.x, pos.y - origin.y, pos.z - origin.z];
        for (fi, face) in Face::ALL.into_iter().enumerate() {
            let Some(info) = s.face_info_for(pos, look, face) else {
                continue;
            };
            let (an, au, av) = axes(face);
            plates
                .entry((fi, at[an], at[av]))
                .or_default()
                .insert(at[au], (info, fit));
        }
    }
    emit_plates(plates, out);
}

fn axes(face: Face) -> (usize, usize, usize) {
    let (n, u, v) = face.axes();
    let axis = |d: [i32; 3]| d.iter().position(|&c| c != 0).unwrap();
    (axis(n), axis(u), axis(v))
}

/// 同一层里先沿 u 再沿 v 合并属性相同且四角一致的格，每块板发一个四边形。
fn emit_plates(mut plates: Plates, out: &mut MeshData) {
    let keys: Vec<_> = plates.keys().copied().collect();
    for (fi, layer, j) in keys {
        let face = Face::ALL[fi];
        let (an, au, av) = axes(face);
        while let Some((&i, &(info, fit))) =
            plates.get(&(fi, layer, j)).and_then(|r| r.iter().next())
        {
            let uniform = info.uniform();
            let (mut w, mut h) = (1, 1);
            let has = |plates: &Plates, row: i32, col: i32| {
                plates.get(&(fi, layer, row)).and_then(|r| r.get(&col)) == Some(&(info, fit))
            };
            while uniform && has(&plates, j, i + w) {
                w += 1;
            }
            while uniform && (0..w).all(|k| has(&plates, j + h, i + k)) {
                h += 1;
            }
            for row in j..j + h {
                if let Some(r) = plates.get_mut(&(fi, layer, row)) {
                    (i..i + w).for_each(|c| {
                        r.remove(&c);
                    });
                }
            }
            let mut c = [0i32; 3];
            (c[an], c[au], c[av]) = (layer, i, j);
            if fit == Fit::Frame {
                crate::model_frame::emit_frame(out, c, face, &info, w, h);
                continue;
            }
            let first = out.vertices.len();
            emit_quad(out, c, face, &info, w, h);
            if fit == Fit::Stretch {
                for v in &mut out.vertices[first..] {
                    v.uv = [v.uv[0] / w as f32, v.uv[1] / h as f32];
                }
            }
        }
    }
}
