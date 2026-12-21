//! 体素光照场景：已算好光照的世界里每刻改一格并更新光照，或每刻换入一块新区块。

use mw_world::*;

const STONE: BlockId = BlockId(1);
const LAMP: BlockId = BlockId(2);

/// 地下一层石头、一层起伏地表、上方一层空气的世界。
pub struct Lit {
    world: World,
    registry: Registry,
    /// 水平边长（区块）。
    side: i32,
    tick: i32,
}

fn ground(x: i32, z: i32) -> Chunk {
    let mut c = Chunk::default();
    for i in 0..256 {
        let (lx, lz) = (i % 16, i / 16);
        let height = 2 + (lx * 7 + lz * 3 + (x * 3 + z * 5).abs()) % 6;
        for y in 0..height {
            c.set(LocalPos::new(lx as u8, y as u8, lz as u8), STONE);
        }
    }
    c
}

impl Lit {
    /// 约 `n` 个区块，光照已全部算好。
    pub fn build(n: usize) -> Self {
        let mut registry = Registry::new();
        registry.register(BlockDef::solid("base:stone", 1)).unwrap();
        let lamp = BlockDef {
            opaque: false,
            emission: 14,
            ..BlockDef::solid("base:lamp", 2)
        };
        registry.register(lamp).unwrap();
        let side = ((n / 3) as f64).sqrt() as i32;
        let mut world = World::new();
        for x in 0..side {
            for z in 0..side {
                world.insert_chunk(ChunkPos::new(x, -1, z), Chunk::filled(STONE));
                world.insert_chunk(ChunkPos::new(x, 0, z), ground(x, z));
                world.insert_chunk(ChunkPos::new(x, 1, z), Chunk::default());
            }
        }
        FloodLight.update(&mut world, &registry);
        Self {
            world,
            registry,
            side,
            tick: 0,
        }
    }

    /// 每刻在地表、地下或灯位上改一格，并把光照算完。
    pub fn edit(&mut self) {
        let t = self.tick;
        self.tick += 1;
        let span = self.side * 16;
        let y = [8, -5, 9, 1][t as usize % 4];
        // 每 200 刻回到同一批位置，上一轮放下的这一轮拆掉。
        let slot = t % 200;
        let at = BlockPos::new((slot * 37 + 5) % span, y, (slot * 53 + 11) % span);
        let block = match self.world.block_or_air(at) {
            AIR if t % 4 == 2 => LAMP,
            AIR => STONE,
            _ => AIR,
        };
        self.world.set_block_with(at, block, &self.registry);
        FloodLight.update(&mut self.world, &self.registry);
    }

    /// 每刻重新放入一个地表区块，光照从头算。
    pub fn reload(&mut self) {
        let t = self.tick;
        self.tick += 1;
        let (x, z) = ((t * 5 + 1) % self.side, (t * 3 + 2) % self.side);
        self.world
            .insert_chunk(ChunkPos::new(x, 0, z), ground(x, z));
        FloodLight.update(&mut self.world, &self.registry);
    }

    /// 全部区块的方块与光照逐格摘要。
    pub fn digest(&self) -> u64 {
        let mut list: Vec<ChunkPos> = self.world.loaded().collect();
        list.sort_unstable();
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut mix = |v: u64| hash = (hash ^ v).wrapping_mul(0x0100_0000_01b3);
        for p in list {
            let chunk = self.world.chunk(p).unwrap();
            let light = self.world.light_chunk(p).unwrap();
            for i in 0..CHUNK_VOLUME {
                mix(u64::from(chunk.get(LocalPos::from_index(i)).0));
                mix(u64::from(light[i]));
            }
        }
        hash
    }
}
