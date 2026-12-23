//! 景观里的树。每格粗网格最多一棵，树冠由几团椭球叠成，边缘挖掉一些叶子，廓形不整齐。

use super::{land, roll, Ground, Vista};
use crate::access::{ChunkAccess, SIZE};
use crate::hash::{below, hash3};
use crate::land::Species;
use crate::palette::Palette;
use land::bumps;

/// 树冠离树干最远多少格。
const REACH: i64 = 7;
/// 树顶离地最多多少格。
const TALLEST: i64 = 30;

/// 一处景观的种树规则。
struct Wood {
    /// 粗网格边长；1 是正好种在这一格。
    spacing: i64,
    /// 每格长树的千分比。
    share: u64,
    species: Species,
    /// 树干高度：最小值与取值个数。
    trunk: (i64, u64),
    /// 树冠半径与高度（半轴）。
    crown: (i64, i64),
    /// 尖塔形：树冠下宽上尖。
    spire: bool,
    /// 每棵树的大小各不相同，从灌木到高出一头的老树。
    mixed: bool,
    /// 树冠由几团小的凑成，伸出去的枝叶之间有缺口。
    ragged: bool,
}

/// 单独摆的一棵树：`(u, v, 树干高, 树冠半径与半高, 尖塔形)`。
type Lone = (i64, i64, i64, (i64, i64), bool);

/// 清晨草地左边的树，从左近处斜着排到画面中间。
const GROVE: [Lone; 7] = [
    (-15, 12, 14, (5, 5), false),
    (-9, 23, 9, (4, 4), false),
    (-4, 29, 14, (4, 9), true),
    (2, 37, 10, (4, 4), false),
    (9, 43, 7, (3, 3), false),
    (-25, 24, 17, (5, 6), false),
    (-16, 40, 12, (5, 5), false),
];

/// 雾河对岸水边的树，倒影落在河里。
const WATERSIDE: [Lone; 4] = [
    (-24, 102, 13, (5, 4), false),
    (-6, 100, 6, (4, 3), false),
    (17, 97, 19, (5, 5), false),
    (45, 94, 9, (5, 3), false),
];

fn wood(vista: Vista, u: i64, v: i64) -> Option<Wood> {
    let make = |spacing, share, species, trunk, crown| {
        Some(Wood {
            spacing,
            share,
            species,
            trunk,
            crown,
            spire: false,
            mixed: false,
            ragged: false,
        })
    };
    // 远处的林子：大小不一，一片密一片空。
    let mixed = |w: Option<Wood>| w.map(|w| Wood { mixed: true, ..w });
    let placed = |list: &[Lone]| {
        let &(_, _, trunk, crown, spire) = list.iter().find(|t| (t.0, t.1) == (u, v))?;
        make(1, 1000, Species::Oak, (trunk, 1), crown).map(|w| Wood { spire, ..w })
    };
    match vista {
        Vista::LampRoom if u > 7 && v > 14 && v < 50 => make(12, 700, Species::Oak, (7, 3), (5, 2)),
        Vista::LampRoom if v > 230 => make(9, 600, Species::Pine, (7, 6), (2, 5)),
        // 屋后一小片树，把左边的屋墙挡在暗处。
        Vista::GoldenVillage if (33..45).contains(&v) && (2..15).contains(&u) => {
            make(6, 1000, Species::Oak, (7, 3), (3, 3))
        }
        // 远山上是矮而密的树冠，大小不一，山的轮廓毛茸茸的，不是方块台阶上插着一根根树。
        // 再远的两排山不种树：一格一格的缓坡远看是圆滑的，树冠反而把山顶线变成大块台阶。
        Vista::GoldenVillage if (90..180).contains(&v) => {
            make(5, 900, Species::Oak, (1, 2), (3, 2))
        }
        // 湖和朝着镜头的岸留空；林子一片一片的，阔叶与松树相间，高低不一。
        Vista::RainValley if ((u - 110) / 2).pow(2) + (v - 155).pow(2) < 74 * 74 => None,
        // 山脊上是一片密密的尖顶松树，天际线上看得出一个个树尖。
        // 林间空地，露出后面的坡面。
        Vista::RainValley if v > 205 && bumps(62, 46, 8, u, v) < -1 => None,
        Vista::RainValley if v > 205 => {
            let pine = make(6, 700, Species::Pine, (2, 2), (3, 4));
            pine.map(|w| Wood { spire: true, ..w })
        }
        Vista::RainValley if v > 115 && bumps(60, 44, 6, u, v) > 1 => {
            mixed(make(9, 750, Species::Oak, (3, 4), (5, 3)))
        }
        Vista::RainValley if v > 115 => {
            let pine = make(8, 620, Species::Pine, (3, 4), (4, 5));
            mixed(pine.map(|w| Wood { spire: true, ..w }))
        }
        Vista::RainValley if u < -16 && v > 20 => make(26, 350, Species::Oak, (5, 2), (4, 2)),
        // 左边几棵大树一棵一棵地摆，高矮错落，树与树之间漏得下阳光。
        Vista::DawnMeadow => placed(&GROVE),
        Vista::MistyRiver if v < 112 && v > 90 => {
            placed(&WATERSIDE).map(|w| Wood { ragged: true, ..w })
        }
        Vista::MistyRiver if (24..45).contains(&v) && u < -4 => {
            make(15, 520, Species::Oak, (6, 6), (3, 4))
        }
        // 山顶离得远，画不出草，用矮树丛盖住台阶。
        Vista::MistyRiver if v > 200 && bumps(61, 38, 6, u, v) <= 1 => {
            make(5, 800, Species::Oak, (1, 2), (3, 2))
        }
        // 对岸一簇一簇的，簇与簇之间空开，前后错落。
        Vista::MistyRiver if v > 112 && bumps(61, 38, 6, u, v) > -1 => {
            mixed(make(10, 700, Species::Oak, (4, 5), (4, 4)))
        }
        Vista::MistyRiver if v > 112 => mixed(make(21, 300, Species::Oak, (6, 6), (4, 4))),
        Vista::MoonCove if u > land::moon_shore(v) + 30 => {
            make(10, 480, Species::Oak, (4, 4), (3, 3))
        }
        _ => None,
    }
}

pub(super) fn grow(vista: Vista, p: &Palette, chunk: &mut dyn ChunkAccess) {
    let (ox, oy, oz) = chunk.origin();
    for z in oz - REACH..oz + SIZE + REACH {
        for x in ox - REACH..ox + SIZE + REACH {
            let (u, v) = vista.to_local(x, z);
            let Some(w) = wood(vista, u, v) else { continue };
            let (gu, gv) = (u.div_euclid(w.spacing), v.div_euclid(w.spacing));
            let h = roll(2, gu, gv);
            // 网格里挑一格当树根，四周留一格，邻格的树不会挨在一起。
            let spot = |turn: u32| match w.spacing {
                1 => 0,
                wide => 1 + below(h.rotate_left(turn), wide as u64 - 2) as i64,
            };
            if (u.rem_euclid(w.spacing), v.rem_euclid(w.spacing)) != (spot(9), spot(27))
                || below(h.rotate_left(45), 1000) >= w.share
            {
                continue;
            }
            let ground = land::column(vista, u, v);
            if ground.ground != Ground::Grass || ground.water.is_some() {
                continue;
            }
            if ground.top + TALLEST < oy || ground.top >= oy + SIZE {
                continue;
            }
            plant(p, chunk, &w, (x, ground.top, z), h);
        }
    }
}

fn plant(p: &Palette, chunk: &mut dyn ChunkAccess, w: &Wood, at: (i64, i64, i64), h: u64) {
    let (log, leaves) = p.land.wood(w.species, (p.log, p.leaves));
    let (x, base, z) = at;
    let trunk = w.trunk.0 + below(h.rotate_left(13), w.trunk.1) as i64;
    // 十分之几的大小：小的多，大的少。树冠最宽不超过 REACH 减去歪出去的两格。
    let size = if w.mixed {
        [5, 6, 8, 10, 11, 13, 15][below(h.rotate_left(52), 7) as usize]
    } else {
        10
    };
    let scaled = |n: i64| (n * size / 10).max(1);
    let trunk = scaled(trunk);
    let top = base + trunk;
    let wide = scaled(w.crown.0).clamp(2, w.crown.0.max(REACH - 2));
    let high = scaled(w.crown.1).max(2);
    // 主冠之外再歪着叠一小团。
    let lean = |turn: u32| below(h.rotate_left(turn), 3) as i64 - 1;
    let mut blobs = vec![
        ((0, 0, 0), wide, high),
        (
            (lean(3) * 2, -high / 2, lean(6) * 2),
            wide - 1,
            high / 2 + 1,
        ),
    ];
    if w.ragged {
        // 主冠缩小，四面各伸一团，高低和远近都不同。
        blobs[0].1 = wide - 2;
        for (k, (x, z)) in [(1, 0), (0, 1), (-1, 0), (0, -1)].into_iter().enumerate() {
            let pick = |turn: u32, n: u64| below(h.rotate_left(turn + k as u32 * 11), n) as i64;
            let (out, side) = (wide - 2 + pick(5, 2), pick(17, 3) - 1);
            let low = pick(23, high as u64 + 2) - high + 1;
            blobs.push((
                (x * out + z * side, low, z * out + x * side),
                2,
                1 + pick(31, 2),
            ));
        }
    }
    for ((bx, by, bz), r, tall) in blobs {
        for dy in -tall..=tall {
            for dz in -r..=r {
                for dx in -r..=r {
                    // 椭球方程两边同乘，只用整数。
                    let (size, full) = if w.spire {
                        // 圆锥：半径从底部的 r 收到顶上的一格。
                        let wide = r * (tall - dy) + tall;
                        ((dx * dx + dz * dz) * 4 * tall * tall, wide * wide)
                    } else {
                        let size = (dx * dx + dz * dz) * tall * tall + dy * dy * r * r;
                        (size, r * r * tall * tall)
                    };
                    let (cx, cy, cz) = (x + bx + dx, top + by + dy, z + bz + dz);
                    let rim = size * 10 > full * 6;
                    let missing = rim && below(hash3(7, 0x903, cx, cy, cz), 10) < 4;
                    if size <= full && !missing && chunk.get(cx, cy, cz) == Some(p.air) {
                        chunk.set(cx, cy, cz, leaves);
                    }
                }
            }
        }
    }
    for y in base + 1..=top {
        chunk.set(x, y, z, log);
    }
}
