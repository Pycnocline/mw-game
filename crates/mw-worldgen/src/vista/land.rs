//! 八处景观的地形，全程整数。

use super::{roll, Column, Ground, Vista, VISTA_SEA as SEA};
use crate::hash::below;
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

/// 海里的礁石：几座高矮不一的尖峰挤在一起，边上有台阶和缺口。每座是中心、半径和峰顶。
fn crag(u: i64, v: i64, peaks: &[(i64, i64, i64, i64)]) -> i64 {
    // 每三格一层的台阶，加上参差，侧面不会是一根直柱。
    let chip = Layer::new(0x97F, 4, 3).sample(0x7A11, u, v);
    let slab = |k: i64| Layer::new(0x980, 7, 4).sample(0x7A11, u, v + k * 31);
    let peak = |k: usize, &(cu, cv, radius, top): &(i64, i64, i64, i64)| {
        let (du, dv) = ((u - cu).abs(), (v - cv).abs());
        let away = du.max(dv) + du.min(dv) / 2 + chip;
        let foot = SEA - 4;
        if away > radius {
            return i64::MIN;
        }
        top - (top - foot) * away.max(0).pow(2) / (radius * radius) + slab(k as i64) - away.max(0)
    };
    let all = peaks.iter().enumerate().map(|(k, p)| peak(k, p));
    all.max().unwrap_or(i64::MIN)
}

/// 一道横着的山脊，中心在 `v = at`。
fn ridge(u: i64, v: i64, at: i64, top: i64, id: u32) -> i64 {
    let crest = at + bumps(id, 90, 16, u, 0);
    let peak = top + bumps(id + 1, 46, 13, u, at) + bumps(id + 2, 130, 10, u, at);
    peak - (v - crest).abs() * 3 / 5
}

/// 一排圆顶的山峰，中心在 `v = at`：峰与峰挨着，高矮、宽窄、前后都不同，之间有深谷，剪影数得出一座座山。
/// `wide` 是峰距，`tall` 是最高的峰高出 `base` 多少。
fn peaks(u: i64, v: i64, at: i64, (base, tall): (i64, i64), wide: i64, id: u32) -> i64 {
    let dome = |k: i64| {
        let h = roll(id, k, at);
        let pick = |turn: u32, n: i64| below(h.rotate_left(turn), n as u64) as i64;
        let (cu, cv) = (k * wide + pick(5, wide / 2), at + pick(17, 24) - 12);
        let radius = wide * (6 + pick(29, 5)) / 10;
        let high = tall * (3 + pick(41, 8)) / 10;
        // 左右圆，朝镜头和背面的坡稍缓。
        let (du, dv) = (u - cu, (v - cv) * 2 / 3);
        base + high - (du * du + dv * dv) * high / (radius * radius)
    };
    let near = u.div_euclid(wide);
    let top = (near - 2..=near + 1).map(dome).max().unwrap_or(base);
    let foot = base - (v - at).abs() / 3;
    // 缓缓的鼓包，不然一座座像光溜溜的蛋。
    top.max(foot) + Layer::new(0x990 + id, 19, 4).sample(0x7A11, u, v)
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
pub(super) fn rain_slope(u: i64, v: i64) -> i64 {
    // 按十六分之一格相加，最后一起取整：几段坡度叠在一处也不会一下跳两格。
    const FINE: i64 = 16;
    let near = ramp(v, 5, 22, 102 * FINE, 98 * FINE);
    let rise = ramp(v, 20, 62, 0, 4 * FINE + (-u).clamp(0, 40) * FINE / 10);
    let fall = ramp(v + u * 3 / 4, 48, 150, 0, 38 * FINE) + (u - 6).max(0) * FINE / 5;
    let soft = Layer::new(0x97E, 24, FINE).sample(0x7A11, u, v) * v.clamp(0, 20) / 20;
    let valley = (66 + bumps(24, 60, 6, u, v)) * FINE;
    // 坡面上坑坑洼洼，等高线弯来弯去、时断时续，不是一级级修齐的梯田。
    let rough = Layer::new(0x981, 9, FINE * 3 / 4).sample(0x7A11, u, v)
        + Layer::new(0x982, 4, FINE / 3).sample(0x7A11, u, v);
    let rough = rough * (v - 4).clamp(0, 10) / 10;
    ((near + rise - fall).max(valley) + soft + rough).div_euclid(FINE)
}

/// 逆光草地上离草道中线多少格。草道从脚下直通海边，正对着傍晚的太阳。
pub(super) fn glade(u: i64, v: i64) -> i64 {
    (u - v / 2 - bumps(35, 14, 1, v, 0)).abs()
}

/// 月湾的岸线在第几列。
pub(super) fn moon_shore(v: i64) -> i64 {
    5 - v.max(0) * 3 / 5 + bumps(43, 24, 5, v, 0)
}

/// 红岬角外的双峰：一高一矮，高的那座往左歪。
const SPIRES: [(i64, i64, i64, i64); 4] = [
    (-49, 175, 10, SEA + 27),
    (-45, 178, 11, SEA + 19),
    (-37, 176, 8, SEA + 12),
    (-30, 172, 5, SEA + 4),
];

/// 月湾远处的长礁：低而宽，中间断开一截。
const REEF: [(i64, i64, i64, i64); 5] = [
    (-180, 99, 8, SEA + 6),
    (-172, 105, 12, SEA + 12),
    (-163, 113, 14, SEA + 19),
    (-159, 125, 9, SEA + 8),
    (-145, 135, 7, SEA + 5),
];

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
            // 一整片水和岸平齐，灯和花所在的土台由展示工具摆；水面空着，映得出灯、花和云洞。
            let bank = v >= 18 + bumps(4, 9, 2, u, 0) || u.abs() > 24 + bumps(5, 9, 3, v, 0);
            if bank {
                // 岸和高处水面平齐，草梢直接衬着天空。
                grass(SEA + 1)
            } else {
                Column {
                    top: if v < 5 { SEA } else { SEA - 2 },
                    ground: Ground::Sand,
                    water: Some(SEA + 1),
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
            // 近、中、远三排山，各隔一百格上下，越远越高。
            let far = [
                (125, (66, 20), 32),
                (232, (74, 36), 40),
                (342, (88, 52), 48),
            ];
            let far = (20..).zip(far);
            let far = far.map(|(id, (at, size, wide))| peaks(u, v, at, size, wide, id));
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
                    .max(crag(u, v, &[(-29, 45, 9, SEA + 11), (-22, 49, 8, SEA + 7)]))
                    .max(crag(u, v, &[(-14, 54, 6, SEA + 6)]))
                    .max(crag(u, v, &SPIRES))
            };
            cliff(at, u, v)
        }
        Vista::RainValley => {
            let land = rain_slope(u, v);
            // 湖在右前方谷底，从草坡边上看得到一整片水面。
            let (du, dv) = ((u - 110) / 2, v - 165 + bumps(26, 40, 8, u, 0));
            let lake = du * du + dv * dv < 55 * 55;
            // 对岸两排山，近的一排只有二百多格远，林子还看得出一棵棵。
            let far = peaks(u, v, 255, (64, 34), 74, 23).max(peaks(u, v, 345, (80, 46), 96, 24));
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
            let at = |u: i64, v: i64| {
                // 床边和正对太阳的草道两侧留平，往外才慢慢起伏。
                let away = (u.abs().max(v) - 6).min(glade(u, v) - 6).clamp(0, 12);
                // 往海边慢慢低下去：从草梢上方看得到尽头的水光和海面。
                let sink = (v - 7).clamp(0, 36) / 9;
                let flat = 74 - sink + bumps(34, 30, 3, u, v) * away / 12;
                if v > edge {
                    flat - (v - edge) * 3
                } else {
                    flat
                }
                .max(SEA - 14)
            };
            let mut c = cliff(at, u, v);
            // 草道尽头积着一小片水，映出天边的亮光；近处全是湿草坪。
            if c.top > SEA && v >= 22 && glade(u, v) <= 1 + (v - 22) / 5 {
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
            // 近处两座缓坡，后面一座山坡托住树林，天际线有高有低。
            let hills = mound(-40, 235, 60, 12).max(0) + mound(70, 210, 44, 8).max(0);
            let far = beyond
                + hills
                    .max(mound(-64, 236, 96, 32))
                    .max(mound(120, 260, 84, 22));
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
                    ramp(step, 0, 24, 64, 84) + bumps(44, 14, 3, u, v) - v.max(0) / 8
                } else {
                    SEA + step * 2
                };
                let stand = if (-2..9).contains(&u) && v < 4 {
                    86
                } else {
                    i64::MIN
                };
                land.max(stand)
                    .max(SEA - 14)
                    .max(crag(u, v, &[(-71, 99, 8, SEA + 9), (-79, 95, 5, SEA + 4)]))
                    .max(crag(u, v, &REEF))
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
