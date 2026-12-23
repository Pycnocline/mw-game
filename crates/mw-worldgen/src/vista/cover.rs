//! 八处景观的草地上各长什么、长多密。

use super::land::{bumps, glade, rain_slope};
use super::Vista;
use crate::decor::Flora;

/// 要露出远景的景观，镜头前这么多格不长高草。
const OPEN: i64 = 18;

/// 草地上各种植物的千分比。
pub(super) fn cover(vista: Vista, u: i64, v: i64) -> &'static [(Flora, i64)] {
    use Flora::*;
    match vista {
        Vista::LampRoom => &[(GrassTuft, 160), (TallGrass, 120)],
        Vista::LanternPond if v < 18 => &[],
        Vista::LanternPond => &[(TallGrass, 480), (Reed, 220), (Cattail, 200), (Shrub, 60)],
        // 花坛前后不长高草，花和花坛都露得出来。
        Vista::GoldenVillage if v < 10 => &[(GrassTuft, 220)],
        // 远山上不长草和花，免得剪影里冒出一个个小白点。
        Vista::GoldenVillage if v > 180 => &[],
        Vista::GoldenVillage => &[(TallGrass, 420), (GrassTuft, 220), (BloomWhite, 8)],
        // 礁石顶上只有几丛草。
        Vista::RedHeadland if u < -12 => &[(GrassTuft, 90)],
        Vista::RedHeadland => &[(BloomPink, 640), (BloomRed, 30), (TallGrass, 200)],
        // 坎下长满矮草，遮住背光的立面，远看是一整片坡。
        Vista::RainValley if v < 90 && rain_slope(u, v + 1) > rain_slope(u, v) => {
            &[(GrassTuft, 760), (BloomViolet, 14)]
        }
        // 镜头前只留矮草和花，看得到远处的林子和水面。
        Vista::RainValley if v < 60 => &[(GrassTuft, 140), (BloomViolet, 14)],
        Vista::RainValley => &[(TallGrass, 360), (GrassTuft, 260), (BloomViolet, 10)],
        // 床边和镜头前不长草，床和草道都露得出来。
        Vista::DawnMeadow if v < 5 && (-3..7).contains(&u) => &[],
        // 亮带两边探进来几丛矮草，影子切着亮处；正中露出来。
        Vista::DawnMeadow if (7..=16).contains(&v) && (1..=2).contains(&glade(u, v)) => {
            &[(GrassTuft, 380)]
        }
        // 亮带中间露出来。
        Vista::DawnMeadow if (5..=20).contains(&v) && glade(u, v) <= 2 => &[],
        // 草道正中一线和远处都空着，看得到尽头的水光和海；再往外也只留矮草。
        Vista::DawnMeadow if v > 12 && glade(u, v) <= 1 + v / 12 => &[],
        Vista::DawnMeadow if v > 9 && glade(u, v) <= 3 + v / 6 => &[],
        Vista::DawnMeadow if v > 24 => &[(GrassTuft, 420)],
        // 草道上只有零星几丛，草影一道道横在亮处；两边一丛一丛地密起来，丛间露出草坪。
        Vista::DawnMeadow if glade(u, v) <= 2 + v / 5 => &[(GrassTuft, 260)],
        Vista::DawnMeadow if bumps(50, 5, 6, u, v) > 1 => &[(TallGrass, 30), (GrassTuft, 760)],
        Vista::DawnMeadow => &[(GrassTuft, 25)],
        Vista::MistyRiver if v > 95 && u < -8 && bumps(51, 16, 6, u, v) > 0 => {
            &[(BloomPink, 380), (Lavender, 240), (TallGrass, 180)]
        }
        // 对岸的坡上铺满草和灌木，一格格的台阶都藏在下面。
        Vista::MistyRiver if v > 112 => &[
            (TallGrass, 620),
            (Shrub, 160),
            (GrassTuft, 200),
            (BloomRed, 10),
        ],
        Vista::MistyRiver if v > 40 => &[(TallGrass, 600), (GrassTuft, 160), (BloomRed, 12)],
        // 近处草丛一簇挨一簇，之间还留得出平地，接得住屋檐和树的影子。
        Vista::MistyRiver => &[(TallGrass, 90), (GrassTuft, 420), (BloomPink, 8)],
        // 镜头朝左看海，那一侧不长草。
        Vista::MoonCove if v < OPEN && u < 3 => &[],
        Vista::MoonCove if v < OPEN => &[(GrassTuft, 260)],
        Vista::MoonCove => &[(TallGrass, 380), (GrassTuft, 200), (Shrub, 30)],
    }
}
