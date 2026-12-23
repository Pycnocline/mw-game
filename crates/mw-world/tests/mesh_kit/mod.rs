//! 网格对照测试的场景：各种画法的方块，以及可复现的随机世界。

use mw_world::*;
use std::sync::Arc;

/// 被网格化的区块。
pub const HOME: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };

/// 混有各种画法的方块表，编号列表以空气开头，接着是石头、同贴图的石头和连坡的草。
pub fn registry() -> (Registry, Vec<BlockId>) {
    let mut r = Registry::new();
    let mut ids = vec![AIR];
    let solid = |n: &str, t| BlockDef::solid(&format!("base:{n}"), t);
    let clear = |n: &str, t| BlockDef {
        opaque: false,
        ..solid(n, t)
    };
    let boxed = |n: &str, t, min, max| BlockDef {
        shape: Shape::Boxes(vec![Aabb::new(min, max)].into()),
        ..clear(n, t)
    };
    let mut grass = solid("grass", 2);
    grass.textures = [20, 21, 22, 23, 24, 25];
    grass.finish.joins_slope = true;
    grass.finish.cover = Some(Cover {
        texture: 32,
        amount: 216,
        high: Some(33),
    });
    let mut leaves = clear("leaves", 3);
    leaves.waving = true;
    leaves.finish.bushy = Some(30);
    let mut pane = boxed("pane", 9, [0; 3], [32, 32, 4]);
    pane.translucent = true;
    let mut flower = clear("flower", 10);
    (flower.solid, flower.waving) = (false, true);
    flower.shape = Shape::Cross(Aabb::FULL);
    flower.finish.petals = Some(Petals {
        texture: 31,
        cell: 5,
        height: 9,
    });
    let mut reed = clear("reed", 13);
    reed.solid = false;
    reed.shape = Shape::Cross(Aabb::FULL);
    reed.finish.tall = Some(Tall {
        texture: 34,
        suits_ground: true,
        height: 32,
    });
    let whole = PartBox {
        aabb: Aabb::FULL,
        textures: [11; 6],
        tilt: Tilt::NONE,
        glow: false,
        flame: false,
    };
    let parts = PartsShape::new(vec![whole], None).unwrap();
    for def in [
        solid("stone", 1),
        solid("stone_twin", 1),
        grass,
        leaves,
        BlockDef {
            translucent: true,
            ..clear("glass", 4)
        },
        BlockDef {
            translucent: true,
            finish: BlockFinish {
                joins: Some(Joins {
                    part: 0,
                    tiles: std::array::from_fn(|i| 40 + i as u32),
                }),
                ..BlockFinish::default()
            },
            ..clear("sheet_glass", 40)
        },
        // 与玻璃同贴图但不透明分组不同，不能并进同一矩形。
        clear("frosted", 4),
        BlockDef {
            translucent: true,
            liquid: true,
            solid: false,
            ..clear("slime", 5)
        },
        BlockDef {
            emission: 15,
            emission_color: [255, 90, 10],
            ..solid("ember", 6)
        },
        BlockDef {
            emission: 7,
            emission_color: [20, 200, 255],
            ..clear("glow", 7)
        },
        boxed("slab", 8, [0; 3], [32, 16, 32]),
        pane,
        flower,
        reed,
        BlockDef {
            shape: Shape::Parts(Arc::new(parts)),
            ..solid("engine", 11)
        },
    ] {
        ids.push(r.register(def).unwrap());
    }
    let water = r
        .register_fluid(FluidSpec {
            name: "base:water".into(),
            texture: 12,
            class: FluidClass::Water,
            max_flow: 7,
            tick_interval: 5,
            infinite: true,
            translucent: true,
            emission: 0,
            light_filter: 1,
        })
        .unwrap();
    ids.extend([8, 3].map(|level| r.fluid_block(water, level).unwrap()));
    (r, ids)
}

/// 可复现的伪随机数。
pub struct Rng(pub u64);

impl Rng {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % n
    }
}

/// 3×3×3 个区块。先铺成片的地层和大方块，再按 `noise`‰ 撒单格。
pub fn random_world(rng: &mut Rng, r: &Registry, ids: &[BlockId], noise: usize) -> World {
    let mut w = World::new();
    for c in HOME.neighbors26().into_iter().chain([HOME]) {
        w.insert_chunk(c, Chunk::default());
    }
    let mut fill = |lo: [i32; 3], hi: [i32; 3], id: BlockId| {
        for y in lo[1]..hi[1] {
            for z in lo[2]..hi[2] {
                for x in lo[0]..hi[0] {
                    w.set_block(BlockPos::new(coord(x), coord(y), coord(z)), id);
                }
            }
        }
    };
    let floor = rng.below(14) as i32;
    fill([-16, -16, -16], [32, floor, 32], ids[1 + rng.below(3)]);
    let boxes = if noise == 0 { 2 } else { 12 };
    for _ in 0..boxes {
        let lo = [0; 3].map(|_| rng.below(30) as i32 - 10);
        let hi = lo.map(|v| (v + 1 + rng.below(9) as i32).min(32));
        fill(lo, hi, ids[rng.below(ids.len())]);
    }
    for _ in 0..48 * 48 * 48 * noise / 1000 {
        let p = [0; 3].map(|_| rng.below(48) as i32 - 16);
        w.set_block(
            BlockPos::new(coord(p[0]), coord(p[1]), coord(p[2])),
            ids[rng.below(ids.len())],
        );
    }
    FloodLight.update(&mut w, r);
    w
}
