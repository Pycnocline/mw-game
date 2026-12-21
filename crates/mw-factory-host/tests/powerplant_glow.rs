//! 设备部件的外观随状态换装（单机与服务端共用 `FactoryState`）：不成形是本名方块，成形待机换 `_ready`，
//! 运转中换 `_lit`，拆掉一格结构不成形就换回本名。工厂只给出“哪格该是哪个方块”，这里扮演宿主写进世界。
//!
//! 预期按状态机手算：裂变堆芯一根燃料棒放进井里每秒出 20 单位，推进十秒必有产出，所以控制器应是 `_lit`；
//! 产出停下后外观再亮 3 秒（`LIT_HOLD_MS`），本测试不依赖这段保持时间，只在推进十秒后读。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};

const O: BlockPos = BlockPos::new(8, 6, 4);

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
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
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    fn id(&self, name: &str) -> BlockId {
        self.reg.lookup(&format!("base:{name}")).unwrap()
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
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
        self.flush();
        n
    }

    fn controller(&self) -> BlockId {
        self.world.block(O).unwrap()
    }

    fn build(&mut self) {
        for x in -3i32..=3 {
            for y in -1..=1 {
                for z in 0..=6 {
                    let ring = x.abs() == 3 || z == 0 || z == 6;
                    if (y == -1 || ring)
                        && [x, y, z] != [0, 0, 0]
                        && !(x.abs() == 3 && y == 0 && z == 3)
                    {
                        self.put([x, y, z], "fission_core_casing_t3");
                    }
                }
            }
        }
        for x in [-3, 3] {
            for z in [0, 6] {
                self.put([x, 2, z], "fission_core_casing_t3");
            }
        }
        self.put([0, 0, 0], "fission_core_controller_t3");
        self.put([3, 0, 3], "port_energy_t3");
        self.put([-3, 0, 3], "port_energy_t3");
        self.flush();
    }
}

#[test]
fn the_controller_changes_look_with_the_state_of_the_plant() {
    let mut s = Site::open();
    let base = s.id("fission_core_controller_t3");
    let ready = s.id("fission_core_controller_t3_ready");
    let lit = s.id("fission_core_controller_t3_lit");
    s.build();
    assert_eq!(s.controller(), base, "没有宿主换装前是本名");
    assert_eq!(s.state.powerplants.count(), 1, "结构成形");

    // 成形待机：换成 `_ready`，结构仍然成形（蓝图把变体当同一种方块）。
    assert_eq!(s.dress(), 1);
    assert_eq!(s.controller(), ready);
    assert_eq!(s.state.powerplants.count(), 1);
    assert_eq!(s.dress(), 0, "没有变化就没有改动");

    // 井里放一根燃料棒，推进十秒：有产出，换成 `_lit`。
    s.state.advance(50).unwrap();
    s.put([0, 0, 3], "fission_fuel_rod");
    s.flush();
    for _ in 0..200 {
        s.state.advance(50).unwrap();
    }
    s.dress();
    assert_eq!(s.controller(), lit);
    assert_eq!(s.state.powerplants.count(), 1);

    // 拆掉一格外壳：不成形，控制器换回本名。
    s.world.set_block(at([2, -1, 2]), AIR);
    s.flush();
    assert_eq!(s.state.powerplants.count(), 0);
    s.dress();
    assert_eq!(s.controller(), base);
    assert_eq!(s.dress(), 0);
}
