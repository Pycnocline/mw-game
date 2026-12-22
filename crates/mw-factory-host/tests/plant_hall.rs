//! 晶圆厂房端到端（单机与服务端共用 `FactoryState`）：围合成形、净化到开工线、
//! 晶锭、镀膜片与流体从进料口进，曝光片留在厂内接着刻成裸片，原片和裸片从出料口出，存档读回后厂房仍在。

mod hall_kit;

use hall_kit::Hall;
use mw_save::DirStore;
use mw_world::{BlockPos, AIR};

const TERMINAL: BlockPos = BlockPos::new(5, 3, 5);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const WATER: BlockPos = BlockPos::new(1, 2, 5);
const GAS: BlockPos = BlockPos::new(1, 2, 6);
const OUT: BlockPos = BlockPos::new(9, 2, 3);
const ENERGY: BlockPos = BlockPos::new(9, 2, 5);
const CABLE: BlockPos = BlockPos::new(10, 2, 5);
const SOURCE: BlockPos = BlockPos::new(11, 2, 5);

/// 各种外壳混着用也算同一间厂房。
const WALLS: [&str; 6] = [
    "cleanroom_panel",
    "plant_wall",
    "plant_roof",
    "plant_window_band",
    "plant_column",
    "plant_truss",
];

/// 内部 x 2..=8、y 2..=4、z 2..=6，共 105 格。
fn build(hall: &mut Hall) {
    hall.shell(BlockPos::new(9, 5, 7), &WALLS);
    hall.put(BlockPos::new(5, 5, 4), "plant_filter_t3");
    hall.put(IN, "port_item_in");
    hall.put(WATER, "port_fluid_in_t1");
    hall.put(BlockPos::new(7, 5, 4), "plant_exhaust");
    hall.put(GAS, "port_fluid_in_t1");
    hall.put(OUT, "port_item_out");
    hall.put(ENERGY, "port_energy_t5");
    hall.put(CABLE, "cable_t5");
    hall.put(SOURCE, "creative_source");
    hall.put(TERMINAL, "plant_terminal_wafer");
    hall.put(BlockPos::new(3, 2, 3), "wafer_stepper_t5");
    hall.put(BlockPos::new(4, 2, 3), "wafer_saw_t5");
    hall.put(BlockPos::new(6, 2, 3), "wafer_etcher_t5");
    hall.flush();
}

#[test]
fn hall_purifies_then_makes_chips_and_survives_reload() {
    let mut hall = Hall::open(None);
    build(&mut hall);
    // 成形检测按游戏时间推进，过一刻后出入口才开容量。
    hall.run(100);
    let rod = hall.item("boule_silicon");
    let wafer = hall.item("wafer_filmed");
    let put = |m: &mut mw_machine::Machine| m.input.insert(rod, 2) + m.input.insert(wafer, 2);
    assert_eq!(hall.state.industry.with_machine(IN, put), Some(4));
    for (at, key, ml) in [(WATER, "distilled_water", 400), (GAS, "hydrogen", 200)] {
        let fluid = hall.state.industry.shop.fluid_id(key).unwrap();
        let fill = |m: &mut mw_machine::Machine| m.tanks_in[0].write().unwrap().fill(fluid, ml);
        assert_eq!(hall.state.industry.with_machine(at, fill), Some(Ok(ml)));
    }

    hall.run(1_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    assert_eq!((view.devices, view.required), (3, 90));
    assert_eq!(hall.state.plant_at(BlockPos::new(3, 2, 3)), Some(TERMINAL));
    assert_eq!(hall.state.plant_at(CABLE), None);

    // 进料口在厂房的第 8 刻发车，前面已走过 2 刻，所以是 0.3 秒时。镀膜片去光刻机 2 格、0.5 秒，已到；
    // 晶锭去切片机 3 格、0.75 秒，走了 14 刻，还在路上，
    // 贴着顶棚（y=4）走，已走 700/750。
    let carts = hall.state.cart_marks([5, 3, 4], 16);
    let [cart] = carts.as_slice() else {
        panic!("{carts:?}");
    };
    assert_eq!((cart.from, cart.to), ([1, 2, 3], [4, 2, 3]));
    assert_eq!((cart.cruise, cart.count, cart.permille), (4, 2, 933));
    assert!(hall.state.cart_marks([200, 3, 4], 16).is_empty());

    // 风量 500、105 格：每秒 4 点（上限），约 25 秒到 100。
    hall.run(80_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(view.cleanliness, 100, "{view:?}");
    // 两根晶锭各切四片，厂里没有清洗台，直接出厂；两片镀膜片曝光后留在厂内，刻成各 6 到 8 枚裸片。
    assert_eq!(hall.output(OUT, "wafer_blank"), 8, "{view:?}");
    let chips = hall.output(OUT, "chip_g2");
    assert!((12..=16).contains(&chips), "{chips} {view:?}");
    assert_eq!(hall.output(OUT, "wafer_g2"), 0, "{view:?}");
    // 晶锭和镀膜片都用完了，页面要说清缺哪样：按设备顺序先报切片机的晶锭。
    let short = hall.state.plant_short(&view);
    assert_eq!(short, Some(("boule_silicon".to_owned(), false)), "{view:?}");

    let dir = std::env::temp_dir().join(format!("mw-plant-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, &hall.reg, Default::default()).unwrap();
    assert!(hall.state.save_domains(&mut store).is_empty());
    let mut back = Hall::open(Some(&mut store));
    back.state.align(hall.now, &mut store).unwrap();
    back.world = hall.world;
    let at = [TERMINAL];
    let events: Vec<_> = at
        .iter()
        .map(|&pos| mw_world::WorldEvent::BlockChanged {
            pos,
            old: AIR,
            new: back.world.block_or_air(pos),
        })
        .collect();
    back.state.on_events(&back.world, &events, &mut back.chests);
    let view = back.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed && !view.checking, "{view:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
