//! 生成帧接口：两张真实帧之间多送一张算出来的画面。默认没有装生成器，画面与呈现方式不变。
//!
//! 装上后，场景先画到一张不含界面的贴图，界面分别叠到真实帧和生成帧上，所以文字和准星
//! 不参与生成。两张画面交给单独的呈现线程（[`present`]）：真实帧马上送出，生成帧隔半个
//! 间隔再送，不压后真实帧。
//!
//! 生成器要用到运动信息，所以只有走时域超分（含比例 100% 时的抗锯齿）的帧才会生成；
//! 真实帧率太低、刚卡过、刚传送时也只送真实帧，见 [`pace`]。
//! 自带的生成器是 [`Extrapolator`]。
use crate::Renderer;
use pace::Pace;
use present::{Pair, Presenter};
use slots::{Images, SLOTS};
use std::time::{Duration, Instant};
use wgpu::*;

mod extrapolate;
mod metalfx;
mod pace;
mod present;
mod slots;
mod status;

pub use extrapolate::Extrapolator;
pub use metalfx::MetalFxInterpolator;
pub use status::{Mode, Presented, State};

/// 生成器一帧能拿到的东西。
pub struct GenerateInputs<'a> {
    /// 刚画完的真实帧：窗口尺寸、显示空间、不含界面。
    pub color: &'a TextureView,
    /// 刚画完的真实帧贴图（供原生底层接口直接读取）。
    pub color_texture: &'a Texture,
    /// 绘制尺寸、单采样的深度，越小越近。
    pub depth: &'a TextureView,
    pub depth_texture: &'a Texture,
    /// 绘制尺寸的运动信息：单位是整幅画面的宽高，指向上一张真实帧，不含抖动。
    pub motion: &'a TextureView,
    pub motion_texture: &'a Texture,
    /// 待写入的生成帧贴图。
    pub out_texture: &'a Texture,
    pub render: [u32; 2],
    pub display: [u32; 2],
    /// 要生成的时刻在 `color` 之后多久，单位是真实帧间隔。
    pub ahead: f32,
    /// 距上一真实帧的毫秒数。
    pub delta_ms: f32,
    pub near: f32,
    pub far: f32,
    /// 垂直视野，弧度。
    pub fovy: f32,
    pub aspect: f32,
    /// 颜色贴图的子像素抖动（单位像素；已超分的画面为 0）。
    pub jitter: [f32; 2],
    /// 历史是否中断（首帧、传送或切换画质）。
    pub reset: bool,
    /// `color` 和输出的格式。
    pub format: TextureFormat,
}

/// 生成帧的实现方。
pub trait FrameGenerator {
    /// 录制生成 `out` 的命令。`out` 是窗口尺寸、窗口格式的渲染目标。出错后生成器会被撤掉。
    ///
    /// 若实现只能往自己的底层命令缓冲编码，可将其返回；调用方会把它排在 `encoder` 已录命令之后提交。
    fn record(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        inputs: &GenerateInputs<'_>,
        out: &TextureView,
    ) -> Result<Option<CommandBuffer>, String>;

    /// 场景发生跳变或中断时丢弃内部历史，避免跨镜头插值。
    fn reset(&mut self) {}
}

/// 装上生成器后的全部状态。
pub(crate) struct Generation {
    generator: Box<dyn FrameGenerator>,
    /// 离屏渲染没有窗口，也就没有呈现线程。
    presenter: Option<Presenter>,
    images: Option<Images>,
    /// 正在录制的那一份。
    slot: usize,
    pace: Pace,
    state: State,
    /// 这一帧录了生成画面。
    generated: bool,
    last_at: Option<Instant>,
}

impl Renderer {
    /// 装上生成器；有窗口时呈现交给单独的线程。换生成器时先撤掉旧的。
    /// 创建时显卡报错就返回原因，照原样呈现。
    pub fn set_frame_generator(
        &mut self,
        make: impl FnOnce(&Device) -> Box<dyn FrameGenerator>,
    ) -> Result<(), String> {
        self.remove_frame_generator();
        self.generation_problem = None;
        let s = &mut self.screen;
        let validation = s.device.push_error_scope(ErrorFilter::Validation);
        let generator = make(&s.device);
        if let Some(e) = pollster::block_on(validation.pop()) {
            return Err(e.to_string());
        }
        let presenter = s.lend_surface().map(|(surface, config)| {
            let gpu = (s.device.clone(), s.queue.clone());
            let presenter = Presenter::start(gpu, surface, config, SLOTS);
            s.set_borrower(Box::new(presenter.configure()));
            presenter
        });
        self.generation = Some(Generation {
            generator,
            presenter,
            images: None,
            slot: 0,
            pace: Pace::default(),
            state: State::default(),
            generated: false,
            last_at: None,
        });
        Ok(())
    }

    /// 撤掉生成器，回到直接呈现。
    pub fn remove_frame_generator(&mut self) {
        if let Some(surface) = self
            .generation
            .take()
            .and_then(|g| g.presenter)
            .and_then(Presenter::stop)
        {
            self.screen.return_surface(surface);
        }
    }

    /// 离屏时把刚生成的那张画面写成图片。这一帧没有生成时返回 `false`。
    pub fn save_generated(&self, path: &std::path::Path) -> Result<bool, String> {
        let Some(g) = self.generation.as_ref().filter(|g| g.generated) else {
            return Ok(false);
        };
        let Some(images) = &g.images else {
            return Ok(false);
        };
        let s = &self.screen;
        let mut encoder = s.device.create_command_encoder(&Default::default());
        let image = &images.slots[g.slot].extra.texture;
        let copy = crate::capture::Readback::record(&s.device, &mut encoder, image);
        s.queue.submit([encoder.finish()]);
        copy.save_now(&s.device, path).map(|()| true)
    }

    /// 占一份画面。返回场景要画到的视图，和有窗口时代替窗口贴图的真实帧。
    /// 呈现线程已停下时撤掉生成器，这一帧照常直接画。
    pub(crate) fn begin_generation(&mut self) -> Option<(TextureView, Option<Texture>)> {
        let g = self.generation.as_mut()?;
        g.generated = false;
        if let Some(p) = &g.presenter {
            match p.free_slot() {
                Ok(slot) => g.slot = slot,
                Err(why) => {
                    self.remove_frame_generator();
                    self.generation_problem = Some(why);
                    return None;
                }
            }
        }
        let s = &self.screen;
        if g.images.as_ref().is_none_or(|i| i.size != s.size) {
            g.images = Some(Images::new(&s.device, s.size, s.format));
        }
        let images = g.images.as_ref()?;
        let real = &images.slots[g.slot].real.texture;
        Some((
            images.clean.view.clone(),
            g.presenter.as_ref().map(|_| real.clone()),
        ))
    }

    /// 场景画完、界面还没叠时调用：铺出真实帧，能生成就录制生成帧并返回它的视图。
    pub(crate) fn generate(
        &mut self,
        encoder: &mut CommandEncoder,
        earlier: &mut Vec<CommandBuffer>,
        frame: &mw_scene::scene::Frame<'_>,
        target: &TextureView,
    ) -> Option<TextureView> {
        let g = self.generation.as_mut()?;
        let images = g.images.as_ref()?;
        let s = &self.screen;
        let clean = &images.clean.view;
        self.stage
            .blit
            .draw(&s.device, encoder, clean, target, false);
        let steady = !self.stage.history.cut();
        let offscreen = g.presenter.is_none();
        let now = Instant::now();
        let delta_ms = g
            .last_at
            .replace(now)
            .filter(|_| !offscreen)
            .map_or(1000. / 60., |t| (now - t).as_secs_f32() * 1000.);
        let paced = g.pace.arrive(now, steady);
        g.state = State::NoMotion;
        let (_, targets) = self.stage.kit()?;
        let temporal = targets.temporal.as_ref()?;
        g.state = g.pace.state();
        if !steady {
            g.generator.reset();
            return None;
        }
        if !(paced || offscreen) {
            return None;
        }
        let mut lens = crate::view::Lens::new(frame, s.size);
        if self.voxel.as_ref().is_some_and(|v| v.caps().deferred) {
            lens.far = crate::view::DISTANT;
        }
        let slot = &images.slots[g.slot];
        let inputs = GenerateInputs {
            color: clean,
            color_texture: &images.clean.texture,
            depth: &targets.depth.view,
            depth_texture: &targets.depth.texture,
            motion: &temporal.motion.view,
            motion_texture: &temporal.motion.texture,
            out_texture: &slot.extra.texture,
            render: targets.render,
            display: targets.display,
            ahead: 0.5,
            delta_ms,
            near: crate::view::NEAR,
            far: lens.far,
            fovy: lens.fovy,
            aspect: lens.aspect,
            jitter: [0., 0.],
            reset: !steady,
            format: s.format,
        };
        let out = slot.extra.view.clone();
        match g
            .generator
            .record(&s.device, &s.queue, encoder, &inputs, &out)
        {
            Ok(None) => {}
            Ok(Some(own)) => {
                let rest = s.device.create_command_encoder(&Default::default());
                earlier.push(std::mem::replace(encoder, rest).finish());
                earlier.push(own);
            }
            Err(why) => {
                self.generation_problem = Some(why);
                return None;
            }
        }
        g.generated = true;
        Some(out)
    }

    /// 提交这一帧的命令之前调用：等呈现线程把上一帧要铺的画面都排进命令队列，返回等了多久。
    pub(crate) fn wait_turn(&self) -> Duration {
        let start = Instant::now();
        if let Some(p) = self.generation.as_ref().and_then(|g| g.presenter.as_ref()) {
            p.wait_turn();
        }
        start.elapsed()
    }

    /// 命令提交之后把这一份交给呈现线程。生成器这一帧出过错时，送完就撤掉。
    pub(crate) fn finish_generation(&mut self) {
        let Some(g) = &self.generation else { return };
        if let (Some(p), Some(images)) = (&g.presenter, &g.images) {
            let slot = &images.slots[g.slot];
            p.show(Pair {
                slot: g.slot,
                real: slot.real.view.clone(),
                extra: (g.generated)
                    .then(|| g.pace.half())
                    .flatten()
                    .map(|after| (slot.extra.view.clone(), after)),
            });
        }
        if self.generation_problem.is_some() {
            self.remove_frame_generator();
        }
    }
}
