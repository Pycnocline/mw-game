//! 槽位 `4c`：构造与生态洞穴原型（A3 塌陷穹顶大厅与石桥、A4 断层错层壁、A5 深根荧光菌穹）。
//!
//! 全部散列与噪声显式绑定 `version = 2`（salt `0xE50..=0xE63`），纯整数运算。
//! 直接复用 [`CaveMask`]、[`CaveBlocksV2`] 与 [`CavePass`]，不改 `ores.rs` 与 `cave_pipeline.rs`。

mod dome;
mod vault;

pub use self::dome::{
    dome_for_node, CollapseDome, StoneBridge, SALT_A3_BRIDGE_ARC, SALT_A3_BRIDGE_COUNT,
    SALT_A3_RADIUS, SALT_A3_TALUS,
};
pub use self::vault::{
    build_fungal_vault, FungalVault, RootPillar, SALT_A5_GLOW, SALT_A5_ROOT_ANCHOR,
    SALT_A5_ROOT_COUNT, SALT_A5_VAULT,
};
pub use crate::fault_ore_hook::{
    fault_for_node, faults_in_aabb, FaultOreBoostStage, FaultPlane, A4_ORE_WALL_DEPTH,
    A4_WALL_COLOR_DEPTH, A4_Y_MAX, A4_Y_MIN, SALT_A4_GATE, SALT_A4_NORMAL, SALT_A4_ORE_BOOST,
    SALT_A4_THROW, SALT_A4_WARP,
};

use crate::access::{ChunkAccess, SIZE};
use crate::cave_graph::{region_nodes, REGION};
use crate::cave_mask::{CaveKind, CaveMask};
use crate::cave_zones::ZoneParams;
use crate::decor::Flora;
use crate::generator::GenCtx;
use crate::hash::{below, hash3_versioned};
use crate::palette::{BlockId, Palette};
use crate::v2_dispatch::{CaveBlocksV2, CavePass};

const VER: u32 = 2;

/// 槽位 `4c` 构造与生态洞穴子阶段：同时处理 A3、A4（开挖与错层壁着色）及 A5。
#[derive(Clone, Copy, Debug, Default)]
pub struct TectonicFungalPass {
    banded: Option<BlockId>,
}

impl TectonicFungalPass {
    /// 创建默认的 `4c` 构造与生态洞穴子阶段（条带岩回退为 `decor.sandstone`）。
    pub const fn new() -> Self {
        Self { banded: None }
    }

    /// 显式指定 A4 错层壁中段条带岩方块。
    pub const fn with_banded(mut self, banded: BlockId) -> Self {
        self.banded = Some(banded);
        self
    }

    fn apply_dome(
        &self,
        ctx: &GenCtx,
        d: &CollapseDome,
        mask: &mut CaveMask,
        c: &mut dyn ChunkAccess,
    ) {
        let (ox, oy, oz) = c.origin();
        let p = ctx.palette;
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let surf = ctx.height.surface(ctx.seed, x, z);
                let talus = d.talus_h(ctx.seed, x, z);
                let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
                for y in oy.max(2)..=(oy + SIZE - 1).min(surf - 4) {
                    let ly = (y - oy) as usize;
                    if d.is_bridge(x, y, z) || d.is_floor(x, y, z) {
                        put_prot(c, mask, (x, y, z), (lx, ly, lz), p, p.decor.limestone);
                    } else if talus > 0
                        && y >= d.y_floor
                        && y < d.y_floor + talus
                        && d.is_inside(x, y, z)
                    {
                        put_prot(c, mask, (x, y, z), (lx, ly, lz), p, p.stone);
                    } else if d.is_inside(x, y, z) {
                        carve(
                            c,
                            mask,
                            (x, y, z),
                            (lx, ly, lz),
                            p,
                            CaveKind::A3CollapseDome,
                        );
                    }
                }
            }
        }
    }

    fn apply_fault(
        &self,
        ctx: &GenCtx,
        fp: &FaultPlane,
        mask: &mut CaveMask,
        c: &mut dyn ChunkAccess,
    ) {
        let (ox, oy, oz) = c.origin();
        let p = ctx.palette;
        let banded = self.banded.unwrap_or(p.decor.sandstone);
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                if fp.strike_t(x, z).abs() > fp.half_len {
                    continue;
                }
                let surf = ctx.height.surface(ctx.seed, x, z);
                let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
                for y in oy.max(A4_Y_MIN)..=(oy + SIZE - 1).min(A4_Y_MAX).min(surf - 4) {
                    let ly = (y - oy) as usize;
                    if mask.is_protected(lx, ly, lz) {
                        continue;
                    }
                    let d = fp.signed_distance(ctx.seed, x, y, z);
                    if d.abs() < fp.half_w {
                        carve(c, mask, (x, y, z), (lx, ly, lz), p, CaveKind::A4FaultRift);
                    } else if d.abs() <= fp.half_w + A4_WALL_COLOR_DEPTH
                        && c.get(x, y, z).is_some_and(|b| p.is_rock(b))
                    {
                        c.set(x, y, z, fp.strata_block(p, banded, y, d));
                    }
                }
            }
        }
    }

    fn apply_fungal(
        &self,
        ctx: &GenCtx,
        v: &FungalVault,
        bl: &CaveBlocksV2,
        mask: &mut CaveMask,
        c: &mut dyn ChunkAccess,
    ) {
        let (ox, oy, oz) = c.origin();
        let p = ctx.palette;
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let surf = ctx.height.surface(ctx.seed, x, z);
                let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
                for y in oy.max(2)..=(oy + SIZE - 1).min(surf - 4) {
                    let ly = (y - oy) as usize;
                    if v.is_root(x, y, z) {
                        let mat = if (x + y + z).rem_euclid(5) == 0 {
                            p.decor.moss_stone
                        } else {
                            bl.cave_root_or(p)
                        };
                        put_prot(c, mask, (x, y, z), (lx, ly, lz), p, mat);
                    } else if v.is_inside(x, y, z) {
                        carve(c, mask, (x, y, z), (lx, ly, lz), p, CaveKind::A5FungalVault);
                        if v.is_glow_candidate(x, y, z) && c.get(x, y, z) == Some(p.air) {
                            let roll =
                                below(hash3_versioned(VER, ctx.seed, SALT_A5_GLOW, x, y, z), 100);
                            if roll < 12 {
                                let flora = if roll < 6 {
                                    p.decor.flora(Flora::GlowFern)
                                } else {
                                    bl.fungal_shelf_or(p)
                                };
                                c.set(x, y, z, flora);
                            }
                        }
                    }
                }
            }
        }
    }
}

impl CavePass for TectonicFungalPass {
    fn name(&self) -> &'static str {
        "cave-tectonic-4c"
    }

    fn apply_pass(
        &self,
        ctx: &GenCtx,
        _: ZoneParams,
        bl: &CaveBlocksV2,
        mask: &mut CaveMask,
        c: &mut dyn ChunkAccess,
    ) {
        let (ox, oy, oz) = c.origin();
        let (x1, y1, z1) = (ox + SIZE - 1, oy + SIZE - 1, oz + SIZE - 1);
        let cx = (ox + SIZE / 2).div_euclid(REGION);
        let cz = (oz + SIZE / 2).div_euclid(REGION);
        for rz in cz - 1..=cz + 1 {
            for rx in cx - 1..=cx + 1 {
                for node in region_nodes(ctx.seed, rx, rz) {
                    let cs = ctx.height.surface(ctx.seed, node.x, node.z);
                    if let Some(d) = dome_for_node(ctx.seed, &node, cs)
                        .filter(|d| d.in_aabb(ox, oy, oz, x1, y1, z1))
                    {
                        self.apply_dome(ctx, &d, mask, c);
                    } else if let Some(fp) = fault_for_node(ctx.seed, &node)
                        .filter(|f| f.in_aabb(ox, oy, oz, x1, y1, z1))
                    {
                        self.apply_fault(ctx, &fp, mask, c);
                    } else if let Some(v) = build_fungal_vault(ctx.seed, &node, cs)
                        .filter(|v| v.in_aabb(ox, oy, oz, x1, y1, z1))
                    {
                        self.apply_fungal(ctx, &v, bl, mask, c);
                    }
                }
            }
        }
    }
}

fn put_prot(
    c: &mut dyn ChunkAccess,
    m: &mut CaveMask,
    (x, y, z): (i64, i64, i64),
    (lx, ly, lz): (usize, usize, usize),
    p: &Palette,
    b: BlockId,
) {
    if m.flags(lx, ly, lz) & CaveMask::FLAG_LINED != 0 {
        return;
    }
    if c.get(x, y, z)
        .is_some_and(|cur| cur == p.air || p.is_rock(cur))
    {
        c.set(x, y, z, b);
    }
    m.set_kind(lx, ly, lz, CaveKind::Solid);
    m.add_flags(lx, ly, lz, CaveMask::FLAG_PROTECT);
}

fn carve(
    c: &mut dyn ChunkAccess,
    m: &mut CaveMask,
    (x, y, z): (i64, i64, i64),
    (lx, ly, lz): (usize, usize, usize),
    p: &Palette,
    k: CaveKind,
) {
    if m.is_protected(lx, ly, lz) {
        return;
    }
    m.set_kind_if_higher(lx, ly, lz, k);
    if m.kind(lx, ly, lz) == k && c.get(x, y, z).is_some_and(|b| p.is_rock(b)) {
        c.set(x, y, z, p.air);
    }
}
