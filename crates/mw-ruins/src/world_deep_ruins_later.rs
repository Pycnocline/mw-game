//! 分层遗迹后期内容组（world-deep-ruins-later）：层图、暗门、罗盘、远域与深层档案、深层奖杯。
//! 全程整数，同样输入得到同样结果；不读时钟，不碰库存，调用方传入坐标与已知矿床。

use crate::world_deep_ruins::LAYERS;

/// 遗迹罗盘的搜索半径（格）。
pub const COMPASS_RANGE: i64 = 256;
/// 远域档案标出矿床的最小距离（格，含）。
pub const FAR_MIN: i64 = 1024;
/// 远域档案标出矿床的最大距离（格，含）。
pub const FAR_MAX: i64 = 2048;
/// 远域档案一次标出的矿床数。
pub const FAR_MARKS: usize = 3;
/// 暗门出现的最浅层。
pub const HIDDEN_DOOR_MIN_LAYER: u8 = 2;
/// 深层档案把矿床升到的知识等级（完整成分）。
pub const DEEP_KNOWLEDGE: u8 = 2;
/// 远域档案由第 3 层产出，深层档案由第 4 层产出。
pub const FAR_ARCHIVE_LAYER: u8 = 3;
/// 深层档案的产出层。
pub const DEEP_ARCHIVE_LAYER: u8 = 4;

/// 层图读取结果：只给格局与封门位置，不给箱内物品。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerMapView {
    /// 层号 1 至 4。
    pub layer: u8,
    /// 显示封门位置。
    pub shows_doors: bool,
    /// 显示箱内物品，恒为 false。
    pub shows_contents: bool,
}

/// 读取第 `layer` 层的层图；层号越界返回 `None`。每层各一张，由该层档案附带。
pub const fn read_layer_map(layer: u8) -> Option<LayerMapView> {
    if layer == 0 || layer > LAYERS {
        return None;
    }
    Some(LayerMapView {
        layer,
        shows_doors: true,
        shows_contents: false,
    })
}

/// 暗门在第 `layer` 层的墙面里是否可能存在：第 2 层以下才有。
pub const fn hidden_door_possible(layer: u8) -> bool {
    layer >= HIDDEN_DOOR_MIN_LAYER && layer <= LAYERS
}

/// 暗门是否被发现：只有用探岩杆点击才发现，其他方式看起来与遗迹砖相同。
pub const fn hidden_door_found(layer: u8, clicked_with_probe_rod: bool) -> bool {
    hidden_door_possible(layer) && clicked_with_probe_rod
}

/// 暗门是否可以藏独占奖励：纯捷径，恒为 false。
pub const fn hidden_door_holds_exclusive_reward() -> bool {
    false
}

/// 罗盘指向的八向方位，0 为正东，逆时针每 45 度加 1（x 向东，z 向北）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bearing(pub u8);

/// 罗盘读数：256 格内最近的塔基残标的方位；找不到返回 `None`。只给方向，不给层数。
/// 距离相同时取 (x, z) 字典序小的残标。
pub fn compass_bearing(from: [i64; 2], remnants: &[[i64; 2]]) -> Option<Bearing> {
    let r2 = COMPASS_RANGE * COMPASS_RANGE;
    let best = remnants
        .iter()
        .map(|m| (d2(from, *m), *m))
        .filter(|(d, _)| *d <= r2)
        .min()?;
    Some(octant(best.1[0] - from[0], best.1[1] - from[1]))
}

fn d2(a: [i64; 2], b: [i64; 2]) -> i64 {
    let (dx, dz) = (a[0] - b[0], a[1] - b[1]);
    dx * dx + dz * dz
}

/// 把位移量化到八向：用 tan(22.5°) 的整数近似 5/12 作分界，原地返回正东。
fn octant(dx: i64, dz: i64) -> Bearing {
    let (ax, az) = (dx.abs(), dz.abs());
    let o = if 12 * az <= 5 * ax {
        if dx >= 0 {
            0
        } else {
            4
        }
    } else if 12 * ax <= 5 * az {
        if dz >= 0 {
            2
        } else {
            6
        }
    } else {
        match (dx >= 0, dz >= 0) {
            (true, true) => 1,
            (false, true) => 3,
            (false, false) => 5,
            (true, false) => 7,
        }
    };
    Bearing(o)
}

/// 已勘出的矿床：位置与主矿编号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deposit {
    /// 水平坐标 (x, z)。
    pub pos: [i64; 2],
    /// 主矿编号，由调用方定义。
    pub main_ore: u32,
}

/// 远域档案：在遗迹周围 1,024 至 2,048 格（含边界）内取 3 个矿床，按距离、再按坐标排序，
/// 同一输入同一结果；不足 3 个时有几个标几个。
pub fn far_archive_marks(ruin: [i64; 2], deposits: &[Deposit]) -> Vec<Deposit> {
    let (lo, hi) = (FAR_MIN * FAR_MIN, FAR_MAX * FAR_MAX);
    let mut ring: Vec<(i64, [i64; 2], Deposit)> = deposits
        .iter()
        .map(|d| (d2(ruin, d.pos), d.pos, *d))
        .filter(|(d, _, _)| (lo..=hi).contains(d))
        .collect();
    ring.sort_by_key(|(d, p, _)| (*d, *p));
    ring.into_iter().take(FAR_MARKS).map(|t| t.2).collect()
}

/// 深层档案：把一个矿床的知识等级直接升到 2（完整成分）；已更高则不降。
pub const fn deep_archive_upgrade(current_level: u8) -> u8 {
    if current_level >= DEEP_KNOWLEDGE {
        current_level
    } else {
        DEEP_KNOWLEDGE
    }
}

/// 深层遗迹奖杯：首次打开第 4 层封门并取出档案时触发，之后不再触发。
pub const fn deep_trophy_fires(layer: u8, took_archive: bool, already_awarded: bool) -> bool {
    layer == DEEP_ARCHIVE_LAYER && took_archive && !already_awarded
}
