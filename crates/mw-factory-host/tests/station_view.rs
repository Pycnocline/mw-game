//! 控制台的总览：范围内每种设备几台在转、停着的原因、全厂出力，以及能停下的大堆芯。

mod grand_kit;

use grand_kit::{Site, GRAND, INLETS, OUTLETS, POOL, STEAM, WATER};
use mw_mod_powerplant::{Kind, Stall, StationReactor, StationView, STATION_RADIUS};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

const DESK: BlockPos = BlockPos::new(-20, 24, -10);

fn view(s: &Site, desk: BlockPos) -> Option<StationView> {
    s.state.station_view(&s.world, desk, |_| true)
}

#[test]
fn the_console_sums_up_the_station_and_offers_to_stop_the_reactor() {
    let mut s = Site::open();
    s.pool(&STEAM);
    s.grand(&INLETS, &OUTLETS);
    s.wake(2);
    assert_eq!(view(&s, DESK), None, "还没放控制台");
    s.put(DESK, "control_console");
    s.rods(576);
    for d in WATER {
        s.fill(d, "water", 8_000);
    }
    for d in INLETS {
        s.fill(d, "steam", 8_000);
    }
    s.run(100, 1_000);

    let v = view(&s, DESK).unwrap();
    let row = |v: &StationView, kind| v.kinds.iter().find(|k| k.kind == kind).unwrap().clone();
    let (pool, grand) = (row(&v, Kind::Pool), row(&v, Kind::GrandTurbine));
    assert_eq!((pool.running, pool.total, pool.idle), (1, 1, vec![]));
    assert_eq!((grand.running, grand.total, grand.idle), (1, 1, vec![]));
    // 机组满功率每秒 14,400 单位；进汽口里的汽一秒内用不完，但第一秒有起步。
    assert!((1..=14_400).contains(&v.power), "{}", v.power);
    let normal = 32_000;
    let on = StationReactor {
        number: 1,
        pos: POOL,
        setting: normal,
        normal,
    };
    assert_eq!(v.reactors, [on]);

    assert!(s.state.powerplants.set_valve(POOL, 0));
    // 汽用完、又没有新的，一秒以后出力归零。
    s.run(100, 20_000);
    let v = view(&s, DESK).unwrap();
    assert_eq!(v.power, 0);
    let off = StationReactor { setting: 0, ..on };
    assert_eq!(v.reactors, [off]);
    assert_eq!(
        row(&v, Kind::Pool).idle,
        [(Some(Stall::TurnedOff), 1, POOL)]
    );
    let idle = row(&v, Kind::GrandTurbine).idle;
    assert_eq!(idle, [(Some(Stall::NoSteam), 1, GRAND)]);
}

#[test]
fn far_or_forbidden_equipment_stays_off_the_console() {
    let mut s = Site::open();
    s.pool(&STEAM);
    s.wake(1);
    s.put(DESK, "control_console");
    let hidden = s.state.station_view(&s.world, DESK, |_| false).unwrap();
    assert_eq!(hidden, StationView::default());

    // 离得正好够远与再远一格。
    for (dx, seen) in [(STATION_RADIUS, 1), (STATION_RADIUS + 1, 0)] {
        let desk = POOL.offset([-dx, 0, 0]);
        s.world
            .insert_chunk(desk.chunk(), mw_world::Chunk::filled(mw_world::AIR));
        s.put(desk, "control_console");
        assert_eq!(view(&s, desk).unwrap().reactors.len(), seen, "{dx}");
    }
}

#[test]
fn a_wall_of_screens_is_shared_out_among_the_machines() {
    let mut s = Site::open();
    s.pool(&STEAM);
    s.grand(&INLETS, &OUTLETS);
    s.wake(2);
    // 一排三块分给两台：前两块是大堆芯，第三块是整机机组。另有一块离得太远，没有设备可显示。
    let lonely = POOL.offset([0, 0, STATION_RADIUS + 20]);
    s.world
        .insert_chunk(lonely.chunk(), mw_world::Chunk::filled(mw_world::AIR));
    s.put(lonely, "info_screen");
    let wall = [0, 1, 2].map(|x| DESK.offset([x, 0, 0]));
    for p in wall {
        s.put(p, "info_screen");
    }
    s.flush();
    let looks = |s: &mut Site| {
        for (p, b) in s.state.take_block_edits(&s.world) {
            s.world.set_block(p, b);
        }
        s.flush();
        let name = |p| {
            let id = s.world.block(p).unwrap();
            s.reg.def(id).unwrap().name.clone()
        };
        [wall[0], wall[1], wall[2], lonely].map(name)
    };
    let (dark, still, live) = (
        "base:info_screen",
        "base:info_screen_ready",
        "base:info_screen_lit",
    );
    assert_eq!(looks(&mut s), [still, still, still, dark]);

    s.rods(576);
    for d in WATER {
        s.fill(d, "water", 8_000);
    }
    s.run(100, 1_000);
    assert_eq!(looks(&mut s), [live, live, still, dark]);

    // 点开前两块只说大堆芯，第三块只说机组，远处那块什么也没有。
    let kinds = |p| -> Vec<Kind> {
        let v = view(&s, p).unwrap();
        v.kinds.iter().map(|k| k.kind).collect()
    };
    assert_eq!(kinds(wall[0]), [Kind::Pool]);
    assert_eq!(kinds(wall[1]), [Kind::Pool]);
    assert_eq!(kinds(wall[2]), [Kind::GrandTurbine]);
    assert_eq!(kinds(lonely), []);

    // 拆掉第一块，剩下两块一台一块。
    s.world.set_block(wall[0], mw_world::AIR);
    s.flush();
    let left = [wall[1], wall[2]].map(|p| view(&s, p).unwrap().kinds[0].kind);
    assert_eq!(left, [Kind::Pool, Kind::GrandTurbine]);
}

#[test]
fn screens_go_dark_only_after_the_machines_have_been_gone_for_a_while() {
    let mut s = Site::open();
    s.pool(&STEAM);
    s.wake(1);
    s.put(DESK, "info_screen");
    s.flush();
    let look = |s: &mut Site| {
        for (p, b) in s.state.take_block_edits(&s.world) {
            s.world.set_block(p, b);
        }
        s.flush();
        let id = s.world.block(DESK).unwrap();
        s.reg.def(id).unwrap().name.clone()
    };
    assert_eq!(look(&mut s), "base:info_screen_ready");
    // 拆掉控制器：十秒内保持原样，满十秒才暗。
    s.world.set_block(POOL, mw_world::AIR);
    let events = s.world.drain_events();
    s.state.on_events(&s.world, &events, &mut s.chests);
    assert_eq!(look(&mut s), "base:info_screen_ready");
    s.run(100, 9_900);
    assert_eq!(look(&mut s), "base:info_screen_ready");
    s.run(100, 100);
    assert_eq!(look(&mut s), "base:info_screen");
}
