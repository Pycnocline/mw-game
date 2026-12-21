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

/// 汽轮机的控制器同时是工场机器（装着叶轮）：换外观不能让机器被拆了重建，叶轮与发电都得留着。
#[test]
fn a_machine_controller_keeps_its_rotor_when_its_look_changes() {
    let mut s = Site::open();
    let base = s.id("turbine_controller_t3");
    for x in -1..=1 {
        for y in -1..=1 {
            for z in 0..=5 {
                if (x, y) != (0, 0) || z == 0 || z == 5 {
                    s.put([x, y, z], "shell_t1");
                }
            }
        }
    }
    s.put([0, 0, 0], "turbine_controller_t3");
    s.put([0, 0, 5], "turbine_steam_inlet_t3");
    s.put([0, -1, 3], "turbine_condensate_outlet_t3");
    s.put([-1, 0, 3], "port_energy_t3");
    s.put([1, 0, 3], "port_energy_t3");
    s.flush();
    assert_eq!(s.state.powerplants.count(), 1);
    s.state.advance(50).unwrap();
    let rotor = s.state.industry.items().id("turbine_rotor_iron").unwrap().0;
    let put = |m: &mut mw_machine::Machine| m.input.insert(rotor, 1);
    assert_eq!(s.state.industry.with_machine(O, put), Some(1));
    let steam = s.state.industry.shop.fluid_id("steam").unwrap();
    s.state
        .industry
        .with_machine(at([0, 0, 5]), |m| {
            m.tanks_in[0].write().unwrap().fill(steam, 3_000).unwrap();
        })
        .unwrap();
    let buffered = |s: &Site| {
        let grid = s.state.industry.shop.factory.plant.grid();
        (0..grid.spec().sources.len())
            .map(|i| grid.fuel(i))
            .sum::<u64>()
    };
    for _ in 0..40 {
        s.state.advance(50).unwrap();
    }
    s.dress();
    s.dress();
    assert_ne!(s.controller(), base, "换成了变体外观");
    assert!(s.state.industry.is_machine(O), "机器还在");
    let steam_left = |s: &Site| {
        s.state
            .industry
            .read_machine(at([0, 0, 5]), |m| {
                m.tanks_in[0]
                    .read()
                    .unwrap()
                    .contents()
                    .map_or(0, |(_, n)| u64::from(n))
            })
            .unwrap()
    };
    let (energy, steam_before) = (buffered(&s), steam_left(&s));
    assert!(energy > 0);
    // 变体外观上接着推进：叶轮还在，继续耗蒸汽。
    for _ in 0..20 {
        s.state.advance(50).unwrap();
    }
    assert!(steam_left(&s) < steam_before, "继续耗蒸汽");
}
