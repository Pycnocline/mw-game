//! 遗迹罗盘与档案柜的纯查询。结果只由种子、区域表与高度来源决定，不读勘探层。

use crate::{Generators, EXTENDED};
use mw_oredist::{deposits_in_rect, world_ore::DepositInfo, RegionTable};
use mw_ruins::world_deep_ruins::{archive_targets, ArchiveDeposit, ARCHIVE_MARKS};
use mw_ruins::world_deep_ruins_later::{
    compass_bearing, deep_archive_upgrade, far_archive_marks, Bearing, Deposit, COMPASS_RANGE,
    FAR_MAX,
};
use mw_ruins::{
    plan_ruin, ruin_anchors_in, ruin_block_at, ArchiveKind, RuinBlock, RuinConfig, SeededRolls,
};
use mw_world::{BlockPos, BlockRegistry, Chunk};
use mw_worldgen::terrain::HeightSource;

/// 近域档案查找矿床的起始半边长与上限（格），按 2 倍翻。
const NEAR_WINDOW: (i64, i64) = (256, 2048);
/// 深层档案一次升级的矿床数。
const DEEP_MARKS: usize = 1;

/// 档案标出的一个矿床。只含普通数据，勘探模块不需要认识生成器。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveMark {
    /// 矿床中心。
    pub pos: [i64; 3],
    /// 主矿名，不含命名空间。
    pub main: String,
    /// 标记后应达到的知识等级：1 为位置与主矿，2 为完整成分。
    pub level: u8,
}

/// 打开档案柜的通知。宿主据此把标记写进打开者的勘探层。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveMarked {
    /// 打开者。
    pub player: u64,
    /// 档案柜所在层：1、3 或 4。
    pub layer: u8,
    /// 遗迹锚点 `[x, z]`。
    pub ruin: [i64; 2],
    /// 本次标出的矿床。
    pub marks: Vec<ArchiveMark>,
}

fn dist2(a: [i64; 2], x: i64, z: i64) -> u128 {
    let (dx, dz) = (u128::from(a[0].abs_diff(x)), u128::from(a[1].abs_diff(z)));
    dx * dx + dz * dz
}

fn window(
    table: &RegionTable,
    seed: i64,
    height: &dyn HeightSource,
    at: [i64; 2],
    r: i64,
) -> Result<Vec<DepositInfo>, String> {
    let rect = [
        at[0].saturating_sub(r),
        at[1].saturating_sub(r),
        at[0].saturating_add(r),
        at[1].saturating_add(r),
    ];
    deposits_in_rect(table, seed, height, rect).map_err(|e| e.to_string())
}

// 窗口按 2 倍翻，直到第 n 近的矿床不超过半边长（窗口外不会有更近的），或到达上限。
fn nearest(
    table: &RegionTable,
    seed: i64,
    height: &dyn HeightSource,
    at: [i64; 2],
    n: usize,
) -> Result<Vec<ArchiveDeposit>, String> {
    let mut r = NEAR_WINDOW.0;
    loop {
        let found: Vec<_> = window(table, seed, height, at, r)?
            .into_iter()
            .map(|d| ArchiveDeposit {
                pos: d.center,
                main: d.main,
            })
            .collect();
        let best = archive_targets([at[0], 0, at[1]], &found);
        let complete = best.len() == ARCHIVE_MARKS
            && best
                .iter()
                .all(|d| dist2(at, d.pos[0], d.pos[2]) <= u128::from(r.unsigned_abs()).pow(2));
        if complete || r >= NEAR_WINDOW.1 {
            return Ok(best.into_iter().take(n).collect());
        }
        r *= 2;
    }
}

/// 一个档案柜标出的矿床。近域取最近 3 个，远域取 1,024 至 2,048 格环内 3 个，
/// 深层取最近 1 个并升到完整成分。只看给定区域表的矿床。
pub fn archive_marks(
    table: &RegionTable,
    seed: i64,
    height: &dyn HeightSource,
    kind: ArchiveKind,
    ruin: [i64; 2],
) -> Result<Vec<ArchiveMark>, String> {
    let mark = |level: u8| {
        move |d: ArchiveDeposit| ArchiveMark {
            pos: d.pos,
            main: d.main,
            level,
        }
    };
    Ok(match kind {
        ArchiveKind::Near => nearest(table, seed, height, ruin, ARCHIVE_MARKS)?
            .into_iter()
            .map(mark(1))
            .collect(),
        ArchiveKind::Deep => nearest(table, seed, height, ruin, DEEP_MARKS)?
            .into_iter()
            .map(mark(deep_archive_upgrade(0)))
            .collect(),
        ArchiveKind::Far => {
            let all = window(table, seed, height, ruin, FAR_MAX)?;
            let points: Vec<_> = all
                .iter()
                .enumerate()
                .map(|(i, d)| Deposit {
                    pos: [d.center[0], d.center[2]],
                    main_ore: i as u32,
                })
                .collect();
            far_archive_marks(ruin, &points)
                .into_iter()
                .map(|p| {
                    let d = &all[p.main_ore as usize];
                    ArchiveMark {
                        pos: d.center,
                        main: d.main.clone(),
                        level: 1,
                    }
                })
                .collect()
        }
    })
}

/// 罗盘读数：`from` 周围 256 格内最近遗迹的方位。
pub fn compass(seed: i64, height: &dyn HeightSource, from: [i64; 2]) -> Option<Bearing> {
    compass_bearing(from, &remnants(seed, height, from, COMPASS_RANGE))
}

fn remnants(seed: i64, height: &dyn HeightSource, center: [i64; 2], radius: i64) -> Vec<[i64; 2]> {
    let at = |d: i64| [center[0].saturating_add(d), center[1].saturating_add(d)];
    ruin_anchors_in(
        &RuinConfig::default(),
        seed,
        height,
        at(-radius),
        at(radius),
    )
    .into_iter()
    .map(|a| [a.x, a.z])
    .collect()
}

/// 命令回执里的矿床清单，每行 `x y z 等级 主矿`。
pub(crate) fn encode_marks(marks: &[ArchiveMark]) -> Vec<u8> {
    let mut out = String::new();
    for m in marks {
        let [x, y, z] = m.pos;
        out.push_str(&format!("{x} {y} {z} {} {}\n", m.level, m.main));
    }
    out.into_bytes()
}

/// 解出 `archive` 命令回执里的矿床清单。
pub fn decode_marks(bytes: &[u8]) -> Result<Vec<ArchiveMark>, String> {
    let bad = || "档案回执格式无效".to_string();
    std::str::from_utf8(bytes)
        .map_err(|_| bad())?
        .lines()
        .map(|line| {
            let f: Vec<_> = line.split_ascii_whitespace().collect();
            let [x, y, z, level, main] = f[..] else {
                return Err(bad());
            };
            let n = |s: &str| s.parse::<i64>().map_err(|_| bad());
            Ok(ArchiveMark {
                pos: [n(x)?, n(y)?, n(z)?],
                main: main.into(),
                level: level.parse().map_err(|_| bad())?,
            })
        })
        .collect()
}

impl Generators {
    /// `center` 周围正方形（半边长 `radius`）内的遗迹锚点。旧版本没有遗迹。
    pub fn ruin_remnants(&self, version: u32, center: [i64; 2], radius: i64) -> Vec<[i64; 2]> {
        match self.region(version, "home") {
            Some(home) if version == EXTENDED => {
                remnants(home.seed, home.height.as_ref(), center, radius)
            }
            _ => vec![],
        }
    }

    /// 确认 `pos` 上仍是某座遗迹自带的档案柜，返回遗迹锚点与柜子种类。
    /// `existing` 是存档里的该区块，玩家拆掉或自己摆放的柜子不算。
    pub fn archive_at(
        &self,
        version: u32,
        pos: [i64; 3],
        existing: Option<Chunk>,
    ) -> Result<([i64; 2], ArchiveKind), String> {
        let none = || "这里没有遗迹档案柜".to_string();
        let home = self
            .region(version, "home")
            .filter(|_| version == EXTENDED)
            .ok_or_else(none)?;
        let n = |v: i64| i32::try_from(v).map_err(|_| none());
        let [x, y, z] = pos;
        let block = BlockPos::new(n(x)?, n(y)?, n(z)?);
        let chunk = self.load_or_generate(version, "home", block.chunk(), existing)?;
        let id = chunk.get(block.local());
        let names = ["ruin_archive", "ruin_archive_far", "ruin_archive_deep"];
        let kinds = [ArchiveKind::Near, ArchiveKind::Far, ArchiveKind::Deep];
        let kind = names
            .iter()
            .zip(kinds)
            .find(|(name, _)| self.blocks().lookup(&format!("base:{name}")) == Some(id))
            .map(|(_, k)| k)
            .ok_or_else(none)?;
        let cfg = RuinConfig::default();
        let rolls = SeededRolls { seed: home.seed };
        ruin_anchors_in(&cfg, home.seed, home.height.as_ref(), [x, z], [x, z])
            .into_iter()
            .find(|&a| {
                let plan = plan_ruin(
                    a,
                    &rolls,
                    a.x.div_euclid(cfg.cell),
                    a.z.div_euclid(cfg.cell),
                );
                ruin_block_at(&plan, &rolls, x, y, z) == Some(RuinBlock::Archive(kind))
            })
            .map(|a| ([a.x, a.z], kind))
            .ok_or_else(none)
    }

    /// 本土区域里一个档案柜标出的矿床。
    pub fn archive_marks(
        &self,
        kind: ArchiveKind,
        ruin: [i64; 2],
    ) -> Result<Vec<ArchiveMark>, String> {
        let home = self.region(EXTENDED, "home").ok_or("缺少本土生成器")?;
        archive_marks(&self.home, home.seed, home.height.as_ref(), kind, ruin)
    }
}
