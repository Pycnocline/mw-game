use crate::{scatter, Rolls};

const SITE: u32 = 0x5246_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Crystal,
    Slag,
    Tundra,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IslandConfig {
    pub cell: i64,
    pub margin: i64,
    pub present: u16,
    pub y_min: i64,
    pub y_max: i64,
    pub r_min: i64,
    pub r_max: i64,
    pub t_min: i64,
    pub t_max: i64,
}

impl Default for IslandConfig {
    fn default() -> Self {
        Self {
            cell: 96,
            margin: 24,
            present: 6000,
            y_min: 80,
            y_max: 160,
            r_min: 8,
            r_max: 20,
            t_min: 4,
            t_max: 10,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IslandPlan {
    pub center: [i64; 3],
    pub radius: i64,
    pub thickness: i64,
    pub theme: Theme,
    pub cluster: [i64; 3],
    pub specialty: [[i64; 3]; 3],
}

impl IslandPlan {
    /// 露头的两格（岛顶面）：能量簇正下方一格，以及朝岛心的相邻一格。冻土岛没有露头。
    /// 簇距岛心 d >= 2 且射线只沿一个轴，所以两格恒在岛内、互不相同，也不与岛心、簇、特产重合。
    pub fn outcrops(&self) -> Option<[[i64; 3]; 2]> {
        if self.theme == Theme::Tundra {
            return None;
        }
        let [x, y, z] = self.cluster;
        let [cx, _, cz] = self.center;
        Some([
            [x, y - 1, z],
            [x - (x - cx).signum(), y - 1, z - (z - cz).signum()],
        ])
    }
}

pub fn island_in_cell(cfg: &IslandConfig, r: &dyn Rolls, cx: i64, cz: i64) -> Option<IslandPlan> {
    let roll = |slot| r.roll(SITE + slot, cx, 0, cz);
    if roll(0) >= cfg.present
        || cfg.r_min < 2
        || cfg.r_max < cfg.r_min
        || cfg.t_min < 0
        || cfg.t_max < cfg.t_min
        || cfg.y_max < cfg.y_min
    {
        return None;
    }
    let (x, z) = scatter(cfg.cell, cfg.margin, cfg.r_max, cx, cz, roll(1), roll(2))?;
    let y = cfg.y_min + i64::from(roll(3)) % cfg.y_max.checked_sub(cfg.y_min)?.checked_add(1)?;
    let span = cfg.r_max - cfg.r_min;
    let radius = cfg.r_min + i64::from(roll(4)) % (span + 1);
    let thickness =
        cfg.t_min + (radius - cfg.r_min).checked_mul(cfg.t_max - cfg.t_min)? / span.max(1);
    y.checked_add(1)?;
    y.checked_sub(thickness)?;
    let theme = [Theme::Crystal, Theme::Slag, Theme::Tundra][usize::from(roll(5)) % 3];
    // 每条射线恰选一格，旋转分配能量簇和三处特产；无需重复抽取。
    let rotation = usize::from(roll(6)) % 4;
    let site = |i: usize| {
        let (dx, dz) = [(1, 0), (0, 1), (-1, 0), (0, -1)][(rotation + i) % 4];
        let d = 2 + i64::from(roll(7 + i as u32)) % (radius - 1);
        [x + dx * d, y + 1, z + dz * d]
    };
    Some(IslandPlan {
        center: [x, y, z],
        radius,
        thickness,
        theme,
        cluster: site(0),
        specialty: [site(1), site(2), site(3)],
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandBlock {
    Rock,
    Soil,
    Core,
    Cluster,
    Specialty,
    Ore,
    /// 能量簇下方的露头，只出现在晶石与熔渣岛。
    Outcrop,
}

/// 圆形平顶，向边缘逐渐变薄。只决定矿格的位置，采集量由调用方另算。
pub fn island_block_at(
    p: &IslandPlan,
    r: &dyn Rolls,
    x: i64,
    y: i64,
    z: i64,
) -> Option<IslandBlock> {
    use IslandBlock::*;
    let pos = [x, y, z];
    if pos == p.center {
        return Some(Core);
    }
    if pos == p.cluster {
        return Some(Cluster);
    }
    if p.specialty.contains(&pos) {
        return Some(Specialty);
    }
    if p.outcrops().is_some_and(|o| o.contains(&pos)) {
        return Some(Outcrop);
    }
    let [cx, cy, cz] = p.center;
    if y > cy
        || p.radius <= 0
        || x.abs_diff(cx) > p.radius as u64
        || z.abs_diff(cz) > p.radius as u64
    {
        return None;
    }
    let r2 = i128::from(p.radius).pow(2);
    let d2 = i128::from(x - cx).pow(2) + i128::from(z - cz).pow(2);
    if d2 > r2 {
        return None;
    }
    let depth = (r2 - d2).checked_mul(i128::from(p.thickness))? / r2;
    if i128::from(cy) - i128::from(y) > depth {
        return None;
    }
    Some(if y == cy && p.theme == Theme::Tundra {
        Soil
    } else if y < cy && r.roll(SITE + 20, x, y, z) < 500 {
        Ore
    } else {
        Rock
    })
}

pub fn core_keepout(p: &IslandPlan, x: i64, y: i64, z: i64) -> bool {
    [x, y, z]
        .into_iter()
        .zip(p.center)
        .all(|(a, b)| a.abs_diff(b) <= 4)
}
