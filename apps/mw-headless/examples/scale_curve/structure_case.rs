//! 多方块结构：成片的窑，分别测每刻改一块砖和每刻重新载入一个区块。
use mw_mod_structure::{kiln_blueprint_json, kiln_bricks, StructureSite, KILN_BLOCKS};
use mw_world::{BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};
use std::hash::{DefaultHasher, Hash, Hasher};

/// 相邻窑的间距，互不接触。
const PITCH: i32 = 8;
const Y: i32 = 8;
/// 与规模互质的步长，让相邻两次操作离得远。
const STRIDE: usize = 7_919;
/// 每刻编辑的次数。单次只有几微秒，太短了判不出变化。
const EDITS: usize = 32;

/// `n` 座成形的窑。
pub struct Kilns {
    world: World,
    site: StructureSite,
    controllers: Vec<BlockPos>,
    brick: BlockId,
    ticks: usize,
}

impl Kilns {
    /// 建 `n` 座窑，排成方阵，建完全部成形。
    pub fn build(n: usize) -> Self {
        let mut reg = Registry::new();
        let [ctrl, brick, port] =
            KILN_BLOCKS.map(|name| reg.register(BlockDef::solid(name, 0)).unwrap());
        let side = (n as f64).sqrt().ceil() as i32;
        let mut world = World::new();
        for x in -1..=side * PITCH / 16 + 1 {
            for z in -1..=side * PITCH / 16 + 1 {
                world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
            }
        }
        world.drain_events();
        let mut controllers = Vec::with_capacity(n);
        for i in 0..n as i32 {
            let at = BlockPos::new(i % side * PITCH, Y, i / side * PITCH);
            for [x, y, z] in kiln_bricks() {
                world.set_block(BlockPos::new(at.x + x, at.y + y, at.z + z), brick);
            }
            world.set_block(BlockPos::new(at.x - 1, at.y, at.z), port);
            world.set_block(at, ctrl);
            controllers.push(at);
        }
        let mut site = StructureSite::new(&reg, &[&kiln_blueprint_json()]).unwrap();
        let events = world.drain_events();
        site.apply(&world, &events);
        assert!(controllers.iter().all(|&p| site.formed(p)), "窑没有成形");
        Self {
            world,
            site,
            controllers,
            brick,
            ticks: 0,
        }
    }

    /// 改 `EDITS` 座窑，每座改一块砖并立即重查。单数刻拆，双数刻把同一批补回。
    pub fn edit(&mut self) {
        let broken = self.ticks % 2 == 0;
        let block = if broken { AIR } else { self.brick };
        for i in 0..EDITS {
            let turn = self.ticks / 2 * EDITS + i;
            let at = self.controllers[turn * STRIDE % self.controllers.len()];
            self.world
                .set_block(BlockPos::new(at.x + 1, at.y, at.z), block);
            let events = self.world.drain_events();
            self.site.apply(&self.world, &events);
            assert_eq!(self.site.formed(at), !broken);
        }
        self.ticks += 1;
    }

    /// 每刻有一个区块重新载入，内容不变。
    pub fn load(&mut self) {
        let at = self.controllers[self.ticks * STRIDE % self.controllers.len()];
        self.site
            .apply(&self.world, &[WorldEvent::ChunkLoaded(at.chunk())]);
        assert!(self.site.formed(at));
        self.ticks += 1;
    }

    /// 已推进刻数与每座窑的成形结果（朝向、段数、格子、端口）。
    pub fn digest(&self) -> u64 {
        let mut hash = DefaultHasher::new();
        self.ticks.hash(&mut hash);
        for &at in &self.controllers {
            format!("{:?}", self.site.formed_info(at)).hash(&mut hash);
        }
        hash.finish()
    }
}
