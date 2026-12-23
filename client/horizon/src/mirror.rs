//! 水中倒影里的远景：换上翻到水面底下的相机，用同一条管线再画一遍。
use crate::pipeline::Uniforms;
use crate::{Horizon, Target};
use glam::{Mat4, Vec3};
use mw_graphics::effect::MirrorView;
use wgpu::*;

/// 各张倒影的全局量缓冲和本帧的绑定组，按倒影编号排。
#[derive(Default)]
pub(crate) struct Mirrors {
    each: Vec<(Buffer, Option<BindGroup>)>,
}

impl Mirrors {
    pub(crate) fn group(&self, index: usize) -> Option<&BindGroup> {
        self.each.get(index)?.1.as_ref()
    }
}

/// 换上倒影的相机，光照和地形不变。
fn seen_from(now: &Uniforms, view: &MirrorView) -> Uniforms {
    let mut out = *now;
    out.inv_eye_proj = view.eye_proj.inverse().to_cols_array_2d();
    out.eye_proj = view.eye_proj.to_cols_array_2d();
    out.eye = view.eye.extend(now.eye[3]).to_array();
    out.sky_up[3] = view.size[0] as f32;
    out.sky_side[3] = view.size[1] as f32;
    out.main_light[3] = view.surface;
    out
}

/// 这张倒影里有没有可能看到远景：只有水平线以上、最高的山头以下那一条要追踪。
/// 低头看水时那一条在画面外，整遍不用画。按画面外接的圆锥算，宁可多画。
fn may_show(frame: &Uniforms) -> bool {
    let through = Mat4::from_cols_array_2d(&frame.inv_eye_proj);
    let ray = |x: f32, y: f32| through.project_point3(Vec3::new(x, y, 0.5)).normalize();
    let middle = ray(0., 0.);
    let spread = [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)]
        .map(|(x, y)| middle.angle_between(ray(x, y)))
        .into_iter()
        .fold(0., f32::max);
    let tilt = middle.y.clamp(-1., 1.).asin();
    let [_, eye, _, near] = frame.eye;
    let highest = (frame.field[3] - eye).max(0.).atan2(near);
    tilt + spread > 0. && tilt - spread < highest
}

impl Horizon {
    /// 备好这几张倒影。主画面这一帧没有远景时也没有倒影。
    pub(crate) fn mirror_all(
        &mut self,
        device: &Device,
        queue: &Queue,
        views: &[MirrorView],
    ) -> bool {
        self.mirrors.each.iter_mut().for_each(|m| m.1 = None);
        let Some(p) = self.pipeline.as_ref().filter(|_| self.ready.is_some()) else {
            return false;
        };
        for view in views {
            while self.mirrors.each.len() <= view.index {
                let buffer = device.create_buffer(&BufferDescriptor {
                    label: Some("horizon mirrored"),
                    size: std::mem::size_of::<Uniforms>() as u64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.mirrors.each.push((buffer, None));
            }
            let buffer = &self.mirrors.each[view.index].0;
            let uniforms = seen_from(&self.now, view);
            if !may_show(&uniforms) {
                continue;
            }
            queue.write_buffer(buffer, 0, bytemuck::bytes_of(&uniforms));
            let group = self.group(device, p, buffer, Target::Scene);
            self.mirrors.each[view.index].1 = Some(group);
        }
        self.mirrors.each.iter().any(|m| m.1.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytemuck::Zeroable;

    /// 在水下 `eye` 高处仰着 `tilt` 度看，最高的山头高 300。
    fn seen(eye: f32, tilt: f32) -> bool {
        let forward = Vec3::new(0., tilt.to_radians().sin(), -tilt.to_radians().cos());
        let up = Vec3::new(0., forward.z.abs(), forward.y);
        let proj = Mat4::perspective_rh(70f32.to_radians(), 1.6, 0.05, 4000.);
        let back = (proj * Mat4::look_to_rh(Vec3::ZERO, forward, up)).inverse();
        may_show(&Uniforms {
            inv_eye_proj: back.to_cols_array_2d(),
            eye: [0., eye, 0., 200.],
            field: [0., 0., 0., 300.],
            ..Uniforms::zeroed()
        })
    }

    #[test]
    fn looking_steeply_down_at_the_water_skips_the_far_hills() {
        assert!(seen(50., 0.) && seen(50., 40.), "平视水面");
        assert!(seen(50., 80.), "山头仰角 51 度，画面下沿还够得到");
        assert!(!seen(280., 80.), "山头只高一点，低头看水");
        assert!(!seen(50., -80.), "朝下看");
    }
}
