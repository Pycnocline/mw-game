//! 固定顺序建小块地形，同一批网格交给低分和参考渲染器。
use super::{palette, Route, Scene, Sequence};
use mw_scene::voxel::{lamps::lamps_in, rain::RainCover, world_mesh::chunk_mesh, ChunkMesh};
use mw_world::{
    BlockId, BlockPos, BlockRegistry, Chunk, ChunkMesher, ChunkPos, FloodLight, GreedyMesher,
    LightEngine, MeshDetail, World, CHUNK_SIZE, SOURCE_HEIGHT,
};

/// 机位周围的地面高度，单位格。
pub(super) const GROUND: i32 = 4;

/// 一条序列的地形和雨滴落点，都不随采样次数改变。
pub(super) struct Terrain {
    /// 区块按坐标顺序上传。
    pub(super) meshes: Vec<ChunkMesh>,
    /// 镜头的移动范围加上雨丝的半径始终小于 16 格。
    pub(super) rain: RainCover,
}

impl Sequence {
    /// 按坐标取样，调整区块遍历顺序也不会重排植被。
    pub(super) fn noise(&self, x: i32, z: i32) -> u32 {
        let cell = (x as u32 as u64) << 32 | z as u32 as u64;
        let mut n = self.seed ^ cell.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (n ^ (n >> 31)) as u32
    }

    /// 近处留平地供相机和生物走动，远处缓坡上有树。
    fn height(&self, x: i32, z: i32) -> i32 {
        let away = x.abs().max(-z);
        GROUND + (away - 7).max(0) / (6 + self.variant())
    }

    fn outside(&self, x: i32, z: i32, put: &mut impl FnMut(i32, &str)) {
        let top = self.height(x, z);
        let edge = self.noise(x.div_euclid(3), 1) as i32 & 1;
        let pond = self.scene == Scene::Rain && x.abs() < 11 && (-8..4 + edge).contains(&z);
        let road = self.scene == Scene::Turn && x.abs() <= 2;
        for y in 0..top - 1 {
            put(y, "base:stone");
        }
        if pond {
            put(top - 1, "base:water");
            return;
        }
        put(top - 1, if road { "base:planks" } else { "base:grass" });
        if self.scene == Scene::Turn && x.abs() == 3 && z.rem_euclid(6) == self.variant() {
            put(top, "base:log");
            put(top + 1, "base:log");
            put(top + 2, "base:industrial_lamp");
            return;
        }
        if road {
            return;
        }
        if self.noise(x, z).is_multiple_of(19) {
            put(top, "base:flower_red");
        }
        // 每个八格小区的树冠都留在本区内。先算树心高度，避免坡地把树冠切成台阶。
        let (i, j) = (x.div_euclid(8), z.div_euclid(8));
        let n = self.noise(i, j);
        let tx = i * 8 + 2 + (n & 3) as i32;
        let tz = j * 8 + 2 + ((n >> 2) & 3) as i32;
        if (tx.abs() < 6 && tz >= -6) || (self.scene == Scene::Rain && tx.abs() < 13 && tz >= -10) {
            return;
        }
        let distance = (tx - x).abs() + (tz - z).abs();
        if distance > 2 {
            return;
        }
        let crown = self.height(tx, tz) + 3 + ((n >> 4) & 1) as i32;
        if distance == 0 {
            for y in top..crown {
                put(y, "base:log");
            }
        }
        for y in crown..=crown + 2 - distance / 2 {
            put(y, "base:leaves");
        }
    }

    fn room(&self, x: i32, z: i32, put: &mut impl FnMut(i32, &str)) {
        let width = 8 + self.variant();
        if x.abs() > width || z.abs() > 13 {
            return;
        }
        put(GROUND - 1, "base:planks");
        put(GROUND + 6, "base:brick");
        if x.abs() == width || z.abs() == 13 {
            for y in GROUND..GROUND + 6 {
                let window = (6..=8).contains(&y) && (x + z).rem_euclid(5) != 0;
                put(y, if window { "base:glass" } else { "base:brick" });
            }
        } else if z.rem_euclid(4) == self.variant() && x.abs() >= 2 + self.variant() {
            let kind = if self.noise(x, z) & 1 == 0 {
                "base:bulk_furnace_t1"
            } else {
                "base:air_separator_t2"
            };
            put(GROUND, kind);
            put(GROUND + 1, kind);
            if x.abs() == width - 2 {
                put(GROUND + 5, "base:industrial_lamp");
            }
        }
    }

    /// 同步完成光照和网格生成，不等待异步加载或推进世界时钟。
    pub(super) fn terrain(&self) -> Result<Terrain, String> {
        let registry = palette::registry()?;
        let mut world = World::new();
        let room = self.scene == Scene::Workshop;
        let r = if room { 1 } else { 2 };
        let positions = (-r..r).flat_map(|x| (-r..r).map(move |z| ChunkPos::new(x, 0, z)));
        for at in positions.clone() {
            let mut chunk = Chunk::default();
            for i in 0..CHUNK_SIZE {
                for j in 0..CHUNK_SIZE {
                    let base = at.origin().offset([i, 0, j]);
                    let mut put = |y, name: &str| {
                        let id = registry.lookup(name).expect("场景方块已登记");
                        chunk.set(base.offset([0, y, 0]).local(), id);
                    };
                    if self.extra {
                        self.alternate(base.x, base.z, &mut put);
                    } else if room {
                        self.room(base.x, base.z, &mut put);
                    } else {
                        self.outside(base.x, base.z, &mut put);
                    }
                    if self.route == Route::Stress && base.z == 5 && base.x.rem_euclid(4) == 1 {
                        for row in 0..4 {
                            put(GROUND + row, "base:log");
                        }
                    }
                }
            }
            world.insert_chunk(at, chunk);
        }
        FloodLight.update(&mut world, &registry);
        let detail = MeshDetail {
            bushy_leaves: true,
            cover: 2,
        };
        let meshes = positions
            .map(|at| {
                let raw = GreedyMesher.mesh_detail(&world, &registry, at, detail);
                let mut mesh = chunk_mesh(&raw, at, 1);
                mesh.lamps = lamps_in(&world, at, &registry);
                mesh
            })
            .collect();
        let mut rain = RainCover::default();
        if self.scene == Scene::Rain {
            let block = |x, y, z| world.block_or_air(BlockPos::new(x, y, z));
            let wet = |id: BlockId| registry.is_liquid(id);
            rain.refresh(
                [0., 6., 8.],
                32,
                |[x, y, z]| {
                    let id = block(x, y, z);
                    Some(y >= 0 && !registry.is_solid(id) && !wet(id))
                },
                |[x, y, z]| {
                    if wet(block(x, y - 1, z)) {
                        1. - SOURCE_HEIGHT
                    } else {
                        0.
                    }
                },
                |_, _| mw_scene::voxel::rain::Precipitation::Rain,
            );
        }
        Ok(Terrain { meshes, rain })
    }
}
