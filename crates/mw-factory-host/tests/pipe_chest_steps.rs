//! 工厂线里“机器经管线进箱子、箱子经管线进机器”的步长无关：同一输入用不同推进切分跑到同一刻，
//! 机器库存、管内在途和箱内货物完全相同。这是[按刻输入日志](../../../docs/design/foundation/tick-input-log.md)
//! 的前提（T1）：崩溃后从存档按刻重算，结果必须与没崩溃的运行一致。
//! 预期值由配方手算：粉碎机每批 2 矿出 3 粉，8 矿四批共 12 粉。

use mw_factory_host::FactoryState;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_logistics::site::Containers;
use mw_save::{SaveError, StateStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    reg
}

const O: BlockPos = BlockPos::new(2, 4, 8);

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
    /// 发电机、电缆、粉碎机成一排，粉碎机另一侧两节管接箱子；`ore` 件铜矿直接放进粉碎机。
    fn open(ore: u32) -> Self {
        let reg = registry();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        let mut s = Self {
            reg,
            world,
            state,
            chests,
        };
        for (d, name) in [
            ([0, 0, 0], "generator"),
            ([1, 0, 0], "cable"),
            ([2, 0, 0], "crusher"),
            ([3, 0, 0], "pipe_t0"),
            ([4, 0, 0], "pipe_t0"),
            ([5, 0, 0], "chest"),
        ] {
            let id = s.reg.lookup(&format!("base:{name}")).unwrap();
            s.world.set_block(at(d), id);
        }
        let events = s.world.drain_events();
        let lost = s.state.on_events(&s.world, &events, &mut s.chests);
        assert!(lost.is_empty());
        // 箱子默认是源头；箭头让这条线从机器流向箱子。
        assert!(s
            .state
            .conduits
            .set_arrow(&s.world, at([4, 0, 0]), at([5, 0, 0])));
        let lost = s.state.on_events(&s.world, &[], &mut s.chests);
        assert!(lost.is_empty());
        assert_eq!(s.state.industry.add_fuel(at([0, 0, 0]), "coal", 64), 64);
        let ore_id = s.state.industry.items().id("copper_ore").unwrap().0;
        s.state
            .industry
            .with_machine(at([2, 0, 0]), |m| m.input.insert(ore_id, ore))
            .unwrap();
        s
    }

    /// 按给定的步长序列循环推进到恰好 `total_ms`，每步之后喂这一刻的世界事件。
    fn run(&mut self, steps: &[u64], total_ms: u64) {
        let mut done = 0;
        let mut i = 0;
        while done < total_ms {
            let dt = steps[i % steps.len()].min(total_ms - done);
            self.state.advance(dt).unwrap();
            let events = self.world.drain_events();
            self.state.on_events(&self.world, &events, &mut self.chests);
            done += dt;
            i += 1;
        }
    }

    /// 粉碎机输入、输出，管内在途，箱内铜粉。
    fn summary(&mut self) -> [u32; 4] {
        let ore = self.state.industry.items().id("copper_ore").unwrap().0;
        let dust = self.state.industry.items().id("copper_dust").unwrap().0;
        let (input, output) = self
            .state
            .industry
            .with_machine(at([2, 0, 0]), |m| {
                (m.input.count(ore), m.output.count(dust))
            })
            .unwrap();
        let chest = self
            .chests
            .chest_at(&self.world, at([5, 0, 0]))
            .expect("箱子");
        let held = chest.read().unwrap().count_of(dust);
        [
            input,
            output,
            self.state.industry.pipes().in_transit(),
            held,
        ]
    }
}

fn run(steps: &[u64], total_ms: u64) -> [u32; 4] {
    let mut s = Site::open(8);
    s.run(steps, total_ms);
    s.summary()
}

#[test]
fn dust_travels_down_the_pipe_into_the_chest_and_nothing_is_lost() {
    let r = run(&[250], 120_000);
    // 四批做完：粉碎机里矿和成品都空了，管内无货，12 粉全在箱子里。
    assert_eq!(r, [0, 0, 0, 12]);
}

#[test]
fn different_step_lengths_give_the_same_goods_at_every_checkpoint() {
    let slicings: [&[u64]; 5] = [&[100], &[250], &[1000], &[30, 470], &[7, 193, 800]];
    // 每 5 秒一个检查点（所有切分的步长之和都整除它或被它截断），中途与终态都要一致。
    for total in (5_000..=60_000).step_by(5_000) {
        let reference = run(slicings[0], total);
        for steps in &slicings[1..] {
            assert_eq!(
                run(steps, total),
                reference,
                "切分 {steps:?} 在 {total} 毫秒"
            );
        }
    }
}

#[test]
fn goods_are_conserved_at_every_moment() {
    // 任何时刻：机器输入 / 2 批折算、成品、在途、箱内合起来对得上 8 矿出 12 粉。
    for total in (1_000..=60_000).step_by(1_000) {
        let [input, output, transit, held] = run(&[250], total);
        // 输入里剩的矿还没开工，每 2 矿对应 3 粉；开工中的一批不拆开，所以只核对不会多出。
        assert!(input <= 8 && output + transit + held <= 12, "{total} 毫秒");
    }
}

/// 内存里的状态存储：把一次存档写出的全部域按名称收下，便于逐字节比较。
#[derive(Default)]
struct Mem(BTreeMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

impl Site {
    /// 工厂线全部存档域的字节。
    fn domains(&mut self) -> BTreeMap<String, Vec<u8>> {
        let mut mem = Mem::default();
        assert!(self.state.save_domains(&mut mem).is_empty());
        mem.0
    }

    /// 箱子在前、两节管、粉碎机、电缆、发电机成一排；箱里放 `ore` 件铜矿，箱子默认就是源头。
    fn open_from_chest(ore: u32) -> Self {
        let reg = registry();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        let mut s = Self {
            reg,
            world,
            state,
            chests,
        };
        for (d, name) in [
            ([0, 0, 0], "chest"),
            ([1, 0, 0], "pipe_t0"),
            ([2, 0, 0], "pipe_t0"),
            ([3, 0, 0], "crusher"),
            ([4, 0, 0], "cable"),
            ([5, 0, 0], "generator"),
        ] {
            let id = s.reg.lookup(&format!("base:{name}")).unwrap();
            s.world.set_block(at(d), id);
        }
        let events = s.world.drain_events();
        assert!(s
            .state
            .on_events(&s.world, &events, &mut s.chests)
            .is_empty());
        assert_eq!(s.state.industry.add_fuel(at([5, 0, 0]), "coal", 64), 64);
        let ore_id = s.state.industry.items().id("copper_ore").unwrap().0;
        let chest = s.chests.chest_at(&s.world, at([0, 0, 0])).expect("箱子");
        let put = chest.write().unwrap().give(Stack {
            item: ore_id,
            count: ore,
        });
        assert_eq!(put, ore);
        s
    }

    /// 箱内矿、管内在途、粉碎机输入与输出（铜粉）。
    fn chest_summary(&mut self) -> [u32; 4] {
        let ore = self.state.industry.items().id("copper_ore").unwrap().0;
        let dust = self.state.industry.items().id("copper_dust").unwrap().0;
        let (input, output) = self
            .state
            .industry
            .with_machine(at([3, 0, 0]), |m| {
                (m.input.count(ore), m.output.count(dust))
            })
            .unwrap();
        let chest = self.chests.chest_at(&self.world, at([0, 0, 0])).unwrap();
        let held = chest.read().unwrap().count_of(ore);
        [
            held,
            self.state.industry.pipes().in_transit(),
            input,
            output,
        ]
    }
}

fn run_from_chest(steps: &[u64], total_ms: u64) -> ([u32; 4], BTreeMap<String, Vec<u8>>) {
    let mut s = Site::open_from_chest(8);
    s.run(steps, total_ms);
    (s.chest_summary(), s.domains())
}

#[test]
fn ore_travels_from_the_chest_through_the_pipe_into_the_machine() {
    let (r, _) = run_from_chest(&[250], 120_000);
    // 箱子与管都空了，粉碎机把 8 矿做成 12 粉。
    assert_eq!(r, [0, 0, 0, 12]);
}

#[test]
fn chest_fed_line_gives_identical_goods_and_saved_bytes_for_any_slicing() {
    let slicings: [&[u64]; 4] = [&[100], &[1000], &[30, 470], &[7, 193, 800]];
    for total in (5_000..=60_000).step_by(5_000) {
        let reference = run_from_chest(slicings[0], total);
        for steps in &slicings[1..] {
            assert_eq!(
                run_from_chest(steps, total),
                reference,
                "切分 {steps:?} 在 {total} 毫秒"
            );
        }
    }
}

#[test]
fn machine_fed_chest_line_gives_identical_saved_bytes_for_any_slicing() {
    let slicings: [&[u64]; 3] = [&[100], &[1000], &[7, 193, 800]];
    for total in (5_000..=40_000).step_by(5_000) {
        let bytes = |steps: &[u64]| {
            let mut s = Site::open(8);
            s.run(steps, total);
            s.domains()
        };
        let reference = bytes(slicings[0]);
        for steps in &slicings[1..] {
            assert_eq!(bytes(steps), reference, "切分 {steps:?} 在 {total} 毫秒");
        }
    }
}
