//! 水面读的体素网格：光线从水池另一侧出来时，要知道哪一格还是水。
use crate::grid::VoxelGrid;
use crate::voxel::VoxelRenderer;
use wgpu::*;

/// 网格的槽位和格子，没有网格时为空。
#[derive(Clone, Default, PartialEq)]
pub(in crate::voxel) struct Cells(Option<[Buffer; 2]>);

impl Cells {
    /// 要绑的两个缓冲。没有网格时给一份小的，着色器看长度就知道没有。
    pub fn buffers(&self, device: &Device) -> [Buffer; 2] {
        self.0.clone().unwrap_or_else(|| {
            let empty = device.create_buffer(&BufferDescriptor {
                label: Some("no voxel grid"),
                size: 64,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            });
            [empty.clone(), empty]
        })
    }
}

impl VoxelRenderer {
    /// 画水之前告诉水面现在用哪一份网格。换了的话，下一步备料时会重建绑定组。
    pub(crate) fn water_grid(&mut self, grid: Option<&VoxelGrid>) {
        self.water.cells = Cells(grid.map(|g| [g.slots().clone(), g.cells().clone()]));
    }
}
