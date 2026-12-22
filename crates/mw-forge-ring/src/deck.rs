//! 熔星炉外环的机械表皮：甲板、灯带、肋条、舷窗、检修舱口和护栏。
//!
//! 每 16 格一道肋，与蓝图里支承骨架的肋同距。护栏隔一段才有一道，人从登环桥踏上圆边后，
//! 沿边走几步就能进到甲板。立着的东西只放在甲板上，圆边只供走路。
use mw_ring::{Cell, RingShape};
use mw_world::{BlockId, BlockPos, BlockRegistry};

/// 甲板宽几列。圆边夹在两面甲板中间，周期是整圈截面的一半。
const DECK: i32 = 21;
const HALF: i32 = 40;
/// 肋距。
const BAY: i32 = 16;
/// 隔几格一扇检修舱口。
const HATCHES: i32 = 48;
/// 步道中线。
const LANE: i32 = 10;

const PLATE: &str = "base:deco_star_ceramic_brick";
const PANEL: &str = "base:line_casing_t5";
const RIB: &str = "base:deco_stellar_alloy_block";
const DARK: &str = "base:deco_vault_pillar";
const TREAD: &str = "base:deco_stellar_alloy_grate";
const GLOW: &str = "base:deco_star_lamp";
const GLASS: &str = "base:deco_void_glass_block";
const HATCH: &str = "base:deco_star_forge_graviton_panel";
const POST: &str = "base:deco_star_ceramic_pillar";
const RAIL: &str = "base:fence_steel";

fn find(registry: &dyn BlockRegistry, name: &str) -> Result<BlockId, String> {
    let id = registry.lookup(name);
    id.ok_or_else(|| format!("缺少方块 {name}"))
}

/// 三层表皮的底色，从最上面一层起。
pub(crate) fn skin(registry: &dyn BlockRegistry) -> Result<[BlockId; 3], String> {
    let [a, b, c] = [PLATE, DARK, DARK].map(|name| find(registry, name));
    Ok([a?, b?, c?])
}

/// 最上面一层第 `u` 格、截面第 `s` 列铺什么。
fn plating(u: i32, s: i32) -> &'static str {
    let (bay, side) = (u % BAY, s % HALF);
    let rib = bay < 2;
    if side >= DECK {
        // 圆边：肋之间是一排亮着的舷窗。
        let across = (side - DECK) - (HALF - DECK) / 2;
        return match (rib, across.abs()) {
            (true, 0) => GLOW,
            (true, _) => RIB,
            (_, 0..=1) if (5..13).contains(&bay) => GLASS,
            (_, 0..=2) => DARK,
            (_, 5..=6) => PANEL,
            _ => PLATE,
        };
    }
    let off = (side - LANE).abs();
    match off {
        3 if !rib => GLOW,
        0..=2 if rib => RIB,
        // 步道中央的箭头，指着前进方向。
        0..=2 if (6..9).contains(&bay) && off == bay - 6 => GLOW,
        0..=2 => TREAD,
        10 => RIB,
        _ if rib => RIB,
        6..=8 if (4..14).contains(&bay) => PANEL,
        _ => PLATE,
    }
}

/// 表皮的花样和甲板上立着的东西，先摆的在前。内容里没有的方块留底色。
pub(crate) fn fittings(shape: RingShape, registry: &dyn BlockRegistry) -> Vec<(BlockPos, BlockId)> {
    let mut out = Vec::new();
    let mut put = |u: i32, h: i32, s: i32, name: &str| {
        let c = shape.normalize(Cell { u, h, s });
        if h >= 0 && !shape.buildable(c) {
            return;
        }
        if let Some(id) = registry.lookup(name) {
            out.push((BlockPos::new(c.u, c.h, c.s), id));
        }
    };
    let (along, around) = (shape.along() as i32, shape.around() as i32);
    for u in 0..along {
        for s in 0..around {
            let name = plating(u, s);
            put(u, -1, s, name);
            if name == GLASS {
                put(u, -2, s, GLOW);
            }
        }
        for deck in [0, HALF] {
            // 隔一段一道护栏：太密了从登环桥踏上来会被挡在外面。
            let bay = u % (2 * BAY);
            for side in [1, DECK - 2] {
                match bay {
                    4 | 15 => {
                        put(u, 0, deck + side, POST);
                        put(u, 1, deck + side, GLOW);
                    }
                    5..=14 => put(u, 0, deck + side, RAIL),
                    _ => {}
                }
            }
        }
    }
    for u in (HATCHES / 2..along).step_by(HATCHES as usize) {
        for deck in [0, HALF] {
            for side in [LANE - 6, LANE + 6] {
                for (du, ds) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))) {
                    let name = if (du, ds) == (0, 0) { GLOW } else { HATCH };
                    put(u + du, -1, deck + side + ds, name);
                }
                // 舱口两头各一座矮柜，柜顶有灯。
                for du in [-3, 3] {
                    put(u + du, 0, deck + side, PANEL);
                    put(u + du, 1, deck + side, GLOW);
                }
            }
        }
    }
    out
}
