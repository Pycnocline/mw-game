//! 大环网格的增量更新：哪些区块要重建，重建后空间里的哪些区块跟着换。
use crate::layer::Layer;
use crate::mirror::Mirror;
use mw_ring::RingShape;
use mw_scene::voxel::ChunkMesh;
use mw_space_store::Change;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Light};
use std::collections::BTreeSet;

/// 各档几格并成一格，见 [`RingMesher::step`]。
pub const STEPS: [i32; 3] = [1, 2, 4];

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
    /// 与 [`STEPS`] 一一对应。用到哪一档才建哪一档，不用的只记下要重建什么。
    layers: [Layer; 3],
    /// 渲染器上是哪一档。
    shown: Option<usize>,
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
        let all = mirror.settle(registry);
        Self {
            layers: STEPS.map(|step| Layer::new(step, all.clone())),
            shown: None,
            shape,
            mirror,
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
        let stale = self.mirror.settle(registry);
        for layer in &mut self.layers {
            layer.pending.extend(&stale);
            for change in changes {
                for chunk in self.mirror.beside(change.pos) {
                    if layer.pending.remove(&chunk) {
                        layer.urgent.insert(chunk);
                    }
                }
            }
        }
    }

    /// 渲染器撤下了这座环，例如换了维度。下一次 [`RingMesher::step`] 会给出全部网格，不重算。
    pub fn resend(&mut self) {
        self.resend = true;
    }

    /// 环上一格有多亮，与画出来的环面同一份光照。坐标须已归到一圈以内。
    #[must_use]
    pub fn light(&self, at: BlockPos) -> Light {
        self.mirror.world.light(at)
    }

    /// 正在画的这一档还有多少个平地区块等着重建。
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.layers[self.shown.unwrap_or(0)].waiting()
    }

    /// 重建刚改过的区块，另外再重建至多 `limit` 个平地区块。改动当场看得见，远一些的光照
    /// 晚几次跟上。`slot` 把贴图编号换成渲染器的驻留槽位。
    ///
    /// `level` 是 [`STEPS`] 里的第几档。换档时先把新的一档建完，再一次整座换上，中间不会缺块。
    pub fn step(
        &mut self,
        level: usize,
        limit: usize,
        registry: &dyn BlockRegistry,
        slot: &dyn Fn(u32) -> u16,
    ) -> Update {
        let level = level.min(STEPS.len() - 1);
        let shown = *self.shown.get_or_insert(level);
        let layer = &mut self.layers[level];
        let mut touched = layer.step(limit, &self.shape, &self.mirror, registry, slot);
        let mut out = Update::default();
        if shown != level {
            if layer.waiting() > 0 {
                return self.resent(shown, out);
            }
            self.shown = Some(level);
            touched.extend(self.layers[level].keys().copied());
            let [old, new] = [shown, level].map(|l| &self.layers[l]);
            let kept: BTreeSet<_> = new.keys().collect();
            out.gone = old.keys().filter(|k| !kept.contains(k)).copied().collect();
        }
        self.gather(level, touched, &mut out);
        self.resent(level, out)
    }

    /// 渲染器要整座重发时补上全部网格。
    fn resent(&mut self, level: usize, mut out: Update) -> Update {
        if std::mem::take(&mut self.resend) {
            out = Update::default();
            let all = self.layers[level].keys().copied().collect();
            self.gather(level, all, &mut out);
        }
        out
    }

    fn gather(&mut self, level: usize, keys: BTreeSet<[i32; 3]>, out: &mut Update) {
        if !keys.is_empty() {
            self.revision += 1;
        }
        for key in keys {
            match self.layers[level].gather(key, self.revision) {
                Some(mesh) => out.meshes.push(mesh),
                None => out.gone.push(key),
            }
        }
    }
}
