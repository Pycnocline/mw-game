//! 八处景观的地形和植被分布，全程整数。

use super::{Column, Ground, Vista, VISTA_SEA as SEA};
use crate::decor::Flora;
use crate::lattice::Layer;

/// 起伏：大中小三层格点插值，`amp` 是总幅度的大致一半。
pub(super) fn bumps(id: u32, spacing: i64, amp: i64, u: i64, v: i64) -> i64 {
    let layer = |k: u32, s: i64, a: i64| {
        Layer::new(0x940 + id * 4 + k, s.max(2), a.max(1)).sample(0x7A11, u, v)
    };
    layer(0, spacing, amp) + layer(1, spacing * 2 / 5, amp * 2 / 5) + layer(2, 6, amp / 6 + 1)
}

/// 从 `from` 起沿距离线性变到 `to`，在 `start..end` 之间过渡。
fn ramp(d: i64, start: i64, end: i64, from: i64, to: i64) -> i64 {
    let t = (d - start).clamp(0, end - start);
    from + (to - from) * t / (end - start)
}

/// 平顶礁石：离中心越远越低，边缘参差。
fn rock(u: i64, v: i64, (cu, cv): (i64, i64), radius: i64, top: i64) -> i64 {
    let (du, dv) = (u - cu, v - cv);
    let ragged = radius + Layer::new(0x97F, 5, radius / 3 + 1).sample(0x7A11, u, v);
    let over = du * du + dv * dv - ragged * ragged;
    if over < 0 {
        top - (du * du + dv * dv) * 6 / (radius * radius + 1)
    } else {
        i64::MIN
    }
}

/// 一道横着的山脊，中心在 `v = at`。
fn ridge(u: i64, v: i64, at: i64, top: i64, id: u32) -> i64 {
    let crest = at + bumps(id, 90, 16, u, 0);
    let peak = top + bumps(id + 1, 46, 13, u, at) + bumps(id + 2, 130, 10, u, at);
    peak - (v - crest).abs() * 3 / 5
}

fn grass(top: i64) -> Column {
    Column {
        top,
        ground: if top <= SEA {
            Ground::Sand
        } else {
            Ground::Grass
        },
        water: (top < SEA).then_some(SEA),
    }
}

/// 高出海面的陡坡露出石头。
fn cliff(at: impl Fn(i64, i64) -> i64, u: i64, v: i64) -> Column {
    let top = at(u, v);
    let steep = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .any(|(a, b)| top - at(u + a, v + b) >= 3);
    let mut c = grass(top);
    if steep && top > SEA - 6 {
        c.ground = Ground::Stone;
    }
    c
}

/// 雨谷近处的草坡：镜头站在小丘上，前面先低下去，再缓缓抬到左前方的坡顶，坡面朝着镜头；
/// 过了坡顶和右边都落进谷里。每级只差一格。
fn rain_slope(u: i64, v: i64) -> i64 {
    // 按十六分之一格相加，最后一起取整：几段坡度叠在一处也不会一下跳两格。
    const FINE: i64 = 16;
    let near = ramp(v, 5, 22, 102 * FINE, 98 * FINE);
    let rise = ramp(v, 20, 62, 0, 4 * FINE + (-u).clamp(0, 40) * FINE / 10);
    let fall = ramp(v + u * 3 / 4, 48, 150, 0, 38 * FINE) + (u - 6).max(0) * FINE / 5;
    let soft = Layer::new(0x97E, 24, FINE).sample(0x7A11, u, v) * v.clamp(0, 20) / 20;
    let valley = (66 + bumps(24, 60, 6, u, v)) * FINE;
    ((near + rise - fall).max(valley) + soft).div_euclid(FINE)
}

/// 月湾的岸线在第几列。
fn moon_shore(v: i64) -> i64 {
    5 + v.max(0) / 4 + bumps(43, 24, 5, v, 0)
}

pub(super) fn column(vista: Vista, u: i64, v: i64) -> Column {
    match vista {
        Vista::LampRoom => {
            let yard = u.abs() <= 14 && (-16..=9).contains(&v);
            let slope = ramp(v, 10, 46, 72, 63) + bumps(0, 40, 4, u, v);
            let far = ridge(u, v, 300, 74, 1);
            let lake = v > 60 && v < 230 && u.abs() < 160;
            grass(if yard {
                72
            } else if lake {
                56
            } else {
                slope.max(far)
            })
        }
        Vista::LanternPond => {
            // 近处水面低一格，灯笼所在的浅池高一格，池边直接露出水的侧面。
            // 浅池退到远处偏左：右前方整片低水面正在云洞底下，映得出亮光。
            if (6..=15).contains(&v) && (-16..=1).contains(&u) {
                return Column {
                    top: SEA,
                    ground: Ground::Grass,
                    water: Some(SEA + 1),
                };
            }
            let bank = v >= 16 + bumps(4, 9, 2, u, 0) || u.abs() > 24 + bumps(5, 9, 3, v, 0);
            if bank {
                // 岸和高处水面平齐，草梢直接衬着天空。
                grass(SEA + 1)
            } else {
                Column {
                    top: if v < 5 { SEA - 1 } else { SEA - 3 },
                    ground: Ground::Sand,
                    water: Some(SEA),
                }
            }
        }
        Vista::GoldenVillage => {
            let near = if u.abs() < 30 && v < 34 {
                0
            } else {
                bumps(6, 34, 3, u, v)
            };
            let field = ramp(v, 40, 130, 74, 65) + near;
            let ridges = [(140, 83), (200, 96), (275, 113), (360, 131)];
            let far = ridges
                .iter()
                .enumerate()
                .map(|(k, &(at, top))| ridge(u, v, at, top, 7 + k as u32 * 3));
            grass(far.fold(field, i64::max))
        }
        Vista::RedHeadland => {
            let at = |u: i64, v: i64| {
                // 山坡往前越收越靠右，让出海面：低太阳从海上斜照到坡上，不会躲在坡后。
                let u = u - v.max(0) * 3 / 10;
                let side = if u >= 0 { u * 11 / 20 } else { u * 2 };
                let tip = ramp(v, 70, 170, 0, -60);
                let land = 82 + side.min(46) + tip - v.max(0) / 9 + bumps(20, 22, 3, u, v);
                land.max(SEA - 14)
                    .max(rock(u, v, (-27, 46), 10, SEA + 9))
                    .max(rock(u, v, (-14, 54), 5, SEA + 5))
                    .max(rock(u, v, (-46, 175), 9, SEA + 24))
            };
            cliff(at, u, v)
        }
        Vista::RainValley => {
            let land = rain_slope(u, v);
            let (du, dv) = ((u - 40) / 2, v - 205 + bumps(26, 40, 8, u, 0));
            let lake = du * du + dv * dv < 34 * 34;
            let far = ridge(u, v, 330, 98, 27).max(ridge(u, v, 450, 122, 30));
            let mut c = grass(if lake { SEA - 5 } else { land.max(far) });
            // 朝镜头的坎上断断续续露出泥土，不是一道道暗绿的墙。
            let step = v < 90 && land > rain_slope(u, v - 1).min(rain_slope(u + 1, v));
            if !lake && step && bumps(27, 7, 6, u, v) > -2 {
                c.ground = Ground::Soil;
            }
            c
        }
        Vista::DawnMeadow => {
            let edge = 46 + bumps(33, 18, 5, u, 0);
            // 一条湿土带从脚下直通海边，正对着傍晚的太阳，映出一整条光。
            let path = |u: i64, v: i64| (u - v / 2 - bumps(35, 14, 1, v, 0)).abs();
            let at = |u: i64, v: i64| {
                // 床边和土带两侧留平，往外才慢慢起伏。
                let away = (u.abs().max(v) - 6).min(path(u, v) - 6).clamp(0, 12);
                let flat = 74 + bumps(34, 30, 3, u, v) * away / 12;
                if v > edge {
                    flat - (v - edge) * 3
                } else {
                    flat
                }
                .max(SEA - 14)
            };
            let mut c = cliff(at, u, v);
            if c.top > SEA && v >= 0 && path(u, v) <= 1 + v / 20 {
                c.ground = Ground::Soil;
            }
            c
        }
        Vista::MistyRiver => {
            // 只留一小块落脚的高处：整片高台会挡住前景。
            if u.abs() <= 1 && (-1..=0).contains(&v) {
                // 石头顶上不长草，草叶不会挡在镜头前。
                return Column {
                    top: 75,
                    ground: Ground::Stone,
                    water: None,
                };
            }
            // 河面宽、对岸低而远：贴着水面看过去，映的是天空而不是山坡。
            let middle = 65 - u / 8 + bumps(37, 44, 6, u, 0);
            let off = (v - middle).abs();
            let wide = 30 + bumps(38, 30, 3, u, 7);
            let near = 65 + bumps(39, 15, 1, u, v);
            let mound = |cu: i64, cv: i64, r: i64, h: i64| {
                let (du, dv) = (u - cu, v - cv);
                h - (du * du + dv * dv) * h / (r * r)
            };
            let beyond = 66 + (v - middle).max(0) / 30 + bumps(40, 26, 3, u, v);
            let far = beyond + mound(-40, 260, 80, 16).max(0) + mound(70, 210, 44, 8).max(0);
            let shore = if off < wide {
                SEA - 4
            } else {
                SEA + 1 + (off - wide) / 2
            };
            grass(shore.min(if v < middle { near } else { far }))
        }
        Vista::MoonCove => {
            let at = |u: i64, v: i64| {
                let shore = moon_shore(v);
                let step = u - shore;
                let land = if step >= 0 {
                    ramp(step, 0, 34, 64, 84) + bumps(44, 14, 3, u, v) - v.max(0) / 8
                } else {
                    SEA + step * 2
                };
                let stand = if u.abs() < 9 && v < 5 { 86 } else { i64::MIN };
                land.max(stand)
                    .max(SEA - 14)
                    .max(rock(u, v, (29, 118), 6, SEA + 9))
                    .max(rock(u, v, (-22, 260), 11, SEA + 26))
            };
            let mut c = cliff(at, u, v);
            // 岸坡是一级级浅色岩石，月光照亮朝天的台面。
            if c.top > SEA && v >= 5 && (0..30).contains(&(u - moon_shore(v))) {
                c.ground = Ground::Pale;
            }
            c
        }
    }
}

/// 要露出远景的景观，镜头前这么多格不长高草。
const OPEN: i64 = 18;

/// 草地上各种植物的千分比。
pub(super) fn cover(vista: Vista, u: i64, v: i64) -> &'static [(Flora, i64)] {
    use Flora::*;
    match vista {
        Vista::LampRoom => &[(GrassTuft, 160), (TallGrass, 120)],
        Vista::LanternPond if v < 14 => &[],
        Vista::LanternPond => &[(TallGrass, 480), (Reed, 220), (Cattail, 200), (Shrub, 60)],
        // 花坛前后不长高草，花和花坛都露得出来。
        Vista::GoldenVillage if v < 10 => &[(GrassTuft, 220)],
        Vista::GoldenVillage => &[(TallGrass, 420), (GrassTuft, 220), (BloomWhite, 8)],
        // 礁石顶上只有几丛草。
        Vista::RedHeadland if u < -12 => &[(GrassTuft, 90)],
        Vista::RedHeadland => &[(BloomPink, 640), (BloomRed, 30), (TallGrass, 200)],
        // 镜头前只留矮草和花，看得到远处的林子和水面。
        Vista::RainValley if v < 60 => &[(GrassTuft, 140), (BloomViolet, 14)],
        Vista::RainValley => &[(TallGrass, 360), (GrassTuft, 260), (BloomViolet, 10)],
        // 矮草一丛一丛的，不挡低太阳。
        Vista::DawnMeadow if bumps(50, 5, 6, u, v) > 3 => &[(TallGrass, 420), (GrassTuft, 300)],
        Vista::DawnMeadow => &[(GrassTuft, 25)],
        Vista::MistyRiver if v > 95 && u < -8 && bumps(51, 16, 6, u, v) > 0 => {
            &[(BloomPink, 380), (Lavender, 240), (TallGrass, 180)]
        }
        Vista::MistyRiver if v > 40 => &[(TallGrass, 600), (GrassTuft, 160), (BloomRed, 12)],
        Vista::MistyRiver => &[(TallGrass, 260), (GrassTuft, 120), (BloomPink, 10)],
        Vista::MoonCove if v < OPEN => &[(GrassTuft, 260)],
        Vista::MoonCove => &[(TallGrass, 380), (GrassTuft, 200), (Shrub, 30)],
    }
}
