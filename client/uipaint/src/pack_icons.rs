use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};

use egui::{Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions};
use mw_items::{ItemId, ItemRegistry};

use crate::icons::{FlatIcons, IconSource};

/// 一张正方形图标：边长和按行排列的 RGBA 像素。
pub type IconPixels = (usize, Vec<u8>);

/// 按图标名给出边长和 RGBA 像素的画图函数。
type Draw = Box<dyn Fn(&str) -> Option<IconPixels>>;

/// 读取材质包里的物品图标。包目录按顺序叠加，后面的覆盖前面的同名图标；
/// 没有图标的物品退回平面图标。图标到第一次用到时才读盘、解码、上传，
/// 开局开销不随物品总数增长。
pub struct PackIcons {
    ctx: Context,
    slots: HashMap<ItemId, Slot>,
    draw: Option<Draw>,
    problems: RefCell<Vec<String>>,
    fallback: FlatIcons,
}

struct Slot {
    name: String,
    /// 带这个图标的文件，优先的在前。
    files: Vec<PathBuf>,
    texture: OnceCell<Option<TextureHandle>>,
}

/// 一个包目录里有图标文件的名字。
fn icon_files(dir: &Path) -> HashSet<String> {
    let Ok(entries) = std::fs::read_dir(dir.join("textures/item")) else {
        return HashSet::new();
    };
    entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name();
            Some(name.to_str()?.strip_suffix(".png")?.to_owned())
        })
        .collect()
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
    /// 只记下每个物品的图标在哪个包里，不读图片。
    pub fn load(ctx: &Context, packs: &[PathBuf], items: &ItemRegistry) -> Self {
        let present: Vec<HashSet<String>> = packs.iter().map(|d| icon_files(d)).collect();
        let slots = items
            .ids()
            .map(|id| {
                let name = items.get(id).icon_name().to_owned();
                let files = packs
                    .iter()
                    .zip(&present)
                    .rev()
                    .filter(|(_, names)| names.contains(&name))
                    .map(|(dir, _)| dir.join("textures/item").join(format!("{name}.png")))
                    .collect();
                let slot = Slot {
                    name,
                    files,
                    texture: OnceCell::new(),
                };
                (id, slot)
            })
            .collect();
        Self {
            ctx: ctx.clone(),
            slots,
            draw: None,
            problems: RefCell::default(),
            fallback: FlatIcons,
        }
    }

    /// 给包里没有图标的物品补图：`draw` 在用到时按图标名给出像素，给不出的仍用平面图标。
    /// 要在画第一个图标之前调用。
    pub fn fill(&mut self, draw: impl Fn(&str) -> Option<IconPixels> + 'static) {
        self.draw = Some(Box::new(draw));
    }

    fn texture(&self, item: ItemId) -> Option<&TextureHandle> {
        let slot = self.slots.get(&item)?;
        slot.texture.get_or_init(|| self.upload(slot)).as_ref()
    }

    /// 后面的包优先；某个包里的文件损坏时，退回更靠前的包，都没有再现画。
    fn upload(&self, slot: &Slot) -> Option<TextureHandle> {
        let from_file = slot.files.iter().find_map(|path| {
            read_png(path)
                .map_err(|e| {
                    let problem = format!("{}：{e}", path.display());
                    self.problems.borrow_mut().push(problem);
                })
                .ok()
        });
        let image = from_file.or_else(|| {
            let (side, px) = self.draw.as_ref()?(&slot.name)?;
            Some(ColorImage::from_rgba_unmultiplied([side, side], &px))
        })?;
        let name = format!("item/{}", slot.name);
        Some(self.ctx.load_texture(name, image, TextureOptions::NEAREST))
    }

    /// 损坏或缺失的图标文件跳过，原因攒在这里，由调用方取走并决定是否记录。
    pub fn take_problems(&self) -> Vec<String> {
        self.problems.take()
    }

    /// 这个物品是否有图片图标，没有的画平面图标。会立即读取它的图标。
    pub fn has(&self, item: ItemId) -> bool {
        self.texture(item).is_some()
    }

    /// 已经读进来的图标数。
    pub fn loaded(&self) -> usize {
        let done = |s: &&Slot| s.texture.get().is_some_and(Option::is_some);
        self.slots.values().filter(done).count()
    }
}

impl IconSource for PackIcons {
    fn paint(&self, painter: &Painter, rect: Rect, item: ItemId, color: Color32) {
        match self.texture(item) {
            Some(t) => {
                let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                painter.image(t.id(), rect.shrink(1.0), uv, Color32::WHITE);
            }
            None => self.fallback.paint(painter, rect, item, color),
        }
    }
}
