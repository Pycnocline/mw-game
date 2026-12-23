//! 适建性稀疏点阵采样与只读全局排除区定义。
//!
//! 全部判断基于纯整数坐标与 `i128` 平方距离，负坐标与大坐标均不会溢出。

use mw_worldgen::biome::Biome;
use mw_worldgen::climate::ClimateSource;
use mw_worldgen::specialty::Override;
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};

/// 出生点保护圈默认半径（对齐 `GuaranteePreset::default().keep_clear`）。
pub const KEEP_CLEAR: i64 = 136;
/// 特产保底 `Override` 点的外扩避让半径（格）。
pub const OVERRIDE_PAD: i64 = 12;
/// 雪线高度（对齐世界生成基准常量）。
pub const SNOW_LINE: i64 = 118;

/// 四向水平方向（用于水岸朝向与站点旋转基准）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Dir4 {
    /// 北（-Z）。
    North,
    /// 东（+X）。
    East,
    /// 南（+Z）。
    South,
    /// 西（-X）。
    West,
}

/// 只读的全局排除区集合。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExclusionSet {
    /// 出生点水平坐标；为 `None` 时不启用出生点保护圈（避免与出生点搜索成环）。
    pub spawn_xz: Option<[i64; 2]>,
    /// 出生点保护半径（格），默认 [`KEEP_CLEAR`]。
    pub keep_clear: i64,
    /// `GuaranteeStage` 特产保底补充点列表（外扩 [`OVERRIDE_PAD`] 格）。
    pub overrides: Vec<Override>,
    /// 外部注册的保留矩形 `[min_x, min_z, max_x, max_z]`（含边界，供后续功能避让）。
    pub reserved_rects: Vec<[i64; 4]>,
}

impl ExclusionSet {
    /// 以指定出生点与特产保底列表构造默认排除集。
    pub fn with_spawn_and_overrides(spawn_xz: Option<[i64; 2]>, overrides: Vec<Override>) -> Self {
        Self {
            spawn_xz,
            keep_clear: KEEP_CLEAR,
            overrides,
            reserved_rects: Vec::new(),
        }
    }

    /// 构造完全不含排除区的空集合。
    pub fn empty() -> Self {
        Self {
            spawn_xz: None,
            keep_clear: KEEP_CLEAR,
            overrides: Vec::new(),
            reserved_rects: Vec::new(),
        }
    }

    /// 判定给定水平包围盒 `[min_x, min_z, max_x, max_z]`（含边界）是否侵入任何排除区。
    pub fn intersects_aabb(&self, min_x: i64, min_z: i64, max_x: i64, max_z: i64) -> bool {
        if let Some([sx, sz]) = self.spawn_xz {
            let r = self.keep_clear.max(0);
            let cx = sx.clamp(min_x, max_x);
            let cz = sz.clamp(min_z, max_z);
            let dx = i128::from(sx) - i128::from(cx);
            let dz = i128::from(sz) - i128::from(cz);
            let r_i = i128::from(r);
            if dx * dx + dz * dz <= r_i * r_i {
                return true;
            }
        }
        for o in &self.overrides {
            let ox0 = o.x.saturating_sub(OVERRIDE_PAD);
            let ox1 = o.x.saturating_add(OVERRIDE_PAD);
            let oz0 = o.z.saturating_sub(OVERRIDE_PAD);
            let oz1 = o.z.saturating_add(OVERRIDE_PAD);
            if min_x <= ox1 && max_x >= ox0 && min_z <= oz1 && max_z >= oz0 {
                return true;
            }
        }
        for &[rx0, rz0, rx1, rz1] in &self.reserved_rects {
            let (ax0, ax1) = (rx0.min(rx1), rx0.max(rx1));
            let (az0, az1) = (rz0.min(rz1), rz0.max(rz1));
            if min_x <= ax1 && max_x >= ax0 && min_z <= az1 && max_z >= az0 {
                return true;
            }
        }
        false
    }
}

/// 纯函数稀疏采样得到的候选选址适建性指标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiteMetrics {
    /// 采样点最低地表高度。
    pub min_h: i64,
    /// 采样点最高地表高度。
    pub max_h: i64,
    /// 采样点平均地表高度。
    pub mean_h: i64,
    /// 极差 `max_h - min_h`。
    pub relief: i64,
    /// 相邻采样点最大高差。
    pub max_step: i64,
    /// 采样点中 `h <= SEA_LEVEL` 的千分比。
    pub water_permille: u16,
    /// 出现频次最高的生态。
    pub dominant_biome: Biome,
    /// 是否存在积雪风险（`max_h >= SNOW_LINE`）。
    pub snow_risk: bool,
    /// 水陆交界主方向（无明显水陆梯度时为 `None`）。
    pub shoreline_dir: Option<Dir4>,
}

/// 对 `(x, z)` 周边半径 `r` 做 3×3 纯整数稀疏点阵采样。
pub fn sample_metrics(
    seed: i64,
    height: &dyn HeightSource,
    climate: &dyn ClimateSource,
    x: i64,
    z: i64,
    radius: i64,
) -> SiteMetrics {
    let step = radius.max(1);
    let mut hs = [0i64; 9];
    let mut biome_counts = [0u8; 18];
    let (mut min_h, mut max_h, mut sum_h, mut water) = (i64::MAX, i64::MIN, 0i64, 0u32);
    for (idx, (dz, dx)) in [
        (-1, -1),
        (-1, 0),
        (-1, 1),
        (0, -1),
        (0, 0),
        (0, 1),
        (1, -1),
        (1, 0),
        (1, 1),
    ]
    .into_iter()
    .enumerate()
    {
        let (sx, sz) = (x.saturating_add(dx * step), z.saturating_add(dz * step));
        let h = height.surface(seed, sx, sz);
        hs[idx] = h;
        min_h = min_h.min(h);
        max_h = max_h.max(h);
        sum_h += h;
        if h <= SEA_LEVEL {
            water += 1;
        }
        let b = climate.biome(seed, sx, sz);
        if let Some(pos) = Biome::ALL.iter().position(|&item| item == b) {
            biome_counts[pos] += 1;
        }
    }
    let mut max_step = 0i64;
    for r in 0..3 {
        for c in 0..3 {
            let h = hs[r * 3 + c];
            if c + 1 < 3 {
                max_step = max_step.max((h - hs[r * 3 + c + 1]).abs());
            }
            if r + 1 < 3 {
                max_step = max_step.max((h - hs[(r + 1) * 3 + c]).abs());
            }
        }
    }
    let mut best_idx = 0usize;
    for i in 1..18 {
        if biome_counts[i] > biome_counts[best_idx] {
            best_idx = i;
        }
    }
    let shoreline_dir = if water > 0 && water < 9 {
        let ew = (hs[5] - hs[3]).abs();
        let ns = (hs[7] - hs[1]).abs();
        if ew >= ns {
            Some(if hs[5] < hs[3] {
                Dir4::East
            } else {
                Dir4::West
            })
        } else {
            Some(if hs[7] < hs[1] {
                Dir4::South
            } else {
                Dir4::North
            })
        }
    } else {
        None
    };
    SiteMetrics {
        min_h,
        max_h,
        mean_h: sum_h.div_euclid(9),
        relief: max_h - min_h,
        max_step,
        water_permille: (water * 1000 / 9) as u16,
        dominant_biome: Biome::ALL[best_idx],
        snow_risk: max_h >= SNOW_LINE,
        shoreline_dir,
    }
}
