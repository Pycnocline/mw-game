#![cfg(feature = "factory")]
//! 暖水回流（暂定，待设计）：冷却器放出的暖水经流体管进一档蒸馏釜，按配方 `recover_coolant`
//! 一比一恢复成冷却液，再经管进右罐。手算：每块热锭 5000 毫秒、30 毫升冷却液，放出 30 毫升暖水；
//! 回流每批 30 毫升、1000 毫秒，所以 4 块热锭放出 120 毫升暖水，恰好回流 4 批，冷却液总量守恒。
use mw_machine::register_machine_blocks;
use mw_play::{Conduits, Containers, Industry};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 1, 1)
}

struct Fx {
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
}

/// 左罐、管、冷却器、管、蒸馏釜、管、右罐沿 x 排开；冷却器旁是二档电缆与光伏，蒸馏釜旁是一档电缆与燃煤发电机。
fn build() -> Fx {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let mut ind = Industry::new(&reg).unwrap();
    ind.tick(150.0);
    let mut fx = Fx {
        cond: Conduits::new(&reg),
        cont: Containers::new(&reg, 64),
        world: World::new(),
        ind,
    };
    fx.world
        .insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    fx.world.drain_events();
    let side = |x, z, name: &str| (BlockPos::new(x, 1, z), name.to_owned());
    for (p, name) in [
        (at(0), "base:tank".to_owned()),
        (at(1), "base:fluid_pipe_t0".into()),
        (at(2), "base:cooler_t2".into()),
        (at(3), "base:fluid_pipe_t0".into()),
        (at(4), "base:still_t1".into()),
        (at(5), "base:fluid_pipe_t0".into()),
        (at(6), "base:tank".into()),
        side(2, 2, "base:cable_t2"),
        side(2, 3, "base:solar_panel_t2"),
        side(4, 2, "base:cable_t1"),
        side(4, 3, "base:generator"),
    ] {
        let id = reg.lookup(&name).unwrap();
        fx.world.set_block(p, id);
    }
    fx.settle();
    // 没有箭头时储罐是源、机器是目标：冷却器到蒸馏釜、蒸馏釜到右罐要用箭头指明方向。
    assert!(fx.cond.set_arrow(&fx.world, at(3), at(4)));
    assert!(fx.cond.set_arrow(&fx.world, at(5), at(6)));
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

    fn tank(&mut self, x: i32) -> (Option<u32>, u32) {
        let t = self.cont.tanks().tank_at(&self.world, at(x)).unwrap();
        let t = t.read().unwrap();
        (t.contents().map(|c| c.0), t.amount())
    }

    /// 机器入罐与出罐里的毫升数合计。
    fn machine_ml(&mut self, x: i32) -> u32 {
        self.ind
            .read_machine(at(x), |m| {
                [&m.tanks_in, &m.tanks_out]
                    .iter()
                    .flat_map(|v| v.iter())
                    .map(|t| t.read().unwrap().amount())
                    .sum()
            })
            .unwrap()
    }
}

#[test]
fn warm_water_from_the_cooler_comes_back_as_coolant_and_the_total_volume_is_conserved() {
    let mut fx = build();
    let coolant = mw_content::chem_fluid_id("coolant").unwrap();
    let warm = mw_content::chem_fluid_id("warm_water").unwrap();
    let (items, _) = mw_content::default_items().unwrap();
    let hot = items.id("hot_iron_ingot").unwrap().0;
    let t = fx.cont.tanks().tank_at(&fx.world, at(0)).unwrap();
    assert_eq!(t.write().unwrap().fill(coolant, 1_000).unwrap(), 1_000);
    assert_eq!(fx.ind.add_fuel(BlockPos::new(4, 1, 3), "coal", 64), 64);
    fx.ind
        .with_machine(at(2), |m| mw_machine::ItemIo::insert(m, hot, 4))
        .unwrap();
    // 4 块共 20 秒，加上管里流动与回流的时间，给 120 秒。
    for _ in 0..1200 {
        fx.ind.tick(0.1);
    }
    // 暖水全部回流：右罐收到 4 x 30 = 120 毫升冷却液，没有暖水残留。
    assert_eq!(fx.tank(6), (Some(coolant), 120));
    let (left, right) = (fx.tank(0).1, fx.tank(6).1);
    let total =
        left + right + fx.machine_ml(2) + fx.machine_ml(4) + fx.ind.fluid_pipes().in_transit();
    assert_eq!(total, 1_000, "冷却液加暖水的总量守恒");
    let still_warm = fx
        .ind
        .read_machine(at(4), |m| {
            m.tanks_in[0]
                .read()
                .unwrap()
                .contents()
                .filter(|c| c.0 == warm)
        })
        .unwrap();
    assert!(still_warm.is_none(), "蒸馏釜入罐里没有残留暖水");
}
