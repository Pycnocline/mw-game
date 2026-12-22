//! 草片：地表方块上只画不存的装饰草，以及两格高植物的整株面片。
//!
//! 装饰草不是方块：不进存档，不挡路，点不中，规则也读不到。哪一格长、长多高、朝哪边都只由
//! 方块坐标决定，重建网格结果不变；调低档位时留下的是高档位的一部分，不会换一批草。
//! 每片记着自己从哪一档起才画（1 到 3，两格高的植物记 0，总是画）。它写进贴图横坐标的整数部分：
//! 贴图重复平铺，画面不受影响，着色器取 `u` 的整数部分就能按距离把将要撤掉的草先缩短。
//! 面片都带 [`FLAG_CARD`]，按朝上的面受光，和脚下的地面明暗一致；根部遮蔽重，草尖没有。

use crate::block::{BlockId, AIR};
use crate::coords::{BlockPos, ChunkPos, CHUNK_SIZE};
use crate::face::Sampler;
use crate::finish::{Cover, Tall};
use crate::mesh::{MeshData, Vertex, FLAG_CARD};
use crate::state::Shape;

/// 面片按 +Y 面受光（[`crate::Face::ALL`] 的第 3 个）。
const LIT_FACE: u8 = 2;
/// 装饰草面片的宽度（方块）。再宽就会伸出台阶边缘，悬在半空。
const COVER_WIDE: f32 = 1.2;
/// 疏密斑块的大小（方块）。
const PATCH: i32 = 7;
/// 两格高植物的面片宽度（方块），最矮的占最高的多少。
const TALL_WIDE: f32 = 1.5;
const TALL_LOW: f32 = 0.7;

/// 档位 1、2、3 的草量占满档的比例，见 [`crate::MeshDetail::cover`]。
const SHARE: [f32; 3] = [0.4, 0.7, 1.];
/// 每丛的第二片从这一档起才画，远处一片就够。
const SECOND_PLANE: u8 = 2;
/// 一个区块最多几丛。平地一层草正好 256 丛；层层叠叠的草坪超出的部分不长。
const MAX_TUFTS: u32 = 512;
/// 贴图横坐标的右端，差一点不到整张，整数部分才不会串到下一档。
const RIGHT: f32 = 31. / 32.;

/// 坐标散列，只用整数运算，各平台一致。
fn hash(x: i32, y: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ (z as u32).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// 取散列的 8 位，换成 0..=1。
fn unit(h: u32, shift: u32) -> f32 {
    ((h >> shift) & 255) as f32 / 255.
}

/// 疏密：0（斑秃）到 1（最密），在 [`PATCH`] 格的格点之间平滑过渡。
fn lushness(x: i32, z: i32) -> f32 {
    let (gx, gz) = (x.div_euclid(PATCH), z.div_euclid(PATCH));
    let ease = |v: i32| {
        let t = v.rem_euclid(PATCH) as f32 / PATCH as f32;
        t * t * (3. - 2. * t)
    };
    let (tx, tz) = (ease(x), ease(z));
    let node = |dx: i32, dz: i32| unit(hash(gx + dx, 77, gz + dz), 8);
    let row = |dz: i32| node(0, dz) + (node(1, dz) - node(0, dz)) * tx;
    row(0) + (row(1) - row(0)) * tz
}

/// 一片立着的面片。
struct Blade {
    /// 底边中点（区块内坐标）。
    foot: [f32; 3],
    yaw: f32,
    wide: f32,
    tall: f32,
    /// 从哪一档起才画，0 为总是画。
    rank: u8,
    /// 贴图上的左右和上下边，整张贴图为 1。
    u: [f32; 2],
    v: [f32; 2],
}

/// 面片的贴图与光照。
struct Look {
    texture: u32,
    sky_light: u8,
    block_light: u8,
    tint: [u8; 3],
}

fn look(s: &Sampler, pos: BlockPos, texture: u32) -> Look {
    let light = s.light(pos);
    Look {
        texture,
        sky_light: light.sky * 17,
        block_light: light.block * 17,
        tint: s.tint.at(pos),
    }
}

/// 输出一片，正反两面都看得见。
fn stand(b: &Blade, look: &Look, mesh: &mut MeshData) {
    let (sin, cos) = b.yaw.sin_cos();
    let base = mesh.vertices.len() as u32;
    let half = b.wide / 2.;
    for (side, up) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
        let along = if side == 0 { -half } else { half };
        mesh.vertices.push(Vertex {
            pos: [
                b.foot[0] + cos * along,
                b.foot[1] + b.tall * up as f32,
                b.foot[2] + sin * along,
            ],
            uv: [b.u[side] + f32::from(b.rank), b.v[1 - up]],
            face: LIT_FACE,
            texture: look.texture,
            ao: if up == 0 { 2 } else { 0 },
            sky_light: look.sky_light,
            block_light: look.block_light,
            tint: look.tint,
            flags: FLAG_CARD,
        });
    }
    let both = [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2];
    mesh.indices.extend(both.map(|i| base + i));
}

/// 两格高的植物：`pos` 上方一格空着时画整株并返回 `true`，否则不画，由调用方照一格高画。
pub(crate) fn mesh_tall(
    s: &Sampler,
    pos: BlockPos,
    local: [i32; 3],
    plant: Tall,
    mesh: &mut MeshData,
) -> bool {
    if s.block(pos.offset([0, 1, 0])) != AIR {
        return false;
    }
    let ground = || s.registry.def(s.block(pos.offset([0, -1, 0])));
    let suited = plant
        .suits_ground
        .then(|| ground()?.finish.cover?.high)
        .flatten();
    let h = hash(pos.x, pos.y, pos.z);
    let look = look(s, pos, suited.unwrap_or(plant.texture));
    let most = f32::from(plant.height.min(32)) / 16.;
    let tall = most * (TALL_LOW + (1. - TALL_LOW) * unit(h, 0));
    let shift = |bits| (unit(h, bits) - 0.5) * 0.3;
    let foot = [
        local[0] as f32 + 0.5 + shift(8),
        local[1] as f32,
        local[2] as f32 + 0.5 + shift(16),
    ];
    let margin = (1. - TALL_WIDE / 2.) / 2.;
    for k in 0..2 {
        let flip = (h >> (28 + k)) & 1 == 1;
        let u = [margin, 1. - margin];
        let blade = Blade {
            foot,
            yaw: std::f32::consts::FRAC_PI_4
                + k as f32 * std::f32::consts::FRAC_PI_2
                + (unit(h, 20) - 0.5) * 0.9,
            wide: TALL_WIDE,
            tall,
            rank: 0,
            u: if flip { [u[1], u[0]] } else { u },
            // 矮的那些从根部截短，草尖总在。
            v: [0., tall / 2.],
        };
        stand(&blade, &look, mesh);
    }
    true
}

/// 装饰草长在 `above` 这一格里：空着，或者只有花草。
fn has_room(s: &Sampler, above: BlockId) -> bool {
    above == AIR
        || s.registry
            .def(above)
            .is_some_and(|d| matches!(d.shape, Shape::Cross(_)) && d.fluid.is_none())
}

/// 把 `chunk` 里全部装饰草加到 `mesh`。`level` 见 [`crate::MeshDetail::cover`]，0 不画。
pub(crate) fn mesh_cover(s: &Sampler, chunk: ChunkPos, level: u8, mesh: &mut MeshData) {
    if level == 0 {
        return;
    }
    let mut room = MAX_TUFTS;
    let origin = chunk.origin();
    let (mut last, mut cover) = (AIR, None);
    for y in 0..CHUNK_SIZE {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let pos = origin.offset([x, y, z]);
                let id = s.block(pos);
                if id != last {
                    cover = s.registry.def(id).and_then(|d| d.finish.cover);
                    last = id;
                }
                let Some(cover) = cover else {
                    continue;
                };
                if room > 0 && tuft(s, pos, [x, y, z], cover, level, mesh) {
                    room -= 1;
                }
            }
        }
    }
}

/// 一格地表上的一丛草；这一格不长或这一档不画时返回 `false`。
fn tuft(
    s: &Sampler,
    pos: BlockPos,
    local: [i32; 3],
    cover: Cover,
    level: u8,
    mesh: &mut MeshData,
) -> bool {
    let above = pos.offset([0, 1, 0]);
    if !has_room(s, s.block(above)) {
        return false;
    }
    let h = hash(pos.x, pos.y, pos.z);
    let lush = lushness(pos.x, pos.z);
    // 斑秃处约四成，最密处长满，平均接近 `amount`。
    let chance = f32::from(cover.amount) / 255. * (0.4 + 1.2 * lush);
    let roll = unit(h, 0) / chance.min(1.);
    let Some(rank) = (1..).zip(SHARE).find(|(_, share)| roll < *share) else {
        return false;
    };
    let rank = rank.0;
    if rank > level {
        return false;
    }
    let look = look(s, above, cover.texture);
    let more = hash(pos.z, pos.y, pos.x ^ 0x55);
    // 密的地方也高：矮的像刚割过，高的接近一格。
    let tall = 0.4 + 0.35 * lush + 0.25 * unit(h, 8);
    let shift = |bits| (unit(more, bits) - 0.5) * 0.3;
    let foot = [
        local[0] as f32 + 0.5 + shift(0),
        local[1] as f32 + 1.,
        local[2] as f32 + 0.5 + shift(8),
    ];
    for k in 0..2u32 {
        let rank = if k == 0 { rank } else { rank.max(SECOND_PLANE) };
        if rank > level {
            continue;
        }
        let bits = 16 + 4 * k;
        // 每片从两条草里任取一段，贴图不重复得太明显。
        let from = ((more >> bits) & 7) as f32 / 7. * (RIGHT - COVER_WIDE / 2.);
        let strip = ((more >> (bits + 3)) & 1) as f32 * 0.5;
        let blade = Blade {
            foot,
            yaw: unit(h, 16) * std::f32::consts::PI + k as f32 * std::f32::consts::FRAC_PI_2,
            wide: COVER_WIDE,
            tall,
            rank,
            u: [from, from + COVER_WIDE / 2.],
            // 从根部截短，草尖总在。
            v: [strip, strip + tall / 2.],
        };
        stand(&blade, &look, mesh);
    }
    true
}
