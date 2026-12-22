//! 一样东西拿在手上长什么样：从材质包取贴图和形状，拼成手坐标系的网格。

use glam::{Mat4, Vec3};
use mw_graphics::voxel::{block_icon::icon_boxes, compose::Image, pack_load::PackStack};
use mw_scene::voxel::held::{self, Grip, Quad, ARM_IMAGES};
use mw_scene::voxel::parts_spec::Templates;
use serde_json::Value;
use std::collections::HashMap;

/// 取方块面图时的边长与气候，和物品栏图标一致。
const SIZE: u32 = 64;
const CLIMATE: (f32, f32) = (0.6, 0.5);
/// 手臂用哪一套皮肤贴图；包里没有时用中性色。
const SKIN: &str = "base:player_smith";
/// 中性的衣袖、手套、皮肤。
const PLAIN: [[u8; 3]; 3] = [[104, 108, 118], [128, 98, 72], [198, 158, 130]];

/// 拿着的东西。
pub struct Thing {
    pub quads: Vec<Quad>,
    /// `quads` 里的 `image` 指向这里。
    pub images: Vec<Image>,
    /// 东西自己在手里的朝向和大小。
    pub local: Mat4,
    /// 手里会动的火苗和各自的底色。
    pub flames: Vec<(held::Flame, [f32; 3])>,
}

pub struct Assets {
    stack: PackStack,
    templates: Templates,
    blocks: Value,
    icons: HashMap<String, String>,
}

impl Assets {
    pub fn load() -> Result<Self, String> {
        let dir = crate::voxel_pack::pack_dir().ok_or("找不到材质包目录")?;
        let read = |f: &str| std::fs::read_to_string(dir.join(f)).map_err(|e| format!("{f}：{e}"));
        let json =
            |f: &str| serde_json::from_str::<Value>(&read(f)?).map_err(|e| format!("{f}：{e}"));
        let table = json("models/icons.json").unwrap_or_default();
        let icons = table["icons"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|i| Some((i["key"].as_str()?.into(), i["texture"].as_str()?.into())));
        Ok(Self {
            stack: crate::voxel_pack::load_stack()?,
            templates: Templates::parse(&read("models/templates.json")?)?,
            blocks: json("blocks.json")?,
            icons: icons.collect(),
        })
    }

    #[cfg(test)]
    pub fn block_names(&self) -> Vec<String> {
        let table = self.blocks["blocks"].as_object();
        table.into_iter().flat_map(|t| t.keys().cloned()).collect()
    }

    /// 手臂的三张贴图，顺序同 [`ARM_IMAGES`]。
    pub fn arm(&self) -> Vec<Image> {
        let skin = |part: &str, plain: [u8; 3]| {
            let drawn = self.icons.get(&format!("{SKIN}_{part}"));
            drawn
                .and_then(|name| self.stack.texture(name))
                .map_or_else(|| flat(plain), Image::first_frame)
        };
        ARM_IMAGES
            .iter()
            .zip(PLAIN)
            .map(|(p, c)| skin(p, c))
            .collect()
    }

    /// 方块 `name`（带命名空间）。花草和带形状的方块按它们的样子，其余是整格小方块。
    pub fn block(&self, name: &str) -> Option<Thing> {
        let entry = self.blocks["blocks"].get(name)?;
        if entry["model"] == "cross" {
            let flat = self
                .stack
                .texture(entry["texture"].as_str()?)?
                .first_frame();
            return Some(flat_thing(flat));
        }
        if let Some(parts) = entry.get("parts") {
            let boxes = icon_boxes(&self.templates.expand(parts).ok()?);
            let mut names: Vec<&str> = boxes
                .iter()
                .flat_map(|b| b.faces.iter().map(String::as_str))
                .collect();
            names.sort_unstable();
            names.dedup();
            let images = names
                .iter()
                .map(|n| self.stack.texture(n).map(Image::first_frame))
                .collect::<Option<Vec<_>>>()?;
            let quads = held::boxes(&boxes, &|b, face| {
                names.binary_search(&b.faces[face].as_str()).unwrap_or(0) as u16
            });
            let flames = held::flames(&boxes, &|b| {
                names.binary_search(&b.faces[4].as_str()).unwrap_or(0) as u16
            });
            let flames = flames
                .into_iter()
                .map(|f| (f, average(&images[usize::from(f.image)])))
                .collect();
            // 细的东西（火把之类）按原比例缩小后看不清，放大一些。
            let thin = quads
                .iter()
                .flat_map(|q| q.pos)
                .all(|p| p[0].abs().max(p[2].abs()) < held::CUBE_SIZE / 4.);
            let local = if thin {
                Mat4::from_translation(Vec3::new(0., -0.08, 0.)) * Mat4::from_scale(Vec3::splat(2.))
            } else {
                Mat4::from_rotation_y(0.75)
            };
            return Some(Thing {
                quads,
                images,
                local,
                flames,
            });
        }
        let images = (0..6)
            .map(|face| self.stack.face_image(name, face, SIZE, CLIMATE))
            .collect::<Option<Vec<_>>>()?;
        Some(Thing {
            quads: held::cube(),
            images,
            local: Mat4::from_translation(Vec3::new(0., -0.02, -0.02))
                * Mat4::from_rotation_x(0.12)
                * Mat4::from_rotation_y(0.72)
                * Mat4::from_scale(Vec3::splat(0.8)),
            flames: Vec::new(),
        })
    }

    /// 物品 `key` 的图标挤出厚度；`icon` 是物品表里写的贴图名。
    pub fn item(&self, key: &str, icon: &str) -> Option<Thing> {
        // 图标清单里很多物品还是通用包裹，物品栏另按物品表的名字取图，这里同样优先。
        let listed = self.icons.get(&format!("base:{key}"));
        let image = listed
            .filter(|n| *n != "item/parcel")
            .and_then(|n| self.stack.texture(n))
            .or_else(|| self.stack.texture(&format!("item/{icon}")))
            .or_else(|| self.stack.texture("item/parcel"))?;
        Some(flat_thing(image.first_frame()))
    }
}

/// 图标做的薄片。斜着画的长柄工具握柄，别的托底。
fn flat_thing(image: Image) -> Thing {
    let grip = Grip::of(&image.px, image.width, image.height);
    let quads = held::slab(&image.px, image.width, image.height, grip);
    // 图标的右边朝左前方，画面朝向镜头。
    let turn = Mat4::from_rotation_y(std::f32::consts::PI + 0.62);
    // 长柄工具要长出手去，托着的小东西缩小一些。
    let lean = match grip {
        Grip::Handle => Mat4::from_rotation_x(-0.12),
        Grip::Base => Mat4::from_scale(Vec3::splat(0.62)),
    };
    Thing {
        quads,
        images: vec![image],
        local: turn * lean,
        flames: Vec::new(),
    }
}

/// 整张图的平均色，火苗拿它当底色（世界里取的是最小一级贴图）。
fn average(image: &Image) -> [f32; 3] {
    let n = (image.px.len() / 4).max(1) as f32;
    let sum = image.px.chunks_exact(4).fold([0.; 3], |mut sum, p| {
        for k in 0..3 {
            sum[k] += f32::from(p[k]);
        }
        sum
    });
    sum.map(|v| v / n / 255.)
}

fn flat([r, g, b]: [u8; 3]) -> Image {
    Image {
        width: 1,
        height: 1,
        px: vec![r, g, b, 255],
    }
}
