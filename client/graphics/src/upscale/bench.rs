//! 测试用的台架：直接喂合成图给一种时域放大算法，不经过场景。没有显卡的机器上建不出来。
use super::{Inputs, Upscaler};
use crate::device::Screen;
use crate::pipeline::{Output, DEPTH};
use crate::targets::{texture, MOTION, REACTIVE, WIDE};
use wgpu::*;

/// 0 或常规范围内的数转半精度，直接截断尾数。
fn half(v: f32) -> u16 {
    if v == 0. {
        return 0;
    }
    let bits = v.to_bits();
    let exponent = ((bits >> 23) & 255) as i32 - 112;
    ((bits >> 16) & 0x8000) as u16 | (exponent << 10) as u16 | ((bits >> 13) & 0x3ff) as u16
}

fn unhalf(h: u16) -> f32 {
    let m = u32::from(h & 0x7fff);
    let bits = match m >> 10 {
        0 => (m as f32 / 16_777_216.).to_bits(),
        31 => 0x7f80_0000 | ((m & 1023) << 13),
        _ => (m << 13) + (112 << 23),
    };
    f32::from_bits(bits | (u32::from(h & 0x8000) << 16))
}

const RELIEF: &str = "
@group(0) @binding(0) var away: texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((i << 1u) & 2u), f32(i & 2u)) * 2. - 1., 0., 1.);
}
@fragment fn fs(@builtin(position) at: vec4<f32>) -> @builtin(frag_depth) f32 {
    return textureLoad(away, vec2<i32>(at.xy), 0).r;
}";

pub struct Bench {
    pub screen: Screen,
    pub moving: bool,
    render: [u32; 2],
    color: Texture,
    exposure: Option<Texture>,
    motion: Texture,
    depth: Texture,
    reactive: Texture,
    result: Texture,
    readback: Buffer,
}

impl Bench {
    pub fn new(render: [u32; 2], display: [u32; 2]) -> Option<Self> {
        let screen = Screen::open(None, display, false, crate::UpscaleMethod::General).ok()?;
        let image = |format, size, extra| {
            let usage = TextureUsages::TEXTURE_BINDING | extra;
            texture(
                &screen.device,
                "test",
                size,
                Output { format, samples: 1 },
                usage,
            )
        };
        let copy = TextureUsages::COPY_DST;
        let out = TextureUsages::STORAGE_BINDING | TextureUsages::COPY_SRC;
        Some(Self {
            render,
            moving: false,
            color: image(WIDE, render, copy),
            exposure: None,
            motion: image(MOTION, render, copy),
            depth: image(DEPTH, render, TextureUsages::RENDER_ATTACHMENT),
            reactive: image(REACTIVE, render, copy),
            result: image(WIDE, display, out),
            readback: screen.device.create_buffer(&BufferDescriptor {
                label: None,
                size: u64::from(display[0] * display[1]) * 8,
                usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
            screen,
        })
    }

    fn fill(&self, to: &Texture, texels: &[u16], bytes: u32) {
        let layout = TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(to.width() * bytes),
            rows_per_image: None,
        };
        let data = bytemuck::cast_slice(texels);
        self.screen
            .queue
            .write_texture(to.as_image_copy(), data, layout, to.size());
    }

    /// 颜色改按线性亮度给，曝光固定为 1。
    pub fn linear(mut self) -> Self {
        let output = Output {
            format: WIDE,
            samples: 1,
        };
        let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        let one = texture(&self.screen.device, "test exposure", [1; 2], output, usage);
        self.fill(&one, &[half(1.); 4], 8);
        self.exposure = Some(one);
        self
    }

    /// 每个绘制像素的灰度，参数是列和行。
    pub fn paint(&self, shade: impl Fn(u32, u32) -> f32) {
        self.paint_rgba(|x, y| [shade(x, y); 4]);
    }

    pub fn paint_rgba(&self, shade: impl Fn(u32, u32) -> [f32; 4]) {
        let [w, h] = self.render;
        let texels: Vec<u16> = (0..w * h)
            .flat_map(|i| shade(i % w, i / w).map(half))
            .collect();
        self.fill(&self.color, &texels, 8);
    }

    /// 整幅画面一起水平移动多少个绘制像素。
    pub fn shift(&self, pixels: f32) {
        let w = self.render[0] as f32;
        self.drift(|_| pixels / w);
    }

    /// 每一列水平移动画面宽度的几分之几，参数是列。
    pub fn drift(&self, moved: impl Fn(u32) -> f32) {
        let [w, h] = self.render;
        let texels: Vec<u16> = (0..w * h).flat_map(|i| [half(moved(i % w)), 0]).collect();
        self.fill(&self.motion, &texels, 4);
    }

    /// 每个绘制像素离镜头多远（格），无穷远是天空；不给时整幅贴着近裁剪面。
    pub fn relief(&self, away: impl Fn(u32, u32) -> f32) {
        let (near, far) = (crate::view::NEAR, crate::view::FAR);
        let [w, h] = self.render;
        let depth = |z: f32| {
            if z.is_finite() {
                far * (z - near) / (z * (far - near))
            } else {
                1.
            }
        };
        let texels: Vec<f32> = (0..w * h).map(|i| depth(away(i % w, i / w))).collect();
        let device = &self.screen.device;
        let output = Output {
            format: TextureFormat::R32Float,
            samples: 1,
        };
        let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        let source = texture(device, "test depth", self.render, output, usage);
        self.fill(&source, bytemuck::cast_slice(&texels), 4);
        // 深度贴图不能直接写，画一遍填进去。
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(RELIEF.into()),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(&source.create_view(&Default::default())),
            }],
        });
        let view = self.depth.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &view,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.screen.queue.submit([encoder.finish()]);
    }

    pub fn step(&self, upscaler: &mut dyn Upscaler, jitter: [f32; 2], reset: bool) {
        let s = &self.screen;
        let mut encoder = s.device.create_command_encoder(&Default::default());
        let inputs = Inputs {
            color: &self.color,
            exposure: self.exposure.as_ref(),
            depth: &self.depth,
            motion: &self.motion,
            reactive: &self.reactive,
            result: &self.result,
            // 平移由输入运动表示，深度不变。矩阵只去掉本帧抖动。
            reprojection: glam::Mat4::from_translation(glam::Vec3::new(
                -2. * jitter[0] / self.render[0] as f32,
                2. * jitter[1] / self.render[1] as f32,
                0.,
            ))
            .to_cols_array(),
            jitter,
            moving: self.moving,
            near: crate::view::NEAR,
            far: crate::view::FAR,
            fovy: 1.,
            delta_ms: 16.,
            sharpness: 0.,
            reset,
        };
        let own = upscaler.record(&mut encoder, &inputs).expect("放大");
        s.queue.submit([encoder.finish()].into_iter().chain(own));
    }

    /// 读回结果的红色通道，按行排列。
    pub fn read(&self) -> Vec<f32> {
        self.read_with(|p| unhalf(p[0]))
    }

    pub fn read_rgba(&self) -> Vec<[f32; 4]> {
        self.read_with(|p| p.map(unhalf))
    }

    fn read_with<T>(&self, convert: impl Fn([u16; 4]) -> T) -> Vec<T> {
        let s = &self.screen;
        let to = TexelCopyBufferInfo {
            buffer: &self.readback,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.result.width() * 8),
                rows_per_image: None,
            },
        };
        let mut encoder = s.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(self.result.as_image_copy(), to, self.result.size());
        s.queue.submit([encoder.finish()]);
        self.readback.slice(..).map_async(MapMode::Read, |_| {});
        s.device.poll(PollType::wait_indefinitely()).expect("读回");
        let pixels = {
            let data = self.readback.slice(..).get_mapped_range();
            let texels: &[[u16; 4]] = bytemuck::cast_slice(&data);
            texels.iter().copied().map(convert).collect()
        };
        self.readback.unmap();
        pixels
    }

    /// 竖直渐变沿水平方向移动，画面其实不变。历史取错位置时会混进画面外的黑色。
    /// 台架须是 128 放大到 256。
    pub fn check_history_place(&self, upscaler: &mut dyn Upscaler) {
        let shade = |row: u32| 0.25 + row as f32 / 256.;
        self.paint(|_, row| shade(row));
        for pixels in [0., 0.3, -0.3, 2.7] {
            self.shift(pixels);
            upscaler.resize(&self.screen.queue, self.render, [256; 2]);
            for frame in 0..12 {
                self.step(upscaler, [0.; 2], frame == 0);
            }
            let red = self.read();
            for y in (16..240).step_by(16) {
                let (got, want) = (red[y * 256 + 128], shade(y as u32 / 2));
                assert!((got - want).abs() < 0.02, "移动 {pixels}：{got} {want}");
            }
        }
    }
}
