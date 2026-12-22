//! 发电设备说得清自己为什么停：缺燃料、缺水、蒸汽堵住、被人关掉、没有蒸汽、电没人用。

mod grand_kit;

use grand_kit::{Site, GRAND, INLETS, OUTLETS, POOL, STEAM, WATER};
use mw_mod_powerplant::{PlantStatus, Stall};

fn why(s: &Site, pos: mw_world::BlockPos) -> Option<Stall> {
    match s.state.powerplants.status(pos).unwrap() {
        PlantStatus::Running => None,
        PlantStatus::Idle(why) => Some(why.expect("应说得出原因")),
    }
}

/// 窗口、准星和联机读的是同一份：状态与原因编码。
fn code(s: &Site, pos: mw_world::BlockPos) -> u8 {
    s.state.machine_window(pos, 0).unwrap().reason
}

#[test]
fn the_pool_names_what_it_lacks() {
    let mut s = Site::open();
    s.pool(&STEAM);
    s.wake(1);
    assert_eq!((why(&s, POOL), code(&s, POOL)), (Some(Stall::NoFuel), 11));
    s.rods(576);
    s.run(100, 1_000);
    assert_eq!((why(&s, POOL), code(&s, POOL)), (Some(Stall::NoWater), 14));
    for d in WATER {
        s.fill(d, "water", 8_000);
    }
    s.run(100, 1_000);
    // 有燃料有水，在烧；露天限功率，窗口仍说明这一点。
    assert_eq!((why(&s, POOL), code(&s, POOL)), (None, 7));
    assert!(s.state.powerplants.set_valve(POOL, 0));
    assert_eq!(
        (why(&s, POOL), code(&s, POOL)),
        (Some(Stall::TurnedOff), 20)
    );
}

#[test]
fn blocked_steam_shuts_the_pool_down_and_says_so() {
    let mut s = Site::open();
    s.pool(&STEAM);
    s.wake(1);
    s.rods(576);
    // 蒸汽口没接管道，水却一直有：罐子满后热攒在池水里，攒够就停堆。
    // 露天四分之一功率，攒满要 60 × 4 = 240 秒，另加升功率和灌满四个汽罐的时间，600 秒足够。
    for _ in 0..60 {
        for d in WATER {
            let id = s.state.industry.shop.fluid_id("water").unwrap();
            s.machine(d, |m| {
                let mut tank = m.tanks_in[0].write().unwrap();
                let room = tank.space();
                tank.fill(id, room).unwrap();
            });
        }
        s.run(100, 10_000);
    }
    assert_eq!(
        (why(&s, POOL), code(&s, POOL)),
        (Some(Stall::SteamBlocked), 17)
    );
}

#[test]
fn the_grand_turbine_tells_no_steam_from_no_customers() {
    let mut s = Site::open();
    s.grand(&INLETS, &OUTLETS);
    s.wake(1);
    s.run(100, 1_000);
    assert_eq!(why(&s, GRAND), Some(Stall::NoSteam));
    // 没人用电，十秒的缓冲满了就停；汽一直有，冷凝水一直抽走。
    for _ in 0..200 {
        for d in INLETS {
            let id = s.state.industry.shop.fluid_id("steam").unwrap();
            s.machine(d, |m| {
                let mut tank = m.tanks_in[0].write().unwrap();
                let room = tank.space();
                tank.fill(id, room).unwrap();
            });
        }
        for x in OUTLETS {
            s.machine([x, -4, 8], |m| {
                let mut tank = m.tanks_out[0].write().unwrap();
                let _ = tank.drain(u32::MAX);
            });
        }
        s.run(100, 200);
    }
    assert_eq!(
        (why(&s, GRAND), code(&s, GRAND)),
        (Some(Stall::PowerUnused), 12)
    );
}
