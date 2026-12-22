//! 直接喂合成图给时域放大，不经过场景。没有合适显卡的机器上自动跳过。
use super::*;
use crate::device::Screen;

const RENDER: [u32; 2] = [128, 128];
const DISPLAY: [u32; 2] = [256, 256];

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
    let exponent = u32::from((h >> 10) & 31) + 112;
    f32::from_bits((exponent << 23) | (u32::from(h & 0x3ff) << 13))
}

fn fill(queue: &Queue, to: &Texture, texels: &[u16], bytes: u32) {
    let layout = TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(to.width() * bytes),
        rows_per_image: None,
    };
    let data = bytemuck::cast_slice(texels);
    queue.write_texture(to.as_image_copy(), data, layout, to.size());
}

fn image(s: &Screen, format: TextureFormat, size: [u32; 2], extra: TextureUsages) -> Texture {
    let output = Output { format, samples: 1 };
    let usage = TextureUsages::TEXTURE_BINDING | extra;
    texture(&s.device, "test", size, output, usage)
}

/// 竖直渐变沿水平方向移动，画面其实不变。历史取错位置时会混进画面外的黑色。
#[test]
fn history_is_read_from_the_right_place() {
    let Ok(s) = Screen::open(None, DISPLAY, false, crate::UpscaleMethod::General) else {
        return;
    };
    if let Some(why) = Shared::missing(&s.device, s.upscalers.backend) {
        eprintln!("跳过：{why}");
        return;
    }
    let mut upscaler = Shared::new(&s.device, &s.queue, false).expect("超分");
    let copy = TextureUsages::COPY_DST;
    let color = image(&s, WIDE, RENDER, copy);
    let motion = image(&s, MOTION, RENDER, copy);
    let depth = image(&s, DEPTH, RENDER, copy);
    let reactive = image(&s, REACTIVE, RENDER, copy);
    let out = TextureUsages::STORAGE_BINDING | TextureUsages::COPY_SRC;
    let result = image(&s, WIDE, DISPLAY, out);
    let shade = |row: u32| 0.25 + row as f32 / 256.;
    let texels: Vec<u16> = (0..RENDER[0] * RENDER[1])
        .flat_map(|i| [half(shade(i / RENDER[0])); 4])
        .collect();
    fill(&s.queue, &color, &texels, 8);
    let readback = s.device.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(DISPLAY[0] * DISPLAY[1]) * 8,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    for pixels in [0., 0.3, -0.3, 2.7] {
        let moved = [half(pixels / RENDER[0] as f32), 0].repeat(texels.len() / 4);
        fill(&s.queue, &motion, &moved, 4);
        upscaler.resize(&s.queue, RENDER, DISPLAY);
        let mut encoder = s.device.create_command_encoder(&Default::default());
        for frame in 0..12 {
            let inputs = Inputs {
                color: &color,
                exposure: None,
                depth: &depth,
                motion: &motion,
                reactive: &reactive,
                result: &result,
                jitter: [0.; 2],
                near: crate::view::NEAR,
                far: crate::view::FAR,
                fovy: 1.,
                delta_ms: 16.,
                sharpness: 0.,
                reset: frame == 0,
            };
            upscaler.record(&mut encoder, &inputs).expect("放大");
            let done = s.device.create_command_encoder(&Default::default());
            s.queue
                .submit([std::mem::replace(&mut encoder, done).finish()]);
        }
        let to = TexelCopyBufferInfo {
            buffer: &readback,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(DISPLAY[0] * 8),
                rows_per_image: None,
            },
        };
        encoder.copy_texture_to_buffer(result.as_image_copy(), to, result.size());
        s.queue.submit([encoder.finish()]);
        readback.slice(..).map_async(MapMode::Read, |_| {});
        s.device.poll(PollType::wait_indefinitely()).expect("读回");
        {
            let data = readback.slice(..).get_mapped_range();
            let texels: &[u16] = bytemuck::cast_slice(&data);
            for y in (16..240).step_by(16) {
                let got = unhalf(texels[((y * DISPLAY[0] + 128) * 4) as usize]);
                let want = shade(y / 2);
                assert!((got - want).abs() < 0.02, "移动 {pixels}：{got} {want}");
            }
        }
        readback.unmap();
    }
}
