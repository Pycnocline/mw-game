//! 渲染器持有的那一份网格：要用时才建，装配入口经 [`GridWriter`] 写入。
use super::{Material, ShapeBox, Tracing, VoxelGrid, CELLS};
use crate::origin::Origin;
use crate::voxel::VoxelRenderer;
use crate::Renderer;
use std::sync::atomic::{AtomicU64, Ordering};
use wgpu::Queue;

static NEXT_SERIAL: AtomicU64 = AtomicU64::new(1);

/// 往网格里写材质和区块。
pub struct GridWriter<'a> {
    grid: &'a mut VoxelGrid,
    queue: &'a Queue,
    voxels: Option<&'a VoxelRenderer>,
    origin: Origin,
}

impl GridWriter<'_> {
    /// 网格的编号。换过一次就不同，旧网格里的内容要重新写。
    pub fn serial(&self) -> u64 {
        self.grid.serial
    }

    /// 换掉整张材质表：第 `i` 项对应格里的编号 `i`，贴图用区块网格那套槽位号。
    /// 要先于用到它的区块写入。
    pub fn set_materials(&mut self, materials: Vec<Material>) {
        self.set_shaped_materials(materials, Vec::new());
    }

    /// 同上，另给盒子拼成的方块用的形状，[`Material::shape`] 是 `shapes` 的下标。
    pub fn set_shaped_materials(
        &mut self,
        mut materials: Vec<Material>,
        mut shapes: Vec<Vec<ShapeBox>>,
    ) {
        if let Some(v) = self.voxels {
            let whole = materials.iter_mut().flat_map(|m| &mut m.tiles);
            let boxes = shapes.iter_mut().flatten().flat_map(|b| &mut b.tiles);
            for tile in whole.chain(boxes) {
                *tile = v.tile_layer(*tile);
            }
        }
        self.grid.set_materials(self.queue, materials, &shapes);
    }

    /// 区块加载或改动。格编码见 [`super::cell`]。
    pub fn set(&mut self, chunk: [i64; 3], cells: &[u32; CELLS]) {
        if let Some(local) = self.origin.try_chunk(chunk) {
            self.grid.set(self.queue, local, cells);
        }
    }

    /// 区块已经加载、排着队等写入。写入前射线把它当作看不清，而不是露天。
    pub fn expect(&mut self, chunk: [i64; 3]) {
        if let Some(local) = self.origin.try_chunk(chunk) {
            self.grid.expect(self.queue, local);
        }
    }

    /// 区块卸载。
    pub fn remove(&mut self, chunk: [i64; 3]) {
        if let Some(local) = self.origin.try_chunk(chunk) {
            self.grid.remove(self.queue, local);
        }
    }
}

impl Renderer {
    /// 现在有谁要读体素网格：最高档的倒影，或装着的附加通道。
    fn needs_grid(&self) -> bool {
        let traced =
            self.tracing.steps > 0 && self.voxel.as_ref().is_some_and(|v| v.caps().deferred);
        traced || self.effects.iter().any(|(_, e)| e.needs_grid())
    }

    /// 需要网格时返回写入口，没有就先建一个空的；没人要用时撤掉网格并返回 `None`。每帧调用。
    pub fn grid_writer(&mut self) -> Option<GridWriter<'_>> {
        if !self.needs_grid() {
            self.grid = None;
            return None;
        }
        let device = &self.screen.device;
        let grid = self.grid.get_or_insert_with(|| {
            // 全程序一起编号：换了渲染器也要重写，装配入口靠编号认网格。
            VoxelGrid::numbered(device, NEXT_SERIAL.fetch_add(1, Ordering::Relaxed))
        });
        Some(GridWriter {
            grid,
            queue: &self.screen.queue,
            voxels: self.voxel.as_ref(),
            origin: self.origin,
        })
    }

    /// 倒影在体素网格里找多远、多细。步数为 0 时不找，也不建网格。
    pub fn set_tracing(&mut self, tracing: Tracing) {
        self.tracing = tracing;
    }
}
