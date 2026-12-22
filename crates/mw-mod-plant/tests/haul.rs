//! 厂内搬运：到站时刻按距离手算，任何时候拆厂房都一件不少。

mod plant_kit;

use mw_mod_plant::{PlantSite, Stall};
use mw_plant_line::{Res, Stock};
use mw_world::{WorldEvent, AIR};
use plant_kit::*;

const RAW: Res = Res::Item(10);
const CHIP: Res = Res::Item(20);

fn dismantle(world: &Grid, site: &mut PlantSite) -> Stock {
    let removed = WorldEvent::BlockChanged {
        pos: TERM,
        old: TERMINAL,
        new: AIR,
    };
    site.on_events(world, &[removed]).remove(0).1
}

/// 进料口在 (-1,0,0)，头一台设备在 (2,0,1)：4 格，每格 250 毫秒，正好走 1 秒；另一台在 (2,0,3)，6 格。
/// 一秒最多出 64 件，每车 16 件，轮流去两台设备。
#[test]
fn a_cart_takes_as_long_as_its_road() {
    let (world, mut site) = built();
    let mut io = Io {
        stock: 100,
        ..Io::default()
    };
    let (near, far) = (p(2, 0, 1), p(2, 0, 3));
    let seen = |site: &PlantSite| -> Vec<_> {
        let trips = site.trips(TERM).iter();
        trips
            .inspect(|t| assert_eq!((t.res, t.from, t.outbound), (RAW, p(-1, 0, 0), false)))
            .map(|t| (t.n, t.to, t.total_ms, t.left_ms))
            .collect()
    };
    // 口的坐标定下它在每秒的第 7 刻发车。
    run(&world, &mut site, &mut io, 300);
    assert_eq!(seen(&site), []);
    run(&world, &mut site, &mut io, 50);
    let (short, long) = ((16, near, 1_000, 1_000), (16, far, 1_500, 1_500));
    assert_eq!(seen(&site), [short, long, short, long]);
    run(&world, &mut site, &mut io, 950);
    assert_eq!(seen(&site)[0].3, 50);
    // 1 秒后去近处的到站，剩下 36 件分三车出发。
    run(&world, &mut site, &mut io, 50);
    let late = (16, far, 1_500, 500);
    let last = (4, near, 1_000, 1_000);
    assert_eq!(seen(&site), [late, late, short, long, last]);
}

#[test]
fn goods_on_the_road_survive_saving_and_demolition() {
    for ms in (0..6_000).step_by(350) {
        let (world, mut site) = built();
        let mut io = Io {
            stock: 200,
            ..Io::default()
        };
        run(&world, &mut site, &mut io, ms);
        let mut back = PlantSite::new(catalog());
        back.load(&site.save()).unwrap();
        let placed = WorldEvent::BlockChanged {
            pos: TERM,
            old: AIR,
            new: TERMINAL,
        };
        back.on_events(&world, &[placed]);
        assert_eq!(back.trips(TERM), site.trips(TERM));
        // 还没净化好，没有一批开工：取走多少就该退多少。
        for side in [&mut site, &mut back] {
            let left = dismantle(&world, side);
            assert_eq!(left.get(&RAW).copied().unwrap_or(0) + io.stock, 200, "{ms}");
        }
    }
}

/// 还没净化好就不开工，料只进不出：两台设备各备 64 批、每批一件，取满 128 件就停。
#[test]
fn a_hall_leaves_the_rest_outside_once_it_has_enough() {
    let (world, mut site) = built();
    let mut io = Io {
        stock: 500,
        ..Io::default()
    };
    run(&world, &mut site, &mut io, 6_000);
    assert_eq!(io.stock, 500 - 128);
}

#[test]
fn a_blocked_outlet_holds_the_carts_and_loses_nothing() {
    let (world, mut site) = built();
    let mut io = Io {
        stock: 40,
        blocked: true,
        ..Io::default()
    };
    let (_, mut twin) = built();
    let mut free = Io {
        stock: 40,
        ..Io::default()
    };
    for _ in 0..4 {
        run(&world, &mut site, &mut io, 60_000);
        run(&world, &mut twin, &mut free, 60_000);
    }
    // 头一车停在口前等；它到站之前可能已经又发了一车，之后不再发。
    let out = || site.trips(TERM).iter().filter(|t| t.outbound);
    assert!(out().any(|t| t.left_ms == 0) && out().count() <= 2);
    assert!(io.got.is_empty());
    let made = free.got[&CHIP];
    assert!(made >= 40 * 6);
    assert_eq!(dismantle(&world, &mut site).get(&CHIP), Some(&made));
}

/// 外面一直堵着：出库缓冲 4096 件装满就停工，报“产物运不出去”，通了之后接着干。
#[test]
fn a_full_hall_stops_until_the_outlet_clears() {
    let (world, mut site) = built();
    let mut io = Io {
        stock: 10_000,
        blocked: true,
        ..Io::default()
    };
    run(&world, &mut site, &mut io, 1_500_000);
    assert_eq!(site.view(TERM).unwrap().stall, Some(Stall::Output(CHIP)));
    io.blocked = false;
    run(&world, &mut site, &mut io, 60_000);
    assert_eq!(site.view(TERM).unwrap().stall, None);
}
