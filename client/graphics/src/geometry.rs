use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};
use mw_scene::scene::Cube;
use wgpu::util::DeviceExt;
use wgpu::{Buffer, BufferUsages, Device, Queue, VertexBufferLayout, VertexStepMode};

use crate::Frame;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Camera {
    view: [f32; 16],
    inverse: [f32; 16],
    light: [f32; 16],
    eye_time: [f32; 4],
    sun: [f32; 4],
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
    pub fn view_proj(frame: &Frame<'_>, size: [u32; 2]) -> Mat4 {
        let aspect = size[0] as f32 / size[1] as f32;
        let fovy = fovy(frame.fov, aspect);
        let far = if frame.far > 0. { frame.far } else { 220. };
        Mat4::perspective_rh(fovy, aspect, 0.035, far)
            * Mat4::look_to_rh(frame.eye, frame.forward, Vec3::Y)
    }

    pub fn new(frame: &Frame<'_>, size: [u32; 2], srgb: bool) -> Self {
        let view = Self::view_proj(frame, size);
        let sun = Vec3::new(-0.72, 1., 0.52).normalize();
        let light = Mat4::orthographic_rh(-21., 21., -21., 21., 1., 120.)
            * Mat4::look_at_rh(sun * 60., Vec3::ZERO, Vec3::Y);
        Self {
            view: view.to_cols_array(),
            inverse: view.inverse().to_cols_array(),
            light: light.to_cols_array(),
            eye_time: frame.eye.extend(frame.seconds).to_array(),
            sun: sun.extend(u8::from(srgb) as f32).to_array(),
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

pub const LAYOUTS: &[VertexBufferLayout<'static>] = &[
    VertexBufferLayout {
        array_stride: 24,
        step_mode: VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3],
    },
    VertexBufferLayout {
        array_stride: 56,
        step_mode: VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![2=>Float32x3,3=>Float32x3,4=>Float32x4,5=>Float32x4],
    },
];

fn pack(c: &Cube, orientation: Quat) -> [f32; 14] {
    let [x, y, z] = c.center;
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
}

impl Batch {
    pub fn upload(&mut self, device: &Device, queue: &Queue, cubes: &[Cube]) {
        self.upload_moving(device, queue, cubes, &[]);
    }

    pub fn upload_moving(
        &mut self,
        device: &Device,
        queue: &Queue,
        cubes: &[Cube],
        rotated: &[(Cube, Quat)],
    ) {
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

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.data.is_empty() {
            pass.set_vertex_buffer(1, self.buffer.as_ref().unwrap().slice(..));
            pass.draw(0..36, 0..self.data.len() as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fovy;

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
