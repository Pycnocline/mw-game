//! 岩层与表土的地貌差异：温润地貌下有石灰岩，干燥地貌下有砂岩，湿地岸边是淤泥，
//! 冻原的填充层是冻土，湿润地貌的浅层岩面长苔。
//!
//! 只看列坐标和种子，与区块边界无关。

use crate::climate::Biome;
use crate::generator::GenCtx;
use crate::hash::{below, hash2};
use crate::lattice::Layer;
use crate::palette::{BlockId, Palette};

/// 苔石只长在岩面以下这么多格内。
const MOSS_DEPTH: i64 = 7;

const CAP_PATCH: Layer = Layer::new(0x822, 40, 100);
const MOSS_PATCH: Layer = Layer::new(0x823, 16, 100);

/// 一列岩石的分层。`depth` 是岩石顶面（地表下三格）往下数的格数，从 1 起。
pub(crate) struct Strata {
    cap: BlockId,
    cap_depth: i64,
    moss: Option<BlockId>,
}

impl Strata {
    pub(crate) fn column(ctx: &GenCtx, biome: Biome, x: i64, z: i64) -> Self {
        let d = &ctx.palette.decor;
        let dry = matches!(biome, Biome::RedSand | Biome::Scrub | Biome::GravelFlat);
        let patchy = CAP_PATCH.sample(ctx.seed, x, z) > -40;
        let moss = matches!(
            biome,
            Biome::Wetland
                | Biome::SteamForest
                | Biome::Highland
                | Biome::Riverbank
                | Biome::Redwood
                | Biome::Rainforest
        ) && MOSS_PATCH.sample(ctx.seed, x, z) > 35;
        Strata {
            cap: if dry { d.sandstone } else { d.limestone },
            cap_depth: if patchy {
                5 + below(hash2(ctx.seed, 0x830, x, z), 10) as i64
            } else {
                0
            },
            moss: moss.then_some(d.moss_stone),
        }
    }

    /// 这一深度的岩石。`base` 是原来的岩石（普通岩或深层岩），深层岩不被盖层替换。
    pub(crate) fn rock(&self, depth: i64, base: BlockId, p: &Palette) -> BlockId {
        if base != p.stone {
            return base;
        }
        match self.moss {
            Some(m) if depth <= MOSS_DEPTH => m,
            _ if depth <= self.cap_depth => self.cap,
            _ => base,
        }
    }
}

/// 地表与填充层：冻原填充冻土，湿地岸边和浅水底是淤泥。
pub(crate) fn soil(
    biome: Biome,
    beach: bool,
    top: BlockId,
    filler: BlockId,
    p: &Palette,
) -> (BlockId, BlockId) {
    match biome {
        Biome::Tundra => (top, p.decor.permafrost),
        Biome::Wetland if beach => (p.decor.silt, p.decor.silt),
        _ => (top, filler),
    }
}
