//! 图标图像像素工具：PNG 解码、错误棋盘格生成、模板上色与图层叠加。

use std::fs::File;
use std::path::Path;

/// 解码后的原始 RGBA 图像（允许非正方形，用于上传兼容旧贴图）。
#[derive(Clone)]
pub(crate) struct RawImage {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) px: Vec<u8>,
}

/// 一张正方形图标：边长和按行排列的 RGBA 像素。
pub type IconPixels = (usize, Vec<u8>);

/// 读取 PNG 文件为未预乘 RGBA8。
pub(crate) fn read_png_rgba(path: &Path) -> Result<RawImage, String> {
    let mut decoder = png::Decoder::new(File::open(path).map_err(|e| e.to_string())?);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (width, height) = (info.width as usize, info.height as usize);
    let data = &buf[..info.buffer_size()];
    let px: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => data
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("未展开的索引色图片".into()),
    };
    if width == 0 || height == 0 || px.len() != width * height * 4 {
        return Err("图片尺寸异常".into());
    }
    Ok(RawImage { width, height, px })
}

/// 生成高对比洋红/黑棋盘格错误贴图。
pub(crate) fn error_pixels(side: usize) -> IconPixels {
    let side = side.max(2);
    let cell = (side / 2).max(1);
    let px = (0..side * side)
        .flat_map(|i| {
            let (x, y) = (i % side, i / side);
            if (x / cell + y / cell).is_multiple_of(2) {
                [255, 0, 255, 255]
            } else {
                [0, 0, 0, 255]
            }
        })
        .collect();
    (side, px)
}

/// 模板红通道 0..=4 选色阶，透明度作遮罩。
pub(crate) fn apply_template(tpl: &RawImage, ramp: &[[u8; 4]; 5]) -> RawImage {
    let mut px = vec![0u8; tpl.px.len()];
    for (dst, src) in px.chunks_exact_mut(4).zip(tpl.px.chunks_exact(4)) {
        if src[3] != 0 {
            let tone = ramp[(src[0] as usize).min(4)];
            dst.copy_from_slice(&[tone[0], tone[1], tone[2], src[3]]);
        }
    }
    RawImage {
        width: tpl.width,
        height: tpl.height,
        px,
    }
}

/// 按未预乘 Porter-Duff over 把 `top` 叠到 `base` 上。尺寸不同时最近邻缩放 `top`。
pub(crate) fn alpha_composite(mut base: RawImage, top: &RawImage) -> RawImage {
    let owned;
    let src = if base.width == top.width && base.height == top.height {
        top
    } else {
        owned = resize_nearest(top, base.width, base.height);
        &owned
    };
    for (b, t) in base.px.chunks_exact_mut(4).zip(src.px.chunks_exact(4)) {
        let ta = t[3] as u32;
        if ta == 0 {
            continue;
        }
        if ta == 255 {
            b.copy_from_slice(t);
            continue;
        }
        let ba = b[3] as u32;
        let out_a = ta * 255 + ba * (255 - ta);
        for c in 0..3 {
            let num = t[c] as u32 * ta * 255 + b[c] as u32 * ba * (255 - ta);
            b[c] = ((num + out_a / 2) / out_a) as u8;
        }
        b[3] = ((out_a + 127) / 255) as u8;
    }
    base
}

fn resize_nearest(img: &RawImage, width: usize, height: usize) -> RawImage {
    let mut px = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        let sy = y * img.height / height;
        for x in 0..width {
            let sx = x * img.width / width;
            let i = (sy * img.width + sx) * 4;
            px.extend_from_slice(&img.px[i..i + 4]);
        }
    }
    RawImage { width, height, px }
}
