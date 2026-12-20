#![cfg(feature = "factory")]
//! 冷却器：二档设备放下、接同档电、冷却液经流体管进、暖水经流体管出，每块热锭出一块冷却后的锭。
//! 手算：每块 5000 毫秒、30 毫升冷却液，一个工位逐块冷却；暖水量等于冷却液量。
use mw_machine::register_machine_blocks;
use mw_play::{Conduits, Containers, Industry};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const COOLANT: u32 = 14;
const WARM: u32 = 15;

struct Fx {
    reg: Registry,
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
    items: mw_items::ItemRegistry,
}

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 1, 1)
}

/// 储罐、管、冷却器、管、储罐沿 x 排开；冷却器旁是二档电缆与二档光伏。`piped` 为假时不放管与罐。
fn build(piped: bool) -> Fx {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let mut ind = Industry::new(&reg).unwrap();
    ind.tick(150.0); // 日出后才有光
    let (items, _) = mw_content::default_items().unwrap();
    let mut fx = Fx {
        cond: Conduits::new(&reg),
        cont: Containers::new(&reg, 64),
        reg,
        world: World::new(),
        ind,
        items,
    };
    fx.world
        .insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    fx.world.drain_events();
    let side = |x, z, name: &str| (BlockPos::new(x, 1, z), name.to_owned());
    let mut put = vec![
        (at(2), "base:cooler_t2".to_owned()),
        side(2, 2, "base:cable_t2"),
        side(2, 3, "base:solar_panel_t2"),
    ];
    if piped {
        put.extend([
            (at(0), "base:tank".into()),
            (at(1), "base:fluid_pipe_t0".into()),
            (at(3), "base:fluid_pipe_t0".into()),
            (at(4), "base:tank".into()),
        ]);
    }
    for (p, name) in put {
        let id = fx.reg.lookup(&name).unwrap();
        fx.world.set_block(p, id);
    }
    fx.settle();
    fx
}

impl Fx {
    fn settle(&mut self) {
        let events = self.world.drain_events();
        self.cond.on_events(&self.world, &events);
        let mut drops = self.cont.on_events(&self.world, &events);
        drops.extend(self.ind.apply_with_pipes(
            &self.world,
            &mut self.cond,
            &mut self.cont,
            &events,
        ));
        assert!(drops.is_empty());
    }

    fn run(&mut self, seconds: u32) {
        for _ in 0..seconds * 10 {
            self.ind.tick(0.1);
        }
    }

    fn item(&self, key: &str) -> u32 {
        self.items.id(key).unwrap().0
    }

    fn feed(&mut self, hot: &str, n: u32) {
        let id = self.item(hot);
        self.ind
            .with_machine(at(2), |m| mw_machine::ItemIo::insert(m, id, n))
            .unwrap();
    }

    fn made(&mut self, key: &str) -> u32 {
        let id = self.item(key);
        self.ind
            .with_machine(at(2), |m| m.output.count(id))
            .unwrap()
    }

    fn cooler_ml(&mut self) -> (u32, u32) {
        self.ind
            .read_machine(at(2), |m| {
                let ml = |t: &mw_logistics::client::Shared<mw_logistics::store::Tank>| {
                    t.read().unwrap().amount()
                };
                (ml(&m.tanks_in[0]), ml(&m.tanks_out[0]))
            })
            .unwrap()
    }

    fn tank_ml(&mut self, x: i32) -> u32 {
        self.cont
            .tanks()
            .tank_at(&self.world, at(x))
            .map_or(0, |t| t.read().unwrap().amount())
    }
}

#[test]
fn the_cooler_is_a_powered_machine_with_one_coolant_and_one_warm_tank() {
    let fx = build(false);
    assert!(fx.ind.is_machine(at(2)));
    // 罐容 2000 毫升（暂定），冷却液入、暖水出各一只。
    let caps = fx
        .ind
        .read_machine(at(2), |m| {
            (
                m.tanks_in.len(),
                m.tanks_out.len(),
                m.tanks_in[0].read().unwrap().space(),
            )
        })
        .unwrap();
    assert_eq!(caps, (1, 1, 2000));
}

#[test]
fn hot_ingots_cool_one_by_one_and_warm_water_equals_the_coolant_used() {
    let mut fx = build(false);
    fx.feed("hot_iron_ingot", 2);
    fx.feed("hot_copper_ingot", 1);
    fx.ind
        .with_machine(at(2), |m| m.tanks_in[0].write().unwrap().fill(COOLANT, 100))
        .unwrap()
        .unwrap();
    // 6 秒：第一块（5 秒）完成。
    fx.run(6);
    assert_eq!(fx.made("iron_ingot"), 1);
    assert_eq!(fx.cooler_ml(), (100 - 60, 30), "第二块已开始，预扣 30");
    // 16 秒：三块共 15 秒全部完成，先铁后铜。
    fx.run(10);
    assert_eq!((fx.made("iron_ingot"), fx.made("copper_ingot")), (2, 1));
    assert_eq!(fx.cooler_ml(), (100 - 90, 90));
}

#[test]
fn without_coolant_nothing_cools_and_the_hot_ingots_stay_hot() {
    let mut fx = build(false);
    fx.feed("hot_iron_ingot", 2);
    fx.run(20);
    assert_eq!(fx.made("iron_ingot"), 0);
    let hot = fx.item("hot_iron_ingot");
    assert_eq!(fx.ind.read_machine(at(2), |m| m.input.count(hot)), Some(2));
}

#[test]
fn coolant_flows_in_through_a_pipe_and_warm_water_flows_out_to_a_tank() {
    let mut fx = build(true);
    let t = fx.cont.tanks().tank_at(&fx.world, at(0)).unwrap();
    assert_eq!(t.write().unwrap().fill(COOLANT, 1_000).unwrap(), 1_000);
    // 没有箭头时储罐是源、机器是目标：出口管要用箭头指向右罐，暖水才往外流。
    assert!(fx.cond.set_arrow(&fx.world, at(3), at(4)));
    fx.settle();
    fx.feed("hot_iron_ingot", 4);
    // 4 块共 20 秒，加上管里流动的时间，给 60 秒。
    fx.run(60);
    assert_eq!(fx.made("iron_ingot"), 4);
    // 暖水 4 × 30 = 120 毫升经管流进右罐；冷却液总量守恒：
    // 左罐 + 冷却器入罐 + 在途 + 右罐 = 1000，暖水与冷却液体积一一对应。
    assert_eq!(fx.tank_ml(4), 120);
    let (cin, cout) = fx.cooler_ml();
    let total = fx.tank_ml(0) + fx.tank_ml(4) + cin + cout + fx.ind.fluid_pipes().in_transit();
    assert_eq!(total, 1_000);
    let warm_tank = fx.cont.tanks().tank_at(&fx.world, at(4)).unwrap();
    assert_eq!(warm_tank.read().unwrap().contents(), Some((WARM, 120)));
}
