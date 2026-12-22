//! 区块网格场景：真实地形、光照已算好，每刻生成一个区块的网格。

use mw_world::*;
use mw_worldgen::{Palette, WorldGen};

const SEED: i64 = 7;
/// 地表约在第 4 层，上下各取几层，含洞穴与岩浆。
const LAYERS: std::ops::Range<i32> = 0..8;

/// 加载好的一片地形，以及会出网格的区块。
pub struct Terrain {
    world: World,
    registry: Registry,
    /// 邻区齐全、不全是空气的区块。
    list: Vec<ChunkPos>,
    tick: usize,
}

impl Terrain {
    /// 约 `n` 个区块。
    pub fn build(n: usize) -> Self {
        let mut registry = Registry::new();
        let palette = Palette::register(&mut registry).expect("登记地形方块");
        let gen = WorldGen::standard(SEED, palette);
        let side = ((n / LAYERS.len()) as f64).sqrt().round() as i32;
        let mut world = World::new();
        let mut list = Vec::new();
        for y in LAYERS {
            for z in 0..side {
                for x in 0..side {
                    let pos = ChunkPos::new(x, y, z);
                    world.insert_chunk(pos, gen.chunk(pos));
                    let edge = |v: i32, end: i32| v == 0 || v == end - 1;
                    if !(edge(x, side) || edge(z, side) || edge(y, LAYERS.end)) {
                        list.push(pos);
                    }
                }
            }
        }
        FloodLight.update(&mut world, &registry);
        list.retain(|&p| world.chunk(p).is_some_and(|c| !c.is_empty()));
        Self {
            world,
            registry,
            list,
            tick: 0,
        }
    }

    fn mesh(&self, pos: ChunkPos) -> ChunkMesh {
        GreedyMesher.mesh(&self.world, &self.registry, pos)
    }

    /// 生成下一个区块的网格。步长与个数互质，各层轮着来。
    pub fn step(&mut self) {
        let pos = self.list[self.tick * 7_919 % self.list.len()];
        self.tick += 1;
        std::hint::black_box(self.mesh(pos));
    }

    /// 前 300 个区块网格的逐顶点、逐索引摘要。
    pub fn digest(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut mix = |v: u32| hash = (hash ^ u64::from(v)).wrapping_mul(0x0100_0000_01b3);
        for &pos in self.list.iter().take(300) {
            let m = self.mesh(pos);
            for part in [&m.opaque, &m.translucent] {
                for v in &part.vertices {
                    v.pos.iter().chain(&v.uv).for_each(|f| mix(f.to_bits()));
                    mix(v.texture);
                    mix(u32::from_le_bytes([
                        v.face,
                        v.ao,
                        v.sky_light,
                        v.block_light,
                    ]));
                    mix(u32::from_le_bytes([
                        v.tint[0], v.tint[1], v.tint[2], v.flags,
                    ]));
                }
                part.indices.iter().for_each(|&i| mix(i));
            }
        }
        hash
    }
}
