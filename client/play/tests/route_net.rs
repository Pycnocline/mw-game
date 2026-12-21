#![cfg(feature = "factory")]
//! 调度网：节点贴在箱子旁，管把节点连起来，按模块互相调货。
//! 期望值都是按规则手算的：每个节点每秒最多发一个包（4 件），货在管里每格走 1 秒。

mod route_fixture;
use route_fixture::{at, build};

/// 供货箱 (0,1,1)、供货节点 (1,1,1)、管 x=2..4、请求节点 (5,1,1)、请求箱 (6,1,1)。
fn line() -> route_fixture::Fx {
    build(&[
        (at(0, 1), "base:chest"),
        (at(1, 1), "base:route_node"),
        (at(2, 1), "base:pipe_t0"),
        (at(3, 1), "base:pipe_t0"),
        (at(4, 1), "base:pipe_t0"),
        (at(5, 1), "base:route_node"),
        (at(6, 1), "base:chest"),
    ])
}

#[test]
fn a_maintain_module_pulls_from_the_supplier_without_asking_twice() {
    let mut fx = line();
    let dust = fx.id("copper_dust");
    fx.conf(at(1, 1), "route:add:supply:*:0");
    fx.conf(at(5, 1), "route:add:maintain:copper_dust:12");
    fx.give(at(0, 1), dust, 20);
    fx.run(2.5);
    // 第 1、2 秒各发一包；目标 12 件，在途量要扣掉，所以不会多发。
    assert_eq!(fx.ind.pipes().in_transit(), 8);
    assert_eq!(fx.count(at(0, 1), dust), 12);
    fx.run(10.0);
    assert_eq!(fx.count(at(6, 1), dust), 12, "只补到目标");
    assert_eq!(fx.count(at(0, 1), dust), 8);
    assert_eq!(fx.ind.pipes().in_transit(), 0);
}

#[test]
fn the_reserve_of_a_supply_module_stays_home() {
    let mut fx = line();
    let dust = fx.id("copper_dust");
    fx.conf(at(1, 1), "route:add:supply:copper_dust:10");
    fx.conf(at(5, 1), "route:add:maintain:copper_dust:12");
    fx.give(at(0, 1), dust, 14);
    fx.run(20.0);
    assert_eq!(
        (fx.count(at(6, 1), dust), fx.count(at(0, 1), dust)),
        (4, 10)
    );
}

#[test]
fn a_node_without_a_supply_module_never_gives_anything() {
    let mut fx = line();
    let dust = fx.id("copper_dust");
    fx.conf(at(5, 1), "route:add:maintain:copper_dust:12");
    fx.give(at(0, 1), dust, 20);
    fx.run(20.0);
    assert_eq!(fx.count(at(6, 1), dust), 0);
    assert_eq!(fx.count(at(0, 1), dust), 20);
}

#[test]
fn a_desk_order_is_filled_once_and_needs_a_desk_module() {
    let mut fx = line();
    let dust = fx.id("copper_dust");
    assert!(fx
        .ind
        .configure(at(5, 1), "route:order:copper_dust:5")
        .is_err());
    fx.conf(at(1, 1), "route:add:supply:*:0");
    fx.conf(at(5, 1), "route:add:desk");
    fx.give(at(0, 1), dust, 20);
    fx.conf(at(5, 1), "route:order:copper_dust:5");
    fx.run(20.0);
    assert_eq!(fx.count(at(6, 1), dust), 5, "4 件加 1 件，送完就不再送");
    assert_eq!(fx.count(at(0, 1), dust), 15);
    assert!(fx
        .ind
        .pipes()
        .route_report(at(5, 1))
        .unwrap()
        .orders
        .is_empty());
}

#[test]
fn requests_go_to_the_nearest_supplier_first_and_fall_through_on_reserve() {
    // 近的供货点 (1,1,1) 保留 8，只剩 2 件可给；远的 (8,1,1) 补上其余 4 件。
    let mut fx = build(&[
        (at(0, 1), "base:chest"),
        (at(1, 1), "base:route_node"),
        (at(2, 1), "base:pipe_t0"),
        (at(3, 1), "base:pipe_t0"),
        (at(4, 1), "base:route_node"),
        (at(4, 0), "base:chest"),
        (at(5, 1), "base:pipe_t0"),
        (at(6, 1), "base:pipe_t0"),
        (at(7, 1), "base:pipe_t0"),
        (at(8, 1), "base:route_node"),
        (at(9, 1), "base:chest"),
    ]);
    let dust = fx.id("copper_dust");
    fx.conf(at(1, 1), "route:add:supply:*:8");
    fx.conf(at(8, 1), "route:add:supply:*:0");
    fx.conf(at(4, 1), "route:add:maintain:copper_dust:6");
    fx.give(at(0, 1), dust, 10);
    fx.give(at(9, 1), dust, 10);
    fx.run(20.0);
    assert_eq!(fx.count(at(4, 0), dust), 6);
    assert_eq!(fx.count(at(0, 1), dust), 8, "近处只给出了超出保留量的 2 件");
    assert_eq!(fx.count(at(9, 1), dust), 6, "远处补了 4 件");
}

#[test]
fn extract_pushes_to_receivers_and_the_terminus_takes_what_nobody_wants() {
    let mut fx = line();
    let (dust, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    fx.conf(at(1, 1), "route:add:extract:0:*");
    fx.conf(at(5, 1), "route:add:receive:copper_dust:1");
    fx.give(at(0, 1), dust, 10);
    fx.give(at(0, 1), iron, 3);
    fx.run(30.0);
    assert_eq!(fx.count(at(6, 1), dust), 10, "收货点要的铜粉全送到");
    assert_eq!(fx.count(at(6, 1), iron), 0, "没人要的铁粉不动");
    fx.conf(at(5, 1), "route:add:terminus:5");
    fx.run(30.0);
    assert_eq!(fx.count(at(6, 1), iron), 3, "兜底点接下没人要的货");
}

#[test]
fn the_result_does_not_depend_on_how_time_is_sliced() {
    let run = |dt: f32| {
        let mut fx = line();
        let dust = fx.id("copper_dust");
        fx.conf(at(1, 1), "route:add:supply:*:0");
        fx.conf(at(5, 1), "route:add:maintain:copper_dust:12");
        fx.give(at(0, 1), dust, 20);
        fx.run_step(4.5, dt);
        (
            fx.count(at(0, 1), dust),
            fx.count(at(6, 1), dust),
            fx.ind.pipes().in_transit(),
        )
    };
    assert_eq!(run(0.1), run(0.5));
    assert_eq!(run(0.1), run(0.25));
}

#[test]
fn removing_the_requesting_node_sends_cargo_in_flight_back_home() {
    let mut fx = line();
    let dust = fx.id("copper_dust");
    fx.conf(at(1, 1), "route:add:supply:*:0");
    fx.conf(at(5, 1), "route:add:maintain:copper_dust:12");
    fx.give(at(0, 1), dust, 20);
    fx.run(2.5);
    assert_eq!(fx.ind.pipes().in_transit(), 8);
    fx.world.set_block(at(5, 1), mw_world::AIR);
    assert!(fx.settle().is_empty());
    fx.run(20.0);
    assert_eq!(fx.count(at(0, 1), dust), 20, "到站没人收，全部退回源箱");
    assert_eq!(fx.count(at(6, 1), dust), 0);
    assert_eq!(fx.ind.pipes().in_transit(), 0);
}

#[test]
fn settings_and_cargo_in_flight_survive_a_save() {
    use mw_save::{SaveError, StateStore};
    #[derive(Default)]
    struct Mem(std::collections::BTreeMap<String, Vec<u8>>);
    impl StateStore for Mem {
        fn read_state(&mut self, d: &str) -> Result<Option<Vec<u8>>, SaveError> {
            Ok(self.0.get(d).cloned())
        }
        fn write_state(&mut self, d: &str, b: &[u8]) -> Result<(), SaveError> {
            self.0.insert(d.to_owned(), b.to_vec());
            Ok(())
        }
    }
    let mut fx = line();
    let dust = fx.id("copper_dust");
    fx.conf(at(1, 1), "route:add:supply:copper_dust:2");
    fx.conf(at(5, 1), "route:kits:1");
    fx.conf(at(5, 1), "route:add:maintain:copper_dust:12");
    fx.conf(at(5, 1), "route:add:desk");
    fx.conf(at(5, 1), "route:add:extract:1:iron_dust");
    fx.give(at(0, 1), dust, 20);
    let before = fx.ind.config_of(at(5, 1));
    assert_eq!(before.len(), 4);
    fx.run(2.5);
    let mut mem = Mem::default();
    fx.ind.save_transit(&mut mem).unwrap();
    let mut again = line();
    again.ind.load_transit(&mut mem).unwrap();
    again.settle();
    assert_eq!(again.ind.config_of(at(5, 1)), before, "设置原样回来");
    assert_eq!(again.ind.pipes().in_transit(), 8, "在途货跟着回来");
}
