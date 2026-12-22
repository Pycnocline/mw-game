//! 岗位加成：每一项都按小厂房手算；空岗时与没有这套接口时一样。

mod plant_kit;

use mw_mod_plant::{Crew, PlantSite};
use mw_plant_line::Res;
use mw_world::{WorldEvent, AIR};
use plant_kit::*;

const CHIP: Res = Res::Item(20);

/// 同一间厂房跑到头一车成品出门：出发时刻（毫秒）、件数、全程用时。
fn first_load(crew: Crew) -> (u64, u64, u64) {
    let (world, mut site) = built();
    assert!(site.set_crew(TERM, crew));
    let mut io = Io {
        stock: 100,
        ..Io::default()
    };
    for tick in 1..4_000 {
        run(&world, &mut site, &mut io, 50);
        if let Some(t) = site.trips(TERM).iter().find(|t| t.outbound) {
            assert_eq!(t.res, CHIP);
            return (tick * 50, t.n, t.total_ms);
        }
    }
    panic!("一直没出货");
}

/// 洁净度到 90 开工，两台各出 6 片；质检员按 95 定级，各出 7 片。
#[test]
fn an_inspector_saves_one_more_chip_per_batch() {
    let inspector = Crew {
        inspector: true,
        ..Crew::default()
    };
    assert_eq!(first_load(Crew::default()).1, 12);
    assert_eq!(first_load(inspector).1, 14);
}

/// 一批 4 秒要 80 刻；每刻多走 10 毫秒，67 刻就完。
#[test]
fn an_engineer_shortens_a_batch_by_thirteen_ticks() {
    let done = |crew| {
        let (world, mut site) = built();
        site.set_crew(TERM, crew);
        let mut io = Io {
            stock: 2,
            ..Io::default()
        };
        let mut started = None;
        for tick in 0_u64.. {
            run(&world, &mut site, &mut io, 50);
            let busy = site.view(TERM).unwrap().busy;
            match started {
                None if busy > 0 => started = Some(tick),
                Some(at) if busy == 0 => return tick - at,
                _ => {}
            }
        }
        unreachable!()
    };
    let engineer = Crew {
        engineer: true,
        ..Crew::default()
    };
    // 开工那一刻就已经推进了一次，所以看得见在忙的刻数少一。
    assert_eq!(done(Crew::default()), 79);
    assert_eq!(done(engineer), 66);
}

#[test]
fn a_dispatcher_halves_the_road() {
    let dispatcher = Crew {
        dispatcher: true,
        ..Crew::default()
    };
    let (_, n, slow) = first_load(Crew::default());
    let (_, same, fast) = first_load(dispatcher);
    assert_eq!((same, fast), (n, slow / 2));
}

#[test]
fn posts_are_saved_and_unknown_halls_refuse_them() {
    let (world, mut site) = built();
    let crew = Crew {
        engineer: true,
        inspector: false,
        dispatcher: true,
    };
    assert!(!site.set_crew(p(9, 9, 9), crew));
    assert_eq!(site.crew(TERM), Some(Crew::default()));
    assert!(site.set_crew(TERM, crew));
    let mut back = PlantSite::new(catalog());
    back.load(&site.save()).unwrap();
    let placed = WorldEvent::BlockChanged {
        pos: TERM,
        old: AIR,
        new: TERMINAL,
    };
    back.on_events(&world, &[placed]);
    assert_eq!(back.crew(TERM), Some(crew));
}
