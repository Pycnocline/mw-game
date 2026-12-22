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
    if h & 0x7c00 == 0 {
        return 0.;
    }
    let exponent = u32::from((h >> 10) & 31) + 112;
    f32::from_bits((exponent << 23) | (u32::from(h & 0x3ff) << 13))
}

pub struct Bench {
    pub screen: Screen,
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
            color: image(WIDE, render, copy),
            exposure: None,
            motion: image(MOTION, render, copy),
            depth: image(DEPTH, render, copy),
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
        let [w, h] = self.render;
        let texels: Vec<u16> = (0..w * h)
            .flat_map(|i| [half(shade(i % w, i / w)); 4])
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
            reprojection: glam::Mat4::IDENTITY.to_cols_array(),
            jitter,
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
        let red = {
            let data = self.readback.slice(..).get_mapped_range();
            let texels: &[u16] = bytemuck::cast_slice(&data);
            texels.iter().step_by(4).map(|h| unhalf(*h)).collect()
        };
        self.readback.unmap();
        red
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
