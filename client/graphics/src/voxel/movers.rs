//! 倒影里会动的模型：玩家、生物、掉落物和载具每帧换姿势，不在体素网格里，
//! 这里把它们的面排成一棵包围盒树，着色器沿反射方向在树里找。
//!
//! 收两份动态网格（主画面里看得见的，和第一人称时自己的身体）和方块拼成的载具。数据每帧重建，
//! 所以倒影里的姿势和这一帧画出来的是同一份。布局见 `shaders/top/movers.wgsl`。
use super::layers::LayerTable;
use glam::Vec3;
use mw_scene::voxel::{ChunkMesh, Placement};
use std::collections::BTreeMap;
use wgpu::*;

mod quad;
mod tree;

use quad::Quad;

/// 树里最多放几个面。再多就只留离相机近的；一个人连同手里的东西是一百多个。
pub(super) const MOST: usize = 4096;
/// 离相机多远以内的面才收，格。再远的倒影只剩几个像素。
const REACH: f32 = 48.;
/// 绑定编号。打光和半透明两套布局的第 1 组都用它，着色器才能共用一份代码。
pub(super) const BINDING: u32 = 13;

/// 哪一份动态网格。
#[derive(Clone, Copy)]
pub(super) enum Which {
    Seen = 0,
    Unseen = 1,
}

/// 两套布局共用的那一项。
pub(super) fn entry() -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding: BINDING,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Buffer {
            ty: BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub(super) struct Movers {
    quads: [Vec<Quad>; 2],
    buffer: Buffer,
    /// 缓冲里现在有没有面。
    filled: bool,
}

impl Movers {
    pub fn new(device: &Device) -> Self {
        Self {
            quads: Default::default(),
            // 按最多的面数一次建好，绑定组就不用跟着换。新缓冲全是零，树是空的。
            buffer: device.create_buffer(&BufferDescriptor {
                label: Some("movers in reflections"),
                size: (tree::MOST_WORDS * std::mem::size_of::<tree::Word>()) as u64,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            filled: false,
        }
    }

    pub fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    /// 换掉一份网格里的面。`meshes` 的坐标已经减过渲染原点。
    pub fn take(&mut self, which: Which, meshes: &[ChunkMesh], layers: &LayerTable) {
        let quads = &mut self.quads[which as usize];
        quads.clear();
        quads.extend(meshes.iter().flat_map(|m| quad::of_mesh(m, layers)));
    }

    pub fn clear(&mut self) {
        self.quads.iter_mut().for_each(Vec::clear);
    }

    /// 按这一帧的相机位置挑面、排树、上传。`near` 是载具上已经挑好的面。
    fn write(&mut self, queue: &Queue, eye: Vec3, mut near: Vec<Quad>, wanted: bool) {
        if wanted {
            let all = self.quads.iter().flatten();
            near.extend(all.filter(|q| q.away(eye) < REACH * REACH));
        }
        if near.is_empty() {
            if std::mem::take(&mut self.filled) {
                queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&[[0u32; 4]]));
            }
            return;
        }
        nearest(&mut near, eye, MOST);
        let words = tree::pack(&mut near);
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&words));
        self.filled = true;
    }
}

/// 超过 `most` 个时只留离 `eye` 最近的。
fn nearest(quads: &mut Vec<Quad>, eye: Vec3, most: usize) {
    if quads.len() > most {
        quads.select_nth_unstable_by(most, |a, b| a.away(eye).total_cmp(&b.away(eye)));
        quads.truncate(most);
    }
}

/// 一个会动的格子里每个区块的面，格子坐标。
#[derive(Default)]
pub(super) struct Faces(BTreeMap<[i32; 3], Vec<Quad>>);

impl Faces {
    pub fn set(&mut self, key: [i32; 3], mesh: &ChunkMesh, layers: &LayerTable) {
        self.0.insert(key, quad::of_mesh(mesh, layers).collect());
    }

    pub fn remove(&mut self, key: &[i32; 3]) {
        self.0.remove(key);
    }

    /// 格子摆在 `place` 时离 `eye` 不远的面，加到 `out` 里。
    fn near(&self, place: &Placement, eye: Vec3, out: &mut Vec<Quad>) {
        // 区块正中到角不到 14 格。
        const CORNER: f32 = 14.;
        let (inside, to) = (place.point_in(eye), place.matrix());
        let close = self.0.iter().filter(|(key, _)| {
            let middle = Vec3::from(key.map(|k| k as f32 * 16. + 8.));
            middle.distance(inside) < REACH + CORNER
        });
        let quads = close.flat_map(|(_, quads)| quads).map(|q| q.moved(&to));
        out.extend(quads.filter(|q| q.away(eye) < REACH * REACH));
    }
}

impl super::VoxelRenderer {
    /// 这一帧的倒影里有没有会动的模型。有的话，打光结果里透明度小于 1 的像素不该信历史。
    pub(crate) fn mirrors_movers(&self) -> bool {
        self.caps().deferred && self.movers.filled
    }

    /// 备好这一帧倒影里会动的模型。`eye` 是减过渲染原点的相机位置，`traced` 是倒影找不找画面外的东西。
    pub(crate) fn prepare_movers(&mut self, eye: Vec3, traced: bool) {
        let mut riding = Vec::new();
        if traced {
            for space in self.spaces.all.values() {
                if let Some(place) = &space.place {
                    space.faces.near(place, eye, &mut riding);
                }
            }
        }
        self.movers.write(&self.queue, eye, riding, traced);
    }
}

#[cfg(test)]
mod tests;
