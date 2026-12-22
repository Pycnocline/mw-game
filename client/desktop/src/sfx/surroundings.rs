//! 听者周围的环境：头在不在水里，头顶有没有遮挡。

use mw_audio::{Surface, Surroundings};
use mw_world::BlockPos;

/// 头顶往上找几格算有顶。
const ROOF_REACH: i32 = 12;

/// `surface` 返回某格的材质，空气为 `None`。树叶和草不算屋顶。
pub(super) fn around(eye: [f32; 3], surface: impl Fn(BlockPos) -> Option<Surface>) -> Surroundings {
    let [x, y, z] = eye.map(|v| v.floor() as i32);
    let underwater = surface(BlockPos::new(x, y, z)) == Some(Surface::Water);
    let sheltered = (1..=ROOF_REACH).any(|up| {
        surface(BlockPos::new(x, y + up, z))
            .is_some_and(|s| !matches!(s, Surface::Grass | Surface::Water))
    });
    Surroundings {
        underwater,
        sheltered,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_roof_shelters_but_leaves_and_open_sky_do_not() {
        let eye = [0.5, 1.5, 0.5];
        let at = |height, surface| move |p: BlockPos| (p.y == height).then_some(surface);
        assert!(!around(eye, |_| None).sheltered);
        assert!(around(eye, at(5, Surface::Stone)).sheltered);
        assert!(!around(eye, at(5, Surface::Grass)).sheltered);
        assert!(around(eye, at(1, Surface::Water)).underwater);
    }
}
