//! 场景画到哪里、怎么放大：画质选择、后台编译和退回。
//!
//! 时域超分要另一套输出格式的管线。它们在工作线程里编译，编好之前继续用普通放大，
//! 所以切换设置不会停住画面。任何一步失败都退回普通放大，并留下原因。
use crate::blit::Blit;
use crate::motion::Motion;
use crate::pipeline::{Encoding, Output, PassLayouts, PassSet};
use crate::post::Post;
use crate::targets::{Targets, WIDE};
use crate::upscale::{shared::SMALLEST, Method, Upscaler};
use crate::view::History;
use crate::voxel::pack::ShaderPack;
use crate::voxel::pipeline_set::{Layouts, PipelineSet};
use std::sync::mpsc::Receiver;
use std::time::Instant;
use wgpu::*;

mod build;
use build::TEMPORAL;

/// 场景的画质选择。界面始终按窗口原生分辨率绘制，不受影响。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    /// 渲染比例，每条边占窗口的几成；1 为原生分辨率。
    pub scale: f32,
    /// 开启时域超分。比例为 1 时只起抗锯齿作用。
    pub temporal: bool,
    /// 时域超分的锐化强度，0 到 1。
    pub sharpness: f32,
    /// 时域超分用哪种算法；设备没有为它准备好时用通用的。
    pub method: Method,
}

impl Quality {
    /// 最低渲染比例。
    pub const MIN_SCALE: f32 = 0.33;

    fn clamped(self) -> Self {
        let or = |v: f32, d| if v.is_finite() { v } else { d };
        Self {
            scale: or(self.scale, 1.).clamp(Self::MIN_SCALE, 1.),
            temporal: self.temporal,
            method: self.method,
            sharpness: or(self.sharpness, 0.).clamp(0., 1.),
        }
    }
}

impl Default for Quality {
    fn default() -> Self {
        Self {
            scale: 1.,
            temporal: false,
            sharpness: 0.3,
            method: Method::General,
        }
    }
}

/// 场景颜色怎么写，由着色器包和设置决定。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mode {
    /// 写线性亮度，由后处理映射到窗口。
    pub linear: bool,
    /// 固定单采样，不随窗口设置。
    pub single: bool,
}

/// 时域超分运行时要的一整套东西。
pub struct Kit {
    pub passes: PassSet,
    pub motion: Motion,
    pub upscaler: Box<dyn Upscaler>,
    /// `upscaler` 实际是哪种算法。
    pub method: Method,
}

type Built = Result<(Kit, Option<PipelineSet>), String>;

/// 时域超分的准备情况。
enum Temporal {
    Off,
    Building(Receiver<Built>),
    Ready(Box<Kit>),
    Failed(String),
}

/// 编译一套管线需要的材料。
pub struct Recipe {
    pub passes: PassLayouts,
    pub voxels: Option<(Layouts, ShaderPack)>,
}

pub struct Stage {
    quality: Quality,
    /// 不走时域超分时的管线，始终可用。
    pub base: PassSet,
    pub blit: Blit,
    /// 场景写线性亮度时才有，代替 `blit` 把画面写到窗口。
    pub post: Option<Post>,
    pub targets: Targets,
    pub history: History,
    mode: Mode,
    /// 窗口的格式和采样数。
    window: Output,
    temporal: Temporal,
    /// 厂商算法中途失败的原因；有值时改用通用算法。
    refused: Option<String>,
    last: Option<Instant>,
}

impl Stage {
    pub fn new(device: &Device, size: [u32; 2], output: Output, passes: &PassLayouts) -> Self {
        Self {
            quality: Quality::default(),
            base: passes.build(device, output),
            blit: Blit::new(device, output.format),
            targets: Targets::new(device, size, 1., output, false, false),
            post: None,
            history: History::default(),
            mode: Mode::default(),
            window: output,
            temporal: Temporal::Off,
            refused: None,
            last: None,
        }
    }

    pub fn quality(&self) -> Quality {
        self.quality
    }

    pub fn set_quality(&mut self, quality: Quality) {
        let quality = quality.clamped();
        let switched = quality.method != self.quality.method;
        self.quality = quality;
        if !self.quality.temporal || switched {
            self.refused = None;
            // 连同历史贴图一起放掉；再打开时重新编译，期间画面照常。
            self.temporal = Temporal::Off;
        }
    }

    /// 不走时域超分时，场景颜色的格式和采样数。区块渲染器按它编译管线。
    pub fn base_output(&self, mode: Mode) -> Output {
        Output {
            format: if mode.linear {
                WIDE
            } else {
                self.window.format
            },
            samples: if mode.single { 1 } else { self.window.samples },
        }
    }

    /// 换场景的写法。区块渲染器的管线由调用方同时换掉。
    pub fn set_mode(&mut self, device: &Device, queue: &Queue, mode: Mode, passes: &PassLayouts) {
        if mode == self.mode {
            return;
        }
        self.mode = mode;
        let on = mode.linear;
        self.post = on.then(|| Post::new(device, queue, self.window.format));
        self.rebuild(device, passes);
    }

    /// 改场景的多重采样数。区块渲染器的管线由调用方同时换掉。
    pub fn set_samples(&mut self, device: &Device, samples: u32, passes: &PassLayouts) {
        self.window.samples = samples;
        self.rebuild(device, passes);
    }

    fn rebuild(&mut self, device: &Device, passes: &PassLayouts) {
        let mode = self.mode;
        self.base = passes.build(device, self.base_output(mode));
        let (display, scale) = (self.targets.display, self.quality.scale);
        self.targets = Targets::new(
            device,
            display,
            scale,
            self.base_output(mode),
            false,
            mode.linear,
        );
        self.restart();
    }

    /// 场景现在的写法。
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// 场景是否写线性亮度。
    pub fn linear(&self) -> bool {
        self.mode.linear
    }

    /// 着色器这一帧该怎么写颜色。
    pub fn encoding(&self) -> Encoding {
        if self.linear() {
            Encoding::Linear
        } else if self.output().format.is_srgb() {
            Encoding::Srgb
        } else {
            Encoding::Display
        }
    }

    /// 区块渲染器换新后，旧的一套管线配不上了。
    pub fn restart(&mut self) {
        self.temporal = Temporal::Off;
        self.history.reset();
    }

    /// 超分没有生效的原因；没开或正常时为 `None`。
    pub fn problem(&self) -> Option<&str> {
        match &self.temporal {
            Temporal::Failed(why) => Some(why),
            _ => None,
        }
    }

    /// 厂商算法中途失败、已改用通用算法的原因。
    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref()
    }

    /// 本帧用的算法；没走时域超分时为 `None`。
    pub fn method(&self) -> Option<Method> {
        match &self.temporal {
            Temporal::Ready(kit) if self.targets.temporal.is_some() => Some(kit.method),
            _ => None,
        }
    }

    /// 让贴图符合窗口尺寸和当前画质。返回这一帧是否走时域超分。
    pub fn fit(&mut self, device: &Device, queue: &Queue, display: [u32; 2]) -> bool {
        let render = crate::targets::scaled(display, self.quality.scale);
        // 窗口缩得极小时画面没什么可放大的，直接拉伸。
        let temporal =
            matches!(self.temporal, Temporal::Ready(_)) && render.iter().all(|v| *v >= SMALLEST);
        let t = &self.targets;
        if t.display != display || t.render != render || t.temporal.is_some() != temporal {
            let linear = self.linear();
            let output = if temporal {
                TEMPORAL
            } else {
                self.base_output(self.mode)
            };
            self.targets = Targets::new(
                device,
                display,
                self.quality.scale,
                output,
                temporal,
                linear,
            );
            if let (Temporal::Ready(kit), true) = (&mut self.temporal, temporal) {
                kit.upscaler.resize(queue, render, display);
            }
            self.history.reset();
        }
        temporal
    }

    /// 时域超分用的部件与配套贴图。
    pub fn kit(&mut self) -> Option<(&mut Kit, &Targets)> {
        match &mut self.temporal {
            Temporal::Ready(kit) => Some((kit, &self.targets)),
            _ => None,
        }
    }

    /// 本帧场景颜色的格式和采样数。
    pub fn output(&self) -> Output {
        match self.targets.temporal {
            Some(_) => TEMPORAL,
            None => self.base_output(self.mode),
        }
    }

    /// 本帧场景用的管线。
    pub fn passes(&self) -> &PassSet {
        match &self.temporal {
            Temporal::Ready(kit) if self.targets.temporal.is_some() => &kit.passes,
            _ => &self.base,
        }
    }

    /// 距上一次调用的毫秒数。第一次和离屏渲染都按 60 帧算，截图才可重复。
    pub fn frame_ms(&mut self, offscreen: bool) -> f32 {
        let now = Instant::now();
        let was = self.last.replace(now).filter(|_| !offscreen);
        was.map_or(1000. / 60., |t| (now - t).as_secs_f32() * 1000.)
    }
}

#[cfg(test)]
mod tests;
