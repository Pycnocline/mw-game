//! 底座建筑方块：台阶、楼梯、栅栏、栅栏门、活板门、梯子、布帘、布块、地毯、桌椅凳与灯笼。
//!
//! 状态变体（台阶上下、楼梯与梯子朝向、栅栏门开合）都是独立编号，不需要额外存档。
//! 形状先在这里给出，服务端直接使用；客户端的资源包可以给栅栏、门和地毯换更细的模型。

use mw_world::{
    Aabb, BlockDef, BlockId, BlockRegistry, HarvestReq, Registry, StateKind, TextureLayout,
    ToolKind,
};

/// 布块与地毯的颜色，顺序即登记顺序。
pub const COLORS: [&str; 8] = [
    "white", "black", "red", "orange", "yellow", "green", "blue", "purple",
];

/// `(材料名, 借用贴图的方块, 是否石料)`：台阶与楼梯的材料。
const MATERIALS: [(&str, &str, bool); 3] = [
    ("plank", "base:planks", false),
    ("cobble", "base:cobble", true),
    ("stone", "base:stone", true),
];

pub(crate) fn solid(
    reg: &mut Registry,
    name: &str,
    like: Option<&str>,
) -> Result<BlockDef, String> {
    let shared = like.and_then(|n| reg.lookup(n)).and_then(|id| reg.def(id));
    let textures = match shared {
        Some(def) => def.textures,
        None => {
            reg.texture_slots()
                .solid(name, TextureLayout::Cube)?
                .textures
        }
    };
    let mut def = BlockDef::solid(name, textures[0]);
    def.textures = textures;
    Ok(def)
}

fn wood(def: &mut BlockDef) {
    def.harvest = Some(HarvestReq {
        kind: ToolKind::Axe,
        min_tier: 0,
    });
}

pub(crate) fn boxed(reg: &mut Registry, def: &mut BlockDef, boxes: &[[[u8; 3]; 2]]) {
    def.shape = reg.intern_shape(boxes.iter().map(|b| Aabb::new(b[0], b[1])).collect());
    def.opaque = false;
}

/// 梯子朝北（正面朝 -z）时的两根立柱和四根横档，贴在 +z 一侧。
const LADDER: [[[u8; 3]; 2]; 6] = [
    [[4, 0, 29], [8, 32, 32]],
    [[24, 0, 29], [28, 32, 32]],
    [[2, 3, 26], [30, 6, 29]],
    [[2, 11, 26], [30, 14, 29]],
    [[2, 19, 26], [30, 22, 29]],
    [[2, 27, 26], [30, 30, 29]],
];

/// 凳子、立灯与吊灯的挡人和点选范围；资源包给出更细的模型。
const STOOL: [[[u8; 3]; 2]; 1] = [[[6, 0, 6], [26, 18, 26]]];
const LANTERN: [[[u8; 3]; 2]; 1] = [[[8, 0, 8], [24, 26, 24]]];
const HUNG: [[[u8; 3]; 2]; 1] = [[[8, 4, 8], [24, 32, 24]]];

/// 活板门：关着是贴地薄板，打开后立在北侧。
const HATCH: [[[u8; 3]; 2]; 1] = [[[0, 0, 0], [32, 6, 32]]];
const HATCH_OPEN: [[[u8; 3]; 2]; 1] = [[[0, 0, 0], [32, 32, 6]]];
/// 布帘：拉上是中间一层薄布，拉开收在两侧且不挡路。
const CURTAIN: [[[u8; 3]; 2]; 1] = [[[0, 0, 14], [32, 32, 18]]];
const CURTAIN_OPEN: [[[u8; 3]; 2]; 2] = [[[0, 0, 12], [8, 32, 20]], [[24, 0, 12], [32, 32, 20]]];
/// 桌面加四条腿；椅面、靠背加四条腿。
const TABLE: [[[u8; 3]; 2]; 5] = [
    [[0, 26, 0], [32, 32, 32]],
    [[2, 0, 2], [6, 26, 6]],
    [[26, 0, 2], [30, 26, 6]],
    [[2, 0, 26], [6, 26, 30]],
    [[26, 0, 26], [30, 26, 30]],
];
const CHAIR: [[[u8; 3]; 2]; 6] = [
    [[4, 14, 4], [28, 18, 28]],
    [[4, 18, 24], [28, 32, 28]],
    [[6, 0, 6], [10, 14, 10]],
    [[22, 0, 6], [26, 14, 10]],
    [[6, 0, 22], [10, 14, 26]],
    [[22, 0, 22], [26, 14, 26]],
];

/// 绕竖直轴顺时针转一个四分之一圈。
fn quarter([lo, hi]: [[u8; 3]; 2]) -> [[u8; 3]; 2] {
    [[32 - hi[2], lo[1], lo[0]], [32 - lo[2], hi[1], hi[0]]]
}

/// 在现有方块之后登记全部底座建筑方块，返回新增编号。
pub fn register_construction_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let start = reg.len() as u32;
    for (material, like, rock) in MATERIALS {
        for (suffix, kind) in [("slab", StateKind::Slab), ("stairs", StateKind::Stairs)] {
            let mut def = solid(reg, &format!("base:{material}_{suffix}"), Some(like))?;
            if rock {
                def.break_ms = 1500;
                def.harvest = Some(HarvestReq {
                    kind: ToolKind::Pickaxe,
                    min_tier: 1,
                });
            } else {
                wood(&mut def);
            }
            reg.register_stateful(def, kind)?;
        }
    }

    let mut fence = solid(reg, "base:fence_wood", None)?;
    wood(&mut fence);
    boxed(reg, &mut fence, &[[[12, 0, 12], [20, 32, 20]]]);
    reg.register(fence)?;

    let mut gate = solid(reg, "base:fence_gate_wood", None)?;
    wood(&mut gate);
    boxed(reg, &mut gate, &[[[0, 0, 12], [32, 32, 20]]]);
    gate.usable = true;
    let mut open = gate.clone();
    open.name = "base:fence_gate_wood_open".into();
    open.solid = false;
    let posts = [[[0, 0, 12], [4, 32, 20]], [[28, 0, 12], [32, 32, 20]]];
    boxed(reg, &mut open, &posts);
    reg.register(gate)?;
    reg.register(open)?;

    let mut ladder = solid(reg, "base:ladder_wood", None)?;
    wood(&mut ladder);
    ladder.solid = false;
    boxed(reg, &mut ladder, &LADDER);
    let first = reg.register_stateful(ladder, StateKind::Facing4)?;
    let mut boxes = LADDER;
    for turn in 1..4 {
        boxes = boxes.map(quarter);
        let shape = reg.intern_shape(boxes.iter().map(|b| Aabb::new(b[0], b[1])).collect());
        reg.set_shape(BlockId(first.0 + turn), shape)?;
    }

    let mut stool = solid(reg, "base:stool", None)?;
    wood(&mut stool);
    boxed(reg, &mut stool, &STOOL);
    reg.register(stool)?;

    // 灯笼不挡路，可立在地上，也可点方块底面吊起来。
    let mut lantern = solid(reg, "base:lantern", None)?;
    lantern.solid = false;
    lantern.emission = 14;
    lantern.emission_color = [0xff, 0xc0, 0x70];
    boxed(reg, &mut lantern, &LANTERN);
    let first = reg.register_stateful(lantern, StateKind::Hanging)?;
    let hung = reg.intern_shape(HUNG.iter().map(|b| Aabb::new(b[0], b[1])).collect());
    reg.set_shape(BlockId(first.0 + 1), hung)?;

    for (name, shut, ajar, blocks_when_open) in [
        ("base:hatch_wood", &HATCH[..], &HATCH_OPEN[..], true),
        ("base:curtain", &CURTAIN[..], &CURTAIN_OPEN[..], false),
    ] {
        let mut closed = solid(reg, name, None)?;
        wood(&mut closed);
        boxed(reg, &mut closed, shut);
        closed.usable = true;
        let mut open = closed.clone();
        open.name = format!("{name}_open");
        open.solid = blocks_when_open;
        boxed(reg, &mut open, ajar);
        reg.register(closed)?;
        reg.register(open)?;
    }

    for (name, boxes) in [("base:table", &TABLE[..]), ("base:chair", &CHAIR[..])] {
        let mut furniture = solid(reg, name, None)?;
        wood(&mut furniture);
        boxed(reg, &mut furniture, boxes);
        reg.register(furniture)?;
    }

    for color in COLORS {
        let cloth = solid(reg, &format!("base:cloth_{color}"), None)?;
        reg.register(cloth)?;
    }
    for color in COLORS {
        let mut carpet = solid(reg, &format!("base:carpet_{color}"), None)?;
        carpet.solid = false;
        boxed(reg, &mut carpet, &[[[0, 0, 0], [32, 2, 32]]]);
        reg.register(carpet)?;
    }
    crate::glass::register(reg)?;
    crate::ice::register(reg)?;
    Ok((start..reg.len() as u32).map(BlockId).collect())
}
