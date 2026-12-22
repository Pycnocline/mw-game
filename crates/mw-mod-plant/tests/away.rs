//! 厂房有一部分区块不在场：看不到的保持原样，看得到的改动立刻生效（#1888）。
mod plant_kit;

use mw_plant_line::Res;
use mw_world::{ChunkPos, WorldEvent, AIR};
use plant_kit::*;

/// 主厂区所在区块流出，留在场的西墙又被改动：设备、在制批次与洁净度都保留，回来后接着生产。
#[test]
fn an_unloaded_chunk_keeps_the_devices_the_work_and_the_clean_air() {
    let (mut world, mut site) = built();
    let mut io = Io {
        stock: 6,
        ..Io::default()
    };
    run(&world, &mut site, &mut io, 97_000);
    let before = site.view(TERM).unwrap();
    assert!(before.busy > 0 && before.formed);

    let home = TERM.chunk();
    world.1.push(home);
    // 相关部件变化会重新汇总，外壳变化会重检成形；两件事都看不到另一半。
    world.set(&mut site, p(-1, 1, 1), FILTER);
    world.set(&mut site, p(-1, 2, 2), FILTER);
    site.recheck(&world);
    let view = site.view(TERM).unwrap();
    assert_eq!((view.devices, view.busy), (2, before.busy));
    assert!(view.formed);
    assert_eq!(view.cleanliness, before.cleanliness);

    world.1.clear();
    site.on_events(&world, &[WorldEvent::ChunkLoaded(home)]);
    run(&world, &mut site, &mut io, 30_000);
    let view = site.view(TERM).unwrap();
    assert!(view.formed && view.devices == 2);
    let made = io.got.get(&Res::Item(20)).copied().unwrap_or(0);
    assert!(made >= 6 * 6, "六批都要出货，不多不少地接上：{made}");
    assert_eq!((io.stock, view.busy), (0, 0));
}

/// 厂房跨在两个区块上，原点那边流出；留在场的西边有墙、进料口和过滤器。
fn half_away() -> (Grid, mw_mod_plant::PlantSite) {
    let (mut world, mut site) = built();
    run(&world, &mut site, &mut Io::default(), 200_000);
    assert_eq!(site.view(TERM).unwrap().cleanliness, 100);
    world.1.push(TERM.chunk());
    (world, site)
}

/// 在场的墙开了洞，不等另一半回来就判漏停产。
#[test]
fn a_hole_in_a_loaded_wall_leaks_at_once() {
    let (mut world, mut site) = half_away();
    let hole = p(-1, 1, 1);
    world.set(&mut site, hole, AIR);
    let mut io = Io {
        stock: 4,
        ..Io::default()
    };
    run(&world, &mut site, &mut io, 30_000);
    let view = site.view(TERM).unwrap();
    assert_eq!((view.formed, view.cleanliness), (false, 0));
    assert_eq!((view.gaps, io.got.len()), (vec![hole], 0));
    // 回来后结论不变，补上墙恢复。
    world.1.clear();
    site.on_events(&world, &[WorldEvent::ChunkLoaded(TERM.chunk())]);
    run(&world, &mut site, &mut io, 50);
    assert!(!site.view(TERM).unwrap().formed);
    world.set(&mut site, hole, WALL);
    run(&world, &mut site, &mut io, 50);
    let view = site.view(TERM).unwrap();
    assert!(view.formed && view.devices == 2);
}

/// 厂房整个在场，只是洞外的空气往上探进了没载入的区块：同样是漏。
#[test]
fn a_hole_leaks_even_when_the_sky_above_is_not_loaded() {
    let (mut world, mut site) = built();
    run(&world, &mut site, &mut Io::default(), 200_000);
    for x in -1..=0 {
        world.1.push(ChunkPos::new(x, 1, 0));
    }
    world.set(&mut site, p(-1, 1, 1), AIR);
    run(&world, &mut site, &mut Io::default(), 200);
    let view = site.view(TERM).unwrap();
    assert_eq!((view.formed, view.cleanliness), (false, 0));
}

/// 不在场的是西边：在场的一台机器拆掉立刻少一台，看不到的墙上进料口与能量口照旧。
#[test]
fn a_device_removed_from_the_loaded_half_stops_at_once() {
    let (mut world, mut site) = built();
    run(&world, &mut site, &mut Io::default(), 200_000);
    let west = ChunkPos::new(-1, 0, 0);
    world.1.push(west);
    world.set(&mut site, p(2, 0, 1), AIR);
    let view = site.view(TERM).unwrap();
    assert_eq!((view.formed, view.devices), (true, 1));
    assert_eq!(site.power_ports(TERM), [p(-1, 0, 4)]);
    // 少看到的西边回来，少掉的口照实去掉。
    world.0.insert(p(-1, 0, 4), WALL);
    world.1.clear();
    site.on_events(&world, &[WorldEvent::ChunkLoaded(west)]);
    assert_eq!(site.power_ports(TERM), []);
    assert_eq!(site.view(TERM).unwrap().devices, 1);
}

/// 西边不在场时用墙把一台机器隔出去：照新的内部算，与全在场时相同。
#[test]
fn a_partition_built_while_half_is_away_counts_at_once() {
    let views = [false, true].map(|gone| {
        let (mut world, mut site) = built();
        run(&world, &mut site, &mut Io::default(), 200_000);
        if gone {
            world.1.push(ChunkPos::new(-1, 0, 0));
        }
        for x in 0..5 {
            for y in 0..3 {
                world.set(&mut site, p(x, y, 2), WALL);
            }
        }
        run(&world, &mut site, &mut Io::default(), 200_000);
        site.view(TERM).unwrap()
    });
    assert_eq!(views[0], views[1]);
    // 过滤器被压在隔墙下面，剩一台机器。
    assert_eq!((views[1].devices, views[1].cleanliness), (1, 0));
}

fn reload(site: &mw_mod_plant::PlantSite) -> mw_mod_plant::PlantSite {
    let mut back = mw_mod_plant::PlantSite::new(catalog());
    back.load(&site.save()).unwrap();
    back
}

/// 读档后只来了终端这一边：拆终端照样退回厂内全部实物；在场的墙破了也立刻判漏。
#[test]
fn a_half_loaded_hall_from_a_save_gives_back_its_stock_and_still_leaks() {
    let (mut world, mut site) = built();
    let mut io = Io {
        stock: 9,
        ..Io::default()
    };
    run(&world, &mut site, &mut io, 92_000);
    assert!(site.view(TERM).unwrap().busy > 0);
    let mut whole = reload(&site);
    let mut half = reload(&site);
    whole.on_events(&world, &[WorldEvent::ChunkLoaded(TERM.chunk())]);
    let removed = WorldEvent::BlockChanged {
        pos: TERM,
        old: TERMINAL,
        new: AIR,
    };
    let want = whole.on_events(&world, &[removed]);
    world.1.push(ChunkPos::new(-1, 0, 0));
    half.on_events(&world, &[WorldEvent::ChunkLoaded(TERM.chunk())]);
    assert_eq!(half.on_events(&world, &[removed]), want);
    assert!(want[0].1.values().sum::<u64>() > 0);

    let mut leaky = reload(&site);
    leaky.on_events(&world, &[WorldEvent::ChunkLoaded(TERM.chunk())]);
    run(&world, &mut leaky, &mut Io::default(), 50);
    assert!(leaky.view(TERM).unwrap().formed, "看不到的一半按存档算");
    world.set(&mut leaky, p(5, 1, 1), AIR);
    run(&world, &mut leaky, &mut Io::default(), 50);
    assert_eq!(leaky.view(TERM).unwrap().cleanliness, 0);
}

/// 读档沿用存下的内部时，开工要求的洁净度也要算出来。
#[test]
fn a_loaded_hall_still_requires_its_cleanliness() {
    let (world, mut site) = built();
    run(&world, &mut site, &mut Io::default(), 1_000);
    let want = site.view(TERM).unwrap();
    let mut back = reload(&site);
    back.on_events(&world, &[WorldEvent::ChunkLoaded(TERM.chunk())]);
    assert_eq!((want.required, back.view(TERM)), (90, Some(want)));
}

/// 宿主可能滤掉纯空气区块的流入事件：那一块回来后同样会接着检测。
#[test]
fn a_chunk_that_returns_without_an_event_is_noticed() {
    let (mut world, mut site) = built();
    let west = ChunkPos::new(-1, 0, 0);
    world.1.push(west);
    run(&world, &mut site, &mut Io::default(), 200);
    assert!(!site.view(TERM).unwrap().formed);
    world.1.clear();
    site.on_events(&world, &[]);
    run(&world, &mut site, &mut Io::default(), 50);
    assert!(site.view(TERM).unwrap().formed);
}

/// 漏着时不补原来的洞，改在里面砌墙隔开：不管外面有没有区块不在场，都要重检成形。
#[test]
fn walling_off_a_hole_from_inside_seals_the_hall() {
    for gone in [None, Some(ChunkPos::new(0, 1, 0))] {
        let (mut world, mut site) = built();
        run(&world, &mut site, &mut Io::default(), 1_000);
        world.1.extend(gone);
        world.set(&mut site, p(5, 1, 3), AIR);
        run(&world, &mut site, &mut Io::default(), 50);
        assert!(!site.view(TERM).unwrap().formed);
        for y in 0..3 {
            for z in 0..5 {
                world.set(&mut site, p(1, y, z), WALL);
                run(&world, &mut site, &mut Io::default(), 50);
            }
        }
        assert!(site.view(TERM).unwrap().formed, "{gone:?}");
    }
}

/// 读档后机器已经一台不剩：在制批次的投料退出来，一件不少。
#[test]
fn batches_whose_devices_are_gone_after_a_load_give_back_their_inputs() {
    let (mut world, mut site) = built();
    let mut io = Io {
        stock: 2,
        ..Io::default()
    };
    // 洁净度到 90 才开工，此时两批都在制。
    run(&world, &mut site, &mut io, 92_000);
    assert_eq!(site.view(TERM).unwrap().busy, 2);
    let mut back = reload(&site);
    for z in [1, 3] {
        world.0.insert(p(2, 0, z), AIR);
    }
    back.on_events(&world, &[WorldEvent::ChunkLoaded(TERM.chunk())]);
    let mut out = Io::default();
    run(&world, &mut back, &mut out, 50);
    assert_eq!(back.view(TERM).unwrap().devices, 0);
    let removed = WorldEvent::BlockChanged {
        pos: TERM,
        old: TERMINAL,
        new: AIR,
    };
    let gone = back.on_events(&world, &[removed]);
    // 厂里没有设备再要这种料，退回的投料改从出料口送走，走了多少都算上。
    let kept = gone[0].1.get(&Res::Item(10)).copied().unwrap_or(0);
    let sent = out.got.get(&Res::Item(10)).copied().unwrap_or(0);
    assert_eq!(kept + sent, 2);
}
