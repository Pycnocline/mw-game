//! 场景画到哪里、怎么放大：画质选择、后台编译和退回。
//!
//! 时域超分要另一套输出格式的管线。它们在工作线程里编译，编好之前继续用普通放大，
//! 所以切换设置不会停住画面。任何一步失败都退回普通放大，并留下原因。
use crate::blit::Blit;
use crate::motion::Motion;
use crate::pipeline::{Output, PassLayouts, PassSet};
use crate::targets::{Targets, WIDE};
use crate::upscale::{self, shared::SMALLEST, Upscaler};
use crate::view::History;
use crate::voxel::pack::ShaderPack;
use crate::voxel::pipeline_set::{Layouts, PipelineSet};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;
use wgpu::*;

/// 场景的画质选择。界面始终按窗口原生分辨率绘制，不受影响。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    /// 渲染比例，每条边占窗口的几成；1 为原生分辨率。
    pub scale: f32,
    /// 开启时域超分。比例为 1 时只起抗锯齿作用。
    pub temporal: bool,
    /// 时域超分的锐化强度，0 到 1。
    pub sharpness: f32,
}

impl Quality {
    /// 最低渲染比例。
    pub const MIN_SCALE: f32 = 0.33;

    fn clamped(self) -> Self {
        let or = |v: f32, d| if v.is_finite() { v } else { d };
        Self {
            scale: or(self.scale, 1.).clamp(Self::MIN_SCALE, 1.),
            temporal: self.temporal,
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
        }
    }
}

/// 时域超分运行时要的一整套东西。
pub struct Kit {
    pub passes: PassSet,
    pub motion: Motion,
    pub upscaler: Box<dyn Upscaler>,
}

type Built = Result<(Kit, Option<PipelineSet>), String>;

/// 时域超分的准备情况。
enum Temporal {
    Off,
    Building(Receiver<Built>),
    Ready(Kit),
    Failed(String),
}

/// 编译一套管线需要的材料。
pub struct Recipe {
    pub passes: PassLayouts,
    pub voxels: Option<(Layouts, ShaderPack)>,
}

pub struct Stage {
    quality: Quality,
    /// 直接输出到窗口格式的管线，始终可用。
    pub base: PassSet,
    pub blit: Blit,
    pub targets: Targets,
    pub history: History,
    output: Output,
    temporal: Temporal,
    last: Option<Instant>,
}

impl Stage {
    pub fn new(device: &Device, size: [u32; 2], output: Output, passes: &PassLayouts) -> Self {
        Self {
            quality: Quality::default(),
            base: passes.build(device, output),
            blit: Blit::new(device, output.format),
            targets: Targets::new(device, size, 1., output, false),
            history: History::default(),
            output,
            temporal: Temporal::Off,
            last: None,
        }
    }

    pub fn quality(&self) -> Quality {
        self.quality
    }

    pub fn set_quality(&mut self, quality: Quality) {
        self.quality = quality.clamped();
        if !self.quality.temporal {
            // 连同历史贴图一起放掉；再打开时重新编译，期间画面照常。
            self.temporal = Temporal::Off;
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

    /// 不再使用时域超分，改用普通放大。
    pub fn fail(&mut self, why: String) {
        eprintln!("超分不可用，改用普通放大：{why}");
        self.temporal = Temporal::Failed(why);
    }

    /// 每帧开头推进后台编译。刚编好时返回区块渲染器要换上的管线。
    /// `wait` 供离屏渲染使用：等到编好再画，结果才可重复。
    pub fn advance(
        &mut self,
        device: &Device,
        queue: &Queue,
        backend: Backend,
        recipe: impl FnOnce() -> Recipe,
        wait: bool,
    ) -> Option<PipelineSet> {
        if !self.quality.temporal {
            return None;
        }
        if matches!(self.temporal, Temporal::Off) {
            if let Some(why) = upscale::missing(device, backend) {
                self.fail(why.into());
                return None;
            }
            self.temporal = Temporal::Building(spawn(device, queue, backend, recipe()));
        }
        let Temporal::Building(job) = &self.temporal else {
            return None;
        };
        let gone = || Err("编译线程意外退出".into());
        let built = if wait {
            job.recv().unwrap_or_else(|_| gone())
        } else {
            match job.try_recv() {
                Ok(built) => built,
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => gone(),
            }
        };
        match built {
            Ok((kit, voxels)) => {
                self.temporal = Temporal::Ready(kit);
                voxels
            }
            Err(why) => {
                self.fail(why);
                None
            }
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
            let output = if temporal { TEMPORAL } else { self.output };
            self.targets = Targets::new(device, display, self.quality.scale, output, temporal);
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
            None => self.output,
        }
    }

    /// 本帧场景用的管线。
    pub fn passes(&self) -> &PassSet {
        match &self.temporal {
            Temporal::Ready(kit) if self.targets.temporal.is_some() => &kit.passes,
            _ => &self.base,
        }
    }

    /// 距上一次调用的毫秒数，第一次按 60 帧算。
    pub fn frame_ms(&mut self) -> f32 {
        let now = Instant::now();
        let was = self.last.replace(now);
        was.map_or(1000. / 60., |t| (now - t).as_secs_f32() * 1000.)
    }
}

const TEMPORAL: Output = Output {
    format: WIDE,
    samples: 1,
};

fn spawn(device: &Device, queue: &Queue, backend: Backend, recipe: Recipe) -> Receiver<Built> {
    let (send, receive) = std::sync::mpsc::channel();
    let (device, queue) = (device.clone(), queue.clone());
    let work = move || {
        // 渲染器可能已经关掉，或玩家又改了设置，没人收也没关系。
        let _ = send.send(build(&device, &queue, backend, recipe));
    };
    // 线程开不出来时发送端随之丢掉，接收端会报“意外退出”。
    if let Err(e) = std::thread::Builder::new()
        .name("upscale pipelines".into())
        .spawn(work)
    {
        eprintln!("无法启动编译线程：{e}");
    }
    receive
}

fn build(device: &Device, queue: &Queue, backend: Backend, recipe: Recipe) -> Built {
    // 先试超分本身，不行就不必编译其余管线。
    let upscaler = upscale::create(device, queue, backend)?;
    let scope = device.push_error_scope(ErrorFilter::Validation);
    let passes = recipe.passes.build(device, TEMPORAL);
    let motion = Motion::new(device);
    if let Some(e) = pollster::block_on(scope.pop()) {
        return Err(e.to_string());
    }
    let voxels = recipe
        .voxels
        .map(|(layouts, pack)| layouts.build(device, &pack, TEMPORAL))
        .transpose()?;
    let kit = Kit {
        passes,
        motion,
        upscaler,
    };
    Ok((kit, voxels))
}

#[cfg(test)]
mod tests;
