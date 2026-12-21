//! 区域矿床的纯查询：给定矩形，列出锚点落在其中的矿床及其信息。
//! 不读区块、不依赖勘测模块，结果只由区域表、种子与高度来源决定。

use crate::world_ore::DepositInfo;
use crate::{RegionDeposits, RegionTable, TableError};
use mw_worldgen::{ores::DepositSource, palette::BlockId, terrain::HeightSource};

/// 区域矿床的单元边长、边距与出现率（百分比），区块阶段与本查询共用。
pub const DEPOSIT_CELL: i64 = 96;
/// 见 [`DEPOSIT_CELL`]。
pub const DEPOSIT_MARGIN: i64 = 16;
/// 见 [`DEPOSIT_CELL`]。
pub const DEPOSIT_PRESENT: u64 = 65;

fn band(t: &RegionTable, y: i64) -> &'static str {
    if y >= t.bands.shallow.0 {
        "shallow"
    } else if y >= t.bands.mid.0 {
        "mid"
    } else {
        "deep"
    }
}

/// 锚点落在闭矩形 `rect = [x0, z0, x1, z1]` 内的矿床，顺序与 `anchors_in` 相同（先 z 格后 x 格）。
/// `center` 与 `root` 都是矿体中心（矿根就在中心）；`main` 为主矿名，`comp` 为完整成分
/// （主矿、伴生、微量，名称不含命名空间）；`band` 按中心深度归入 `shallow`、`mid`、`deep`；
/// `remaining` 是未开采时的矿体格数（含矿根）。表无效时返回错误。
pub fn deposits_in_rect(
    table: &RegionTable,
    seed: i64,
    height: &dyn HeightSource,
    rect: [i64; 4],
) -> Result<Vec<DepositInfo>, TableError> {
    // 只要锚点与矿体几何，方块编号用不到，任意给定。
    let src = RegionDeposits::standard(table, &|_| Some(BlockId(0)))?;
    let kinds = src.kinds();
    Ok(src
        .anchors_in(seed, height, rect[0], rect[1], rect[2], rect[3])
        .into_iter()
        .map(|d| {
            let k = &table.kinds[d.kind];
            let at = [d.x, d.y, d.z];
            DepositInfo {
                center: at,
                main: k.main.0.clone(),
                comp: k.parts().cloned().collect(),
                band: band(table, d.y).to_owned(),
                remaining: d.body_cells(seed, kinds),
                root: at,
            }
        })
        .collect())
}
