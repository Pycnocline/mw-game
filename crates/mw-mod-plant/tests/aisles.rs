//! 地面机器人：路线与用时按小厂房的格子手算；过道堵死就改走顶棚，一件不少。

mod plant_kit;

use mw_mod_plant::{PlantSite, Trip};
use mw_world::{BlockId, BlockPos, Coord, WorldEvent, AIR};
use plant_kit::*;

/// 不是厂房部件的普通方块，如一只箱子。
const CRATE: BlockId = BlockId(50);
/// 进料口改到西墙中间，正对着空过道。
const DOCK: BlockPos = BlockPos::new(-1, 0, 2);

fn docked() -> (Grid, PlantSite) {
    let (mut world, mut site) = built();
    world.set(&mut site, p(-1, 0, 0), WALL);
    world.set(&mut site, DOCK, IN);
    (world, site)
}

/// 推进到头一批机器人出发，返回去近处那台的一趟。
fn first(world: &Grid, site: &mut PlantSite) -> Trip {
    let mut io = Io {
        stock: 32,
        ..Io::default()
    };
    for _ in 0..20 {
        run(world, site, &mut io, 50);
        if let Some(t) = site.trips(TERM).iter().find(|t| t.to == p(2, 0, 1)) {
            return t.clone();
        }
    }
    panic!("一秒内没发车");
}

/// 口前是 (0,0,2)，走一格再拐一格到设备西侧 (1,0,1)：2 步，装卸各加一格，共 4 格 1 秒。
#[test]
fn a_robot_takes_the_shortest_way_around() {
    let (world, mut site) = docked();
    let trip = first(&world, &mut site);
    assert_eq!(trip.route, [p(0, 0, 2), p(1, 0, 2), p(1, 0, 1)]);
    assert_eq!((trip.from, trip.total_ms), (DOCK, 1_000));
}

/// 在路中间放一只箱子：绕 (0,0,1) 走，还是 2 步。再把它头顶那格也算进来：两格高才走得过。
#[test]
fn robots_go_around_what_is_put_in_the_way() {
    for y in [0, 1] {
        let (mut world, mut site) = docked();
        world.set(&mut site, p(1, y, 2), CRATE);
        let trip = first(&world, &mut site);
        assert_eq!(trip.route, [p(0, 0, 2), p(0, 0, 1), p(1, 0, 1)], "{y}");
    }
    // 第三格高的东西碰不到机器人。
    let (mut world, mut site) = docked();
    world.set(&mut site, p(1, 2, 2), CRATE);
    assert_eq!(first(&world, &mut site).route[1], p(1, 0, 2));
}

/// 一排箱子把过道拦断：改走顶棚，按直角距离 3 + 1 格算；搬开一只又走地面。
#[test]
fn a_blocked_floor_sends_the_goods_overhead() {
    let (mut world, mut site) = docked();
    for z in 0..5 {
        world.set(&mut site, p(1, 0, z), CRATE);
    }
    let trip = first(&world, &mut site);
    assert_eq!((trip.route, trip.total_ms), (Vec::new(), 1_000));
    let (mut world, mut site) = docked();
    for z in 0..5 {
        world.set(&mut site, p(1, 0, z), CRATE);
    }
    world.set(&mut site, p(1, 0, 4), AIR);
    // 从南头绕：(0,2) 往南 2、往东 2、往北 1，到近处设备南侧 (2,0,2) 要再绕过远处那台。
    let trip = first(&world, &mut site);
    let steps: Coord = trip.route.windows(2).map(|w| far(w[0], w[1])).sum();
    assert_eq!(trip.route.last(), Some(&p(3, 0, 1)));
    assert_eq!((steps, trip.total_ms), (8, 2_500));
}

fn far(a: BlockPos, b: BlockPos) -> Coord {
    (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs()
}

#[test]
fn routes_survive_saving() {
    let (world, mut site) = docked();
    let trip = first(&world, &mut site);
    assert!(!trip.route.is_empty());
    let mut back = PlantSite::new(catalog());
    back.load(&site.save()).unwrap();
    let placed = WorldEvent::BlockChanged {
        pos: TERM,
        old: AIR,
        new: TERMINAL,
    };
    back.on_events(&world, &[placed]);
    assert_eq!(back.trips(TERM), site.trips(TERM));
    // 读档后重新探出的过道和原来一样。
    let mut io = [32, 32].map(|stock| Io {
        stock,
        ..Io::default()
    });
    for _ in 0..40 {
        run(&world, &mut site, &mut io[0], 50);
        run(&world, &mut back, &mut io[1], 50);
        assert_eq!(back.trips(TERM), site.trips(TERM));
    }
}
