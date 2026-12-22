//! 会动的方块格子：每个格子有自己的区块表和一份摆放，方块不动，只换摆放。
//!
//! 选区块时把相机和太阳换到格子坐标里，剔除、远近排序、按朝向取舍都和静止世界用同一套代码；
//! 着色器再按第 2 组的摆放把顶点和法线换回世界。所以转动时不重建、不重传任何网格，
//! 没有会动的格子时静止世界的步骤一步不多。
//!
//! 目前的限制：半透明方块按格子整体从远到近画在静止世界的之后，水面后方的玻璃会叠错先后；
//! 不参与两遍剔除。
use super::batch::{self, BatchPlan};
use super::chunk_table::{ChunkTable, Sheets};
use super::gpu_buf::{self, GrowBuffer};
use super::select::{Change, Selection};
use super::shadow_layer::Casters;
use super::{indirect_buffer, ORIGIN_BYTES};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use mw_scene::voxel::{Bounds, Placement, RingBend, SpaceId};
use std::collections::BTreeMap;
use wgpu::*;

mod api;
mod shadow;

use shadow::MovingShadows;
pub use shadow::ShadowPace;

/// 新格子的缓冲先按这么多个区块备，小载具不必占一大块。
const FIRST_CHUNKS: u64 = 16;

/// 外接球半径超过它的格子不当载具，格。
const LARGEST_CABIN: f32 = 64.;

/// 摆放在原点缓冲那一组里的绑定编号，着色器里写死同一个数。
pub(super) const PLACE_BINDING: u32 = 7;

/// [`PLACE_BINDING`] 的内容，布局与 `surface.wgsl`、`motion.wgsl` 的 `Space` 一致。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Place {
    now: [f32; 16],
    was: [f32; 16],
    /// 大环的半径、甲板半宽、几倍远才融进天色（1 或 [`RingBend::CLEAR`]），最后补零；不是环时全为零。
    ring: [f32; 4],
}

impl Place {
    fn new(now: &Placement, was: &Placement, ring: Option<RingBend>) -> Self {
        Self {
            now: now.matrix().to_cols_array(),
            was: was.matrix().to_cols_array(),
            ring: ring.map_or([0.; 4], |r| {
                [
                    r.radius,
                    r.deck_half,
                    if r.lofty { RingBend::CLEAR } else { 1. },
                    0.,
                ]
            }),
        }
    }
}

/// 一份摆放的缓冲，先按不动写好。
pub(super) fn place_buffer(device: &Device, queue: &Queue) -> Buffer {
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("space place"),
        size: std::mem::size_of::<Place>() as u64,
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let rest = Place::new(&Placement::REST, &Placement::REST, None);
    queue.write_buffer(&buffer, 0, bytemuck::bytes_of(&rest));
    buffer
}

pub(super) struct Space {
    pub table: ChunkTable,
    /// 还没摆放过、或藏起来的格子不画。
    pub place: Option<Placement>,
    /// 弯成大环的格子才有。
    ring: Option<RingBend>,
    /// 上一帧画在哪；刚出现或刚断开时没有。
    was: Option<Placement>,
    /// 有网格的范围和它对应的槽位版本。
    bounds: (u64, Option<Bounds>),
    selection: Selection,
    /// 近处、远处两张阴影图各自的投射体。
    pub casters: [Casters; 2],
    origins: GrowBuffer,
    place_buffer: Buffer,
    /// 缓冲里现在写着的摆放。
    written: Option<[Placement; 2]>,
    pub group: BindGroup,
    /// 画水和补画玻璃用的两组，见 `water.rs`；原点缓冲或场景贴图换新后重建。
    pub water: Option<[BindGroup; 2]>,
    /// 画冰和玻璃用的两组，见 `clear.rs`，重建的时机同上。
    pub clear: Option<[BindGroup; 2]>,
    /// 不透明、半透明的间接参数。
    indirect: Option<[GrowBuffer; 2]>,
}

impl Space {
    fn new(device: &Device, queue: &Queue, layout: &BindGroupLayout, mdi: bool) -> Self {
        let usage = BufferUsages::STORAGE | BufferUsages::COPY_DST;
        let bytes = ORIGIN_BYTES * FIRST_CHUNKS;
        let origins = GrowBuffer::new(device, "space origins", bytes, usage);
        let place_buffer = place_buffer(device, queue);
        let args = |label| indirect_buffer(device, label, FIRST_CHUNKS);
        Self {
            table: ChunkTable::default(),
            place: None,
            ring: None,
            was: None,
            bounds: (0, None),
            selection: Selection::default(),
            casters: [(); 2].map(|()| Casters::new(mdi.then(|| args("space shadow indirect")))),
            group: gpu_buf::origin_bind_group(device, layout, origins.buffer(), &place_buffer),
            water: None,
            clear: None,
            origins,
            place_buffer,
            written: None,
            indirect: mdi
                .then(|| ["space opaque indirect", "space translucent indirect"].map(args)),
        }
    }

    /// 换渲染原点：摆放的位置跟着挪。
    pub fn shift(&mut self, by: glam::DVec3) {
        for place in [&mut self.place, &mut self.was].into_iter().flatten() {
            place.at -= by;
        }
        self.written = None;
    }

    /// 有网格的范围，格子坐标。
    pub fn bounds(&self) -> Option<Bounds> {
        self.bounds.1
    }

    /// 离世界里的一点多远；没摆放或没有区块时是 `None`。
    pub fn distance(&self, p: Vec3) -> Option<f32> {
        Some(self.bounds()?.distance(self.place?.point_in(p)))
    }

    /// 写好这一帧的摆放，选出看得见的区块。
    fn prepare(
        &mut self,
        device: &Device,
        queue: &Queue,
        layout: &BindGroupLayout,
        view_proj: Mat4,
        eye: Vec3,
    ) {
        let Some(place) = self.place else { return };
        let was = self.was.unwrap_or(place);
        if self.written != Some([place, was]) {
            let bytes = Place::new(&place, &was, self.ring);
            queue.write_buffer(&self.place_buffer, 0, bytemuck::bytes_of(&bytes));
            self.written = Some([place, was]);
        }
        if self.bounds.0 != self.table.layout() {
            self.bounds = (self.table.layout(), Bounds::of_chunks(self.table.keys()));
        }
        let mut grown = false;
        for slots in self.table.take_dirty() {
            let all = bytemuck::cast_slice(self.table.origins());
            let bytes = ORIGIN_BYTES as usize;
            let range = slots.start * bytes..slots.end * bytes;
            grown |= self.origins.write_range(device, queue, all, range);
        }
        if grown {
            let origins = self.origins.buffer();
            self.group = gpu_buf::origin_bind_group(device, layout, origins, &self.place_buffer);
            self.water = None;
            self.clear = None;
        }
        let local = view_proj * place.matrix();
        let change = self
            .selection
            .update(&self.table, local, place.point_in(eye), |_| {});
        if let Some(args) = self.indirect.as_mut().filter(|_| change == Change::Rebuilt) {
            for (args, plan) in args
                .iter_mut()
                .zip([&self.selection.opaque, &self.selection.translucent])
            {
                args.write_bytes(device, queue, bytemuck::cast_slice(&plan.cmds));
            }
        }
    }

    /// 着色器取顶点要的两份缓冲：区块原点和摆放。
    pub fn buffers(&self) -> [&Buffer; 2] {
        [self.origins.buffer(), &self.place_buffer]
    }

    fn record(&self, pass: &mut RenderPass<'_>, arena: &super::Arena, which: usize) {
        let plan: &BatchPlan = [&self.selection.opaque, &self.selection.translucent][which];
        let args = self.indirect.as_ref().map(|a| a[which].buffer());
        batch::record_plan(pass, arena, plan, args);
    }
}

/// 全部会动的格子。
pub(super) struct Spaces {
    pub all: BTreeMap<SpaceId, Space>,
    /// 静止世界用的摆放，恒为不动。
    pub rest: Buffer,
    /// 由远到近，半透明按这个顺序画。
    order: Vec<SpaceId>,
    pub shadows: MovingShadows,
}

impl Spaces {
    pub fn new(rest: Buffer) -> Self {
        Self {
            all: BTreeMap::new(),
            rest,
            order: Vec::new(),
            shadows: MovingShadows::default(),
        }
    }

    pub fn prepare(
        &mut self,
        device: &Device,
        queue: &Queue,
        layout: &BindGroupLayout,
        view_proj: Mat4,
        eye: Vec3,
    ) {
        if self.all.is_empty() {
            self.order.clear();
            return;
        }
        let mut order = Vec::with_capacity(self.all.len());
        for (id, space) in &mut self.all {
            space.prepare(device, queue, layout, view_proj, eye);
            order.extend(space.distance(eye).map(|d| (d, *id)));
        }
        order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        self.order.clear();
        self.order.extend(order.into_iter().map(|(_, id)| id));
    }

    /// 离镜头最近的载具占的范围，它里面没有云：世界到以范围正中为原点的格子坐标，和半边长。
    /// 大环和整座会动的建筑太大，里面本来就该有云，不算。
    pub fn cabin(&self) -> Option<(Mat4, Vec3)> {
        let small = |s: &&Space| {
            s.ring.is_none() && s.bounds().is_some_and(|b| b.radius() <= LARGEST_CABIN)
        };
        let spaces = self.order.iter().rev().filter_map(|id| self.all.get(id));
        let space = spaces.filter(|s| s.place.is_some()).find(small)?;
        let (place, bounds) = (space.place?, space.bounds()?);
        let to_centre = Mat4::from_translation(-bounds.centre());
        let half = (bounds.max - bounds.min) * 0.5;
        Some((to_centre * place.matrix().inverse(), half))
    }

    /// 看得见的格子，由远到近。
    fn visible(&self) -> impl DoubleEndedIterator<Item = &Space> {
        let spaces = self.order.iter().filter_map(|id| self.all.get(id));
        spaces.filter(|s| s.selection.len() > 0)
    }

    /// 看得见的格子里有哪些半透明方块。
    pub fn sheets(&self) -> Sheets {
        self.visible().fold(Sheets::default(), |seen, s| {
            seen.or(s.selection.sheets(&s.table))
        })
    }

    /// 这一帧有没有半透明方块要画。
    pub fn any_clear(&self) -> bool {
        self.visible()
            .any(|s| !s.selection.translucent.cmds.is_empty())
    }

    /// 看得见的区块数和绘制调用数。
    pub fn counts(&self) -> [usize; 2] {
        self.visible().fold([0; 2], |[chunks, calls], s| {
            let mdi = s.indirect.is_some();
            let more = s.selection.opaque.draw_calls(mdi) + s.selection.translucent.draw_calls(mdi);
            [chunks + s.selection.len(), calls + more]
        })
    }

    /// 这一帧画完了：现在的摆放就是下一帧的“上一帧”。
    pub fn finish_frame(&mut self) {
        for space in self.all.values_mut() {
            space.was = space.place;
        }
    }
}
