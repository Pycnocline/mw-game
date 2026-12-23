//! 离屏训练样本。读的是场景线性亮度，不含色调映射、光晕或界面。
//! 同帧比较时两种算法共用同一份输入，各自保留历史和结果。
use crate::pipeline::Output;
use crate::targets::{self, WIDE};
use crate::upscale::{self, Inputs, Method, Upscaler};
use crate::{Frame, Quality, Renderer};
use plane::Plane;
use wgpu::*;

mod plane;

/// 一张线性场景图及其可选的时域通道。所有行紧密排列，左上为原点。
pub struct Sample {
    /// 绘制尺寸的原始颜色，RGBA16Float。
    pub color: Vec<u8>,
    /// 仅在低分辨率时域通道存在。
    pub temporal: Option<Temporal>,
}

/// 实际送给时域放大的数据及两种算法的独立输出。
pub struct Temporal {
    /// 深度值为 0 到 1，Depth32Float。
    pub depth: Vec<u8>,
    /// 当前指向上一帧，不含抖动，以整幅画面宽高为单位，Rg16Float。
    pub motion: Vec<u8>,
    /// 反应遮罩，R8Unorm。
    pub reactive: Vec<u8>,
    /// 本帧超分实际读到的曝光，半精度浮点数的原始位。
    pub exposure: u16,
    /// 本帧相机参数。
    pub view: View,
    /// 开启比较时的自研结果，输出尺寸的 RGBA16Float。
    pub own: Option<Vec<u8>>,
    /// 通用结果，输出尺寸的 RGBA16Float。设备缺少能力时为空。
    pub general: Option<Vec<u8>>,
}

/// 从本帧输入直接取得的相机与时序信息。
pub struct View {
    /// 列主序，输入的深度应先减一。
    pub reprojection: [f32; 16],
    /// 绘制像素为单位，右下为正。
    pub jitter: [f32; 2],
    /// 近裁剪面。
    pub near: f32,
    /// 远裁剪面。
    pub far: f32,
    /// 垂直视野，弧度。
    pub fovy: f32,
    /// 帧间隔，毫秒。
    pub delta_ms: f32,
    /// 是否要丢掉旧历史。
    pub reset: bool,
}

struct Comparison {
    algorithm: Box<dyn Upscaler>,
    result: Texture,
}

impl Comparison {
    fn new(r: &Renderer, display: [u32; 2]) -> Result<Option<Self>, String> {
        let s = &r.screen;
        if let Some(reason) = s.upscalers.general_missing(&s.device) {
            eprintln!("通用基线未测，{reason}");
            return Ok(None);
        }
        let (mut algorithm, used) =
            upscale::create(&s.device, &s.queue, &s.upscalers, Method::General, true)?;
        if used != Method::General {
            return Err("通用算法创建失败，不能把回退结果当作通用基线".into());
        }
        algorithm.resize(&s.queue, display.map(|v| v / 2), display);
        let result = targets::texture(
            &s.device,
            "comparison",
            display,
            Output {
                format: WIDE,
                samples: 1,
            },
            TextureUsages::STORAGE_BINDING
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_SRC,
        );
        Ok(Some(Self { algorithm, result }))
    }
}

pub(crate) struct Probe {
    compare: bool,
    comparison: Option<Comparison>,
    recorded: Option<Result<(View, Plane), String>>,
}

impl Probe {
    pub(crate) fn record(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        earlier: &mut Vec<CommandBuffer>,
        inputs: &Inputs<'_>,
    ) {
        self.recorded = Some(self.observe(device, encoder, earlier, inputs));
    }

    fn observe(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        earlier: &mut Vec<CommandBuffer>,
        i: &Inputs<'_>,
    ) -> Result<(View, Plane), String> {
        // 后处理会更新同一张贴图，必须在这里录拷贝。
        let exposure = Plane::copy(device, encoder, i.exposure.ok_or("缺少线性曝光")?);
        if let Some(c) = &mut self.comparison {
            let input = Inputs {
                result: &c.result,
                ..*i
            };
            if let Some(commands) = c.algorithm.record(encoder, &input)? {
                let rest = device.create_command_encoder(&Default::default());
                earlier.push(std::mem::replace(encoder, rest).finish());
                earlier.push(commands);
            }
        }
        let view = View {
            reprojection: i.reprojection,
            jitter: i.jitter,
            near: i.near,
            far: i.far,
            fovy: i.fovy,
            delta_ms: i.delta_ms,
            reset: i.reset,
        };
        Ok((view, exposure))
    }
}

/// 同一条路径的一遍离屏绘制。结束后释放额外基线，以免影响下一条路径。
pub struct Capture<'a> {
    gpu: &'a mut Renderer,
    context: egui::Context,
}

impl Renderer {
    /// 开始一条独立序列。时域通道每边按一半绘制，参考通道原生绘制、不加抖动。
    /// 只允许离屏线性场景。开启比较时也运行设备支持的通用算法。
    pub fn capture_sequence(
        &mut self,
        size: [u32; 2],
        temporal: bool,
        compare: bool,
    ) -> Result<Capture<'_>, String> {
        if self.present_mode().is_some() || !self.stage.linear() {
            return Err("只支持线性亮度的离屏场景".into());
        }
        if temporal
            && size
                .iter()
                .any(|v| v % 2 != 0 || v / 2 < upscale::shared::SMALLEST)
        {
            return Err("时域样本的输出宽高须为不小于 256 的偶数".into());
        }
        let limits = self.screen.device.limits();
        let pitch =
            (u64::from(size[0]) * 8).next_multiple_of(u64::from(COPY_BYTES_PER_ROW_ALIGNMENT));
        if size
            .iter()
            .any(|&n| n == 0 || n > limits.max_texture_dimension_2d)
            || pitch * u64::from(size[1]) > limits.max_buffer_size
        {
            return Err("样本尺寸超出设备纹理或读回缓冲上限".into());
        }
        self.resize(size);
        if let Some(v) = &mut self.voxel {
            v.reset_capture(&self.screen.device);
        }
        self.set_multisample(false)?;
        self.stage.restart();
        self.set_quality(Quality {
            scale: if temporal { 0.5 } else { 1. },
            temporal,
            sharpness: 0.,
            method: Method::Own,
        });
        self.keep_offscreen_target();
        if temporal {
            let comparison = if compare {
                Comparison::new(self, size)?
            } else {
                None
            };
            let post = self.stage.post.as_ref().ok_or("缺少测光通道")?;
            self.screen.queue.write_texture(
                post.exposure().as_image_copy(),
                &0x3c00u16.to_le_bytes(),
                TexelCopyBufferLayout::default(),
                post.exposure().size(),
            );
            self.probe = Some(Probe {
                compare,
                comparison,
                recorded: None,
            });
        }
        Ok(Capture {
            gpu: self,
            context: egui::Context::default(),
        })
    }
}

impl Capture<'_> {
    /// 上传本帧变化的场景数据。
    pub fn renderer(&mut self) -> &mut Renderer {
        self.gpu
    }

    /// 同步绘制并读回一帧。任何意外的算法回退都使这帧作废。
    pub fn draw(&mut self, frame: &Frame<'_>) -> Result<Sample, String> {
        let full = self.context.run_ui(Default::default(), |_| {});
        let r = &mut self.gpu;
        r.draw(frame, &self.context, full, None)?;
        let s = &r.screen;
        let t = &r.stage.targets;
        let mut encoder = s.device.create_command_encoder(&Default::default());
        let mut copy = |texture: &Texture| Plane::copy(&s.device, &mut encoder, texture);
        let color = copy(&t.scene.as_ref().ok_or("缺少场景亮度")?.texture);
        let planes = if let Some(p) = &mut r.probe {
            if r.stage.method() != Some(Method::Own) {
                return Err(r.stage.problem().unwrap_or("自研时域通道未生效").into());
            }
            let images = t.temporal.as_ref().ok_or("缺少时域贴图")?;
            let recorded = p.recorded.take().ok_or("没有采到时域输入")??;
            Some((
                recorded,
                copy(&t.depth.texture),
                copy(&images.motion.texture),
                copy(&images.reactive.texture),
                p.compare.then(|| copy(&images.result.texture)),
                p.comparison.as_ref().map(|c| copy(&c.result)),
            ))
        } else {
            None
        };
        s.queue.submit([encoder.finish()]);
        let color = color.read(&s.device)?;
        let temporal =
            if let Some(((view, exposure), depth, motion, reactive, own, general)) = planes {
                let bits = exposure.read(&s.device)?;
                Some(Temporal {
                    view,
                    exposure: u16::from_le_bytes([bits[0], bits[1]]),
                    depth: depth.read(&s.device)?,
                    motion: motion.read(&s.device)?,
                    reactive: reactive.read(&s.device)?,
                    own: own.map(|p| p.read(&s.device)).transpose()?,
                    general: general.map(|p| p.read(&s.device)).transpose()?,
                })
            } else {
                None
            };
        Ok(Sample { color, temporal })
    }
}

impl Drop for Capture<'_> {
    fn drop(&mut self) {
        self.gpu.probe = None;
    }
}
