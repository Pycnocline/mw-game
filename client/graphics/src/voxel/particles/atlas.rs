//! 内置小粒子图集：5 层 32×32 RGBA8 程序化贴图（烟、火花、气泡、水花、尘屑）。

use mw_scene::voxel::particles::ParticleSprite;
use wgpu::*;

const SIZE: u32 = 32;

fn hash2(x: u32, y: u32, seed: u32) -> f32 {
    let mut h =
        x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0x9e37_79b9);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.0
}

fn layer_pixels(layer: u32) -> Vec<u8> {
    let mut data = vec![0u8; (SIZE * SIZE * 4) as usize];
    let c = (SIZE as f32 - 1.0) * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = (x as f32 - c) / c;
            let dy = (y as f32 - c) / c;
            let r = (dx * dx + dy * dy).sqrt();
            let n = hash2(x / 2, y / 2, layer + 1);
            let (rgb, a) = match layer {
                // 0: 烟团（柔和云状边缘）
                0 => {
                    let edge = (1.0 - (r + (n - 0.5) * 0.35)).clamp(0.0, 1.0);
                    ([235u8, 235, 235], edge * edge)
                }
                // 1: 火花（锐利中心亮斑）
                1 => {
                    let core = (1.0 - r * 1.15).clamp(0.0, 1.0);
                    let glow = core * core * core;
                    ([255u8, 235, 210], glow)
                }
                // 2: 气泡（圆环加高光点）
                2 => {
                    let ring = (1.0 - ((r - 0.68).abs() / 0.24)).clamp(0.0, 1.0);
                    let hx = dx + 0.32;
                    let hy = dy + 0.32;
                    let hl = (1.0 - (hx * hx + hy * hy).sqrt() / 0.30).clamp(0.0, 1.0);
                    let a = (ring * 0.72 + hl * 0.85).clamp(0.0, 1.0);
                    ([230u8, 248, 255], a)
                }
                // 3: 水花（不规则亮滴）
                3 => {
                    let edge = (1.0 - (r * 1.1 + (n - 0.5) * 0.4)).clamp(0.0, 1.0);
                    ([225u8, 244, 255], edge * edge.sqrt())
                }
                // 4: 尘屑（方硬碎块）
                _ => {
                    let edge = if dx.abs() < 0.82 && dy.abs() < 0.82 {
                        (0.75 + 0.25 * n).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let tone = (205.0 + 45.0 * n).clamp(0.0, 255.0) as u8;
                    ([tone, tone, tone], edge)
                }
            };
            let idx = ((y * SIZE + x) * 4) as usize;
            data[idx] = rgb[0];
            data[idx + 1] = rgb[1];
            data[idx + 2] = rgb[2];
            data[idx + 3] = (a * 255.0).round() as u8;
        }
    }
    data
}

/// 在显存上创建并上传内置粒子图集纹理视图。
pub(super) fn create_sprite_array(device: &Device, queue: &Queue) -> TextureView {
    let layers = ParticleSprite::COUNT as u32;
    let tex = device.create_texture(&TextureDescriptor {
        label: Some("particle sprites"),
        size: Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for layer in 0..layers {
        let pixels = layer_pixels(layer);
        queue.write_texture(
            TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: Origin3d {
                    x: 0,
                    y: 0,
                    z: layer,
                },
                aspect: TextureAspect::All,
            },
            &pixels,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE * 4),
                rows_per_image: Some(SIZE),
            },
            Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
        );
    }
    tex.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..Default::default()
    })
}
