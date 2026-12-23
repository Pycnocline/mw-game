//! 路网折线跨区块裁剪与栅格化（复用 S2 [`bridge_ops`] 落底桥墩与通航净空）。

use crate::compile::ChunkOp;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::roads::{ConnectorPlan, RoadsideKind, SpanKind};
use crate::water_adapt::{bridge_ops, BridgeSpec, NAVIGABLE_SOFFIT_Y};
use mw_worldgen::access::SIZE;
use mw_worldgen::terrain::HeightSource;
use mw_worldgen::ChunkAccess;

/// 将单条连接路中与区块 `[ox..ox+16, oy..oy+16, oz..oz+16]` 相交的折线段栅格化为写入操作。
pub fn rasterize_connector_in_chunk(
    seed: i64,
    plan: &ConnectorPlan,
    ox: i64,
    oy: i64,
    oz: i64,
    height: &dyn HeightSource,
    palette: &BlockPalette,
) -> Vec<ChunkOp> {
    let in_chunk = |w: [i64; 3]| {
        (ox..ox + SIZE).contains(&w[0])
            && (oy..oy + SIZE).contains(&w[1])
            && (oz..oz + SIZE).contains(&w[2])
    };
    let mut ops = Vec::new();
    let pad = 2;
    for span in &plan.spans {
        let is_bridge = matches!(span.kind, SpanKind::TimberBridge | SpanKind::StoneViaduct);
        for i in span.start_idx..span.end_idx {
            let (p, q) = (plan.waypoints[i], plan.waypoints[i + 1]);
            if p[0].max(q[0]) < ox - pad
                || p[0].min(q[0]) >= ox + SIZE + pad
                || p[2].max(q[2]) < oz - pad
                || p[2].min(q[2]) >= oz + SIZE + pad
            {
                continue;
            }
            if is_bridge {
                let spec = BridgeSpec {
                    start_xz: [p[0], p[2]],
                    end_xz: [q[0], q[2]],
                    deck_y: p[1].max(q[1]).max(NAVIGABLE_SOFFIT_Y + 1),
                    width: 3,
                    pier_spacing: 5,
                    navigable: true,
                };
                let (deck, pier) = if span.kind == SpanKind::StoneViaduct {
                    (palette.cobble, palette.env.deep_stone)
                } else {
                    (palette.planks, palette.env.deep_stone)
                };
                let (_, bops) = bridge_ops(&spec, seed, height, deck, pier);
                ops.extend(bops.into_iter().filter(|op| in_chunk(op.world)));
                continue;
            }
            let (dx, dz) = (q[0] - p[0], q[2] - p[2]);
            let len = dx.abs().max(dz.abs()).max(1);
            let block = match span.kind {
                SpanKind::CobbleRoad | SpanKind::SteppedSwitchback => palette.cobble,
                _ => palette.huts.cobble_slab,
            };
            for t in 0..=len {
                let x = p[0] + (i128::from(dx) * i128::from(t) / i128::from(len)) as i64;
                let z = p[2] + (i128::from(dz) * i128::from(t) / i128::from(len)) as i64;
                if !(ox..ox + SIZE).contains(&x) || !(oz..oz + SIZE).contains(&z) {
                    continue;
                }
                let y = height.surface(seed, x, z);
                if in_chunk([x, y, z]) {
                    ops.push(ChunkOp {
                        pass: Pass::Foundation,
                        world: [x, y, z],
                        block,
                    });
                }
            }
        }
    }
    for m in &plan.markers {
        let [x, y, z] = m.pos;
        if !(ox..ox + SIZE).contains(&x) || !(oz..oz + SIZE).contains(&z) {
            continue;
        }
        match m.kind {
            RoadsideKind::Cairn => {
                if in_chunk([x, y + 1, z]) {
                    ops.push(ChunkOp {
                        pass: Pass::Fixtures,
                        world: [x, y + 1, z],
                        block: palette.cobble,
                    });
                }
            }
            RoadsideKind::LanternPost => {
                for (dy, block) in [(1, palette.fence), (2, palette.lantern)] {
                    if in_chunk([x, y + dy, z]) {
                        ops.push(ChunkOp {
                            pass: Pass::Fixtures,
                            world: [x, y + dy, z],
                            block,
                        });
                    }
                }
            }
        }
    }
    ops
}

/// 按固定 `Pass` 顺序将一批区域连接路写入当前区块（严格裁剪到区块范围）。
pub fn apply_roads_in_chunk(
    seed: i64,
    roads: &[ConnectorPlan],
    height: &dyn HeightSource,
    palette: &BlockPalette,
    chunk: &mut dyn ChunkAccess,
) {
    let (ox, oy, oz) = chunk.origin();
    let mut ops = Vec::new();
    for plan in roads {
        ops.extend(rasterize_connector_in_chunk(
            seed, plan, ox, oy, oz, height, palette,
        ));
    }
    ops.sort_by_key(|op| (op.pass, op.world[1], op.world[2], op.world[0]));
    for op in ops {
        chunk.set(op.world[0], op.world[1], op.world[2], op.block);
    }
}
