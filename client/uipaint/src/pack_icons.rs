use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use egui::{Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions};
use mw_items::{ItemId, ItemRegistry};

use crate::icons::{FlatIcons, IconSource};

/// 一张正方形图标：边长和按行排列的 RGBA 像素。
pub type IconPixels = (usize, Vec<u8>);

/// 读取材质包里的物品图标。包目录按顺序叠加，后面的覆盖前面的同名图标；
/// 没有图标的物品退回平面图标。
pub struct PackIcons {
    textures: HashMap<ItemId, TextureHandle>,
    fallback: FlatIcons,
}

fn read_png(path: &Path) -> Result<ColorImage, String> {
    let mut decoder = png::Decoder::new(File::open(path).map_err(|e| e.to_string())?);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width as usize, info.height as usize);
    let data = &buf[..info.buffer_size()];
    let rgba: Vec<Color32> = match info.color_type {
        png::ColorType::Rgba => data
            .chunks_exact(4)
            .map(|p| Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3]))
            .collect(),
        png::ColorType::Rgb => data
            .chunks_exact(3)
            .map(|p| Color32::from_rgb(p[0], p[1], p[2]))
            .collect(),
        png::ColorType::GrayscaleAlpha => data
            .chunks_exact(2)
            .map(|p| Color32::from_rgba_unmultiplied(p[0], p[0], p[0], p[1]))
            .collect(),
        png::ColorType::Grayscale => data.iter().map(|&g| Color32::from_gray(g)).collect(),
        png::ColorType::Indexed => return Err("未展开的索引色图片".into()),
    };
    if w == 0 || h == 0 || rgba.len() != w * h {
        return Err("图片尺寸异常".into());
    }
    Ok(ColorImage::new([w, h], rgba))
}

impl PackIcons {
    /// 损坏或缺失的图标文件跳过，并把原因收集到第二个返回值里，由调用方决定是否记录。
    pub fn load(ctx: &Context, packs: &[PathBuf], items: &ItemRegistry) -> (Self, Vec<String>) {
        let mut textures = HashMap::new();
        let mut problems = Vec::new();
        for id in items.ids() {
            let name = items.get(id).icon_name();
            // 后面的包优先；某个包里的文件损坏时，退回更靠前的包。
            for dir in packs.iter().rev() {
                let path = dir.join("textures/item").join(format!("{name}.png"));
                if !path.is_file() {
                    continue;
                }
                match read_png(&path) {
                    Ok(image) => {
                        let tex = ctx.load_texture(
                            format!("item/{name}"),
                            image,
                            TextureOptions::NEAREST,
                        );
                        textures.insert(id, tex);
                        break;
                    }
                    Err(e) => problems.push(format!("{}：{e}", path.display())),
                }
            }
        }
        (
            Self {
                textures,
                fallback: FlatIcons,
            },
            problems,
        )
    }

    /// 给还没有图标的物品补图：`draw` 按图标名给出边长和 RGBA 像素，给不出的仍用平面图标。
    pub fn fill(
        &mut self,
        ctx: &Context,
        items: &ItemRegistry,
        draw: &dyn Fn(&str) -> Option<IconPixels>,
    ) {
        for id in items.ids() {
            if self.textures.contains_key(&id) {
                continue;
            }
            let name = items.get(id).icon_name();
            if let Some((side, px)) = draw(name) {
                let image = ColorImage::from_rgba_unmultiplied([side, side], &px);
                let tex = ctx.load_texture(format!("item/{name}"), image, TextureOptions::NEAREST);
                self.textures.insert(id, tex);
            }
        }
    }

    /// 这个物品是否有图片图标，没有的画平面图标。
    pub fn has(&self, item: ItemId) -> bool {
        self.textures.contains_key(&item)
    }

    pub fn loaded(&self) -> usize {
        self.textures.len()
    }
}

impl IconSource for PackIcons {
    fn paint(&self, painter: &Painter, rect: Rect, item: ItemId, color: Color32) {
        match self.textures.get(&item) {
            Some(t) => {
                let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                painter.image(t.id(), rect.shrink(1.0), uv, Color32::WHITE);
            }
            None => self.fallback.paint(painter, rect, item, color),
        }
    }
}
