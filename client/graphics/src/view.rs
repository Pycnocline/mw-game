//! 相机与帧间历史：不抖动的矩阵、带子像素抖动的绘制矩阵，以及从本帧像素找到上一帧位置的矩阵。
//! 重投影在 `f64` 里以相机为原点计算，离世界原点很远时也不丢精度。
use crate::{geometry::fovy, Frame};
use bytemuck::{Pod, Zeroable};
use glam::{DMat4, DVec3, Mat4, Vec2, Vec3};
use mw_scene::voxel::Frustum;

/// 近裁剪面，方块。
pub const NEAR: f32 = 0.035;
/// 没给远裁剪面时的默认值，方块。
pub const FAR: f32 = 220.;
/// 最高档的远裁剪面，方块：远景画在加载范围之外，也要写深度。
pub const DISTANT: f32 = 4000.;
/// 一帧里视点移动超过这么远就当作传送，丢掉历史。
const JUMP: f64 = 8.;

/// 一帧的镜头参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub eye: DVec3,
    pub forward: Vec3,
    /// 镜头的上方，不必与 `forward` 垂直。
    pub up: Vec3,
    /// 垂直视野，弧度。
    pub fovy: f32,
    pub aspect: f32,
    pub far: f32,
    /// 画面的时间，秒；草叶按它摆动。
    pub seconds: f32,
}

impl crate::Renderer {
    /// 画 `frame` 时看得见的范围，宿主用来提前剔除。
    pub fn frustum(&self, frame: &Frame<'_>) -> Frustum {
        // 宿主拿它裁世界坐标里的东西，所以不减渲染原点。
        let lens = Lens::new(frame, self.stage.targets.render);
        Frustum::from_view_proj(lens.view_proj())
    }
}

impl Lens {
    /// `size` 是窗口尺寸：低分辨率绘制时宽高比也以窗口为准。
    pub fn new(frame: &Frame<'_>, size: [u32; 2]) -> Self {
        let aspect = size[0] as f32 / size[1] as f32;
        Self {
            eye: frame.eye,
            forward: frame.forward,
            up: frame.up,
            fovy: fovy(frame.fov, aspect),
            aspect,
            far: if frame.far > 0. { frame.far } else { FAR },
            seconds: frame.seconds,
        }
    }

    pub fn view_proj(&self) -> Mat4 {
        (DMat4::perspective_rh(
            self.fovy.into(),
            self.aspect.into(),
            NEAR.into(),
            self.far.into(),
        ) * DMat4::look_to_rh(self.eye, self.forward.into(), self.up.into()))
        .as_mat4()
    }

    /// 各像素的视线。`shift` 是抖动，裁剪坐标。
    pub fn rays(&self, shift: Vec2) -> Rays {
        let up = (self.fovy * 0.5).tan();
        let size = Vec2::new(up * self.aspect, up);
        // 列依次是相机的右、上、后。
        let turn = Mat4::look_to_rh(Vec3::ZERO, self.forward, self.up).inverse();
        let at = |ndc: Vec2| {
            let p = (ndc - shift) * size;
            turn.transform_vector3(p.extend(-1.))
        };
        let corner = at(Vec2::new(-1., 1.));
        let flat = |v: Vec3| v.extend(0.).to_array();
        Rays {
            corner: flat(corner),
            right: flat(at(Vec2::new(1., 1.)) - corner),
            down: flat(at(Vec2::new(-1., -1.)) - corner),
            planes: [NEAR, self.far, 0., 0.],
        }
    }

    /// [`Self::relative`] 的单精度版本，绘制用：乘的是减去视点之后的位置。
    ///
    /// 近裁剪面很近，深度换算成距离时，矩阵里含世界坐标的那一列差一个最低位，离原点几千格处
    /// 五十格外就偏出四分之一格，而且随视角变。凡是写深度的都用这个，不用 [`Self::view_proj`]。
    pub fn eye_proj(&self) -> Mat4 {
        self.relative().as_mat4()
    }

    /// 以视点为原点的视图投影矩阵。
    fn relative(&self) -> DMat4 {
        DMat4::perspective_rh(
            self.fovy.into(),
            self.aspect.into(),
            NEAR.into(),
            self.far.into(),
        ) * DMat4::look_to_rh(DVec3::ZERO, self.forward.into(), self.up.into())
    }
}

/// 从像素位置和深度求出相对相机的位置，布局与 `shaders/top/light.wgsl` 的 `Lens` 一致。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Rays {
    /// 画面左上角方向上，沿视线前进一格时的位移。
    pub corner: [f32; 4],
    /// 横穿、纵穿整幅画面的位移。
    pub right: [f32; 4],
    pub down: [f32; 4],
    /// 近、远裁剪面。
    pub planes: [f32; 4],
}

/// 渲染器各通道使用的相机。
pub struct View {
    /// 不抖动，用于剔除。
    pub steady: Mat4,
    /// 实际绘制用；没有开超分时与 `steady` 相同。
    pub raster: Mat4,
    /// 同 `raster`，但以视点为原点，见 [`Lens::eye_proj`]。
    pub eye_proj: Mat4,
    pub mip_bias: f32,
    /// 这一帧的序号，写进着色器的 `g.origin.w`，见 [`Step::turn`]；没有时域累积时恒为 0。
    pub turn: u32,
    pub rays: Rays,
    /// 着色器写颜色的方式。
    pub encoding: crate::pipeline::Encoding,
}

/// 运动通道的全局量，布局与 `motion.wgsl` 一致。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Reprojection {
    /// 本帧抖动后的裁剪坐标到上一帧裁剪坐标。第三个输入是深度减一：远处的深度紧挨着 1，
    /// 先减掉才不会在单精度里抵消出误差。
    pub world: [f32; 16],
    /// 同上，但忽略视点平移，用于天空。
    pub sky: [f32; 16],
    /// 与主通道相同的绘制矩阵，以视点为原点。
    pub raster: [f32; 16],
    /// 以本帧、上一帧视点为原点的矩阵，不含抖动。
    pub now: [f32; 16],
    pub was: [f32; 16],
    /// 视点，以及那一帧的时间（秒）。
    pub eye: [f32; 4],
    pub eye_was: [f32; 4],
    /// 绘制尺寸（像素）与抖动（裁剪坐标）。
    pub size_jitter: [f32; 4],
    /// 近、远裁剪面。
    pub planes: [f32; 4],
    /// 本帧抖动后的裁剪坐标到以视点为原点的位置，取视线方向用。
    pub aim: [f32; 16],
}

/// 帧间历史。
#[derive(Default)]
pub struct History {
    last: Option<Lens>,
    index: u32,
    cut: bool,
}

/// 一帧的抖动、重投影，以及历史是否要作废。
pub struct Step {
    /// 子像素偏移，单位像素，范围 ±0.5，y 向下。
    pub jitter: Vec2,
    pub raster: Mat4,
    pub eye_proj: Mat4,
    pub reprojection: Reprojection,
    pub reset: bool,
    /// 从 1 数到 [`TURNS`] 再重来，供着色器逐帧换随机图案。
    pub turn: u32,
}

/// 逐帧换的随机图案这么多帧重来一遍。
const TURNS: u32 = 64;

impl Step {
    /// 抖动，裁剪坐标。
    pub fn shift(&self) -> Vec2 {
        let [_, _, x, y] = self.reprojection.size_jitter;
        Vec2::new(x, y)
    }
}

impl History {
    /// 下一帧起不再参考之前的画面。
    pub fn reset(&mut self) {
        self.last = None;
        self.index = 0;
    }

    /// 换了渲染原点（挪了 `by`）：上一帧的视点跟着挪，画面照常接得上。
    pub fn shift(&mut self, by: DVec3) {
        if let Some(last) = &mut self.last {
            last.eye -= by;
        }
    }

    /// 最近一帧和它之前的画面接不上：第一帧、传送或刚换过画质。
    pub fn cut(&self) -> bool {
        self.cut
    }

    /// 推进一帧。`render` 是绘制尺寸，`display` 是窗口尺寸。
    pub fn step(&mut self, lens: Lens, render: [u32; 2], display: [u32; 2]) -> Step {
        let kept = self.last.filter(|l| l.eye.distance(lens.eye) <= JUMP);
        let was = kept.unwrap_or(lens);
        let jitter = jitter(self.index, phases(render[0], display[0]));
        let size = Vec2::new(render[0] as f32, render[1] as f32);
        let offset = jitter * Vec2::new(2., -2.) / size;
        let shift = Mat4::from_translation(offset.extend(0.));
        let raster = shift * lens.view_proj();
        let (now_rel, was_rel) = (lens.relative(), was.relative());
        let eye_proj = (shift.as_dmat4() * now_rel).as_mat4();
        let from_far = DMat4::from_translation(DVec3::Z);
        let back = (shift.as_dmat4() * now_rel).inverse() * from_far;
        let moved = lens.eye - was.eye;
        let flat = |m: DMat4| m.as_mat4().to_cols_array();
        let reprojection = Reprojection {
            world: flat(was_rel * DMat4::from_translation(moved) * back),
            sky: flat(was_rel * back),
            raster: eye_proj.to_cols_array(),
            now: flat(now_rel),
            was: flat(was_rel),
            eye: lens.eye.as_vec3().extend(lens.seconds).to_array(),
            eye_was: was.eye.as_vec3().extend(was.seconds).to_array(),
            size_jitter: [size.x, size.y, offset.x, offset.y],
            planes: [NEAR, lens.far, 0., 0.],
            aim: flat((shift.as_dmat4() * now_rel).inverse()),
        };
        self.last = Some(lens);
        self.cut = kept.is_none();
        self.index = self.index.wrapping_add(1);
        Step {
            jitter,
            raster,
            eye_proj,
            reprojection,
            reset: kept.is_none(),
            turn: self.index.wrapping_sub(1) % TURNS + 1,
        }
    }
}

/// 抖动多少帧循环一遍：放大越多，要凑齐一个输出像素的样本就越多。
pub fn phases(render: u32, display: u32) -> u32 {
    let ratio = display as f32 / render.max(1) as f32;
    ((8. * ratio * ratio).ceil() as u32).max(1)
}

/// 低差异序列给出的子像素偏移，±0.5 像素。
pub fn jitter(index: u32, phases: u32) -> Vec2 {
    let radical = |mut i: u32, base: u32| {
        let (mut f, mut r) = (1., 0.);
        while i > 0 {
            f /= base as f32;
            r += f * (i % base) as f32;
            i /= base;
        }
        r
    };
    let i = index % phases + 1;
    Vec2::new(radical(i, 2) - 0.5, radical(i, 3) - 0.5)
}

#[cfg(test)]
mod tests;
