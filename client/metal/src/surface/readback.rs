//! GPU 纹理回读（`BGRA8Unorm` / `RGBA8Unorm` / `RGBA16Float`）与 PNG 写出。
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlitCommandEncoder, MTLBuffer, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue,
    MTLDevice, MTLOrigin, MTLPixelFormat, MTLResourceOptions, MTLSize, MTLTexture,
};

/// 将任意 `BGRA8Unorm` / `RGBA8Unorm` / `RGBA16Float` 纹理回读为紧凑 RGBA8 字节数组。
pub(crate) fn readback_rgba(
    device: &ProtocolObject<dyn MTLDevice>,
    queue: &ProtocolObject<dyn MTLCommandQueue>,
    texture: &ProtocolObject<dyn MTLTexture>,
) -> Result<(u32, u32, Vec<u8>), String> {
    let width = texture.width();
    let height = texture.height();
    let format = texture.pixelFormat();
    let bpp: usize = match format {
        MTLPixelFormat::BGRA8Unorm | MTLPixelFormat::RGBA8Unorm => 4,
        MTLPixelFormat::RGBA16Float => 8,
        other => return Err(format!("不支持回读的像素格式: {other:?}")),
    };
    let row_bytes = (width * bpp).div_ceil(256) * 256;
    let total_bytes = row_bytes * height;
    let staging = device
        .newBufferWithLength_options(total_bytes, MTLResourceOptions::StorageModeShared)
        .ok_or_else(|| "分配回读 MTLBuffer 失败".to_string())?;
    let cmd = queue
        .commandBuffer()
        .ok_or_else(|| "创建回读命令缓冲失败".to_string())?;
    let blit = cmd
        .blitCommandEncoder()
        .ok_or_else(|| "创建回读 Blit 编码器失败".to_string())?;
    let origin = MTLOrigin { x: 0, y: 0, z: 0 };
    let size = MTLSize {
        width,
        height,
        depth: 1,
    };
    // SAFETY: 目标缓冲按 256 字节对齐分配，长度覆盖全部像素行。
    unsafe {
        blit.copyFromTexture_sourceSlice_sourceLevel_sourceOrigin_sourceSize_toBuffer_destinationOffset_destinationBytesPerRow_destinationBytesPerImage(
            texture,
            0,
            0,
            origin,
            size,
            &staging,
            0,
            row_bytes,
            total_bytes,
        );
    }
    blit.endEncoding();
    cmd.commit();
    cmd.waitUntilCompleted();

    // SAFETY: GPU 已完成回读写入，共享缓冲在 CPU 可直接读取。
    let raw = unsafe {
        std::slice::from_raw_parts(staging.contents().as_ptr().cast::<u8>(), total_bytes)
    };
    let mut out = vec![0u8; width * height * 4];
    for y in 0..height {
        let src_row = &raw[y * row_bytes..y * row_bytes + width * bpp];
        let dst_row = &mut out[y * width * 4..(y + 1) * width * 4];
        convert_row(format, src_row, dst_row);
    }
    Ok((width as u32, height as u32, out))
}

fn convert_row(format: MTLPixelFormat, src: &[u8], dst: &mut [u8]) {
    match format {
        MTLPixelFormat::BGRA8Unorm => {
            for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
                d[3] = s[3];
            }
        }
        MTLPixelFormat::RGBA8Unorm => dst.copy_from_slice(src),
        MTLPixelFormat::RGBA16Float => {
            for (s, d) in src.chunks_exact(8).zip(dst.chunks_exact_mut(4)) {
                for c in 0..4 {
                    let bits = u16::from_le_bytes([s[c * 2], s[c * 2 + 1]]);
                    let v = f16_to_f32(bits).clamp(0.0, 1.0);
                    d[c] = (v * 255.0 + 0.5) as u8;
                }
            }
        }
        _ => {}
    }
}

fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits >> 15) as u32) << 31;
    let exp = ((bits >> 10) & 0x1f) as u32;
    let frac = (bits & 0x03ff) as u32;
    if exp == 0 {
        if frac == 0 {
            return f32::from_bits(sign);
        }
        let mut f = frac;
        let mut e = 127i32 - 14;
        while (f & 0x0400) == 0 {
            f <<= 1;
            e -= 1;
        }
        f &= 0x03ff;
        f32::from_bits(sign | ((e as u32) << 23) | (f << 13))
    } else if exp == 31 {
        f32::from_bits(sign | (0xff << 23) | (frac << 13))
    } else {
        f32::from_bits(sign | ((exp + 127 - 15) << 23) | (frac << 13))
    }
}

/// 将 RGBA8 图像写入 PNG 文件（自动创建父目录）。
pub(crate) fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建截图目录失败: {e}"))?;
        }
    }
    let file = File::create(path).map_err(|e| format!("创建 PNG 文件失败: {e}"))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| format!("写入 PNG 文件头失败: {e}"))?;
    writer
        .write_image_data(rgba)
        .map_err(|e| format!("写入 PNG 像素数据失败: {e}"))
}
