//! 冶炼炉部件的外观随状态换装：成形待机 `_ready`，有批次在跑 `_lit`，拆掉一格外壳不成形换回本名。
//! 工厂只给出“哪格该是哪个方块”，这里扮演宿主写进世界。
//!
//! 预期按状态机手算：炉膛三节，一档控制器、一档能量口加手摇之外的发电机烧煤供电；
//! 升温到配方最低炉温 1000 度需 10 秒，之后每批 4 秒；下单后推进 30 秒必有批次在跑，
//! 所以控制器与每节炉膛都应是 `_lit`；本测试只在推进十几秒后读，不依赖保持时间的具体值。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};

const O: BlockPos = BlockPos::new(2, 4, 8);

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    now: u64,
}

impl Site {
    fn open() -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_glow_twins(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, now) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
            now,
        }
    }

    fn id(&self, name: &str) -> BlockId {
        self.reg.lookup(&format!("base:{name}")).unwrap()
    }

    fn flush(&mut self) -> usize {
        let events = self.world.drain_events();
        self.state
            .on_events(&self.world, &events, &mut self.chests)
            .len()
    }

    fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.id(name);
        self.world.set_block(at(d), id);
    }

    /// 宿主每刻做的事：取外观改动写进世界，再把方块事件喂回工厂。
    fn dress(&mut self) -> usize {
        let edits = self.state.take_block_edits(&self.world);
        let n = edits.len();
        for (pos, block) in edits {
            self.world.set_block(pos, block);
        }
        assert_eq!(self.flush(), 0, "换外观不退回任何东西");
        n
    }

    fn build(&mut self) {
        self.put([0, 0, 0], "smelter_controller_t1");
        for d in [[0, -1, 0], [0, 1, 0], [0, 0, -1]] {
            self.put(d, "shell_t1");
        }
        self.put([0, 0, 1], "port_energy_t1");
        for k in 1..=3 {
            self.put([k, 0, 0], "smelter_chamber");
            for d in [[k, 1, 0], [k, -1, 0], [k, 0, 1], [k, 0, -1]] {
                self.put(d, "shell_t1");
            }
        }
        self.put([4, 0, 0], "shell_t1");
        self.put([0, 0, 2], "cable");
        self.put([0, 0, 3], "generator");
        self.flush();
        assert_eq!(self.state.industry.add_fuel(at([0, 0, 3]), "coal", 64), 64);
    }

    fn run(&mut self, secs: u64) {
        for _ in 0..secs * 10 {
            self.state.advance(100).unwrap();
            self.now += 100;
        }
    }
}

#[test]
fn the_smelter_changes_look_with_its_state() {
    let mut s = Site::open();
    let (base, ready, lit) = (
        s.id("smelter_controller_t1"),
        s.id("smelter_controller_t1_ready"),
        s.id("smelter_controller_t1_lit"),
    );
    let chamber = [s.id("smelter_chamber_ready"), s.id("smelter_chamber_lit")];
    s.build();
    s.state.advance(100).unwrap();
    assert_eq!(s.world.block(O), Some(base), "没有宿主换装前是本名");

    // 成形待机：控制器与三节炉膛换成 `_ready`，没有变化就没有改动。
    assert_eq!(s.dress(), 4);
    assert_eq!(s.world.block(O), Some(ready));
    assert_eq!(s.world.block(at([2, 0, 0])), Some(chamber[0]));
    assert_eq!(s.dress(), 0);

    // 下单开火：升温十秒后批次在跑，控制器与炉膛换成 `_lit`，炉子没被换外观拆掉。
    let (x, y, z) = (O.x, O.y, O.z);
    for line in [
        format!("furnace_bricks {x} {y} {z} 1"),
        format!("furnace_order {x} {y} {z} 3 1000"),
    ] {
        s.state.thermal.command(s.now, line.as_bytes()).unwrap();
    }
    s.run(14);
    s.dress();
    assert_eq!(s.world.block(O), Some(lit));
    assert_eq!(s.world.block(at([2, 0, 0])), Some(chamber[1]));
    assert!(s.state.structures.formed(O), "换外观后结构仍成形");

    // 拆掉一格外壳：不成形，控制器与炉膛换回本名。
    s.world.set_block(at([2, 1, 0]), AIR);
    s.flush();
    s.dress();
    assert_eq!(s.world.block(O), Some(base));
    assert_eq!(s.world.block(at([2, 0, 0])), Some(s.id("smelter_chamber")));
}
