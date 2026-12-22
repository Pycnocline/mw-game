//! 等离子涡轮（单机与服务端共用 `FactoryState`）：热等离子从入口进，冷却等离子从出口出，两个五档能量口供电。
//!
//! 手算（规则库 `mw_reactor::fusion::Turbine`）：每毫升热等离子 800 × 90% × 10 = 720,000 毫单位。
//! 两个五档口各 2,430 单位/秒，缓冲各放 10 秒，合计 48,600,000 毫单位，恰好是十秒满出力的量，
//! 折合 67.5 毫升，整毫升取用所以进气 68 毫升（余 360,000 毫单位记在涡轮内部），冷却等离子出 68 毫升。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::{DirStore, StateStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const O: BlockPos = BlockPos::new(2, 4, 8);

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

const PLASMA_IN: [i32; 3] = [0, 1, 1];
const PLASMA_OUT: [i32; 3] = [0, -1, 1];

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    now: u64,
}

impl Site {
    fn open(store: Option<&mut DirStore>) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, now) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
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

    fn flush(&mut self) {
        let events = self.world.drain_events();
        assert!(self
            .state
            .on_events(&self.world, &events, &mut self.chests)
            .is_empty());
    }

    fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at(d), id);
    }

    fn build(&mut self) {
        for x in -1..=1 {
            for y in -1..=1 {
                for z in 0..=2 {
                    if (x, y, z) != (0, 0, 1) {
                        self.put([x, y, z], "shell_t1");
                    }
                }
            }
        }
        self.put([0, 0, 0], "plasma_turbine_controller_t5");
        self.put(PLASMA_IN, "port_fluid_in_t1");
        self.put(PLASMA_OUT, "fusion_plasma_port_t5");
        self.put([-1, 0, 1], "port_energy_t5");
        self.put([1, 0, 1], "port_energy_t5");
        self.flush();
    }

    fn pour(&mut self, ml: u32) {
        let id = self.state.industry.shop.fluid_id("hot_plasma").unwrap();
        self.state
            .industry
            .with_machine(at(PLASMA_IN), |m| {
                m.tanks_in[0].write().unwrap().fill(id, ml).unwrap();
            })
            .unwrap();
    }

    fn tank(&self, d: [i32; 3], out: bool) -> u64 {
        let read = |m: &mw_machine::Machine| {
            let t = if out { &m.tanks_out[0] } else { &m.tanks_in[0] };
            t.read()
                .unwrap()
                .contents()
                .map_or(0, |(_, n)| u64::from(n))
        };
        self.state.industry.read_machine(at(d), read).unwrap()
    }

    fn run(&mut self, step_ms: u64, ms: u64) {
        for _ in 0..ms / step_ms {
            self.state.advance(step_ms).unwrap();
            self.now += step_ms;
        }
    }

    fn buffered(&self) -> u64 {
        let grid = self.state.industry.shop.factory.plant.grid();
        (0..grid.spec().sources.len()).map(|i| grid.fuel(i)).sum()
    }

    fn ledger(&self) -> [u64; 3] {
        [
            self.buffered(),
            self.tank(PLASMA_IN, false),
            self.tank(PLASMA_OUT, true),
        ]
    }
}

fn spin(step_ms: u64) -> [u64; 3] {
    let mut s = Site::open(None);
    s.build();
    assert_eq!(s.state.powerplants.count(), 1);
    s.state.advance(50).unwrap();
    s.pour(2_000);
    s.run(step_ms, 10_000);
    s.ledger()
}

#[test]
fn a_formed_plasma_turbine_turns_hot_plasma_into_power_and_cooled_plasma() {
    assert_eq!(spin(50), [48_600_000, 1_932, 68]);
}

#[test]
fn the_ledger_does_not_depend_on_the_step() {
    let fine = spin(10);
    assert_eq!(spin(50), fine);
    assert_eq!(spin(250), fine);
    assert_eq!(spin(1000), fine);
}

#[test]
fn a_full_buffer_stops_the_turbine() {
    let mut s = Site::open(None);
    s.build();
    s.state.advance(50).unwrap();
    s.pour(2_000);
    s.run(50, 10_000);
    let full = s.ledger();
    s.run(50, 20_000);
    assert_eq!(s.ledger(), full, "缓冲满了就不进气");
}

#[test]
fn a_full_turbine_survives_save_and_reload() {
    let dir = std::env::temp_dir().join(format!("mw-plasma-reload-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::open(None);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    s.build();
    s.state.advance(50).unwrap();
    s.pour(2_000);
    // 缓冲满了再多推进一段：这时设备的出力上限是 0，旧代码会把它写进存档。
    s.run(50, 20_000);
    assert!(s.state.save_domains(&mut store).is_empty());

    let bytes = store.read_state("workshop_powerplants").unwrap().unwrap();
    let mut back = Site::open(None);
    assert_eq!(back.state.powerplants.load(&bytes), Ok(Vec::new()));
    assert_eq!(
        back.state
            .powerplants
            .save(&back.state.industry.shop.factory),
        bytes,
        "读进来再写出去，字节不变"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 一条设备记录：位置、种类标签、推进时刻 0、没有缓冲、状态字节。
fn record(x: i32, tag: u8, state: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    for c in [x, 0, 0] {
        v.extend(c.to_le_bytes());
    }
    v.push(tag);
    v.extend(0u64.to_le_bytes());
    v.push(0);
    v.extend((state.len() as u32).to_le_bytes());
    v.extend(state);
    v
}

#[test]
fn one_unreadable_device_does_not_drop_the_others() {
    let turbine = mw_mod_powerplant::KINDS[1];
    let good = record(7, turbine.tag(), &turbine.new_device(3).save());
    let domain = |records: &[Vec<u8>]| {
        let mut v = vec![1u8];
        v.extend((records.len() as u32).to_le_bytes());
        records.iter().for_each(|r| v.extend(r));
        v
    };
    let bytes = domain(&[
        record(1, turbine.tag(), &[9, 9]),
        record(2, 200, &[]),
        good.clone(),
    ]);
    let mut s = Site::open(None);
    let skipped = s.state.powerplants.load(&bytes).unwrap();
    assert_eq!(skipped.len(), 2, "{skipped:?}");
    assert_eq!(
        s.state.powerplants.save(&s.state.industry.shop.factory),
        domain(&[good]),
        "读得出的那台留着"
    );
    // 记录边界坏了就整体拒绝，已经读进来的内容保持原样。
    assert!(s.state.powerplants.load(&bytes[..bytes.len() - 1]).is_err());
}

#[test]
fn no_plasma_means_no_power() {
    let mut s = Site::open(None);
    s.build();
    s.state.advance(50).unwrap();
    s.run(50, 5_000);
    assert_eq!(s.ledger(), [0, 0, 0]);
}
