//! 扩建：接着盖、打通合并都不拆旧机器，在制的批次和库存不丢；一间厂房只归一个终端管。

mod plant_kit;

use mw_mod_plant::{PlantSite, Stall};
use mw_plant_line::Res;
use mw_world::{BlockPos, WorldEvent, AIR};
use plant_kit::*;

const CHIP: Res = Res::Item(20);
/// 隔壁那间的终端。
const NEXT: BlockPos = BlockPos::new(6, 0, 1);

/// 东墙外再盖一间 5×3×5，内部 x 从 6 到 10，和原来那间共用东墙；里面一台设备。
fn annex(world: &mut Grid, site: &mut PlantSite) {
    for x in 6..=11 {
        for y in -1..=3 {
            for z in -1..=5 {
                if x == 11 || y == -1 || y == 3 || z == -1 || z == 5 {
                    world.set(site, p(x, y, z), WALL);
                }
            }
        }
    }
    world.set(site, p(8, -1, 2), FILTER);
    world.set(site, p(8, 0, 3), TOOL);
}

/// 打通中间那堵墙（出料口改到新东墙）。
fn knock_through(world: &mut Grid, site: &mut PlantSite) {
    world.set(site, p(11, 0, 0), OUT);
    for y in 0..3 {
        for z in 0..5 {
            world.set(site, p(5, y, z), AIR);
        }
    }
}

/// 电给足，三台设备都能满载。
fn drive(world: &Grid, site: &mut PlantSite, io: &mut Io, ms: u64) {
    for _ in 0..ms / 50 {
        site.recheck(world);
        site.run(50, |_| 100, io);
    }
}

fn total(site: &mut PlantSite, world: &Grid, io: &Io) -> u64 {
    let mut n = io.got.get(&CHIP).copied().unwrap_or(0);
    for term in [TERM, NEXT] {
        let gone = WorldEvent::BlockChanged {
            pos: term,
            old: TERMINAL,
            new: AIR,
        };
        for (_, stock) in site.on_events(world, &[gone]) {
            n += stock.get(&CHIP).copied().unwrap_or(0);
        }
    }
    n
}

#[test]
fn knocking_through_keeps_the_old_machines_running() {
    let (mut world, mut site) = built();
    let mut io = Io {
        stock: 1_000,
        ..Io::default()
    };
    drive(&world, &mut site, &mut io, 130_000);
    let before = site.view(TERM).unwrap();
    assert_eq!((before.devices, before.stall), (2, None));
    annex(&mut world, &mut site);
    knock_through(&mut world, &mut site);
    drive(&world, &mut site, &mut io, 60_000);
    let after = site.view(TERM).unwrap();
    assert!(after.formed, "{after:?}");
    assert_eq!((after.devices, after.stall), (3, None), "{after:?}");
}

/// 两间各有终端、各自在产。打通后设备只归靠前的终端，另一个让位；它手里的料和半成品一件不少地交过去。
#[test]
fn two_terminals_in_one_hall_do_not_double_the_goods() {
    let (mut world, mut site) = built();
    annex(&mut world, &mut site);
    world.set(&mut site, NEXT, TERMINAL);
    world.set(&mut site, p(11, 0, 4), IN);
    let mut io = Io {
        stock: 400,
        ..Io::default()
    };
    drive(&world, &mut site, &mut io, 130_000);
    let devices = |site: &PlantSite| [TERM, NEXT].map(|t| site.view(t).unwrap().devices);
    assert_eq!(devices(&site), [2, 1]);
    knock_through(&mut world, &mut site);
    drive(&world, &mut site, &mut io, 5_000);
    assert_eq!(devices(&site), [3, 0]);
    assert_eq!(site.view(NEXT).unwrap().stall, Some(Stall::Shared(TERM)));
    assert_eq!(site.view(TERM).unwrap().stall, None);
    assert_eq!(site.demand(NEXT), 0);
    assert_eq!(site.hall_at(p(8, 1, 1)), Some(TERM));
    // 全部做完：满洁净度一份料出 8 片，头几批洁净度还没满，每份至少 6 片。
    drive(&world, &mut site, &mut io, 1_000_000);
    assert_eq!(io.stock, 0);
    let made = total(&mut site, &world, &io);
    assert!((400 * 6..=400 * 8).contains(&made), "{made}");
    assert!(made > 400 * 7, "{made}");
}

/// 管事的终端拆掉，让位的那个马上接手，设备接着干。
#[test]
fn the_other_terminal_takes_over() {
    let (mut world, mut site) = built();
    annex(&mut world, &mut site);
    world.set(&mut site, NEXT, TERMINAL);
    knock_through(&mut world, &mut site);
    let mut io = Io {
        stock: 1_000,
        ..Io::default()
    };
    drive(&world, &mut site, &mut io, 200_000);
    world.set(&mut site, TERM, AIR);
    drive(&world, &mut site, &mut io, 200_000);
    let view = site.view(NEXT).unwrap();
    assert_eq!((view.devices, view.stall), (3, None), "{view:?}");
}
