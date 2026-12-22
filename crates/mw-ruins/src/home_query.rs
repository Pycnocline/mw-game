//! 普通世界的档案柜与遗迹罗盘：只由种子、高度与生成器的矿床来源决定，不读区块，不存档。

use crate::world_deep_ruins::{archive_targets, ArchiveDeposit};
use crate::world_deep_ruins_later::{
    compass_bearing, far_archive_marks, Bearing, Deposit as FarDeposit, COMPASS_RANGE, FAR_MAX,
};
use crate::{
    plan_ruin, ruin_anchors_in, ruin_block_at, ArchiveKind, RuinBlock, RuinConfig, SeededRolls,
};
use mw_world::BlockId;
use mw_worldgen::terrain::HeightSource;
use mw_worldgen::WorldGen;

/// 档案柜方块名。挖不动，可以反复查阅。
pub const ARCHIVE_BLOCK: &str = "base:ruin_sealed_archive";

/// 近域与深层档案查找矿床的半边长（格，待平衡）。
const NEAR_WINDOW: i64 = 1024;

/// 档案标出的一个矿床。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeMark {
    /// 矿床中心 `[x, y, z]`。
    pub pos: [i64; 3],
    /// 主矿方块。
    pub main: BlockId,
    /// 伴生矿方块；只有深层档案给出。
    pub companions: Vec<BlockId>,
}

/// `pos` 处生成器放的档案柜属于哪座遗迹、哪一种；不是柜位时为空。
pub fn home_archive_at(
    seed: i64,
    height: &dyn HeightSource,
    [x, y, z]: [i64; 3],
) -> Option<([i64; 2], ArchiveKind)> {
    let cfg = RuinConfig::default();
    let rolls = SeededRolls { seed };
    ruin_anchors_in(&cfg, seed, height, [x, z], [x, z])
        .into_iter()
        .find_map(|a| {
            let plan = plan_ruin(
                a,
                &rolls,
                a.x.div_euclid(cfg.cell),
                a.z.div_euclid(cfg.cell),
            );
            match ruin_block_at(&plan, &rolls, x, y, z)? {
                RuinBlock::Archive(kind) => Some(([a.x, a.z], kind)),
                _ => None,
            }
        })
}

/// 一个档案柜标出的矿床：近域最近 3 个，远域 1,024 至 2,048 格环内 3 个，深层最近 1 个并列出伴生矿。
pub fn home_archive_marks(gen: &WorldGen, kind: ArchiveKind, ruin: [i64; 2]) -> Vec<HomeMark> {
    let ctx = gen.ctx();
    let kinds = ctx.deposits.kinds();
    let reach = match kind {
        ArchiveKind::Far => FAR_MAX,
        _ => NEAR_WINDOW,
    };
    let found = ctx.deposits.anchors_in(
        ctx.seed,
        ctx.height,
        ruin[0].saturating_sub(reach),
        ruin[1].saturating_sub(reach),
        ruin[0].saturating_add(reach),
        ruin[1].saturating_add(reach),
    );
    let mark = |i: usize| {
        let d = found[i];
        HomeMark {
            pos: [d.x, d.y, d.z],
            main: kinds[d.kind].main.0,
            companions: match kind {
                ArchiveKind::Deep => kinds[d.kind].companions.iter().map(|c| c.0).collect(),
                _ => Vec::new(),
            },
        }
    };
    // 两个挑选函数都不认识矿床，这里用列表下标认回来。
    let picked: Vec<usize> = match kind {
        ArchiveKind::Far => {
            let points: Vec<_> = found
                .iter()
                .zip(0u32..)
                .map(|(d, i)| FarDeposit {
                    pos: [d.x, d.z],
                    main_ore: i,
                })
                .collect();
            far_archive_marks(ruin, &points)
                .into_iter()
                .map(|p| p.main_ore as usize)
                .collect()
        }
        _ => {
            let points: Vec<_> = found
                .iter()
                .enumerate()
                .map(|(i, d)| ArchiveDeposit {
                    pos: [d.x, d.y, d.z],
                    main: i.to_string(),
                })
                .collect();
            let count = if kind == ArchiveKind::Deep { 1 } else { 3 };
            archive_targets([ruin[0], 0, ruin[1]], &points)
                .into_iter()
                .take(count)
                .filter_map(|d| d.main.parse().ok())
                .collect()
        }
    };
    picked.into_iter().map(mark).collect()
}

/// 遗迹罗盘：256 格内最近遗迹的八向方位（0 正东，逆时针），北是 z 减小的方向。
pub fn home_compass(seed: i64, height: &dyn HeightSource, [x, z]: [i64; 2]) -> Option<Bearing> {
    let r = COMPASS_RANGE;
    let remnants: Vec<_> = ruin_anchors_in(
        &RuinConfig::default(),
        seed,
        height,
        [x.saturating_sub(r), z.saturating_sub(r)],
        [x.saturating_add(r), z.saturating_add(r)],
    )
    .into_iter()
    // 读数函数按 z 向北计，这里翻过来，和地图一致。
    .map(|a| [a.x, -a.z])
    .collect();
    compass_bearing([x, -z], &remnants)
}
