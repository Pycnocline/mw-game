//! 移动模式、铺线模式、机器配置复制，以及卷尺与测绘桩。

use super::{Cell, Region};

/// 卷尺虚线在世界里停留的毫秒数。
pub const DOTTED_LINE_MS: u64 = 60_000;

/// 卷尺读数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measure {
    /// 三轴格距（两点坐标差的绝对值）。
    pub distance: [u32; 3],
    /// 含两端的三轴边长。
    pub size: [u32; 3],
    /// 含两端的体积。
    pub volume: u64,
}

/// 卷尺：右键两点出读数。不放置、不消耗，只是纯计算。
pub fn measure(a: Cell, b: Cell) -> Measure {
    let r = Region::from_corners(a, b);
    let size = r.dims();
    Measure {
        distance: size.map(|d| d - 1),
        size,
        volume: r.volume(),
    }
}

/// 卷尺虚线在 `placed_ms` 放下，`now_ms` 时是否还显示。
pub fn dotted_line_visible(placed_ms: u64, now_ms: u64) -> bool {
    now_ms >= placed_ms && now_ms - placed_ms < DOTTED_LINE_MS
}

/// 测绘桩选区：恰好两桩时得到选区，可直接交给建造器；其余数量返回 `None`。
pub fn stake_selection(stakes: &[Cell]) -> Option<Region> {
    match stakes {
        [a, b] => Some(Region::from_corners(*a, *b)),
        _ => None,
    }
}

/// 移动计划：原处清除、新处放置，两侧各计一次耗能与一条撤销记录。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MovePlan {
    /// 原处选区。
    pub from: Region,
    /// 新处选区。
    pub to: Region,
    /// 清除与放置合计块数。
    pub operations: u64,
    /// 总耗能。
    pub energy: u64,
    /// 计入撤销的记录条数。
    pub undo_records: usize,
}

/// 把选区平移 `offset`，`energy_per_block` 为单块耗能。
pub fn plan_move(region: Region, offset: Cell, energy_per_block: u64) -> MovePlan {
    let shift = |c: Cell| [c[0] + offset[0], c[1] + offset[1], c[2] + offset[2]];
    let to = Region {
        min: shift(region.min),
        max: shift(region.max),
    };
    let operations = region.volume() * 2;
    MovePlan {
        from: region,
        to,
        operations,
        energy: operations * energy_per_block,
        undo_records: 2,
    }
}

/// 铺线单元的形状。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// 路径端点，只连一侧。
    End,
    /// 直段，两侧相对。
    Straight,
    /// 转角，两侧成直角。
    Corner,
}

/// 一个铺线单元。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteCell {
    /// 位置。
    pub pos: Cell,
    /// 连接方向位：0 为 +x、1 为 -x、2 为 +y、3 为 -y、4 为 +z、5 为 -z。
    pub links: u8,
    /// 由连接得到的形状。
    pub shape: Shape,
}

/// 铺线结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutePlan {
    /// 已铺的单元（转角与端点按完整路径定形）。
    pub placed: Vec<RouteCell>,
    /// 缺料时停下的位置，铺完为 `None`。
    pub stopped_at: Option<Cell>,
    /// 耗能。
    pub energy: u64,
}

/// 沿折线路点铺设，路点两两之间须沿同一根轴。每格耗料 1，料不够就停在当前位置。
pub fn plan_route(waypoints: &[Cell], stock: u64, energy_per_block: u64) -> Option<RoutePlan> {
    let mut path: Vec<Cell> = Vec::new();
    for w in waypoints {
        let Some(&last) = path.last() else {
            path.push(*w);
            continue;
        };
        let diff: Vec<usize> = (0..3).filter(|&i| w[i] != last[i]).collect();
        match diff[..] {
            [] => {}
            [i] => {
                let step = (w[i] - last[i]).signum();
                let mut c = last;
                while c[i] != w[i] {
                    c[i] += step;
                    path.push(c);
                }
            }
            _ => return None,
        }
    }
    let dir = |from: Cell, to: Cell| -> u8 {
        (0..3)
            .find(|&i| from[i] != to[i])
            .map_or(0, |i| 1 << (i * 2 + usize::from(to[i] < from[i])))
    };
    let n = path.len();
    let cells: Vec<RouteCell> = (0..n)
        .map(|k| {
            let mut links = 0u8;
            if k > 0 {
                links |= dir(path[k], path[k - 1]);
            }
            if k + 1 < n {
                links |= dir(path[k], path[k + 1]);
            }
            let shape = match links {
                0b11 | 0b1100 | 0b11_0000 => Shape::Straight,
                l if l.count_ones() == 2 => Shape::Corner,
                _ => Shape::End,
            };
            RouteCell {
                pos: path[k],
                links,
                shape,
            }
        })
        .collect();
    let take = (stock as usize).min(n);
    let stopped_at = (take < n).then(|| path[take]);
    Some(RoutePlan {
        placed: cells[..take].to_vec(),
        stopped_at,
        energy: take as u64 * energy_per_block,
    })
}

/// 机器配置：只含六面设置、档位与过滤，不含内部物品、进度和预留。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineConfig {
    /// 六面输入输出设置。
    pub faces: [u8; 6],
    /// 档位。
    pub tier: u8,
    /// 过滤条目。
    pub filter: Vec<String>,
}

/// 世界里的一台机器。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Machine {
    /// 配置。
    pub config: MachineConfig,
    /// 内部物品数。
    pub inventory: u32,
    /// 加工进度。
    pub progress: u32,
    /// 预留数。
    pub reserved: u32,
}

/// 复制：只取配置，原机器不受影响。
pub fn copy_config(m: &Machine) -> MachineConfig {
    m.config.clone()
}

/// 粘贴：放下一台应用了配置的空机器。
pub fn paste_config(c: &MachineConfig) -> Machine {
    Machine {
        config: c.clone(),
        inventory: 0,
        progress: 0,
        reserved: 0,
    }
}
