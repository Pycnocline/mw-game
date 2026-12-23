//! 标签牌的实体画法：管身没接臂的面上贴一块深色小板，板上用小方块拼出标签图标。

use mw_play::TagPlate;
use mw_scene::scene::Cube;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// 板底颜色。
const BACK: u32 = 0x1a212c;
/// 图标在贴图里占的区域：从第 4 像素起 8×8。
const FROM: usize = 4;
const SPAN: usize = 8;

/// 从默认材质包读一次的牌子数据。
struct Art {
    /// 每种管线的管身半宽（格）。
    radius: BTreeMap<String, f32>,
    /// 每个图标逐行的亮点位图。
    icons: Vec<[u8; SPAN]>,
    colors: Vec<u32>,
}

fn art() -> &'static Art {
    static ART: OnceLock<Art> = OnceLock::new();
    ART.get_or_init(load)
}

/// 读不到的部分留空，对应的牌子不画。
fn load() -> Art {
    let blocks = include_str!("../../../assets/packs/default/blocks.json");
    let tags = include_str!("../../../assets/packs/default/models/tags.json");
    let radius = serde_json::from_str::<serde_json::Value>(blocks)
        .ok()
        .and_then(|v| v.get("blocks").unwrap_or(&v).as_object().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(name, spec)| {
            let lo = spec["tag_overlay"]["params"]["lo"].as_f64()?;
            Some((name, ((8.0 - lo) / 16.0) as f32))
        })
        .collect();
    let palette = crate::tag_palette::parse(tags).ok();
    let stack = crate::voxel_pack::load_stack().ok();
    let icons = (0..palette.as_ref().map_or(0, |p| p.icons))
        .map(|i| {
            let name = format!("tag_icon_{i}");
            let image = stack.as_ref().and_then(|s| s.texture(&name));
            image.map_or([0; SPAN], |image| {
                let image = image.first_frame();
                let width = image.width as usize;
                glyph(&image.px, width)
            })
        })
        .collect();
    let colors = palette.map_or_else(Vec::new, |p| {
        let pack = |c: [u8; 3]| u32::from_be_bytes([0, c[0], c[1], c[2]]);
        p.colors.into_iter().map(pack).collect()
    });
    Art {
        radius,
        icons,
        colors,
    }
}

/// 贴图里白色的像素记成位图。16 像素以外的高清贴图按比例取样。
fn glyph(rgba: &[u8], width: usize) -> [u8; SPAN] {
    let scale = (width / 16).max(1);
    let lit = |x: usize, y: usize| {
        let i = ((y * scale) * width + x * scale) * 4;
        rgba.get(i..i + 4)
            .is_some_and(|p| p[0] > 200 && p[1] > 200 && p[2] > 200 && p[3] > 0)
    };
    std::array::from_fn(|row| {
        (0..SPAN).fold(0, |bits, x| {
            bits | (u8::from(lit(FROM + x, FROM + row)) << x)
        })
    })
}

/// 本帧要画的全部标签牌。
pub fn tag_cubes(plates: &[TagPlate]) -> Vec<Cube> {
    if plates.is_empty() {
        return Vec::new();
    }
    let art = art();
    let mut out = Vec::new();
    for plate in plates {
        let (Some(&r), Some(icon), Some(&color)) = (
            art.radius.get(&plate.block),
            art.icons.get(usize::from(plate.icon)),
            art.colors.get(usize::from(plate.color)),
        ) else {
            continue;
        };
        for &face in &plate.open {
            face_cubes(&mut out, plate.cell, face, r, icon, color);
        }
    }
    out
}

/// 一面的底板和图标；图标横向连着的像素并成一条。
fn face_cubes(
    out: &mut Vec<Cube>,
    cell: [i32; 3],
    face: [i32; 3],
    radius: f32,
    icon: &[u8; SPAN],
    color: u32,
) {
    let side = (radius * 2.0).max(0.25);
    let n = face.map(|v| v as f32);
    // 图标的右方向和上方向：侧面上方朝天，顶面和底面的右方向朝东。
    let (right, up) = match face[1] {
        0 => ([n[2], 0.0, -n[0]], [0.0, 1.0, 0.0]),
        y => ([1.0, 0.0, 0.0], [0.0, 0.0, -y as f32]),
    };
    let mut slab = |u: f32, v: f32, lift: f32, w: f32, h: f32, color: u32, glow: f32| {
        out.push(Cube {
            center: std::array::from_fn(|i| {
                f64::from(cell[i])
                    + f64::from(0.5 + n[i] * (radius + lift) + right[i] * u + up[i] * v)
            }),
            size: std::array::from_fn(|i| right[i].abs() * w + up[i].abs() * h + n[i].abs() * 0.01),
            color,
            glow,
        });
    };
    slab(0.0, 0.0, 0.01, side, side, BACK, 0.0);
    let pixel = side * 0.9 / SPAN as f32;
    let at = |i: f32| (i - SPAN as f32 / 2.0) * pixel;
    for (row, &bits) in icon.iter().enumerate() {
        let mut x = 0;
        while x < SPAN {
            let run = (x..SPAN).take_while(|&i| bits & (1 << i) != 0).count();
            if run > 0 {
                let u = at(x as f32 + run as f32 / 2.0);
                let v = -at(row as f32 + 0.5);
                slab(u, v, 0.02, run as f32 * pixel, pixel, color, 0.6);
            }
            x += run.max(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tagged_pipe_gets_a_plate_and_an_icon_on_each_open_face() {
        let plate = TagPlate {
            cell: [0; 3],
            block: "base:cable_t0".into(),
            open: vec![[0, 1, 0]],
            icon: 0,
            color: 0,
        };
        let cubes = tag_cubes(std::slice::from_ref(&plate));
        assert!(cubes.len() > 1, "底板加图标");
        assert_eq!(cubes[0].color, BACK);
        assert!(cubes.iter().all(|c| c.center[1] > 0.5), "都在顶面上");
        let both = TagPlate {
            open: vec![[0, 1, 0], [1, 0, 0]],
            ..plate
        };
        assert_eq!(tag_cubes(&[both]).len(), cubes.len() * 2);
    }
}
