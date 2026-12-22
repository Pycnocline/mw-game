//! Item icons drawn from a block's own boxes and textures, seen from above one corner.
//! All CPU. The view and shading match `tools/pack_iso_parts.py`, which draws the icons
//! that are shipped as files.
use mw_scene::voxel::parts_spec::{BoxSpec, PartSpec};

use super::compose::Image;

/// Pack units per block edge.
const EDGE: f32 = 16.0;
/// World box units per pack unit, see `parts_spec`.
const UNIT: f32 = 2.0;
/// A start point well outside the block.
const FAR: f32 = 64.0;
/// Face indexes of `parts_spec::FACE_KEYS` that the view shows, with their brightness.
const WEST: (usize, f32) = (1, 0.62);
const UP: (usize, f32) = (2, 1.0);
const NORTH: (usize, f32) = (5, 0.82);

/// The boxes that stand for a whole model: a connector or fence shows a straight run.
pub fn icon_boxes(spec: &PartSpec) -> Vec<BoxSpec> {
    let full = (EDGE * UNIT) as u8;
    let mirrored = spec.arm.iter().map(|b| {
        let mut b = b.clone();
        (b.from[0], b.to[0]) = (full - b.to[0], full - b.from[0]);
        b
    });
    let straight = spec.core.iter().chain(&spec.arm).cloned().chain(mirrored);
    straight.chain(spec.boxes.iter().cloned()).collect()
}

/// Draws `boxes` into a square icon. `tile(box, face)` gives the image on one face. Leans and
/// quarter turns are left out, so every model shows the side it was authored with. `None` when
/// nothing would be visible.
pub fn block_icon<'a>(
    boxes: &[BoxSpec],
    tile: &dyn Fn(&BoxSpec, usize) -> Option<&'a Image>,
    size: u32,
) -> Option<Image> {
    let mut px = vec![0; (size * size * 4) as usize];
    let step = EDGE / size as f32;
    let mut hits = Vec::new();
    for (i, out) in px.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % size, i as u32 / size);
        let (sx, sy) = ((x as f32 + 0.5) * step, (y as f32 + 0.5) * step);
        // The sight line runs along (1, -1, 1).
        let z = 2.0 * (sx - EDGE / 2.0) - FAR;
        let start = [-FAR, (4.0 * (EDGE - sy) + FAR - z) / 2.0, z];
        hits.clear();
        hits.extend(boxes.iter().filter_map(|b| hit(b, start)));
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(t, b, (face, light)) in &hits {
            let at = [start[0] + t, start[1] - t, start[2] + t];
            let color = tile(b, face).map_or([0; 4], |image| texel(image, face, at));
            if color[3] > 0 {
                for c in 0..3 {
                    out[c] = (color[c] as f32 * light) as u8;
                }
                out[3] = color[3];
                break;
            }
        }
    }
    px.chunks_exact(4)
        .any(|p| p[3] > 0)
        .then(|| Image::new(size, size, px))?
}

/// Where the sight line enters a box: distance, box, and the face it goes through.
fn hit(b: &BoxSpec, start: [f32; 3]) -> Option<(f32, &BoxSpec, (usize, f32))> {
    let lo = b.from.map(|v| v as f32 / UNIT);
    let hi = b.to.map(|v| v as f32 / UNIT);
    let enter = [
        (lo[0] - start[0], WEST),
        (start[1] - hi[1], UP),
        (lo[2] - start[2], NORTH),
    ];
    let leave = (hi[0] - start[0])
        .min(start[1] - lo[1])
        .min(hi[2] - start[2]);
    let (t, face) = enter.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    (t < leave).then_some((t, b, face))
}

fn texel(image: &Image, face: usize, [x, y, z]: [f32; 3]) -> [u8; 4] {
    let (u, v) = match face {
        f if f == UP.0 => (x, z),
        f if f == WEST.0 => (z, EDGE - y),
        _ => (EDGE - x, EDGE - y),
    };
    let side = image.width.min(image.height);
    let cell = |v: f32| ((v * side as f32 / EDGE).max(0.0) as u32).min(side - 1);
    let i = ((cell(v) * image.width + cell(u)) * 4) as usize;
    [0, 1, 2, 3].map(|c| image.px[i + c])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(from: [u8; 3], to: [u8; 3]) -> BoxSpec {
        BoxSpec {
            from,
            to,
            faces: std::array::from_fn(|_| String::new()),
            tilt: None,
            glow: false,
            flame: false,
        }
    }

    fn plain(rgba: [u8; 4]) -> Image {
        Image::new(1, 1, rgba.to_vec()).unwrap()
    }

    fn at(image: &Image, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * image.width + x) * 4) as usize;
        [0, 1, 2, 3].map(|c| image.px[i + c])
    }

    #[test]
    fn a_cube_shows_top_front_and_side_in_falling_brightness() {
        let white = plain([200, 200, 200, 255]);
        let cube = solid([0; 3], [32; 3]);
        let icon = block_icon(&[cube], &|_, _| Some(&white), 32).unwrap();
        assert_eq!(at(&icon, 16, 6)[0], 200);
        assert_eq!(at(&icon, 6, 20)[0], 164);
        assert_eq!(at(&icon, 26, 20)[0], 124);
        assert_eq!(at(&icon, 0, 0)[3], 0, "the corners stay clear");
    }

    #[test]
    fn a_nearer_box_hides_a_farther_one_unless_it_is_clear() {
        let (near, far) = (
            solid([0, 0, 0], [8, 32, 8]),
            solid([24, 0, 24], [32, 32, 32]),
        );
        let (red, blue, clear) = (
            plain([255, 0, 0, 255]),
            plain([0, 0, 255, 255]),
            plain([0; 4]),
        );
        let pair = [far, near.clone()];
        let seen = |front: &Image| {
            let icon = block_icon(
                &pair,
                &|b, _| Some(if *b == near { front } else { &blue }),
                32,
            );
            at(&icon.unwrap(), 16, 14)
        };
        assert!(seen(&red)[0] > 0);
        assert!(seen(&clear)[2] > 0);
    }

    #[test]
    fn nothing_visible_is_no_icon_and_arms_run_both_ways() {
        assert!(block_icon(&[solid([0; 3], [32; 3])], &|_, _| None, 16).is_none());
        let spec = PartSpec {
            core: vec![solid([12; 3], [20; 3])],
            arm: vec![solid([20, 12, 12], [32, 20, 20])],
            ..Default::default()
        };
        let boxes = icon_boxes(&spec);
        assert_eq!(boxes.len(), 3);
        assert_eq!((boxes[2].from[0], boxes[2].to[0]), (0, 12));
    }
}
