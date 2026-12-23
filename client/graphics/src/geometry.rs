use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};
use mw_scene::scene::Cube;
use mw_scene::voxel::daylight::Daylight;
use wgpu::util::DeviceExt;
use wgpu::{Buffer, BufferUsages, Device, Queue, VertexBufferLayout, VertexStepMode};

use crate::pipeline::Encoding;
use crate::Frame;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Camera {
    view: [f32; 16],
    inverse: [f32; 16],
    light: [f32; 16],
    eye_time: [f32; 4],
    lit: Lit,
}

/// 照在方块物体上的光。`sun.w` 是写颜色的方式，为 [`Lit::BY_DAY`] 时改用后三项按真实明暗着色。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Lit {
    sun: [f32; 4],
    direct: [f32; 4],
    above: [f32; 4],
    below: [f32; 4],
}

impl Lit {
    const BY_DAY: f32 = 3.;
    pub const OFFSET: u64 = std::mem::offset_of!(Camera, lit) as u64;

    /// 最高档：用和地形相同的日光月光，夜里才不会发白。
    pub fn by_day(day: &Daylight) -> Self {
        let full = |v: Vec3| v.extend(0.).to_array();
        Self {
            sun: day.main.dir.extend(Self::BY_DAY).to_array(),
            direct: full(day.main_on_average()),
            above: full(day.sky_on(Vec3::Y)),
            below: full(day.sky_on(Vec3::NEG_Y)),
        }
    }
}

/// 垂直视野（弧度）：设置里给了角度就用它（限制在 30 到 120 度），
/// 没给（0）沿用旧的按宽高比取的默认值。
pub fn fovy(fov_degrees: f32, aspect: f32) -> f32 {
    if fov_degrees > 0. {
        fov_degrees.clamp(30., 120.).to_radians()
    } else {
        2.0 * (0.87 / aspect).clamp(0.54, 0.97).atan()
    }
}

impl Camera {
    /// `view` 是绘制用的视图投影矩阵，以视点为原点。
    pub fn new(frame: &Frame<'_>, view: Mat4, encoding: Encoding) -> Self {
        let sun = Vec3::new(-0.72, 1., 0.52).normalize();
        let light = Mat4::orthographic_rh(-21., 21., -21., 21., 1., 120.)
            * Mat4::look_at_rh(sun * 60., Vec3::ZERO, Vec3::Y);
        Self {
            view: view.to_cols_array(),
            inverse: view.inverse().to_cols_array(),
            light: light.to_cols_array(),
            eye_time: frame.eye.as_vec3().extend(frame.seconds).to_array(),
            lit: Lit {
                sun: sun.extend(encoding as u8 as f32).to_array(),
                ..Lit::zeroed()
            },
        }
    }
}

impl Camera {
    /// 画水中倒影的相机：`view`（以 `eye` 为原点）、`eye` 翻到了水面另一边，和 `eye` 在 `cut` 同一边的部分不画。
    pub fn reflected(view: Mat4, eye: Vec3, seconds: f32, day: &Daylight, cut: f32) -> Self {
        let mut lit = Lit::by_day(day);
        lit.direct[3] = cut;
        Self {
            view: view.to_cols_array(),
            inverse: view.inverse().to_cols_array(),
            // 倒影里不看老场景的阴影图：区块的影子在另外的图里。
            light: Mat4::IDENTITY.to_cols_array(),
            eye_time: eye.extend(seconds).to_array(),
            lit,
        }
    }
}

pub fn cube_mesh(device: &Device) -> Buffer {
    let mut mesh = vec![];
    for axis in 0..3 {
        for sign in [1.0f32, -1.] {
            let mut n = [0f32; 3];
            n[axis] = sign;
            for k in [0, 1, 3, 0, 3, 2] {
                let mut point = n.map(|v| v * 0.5);
                point[(axis + 1) % 3] = if k & 1 == 0 { -0.5 } else { 0.5 } * sign;
                point[(axis + 2) % 3] = if k & 2 == 0 { -0.5 } else { 0.5 };
                mesh.extend(point);
                mesh.extend(n);
            }
        }
    }
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("unit cube"),
        contents: bytemuck::cast_slice(&mesh),
        usage: BufferUsages::VERTEX,
    })
}

/// 单位方块的顶点。
pub const MESH: VertexBufferLayout<'static> = VertexBufferLayout {
    array_stride: 24,
    step_mode: VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3],
};
/// 方块实例：中心、尺寸、颜色、朝向。
pub const INSTANCE: VertexBufferLayout<'static> = VertexBufferLayout {
    array_stride: 56,
    step_mode: VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![2=>Float32x3,3=>Float32x3,4=>Float32x4,5=>Float32x4],
};
pub const LAYOUTS: &[VertexBufferLayout<'static>] = &[MESH, INSTANCE];

fn pack(c: &Cube, orientation: Quat) -> [f32; 14] {
    let [x, y, z] = c.center.map(|v| v as f32);
    let [w, h, d] = c.size;
    let [_, r, g, b] = c.color.to_be_bytes();
    [
        x,
        y,
        z,
        w,
        h,
        d,
        r as f32 / 255.,
        g as f32 / 255.,
        b as f32 / 255.,
        c.glow,
        orientation.x,
        orientation.y,
        orientation.z,
        orientation.w,
    ]
}

#[derive(Default)]
pub struct Batch {
    buffer: Option<Buffer>,
    data: Vec<[f32; 14]>,
    /// 上一帧的实例缓冲和个数，只有每帧更新的批次才有。
    was: Option<(Buffer, usize)>,
}

impl Batch {
    pub fn upload(&mut self, device: &Device, queue: &Queue, cubes: &[Cube]) {
        self.write(device, queue, cubes, &[]);
    }

    pub fn upload_moving(
        &mut self,
        device: &Device,
        queue: &Queue,
        cubes: &[Cube],
        rotated: &[(Cube, Quat)],
    ) {
        self.keep_previous();
        self.write(device, queue, cubes, rotated);
    }

    /// 换了渲染原点，上一帧的实例对不上了。
    pub fn forget_previous(&mut self) {
        self.buffer = None;
        self.was = None;
    }

    /// 本帧的缓冲留作“上一帧”，原来那份换来写新数据。
    fn keep_previous(&mut self) {
        let spare = self.was.take().map(|(b, _)| b);
        if let Some(b) = std::mem::replace(&mut self.buffer, spare) {
            self.was = Some((b, self.data.len()));
        }
    }

    fn write(&mut self, device: &Device, queue: &Queue, cubes: &[Cube], rotated: &[(Cube, Quat)]) {
        self.data.clear();
        self.data
            .extend(cubes.iter().map(|c| pack(c, Quat::IDENTITY)));
        self.data.extend(rotated.iter().map(|(c, q)| pack(c, *q)));
        if self.data.is_empty() {
            return;
        }
        let bytes = bytemuck::cast_slice(&self.data);
        if self
            .buffer
            .as_ref()
            .is_none_or(|b| b.size() < bytes.len() as u64)
        {
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("voxel instances"),
                size: bytes.len().next_power_of_two() as u64,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        queue.write_buffer(self.buffer.as_ref().unwrap(), 0, bytes);
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.data.is_empty() {
            pass.set_vertex_buffer(1, self.buffer.as_ref().unwrap().slice(..));
            pass.draw(0..36, 0..self.data.len() as u32);
        }
    }

    /// 连同上一帧的实例一起画，给运动通道用。个数变了说明对不上号，这一帧不画。
    pub fn draw_moved(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some((was, _)) = self.was.as_ref().filter(|w| w.1 == self.data.len()) {
            pass.set_vertex_buffer(2, was.slice(..));
            self.draw(pass);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{fovy, Lit};
    use mw_scene::voxel::{daylight::Daylight, sky::DayCycle};

    #[test]
    fn moving_cubes_are_dark_at_night() {
        let lit = |time| {
            let lit = Lit::by_day(&Daylight::of(&DayCycle::new(time).state()));
            lit.direct[1] + lit.above[1]
        };
        assert!(lit(0.5) > 0.8, "{}", lit(0.5));
        assert!(lit(0.) < 0.03 && lit(0.) > 0.005, "{}", lit(0.));
    }

    #[test]
    fn settings_fov_sets_the_vertical_angle() {
        assert!((fovy(90., 16. / 9.) - 90f32.to_radians()).abs() < 1e-5);
        assert!((fovy(60., 16. / 9.) - 60f32.to_radians()).abs() < 1e-5);
        assert!(fovy(110., 1.) > fovy(50., 1.));
    }

    #[test]
    fn fov_is_clamped_and_zero_keeps_the_legacy_default() {
        assert!((fovy(500., 1.) - 120f32.to_radians()).abs() < 1e-5);
        assert!((fovy(1., 1.) - 30f32.to_radians()).abs() < 1e-5);
        assert!(
            (fovy(0., 16. / 9.) - 2. * (0.87f32 / (16. / 9.)).clamp(0.54, 0.97).atan()).abs()
                < 1e-5
        );
    }
}
