#![cfg(feature = "factory")]
//! 物流分片方块接进单机：高档箱罐是真的容器，封闭与宽口物品管像同档物品管一样搬货。

use mw_content::logistics_blocks::register_logistics_blocks;
use mw_machine::register_machine_blocks;
use mw_play::{Conduits, Containers, Industry};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

struct Fx {
    reg: Registry,
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
    dust: u32,
}

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 1, 1)
}

/// 两台压碎机之间 `pipes` 段指定名字的管，源机器输出里放 `dust_count` 个铜粉。
fn fixture(pipe: &str, pipes: i32, dust_count: u32) -> Fx {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_logistics_blocks(&mut reg).unwrap();
    let ind = Industry::new(&reg).unwrap();
    let cond = Conduits::new(&reg);
    let cont = Containers::new(&reg, 64);
    let dust = ind.items().id("copper_dust").unwrap().0;
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut fx = Fx {
        reg,
        world,
        ind,
        cond,
        cont,
        dust,
    };
    fx.place(0, "base:crusher");
    for x in 1..=pipes {
        fx.place(x, pipe);
    }
    fx.place(pipes + 1, "base:crusher");
    fx.settle();
    fx.ind
        .with_machine(at(0), |m| m.output.insert(dust, dust_count))
        .unwrap();
    fx
}

impl Fx {
    fn place(&mut self, x: i32, name: &str) {
        let id = self
            .reg
            .lookup(name)
            .unwrap_or_else(|| panic!("缺少方块 {name}"));
        self.world.set_block(at(x), id);
    }

    fn settle(&mut self) -> u32 {
        let events = self.world.drain_events();
        self.cond.on_events(&self.world, &events);
        let mut drops = self.cont.on_events(&self.world, &events);
        drops.extend(self.ind.apply_with_pipes(
            &self.world,
            &mut self.cond,
            &mut self.cont,
            &events,
        ));
        drops.iter().flat_map(|d| &d.items).map(|i| i.1).sum()
    }

    fn run(&mut self, seconds: u32) {
        for _ in 0..seconds * 10 {
            self.ind.tick(0.1);
        }
    }

    /// 目标机器里收到的铜粉。
    fn delivered(&mut self, last: i32) -> u32 {
        let d = self.dust;
        self.ind
            .with_machine(at(last), |m| m.input.count(d))
            .unwrap()
    }
}

#[test]
fn sealed_and_wide_pipes_are_registered_after_the_old_blocks_with_items() {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let old = reg.len();
    let ids = register_logistics_blocks(&mut reg).unwrap();
    // 三档箱 + 两档罐 + 八档大容量罐 + 三种管各八档 + 筛管、限量管、抽取管。
    // 再加调度节点 1 个，抽屉柜 3 种与联柜器（分片 logistics-drawers），以及换算抽屉。
    // 另加后期物流分组的 44 个占位方块：drawers 5、machine-covers 4、misc 29、routed-pipes 2、x 4。
    // 再加生物类后期分组的 54 个占位方块：场地 23、机器 31（推导见 mw-content 的 legacy_catalog 测试）。
    // 再加生物类首期 14 个分组的 91 个占位方块（93 减去归属玩法包的 trough、pen_fence）。
    assert_eq!(
        ids.len(),
        3 + 2 + 8 + 24 + 7 + 2 + 1 + 5 + 44 + 51 + 91 + 54 + 91 + 2 // 51 含窗口数独板与液位显示板，末尾 2 是控制器与控制线缆
    );
    // 四种直插方块是六向状态族，各多占 5 个朝向变体；`ids` 只记每族首个。
    assert_eq!(reg.len(), old + ids.len() + 4 * 5);
    assert!(register_logistics_blocks(&mut reg).unwrap().is_empty());
    let (items, _) = mw_content::default_items().unwrap();
    for key in [
        "chest_t3",
        "tank_t2",
        "mass_tank_t7",
        "pipe_sealed_t0",
        "pipe_wide_t7",
        "pipe_wide_sealed_t4",
    ] {
        assert!(items.id(key).is_some(), "缺放置物品 {key}");
    }
}

#[test]
fn every_pipe_variant_carries_cargo_between_machines() {
    for name in [
        "base:pipe_sealed_t0",
        "base:pipe_wide_t0",
        "base:pipe_wide_sealed_t0",
    ] {
        let mut fx = fixture(name, 2, 8);
        assert_eq!(fx.ind.pipes().run_count(), 1, "{name} 应连成一条线");
        fx.run(30);
        assert_eq!(fx.delivered(3), 8, "{name} 货物应全部送达");
    }
}

#[test]
fn a_wide_pipe_moves_a_bigger_packet_than_a_standard_one() {
    // 八个货物：标准管一包四个，宽管一包八个。同样走一段时间，宽管先送完。
    let mut wide = fixture("base:pipe_wide_t0", 1, 8);
    let mut std = fixture("base:pipe_t0", 1, 8);
    for _ in 0..25 {
        wide.run(1);
        std.run(1);
        if wide.delivered(2) == 8 {
            break;
        }
    }
    assert_eq!(wide.delivered(2), 8);
    assert!(std.delivered(2) < 8, "标准管此时还没送完");
}

#[test]
fn breaking_a_sealed_pipe_returns_cargo_to_the_source() {
    let mut fx = fixture("base:pipe_wide_sealed_t0", 3, 8);
    fx.run(1);
    fx.world.set_block(at(2), AIR);
    let lost = fx.settle();
    fx.run(30);
    let d = fx.dust;
    let src = fx
        .ind
        .with_machine(at(0), |m| m.output.count(d) + m.input.count(d))
        .unwrap();
    assert_eq!(lost, 0, "放得下的货物不散落");
    assert_eq!(src + fx.delivered(4), 8, "货物不丢");
}

mod in_game {
    use mw_play::{ChestStack, VoxelGame};
    use mw_player::FrameInput;
    use mw_stream::StreamConfig;
    use mw_world::{BlockPos, BlockRegistry};

    fn game() -> VoxelGame {
        let cfg = StreamConfig {
            radius_h: 2,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut g = VoxelGame::new(7, cfg).unwrap();
        for _ in 0..300 {
            g.frame(&FrameInput::default(), 0.016);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        g
    }

    fn spot(g: &VoxelGame, dx: i32) -> BlockPos {
        let f = g.player().body.pos;
        BlockPos::new(
            f.x.floor() as i32 + dx,
            f.y.floor() as i32 + 3,
            f.z.floor() as i32,
        )
    }

    #[test]
    fn upgraded_chests_and_tanks_are_real_containers_with_their_sizes() {
        let mut g = game();
        for (name, slots) in [
            ("base:chest_t1", 36),
            ("base:chest_t2", 54),
            ("base:chest_t3", 72),
        ] {
            let at = spot(&g, 2);
            g.set_block(at, g.registry().lookup(name).unwrap());
            let chest = g.chest_at(at).unwrap_or_else(|| panic!("{name} 应是箱子"));
            assert_eq!(chest.read().unwrap().slots().len(), slots, "{name} 的格数");
            assert_eq!(
                chest
                    .write()
                    .unwrap()
                    .give(ChestStack::new(mw_items::ItemId(3), 40)),
                40
            );
            g.set_block(at, mw_world::AIR);
            g.frame(&FrameInput::default(), 0.016);
        }
        for (name, ml) in [
            ("base:tank_t1", 36_000),
            ("base:tank_t2", 96_000),
            ("base:mass_tank_t0", 256_000),
            ("base:mass_tank_t7", 4_194_304_000),
        ] {
            let at = spot(&g, 3);
            g.set_block(at, g.registry().lookup(name).unwrap());
            let tank = g.tank_at(at).unwrap_or_else(|| panic!("{name} 应是储罐"));
            assert_eq!(tank.read().unwrap().capacity(), ml, "{name} 的容量");
            g.set_block(at, mw_world::AIR);
            g.frame(&FrameInput::default(), 0.016);
        }
    }
}
