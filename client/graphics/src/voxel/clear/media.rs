//! 透明方块里面是什么：每种介质吸多少光、多浑浊。编号记在细节图里，数值放进一张小表。
use crate::voxel::surface::Surface;
use bytemuck::{Pod, Zeroable};
use mw_scene::voxel::glow::Inside;

/// 细节图只留了 4 位给编号，0 是没有写 `inside` 的薄片。
pub const MOST: usize = 15;
/// 一格里最多挡掉这么多，再高对数会发散。
const LEAST_LEFT: f32 = 0.002;

/// 着色器里的 `Media`。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Table {
    pub liquids: [u32; 4],
    /// 每格吸收多少（红绿蓝）和散射多少，第 0 项不用。
    pub items: [[f32; 4]; MOST + 1],
}

/// 一格厚的 `inside` 换成每格的吸收和散射系数。
fn coefficients(inside: Inside) -> [f32; 4] {
    let lost = |left: f32| -left.max(LEAST_LEFT).ln();
    // 颜色按显示空间写，和贴图一样换成线性。
    let [r, g, b] = inside.tint.map(|c| lost((f32::from(c) / 255.).powf(2.2)));
    [r, g, b, lost(1. - f32::from(inside.cloudy) / 255.)]
}

/// 给每层材质写上介质编号，返回各编号的系数。第 16 种起当作普通薄片。
pub fn number<'a>(surfaces: impl Iterator<Item = &'a mut Surface>) -> [[f32; 4]; MOST + 1] {
    let mut seen: Vec<Inside> = Vec::new();
    for surface in surfaces {
        let Some(inside) = surface.inside else {
            continue;
        };
        let known = seen.iter().position(|s| *s == inside);
        let at = known.or_else(|| {
            (seen.len() < MOST).then(|| {
                seen.push(inside);
                seen.len() - 1
            })
        });
        surface.medium = at.map_or(0, |at| at as u8 + 1);
    }
    let mut items = [[0.; 4]; MOST + 1];
    for (item, inside) in items[1..].iter_mut().zip(seen) {
        *item = coefficients(inside);
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(tint: [u8; 3], cloudy: u8) -> Surface {
        Surface {
            inside: Some(Inside { tint, cloudy }),
            ..Surface::default()
        }
    }

    #[test]
    fn equal_media_share_a_number_and_plain_panes_have_none() {
        let mut all = [
            of([200, 230, 255], 20),
            Surface::default(),
            of([10, 20, 255], 0),
            of([200, 230, 255], 20),
        ];
        let items = number(all.iter_mut());
        assert_eq!(all.each_ref().map(|s| s.medium), [1, 0, 2, 1]);
        // 蓝色全留下，红色吸得最多。
        assert!(items[1][0] > items[1][1] && items[1][1] > items[1][2]);
        assert!(items[1][2].abs() < 1e-6);
        assert_eq!(items[2][3], 0.);
    }

    #[test]
    fn media_past_the_limit_are_drawn_as_panes() {
        let mut many: Vec<_> = (0..20).map(|k| of([k * 10, 0, 0], 0)).collect();
        number(many.iter_mut());
        assert_eq!(many[14].medium, 15);
        assert!(many[15..].iter().all(|s| s.medium == 0));
    }
}
