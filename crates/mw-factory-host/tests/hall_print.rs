//! 厂房图纸：名字都查得到，四个朝向按图补齐后都真成形，玩家自己改过的墙不会被拆。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{hall_prints_of, CellState, HallPlan, HallPrint, HALL_PRINTS};
use mw_mod_plant::Stall;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};

const TERMINAL: BlockPos = BlockPos::new(0, 80, 0);

fn site(print: &HallPrint) -> Hall {
    let mut hall = Hall::open(None);
    let far = print.last.into_iter().max().unwrap() / 16 + 1;
    for x in -far..=far {
        for z in -far..=far {
            for y in 4..9 {
                hall.world
                    .insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
            }
        }
    }
    hall.world.drain_events();
    hall.put(TERMINAL, print.terminal_block);
    hall
}

fn plan(hall: &Hall, print: &HallPrint, turn: u8) -> HallPlan {
    let look = |p| hall.world.block(p);
    let plan = print.plan(&hall.reg, TERMINAL, turn, look);
    plan.unwrap_or_else(|| panic!("{} 有查不到的方块", print.id))
}

/// 按图补齐，再推进到检测完。
fn raise(hall: &mut Hall, print: &HallPrint, turn: u8) {
    for (at, block) in plan(hall, print, turn).gaps().collect::<Vec<_>>() {
        hall.world.set_block_with(at, block, &hall.reg);
    }
    hall.run(3_000);
}

#[test]
fn every_print_forms_whichever_way_it_faces() {
    for print in HALL_PRINTS {
        for turn in 0..4 {
            let mut hall = site(print);
            raise(&mut hall, print, turn);
            let view = hall.state.plant_view(TERMINAL).unwrap();
            assert!(view.formed, "{} 转 {turn}：{view:?}", print.id);
            assert_eq!(view.missing, [], "{} 转 {turn}", print.id);
            let layout = print.layout();
            let machines = layout
                .keys()
                .filter(|at| (0..3).all(|i| at[i] > 0 && at[i] < print.last[i]));
            // 压板线几件连成一台，按件数和按台数对不上，只要求至少有设备。
            assert!(view.devices > 0 && view.devices <= machines.count() as u64);
            assert_ne!(view.stall, Some(Stall::NoDevices));
            assert_eq!(plan(&hall, print, turn).gaps().count(), 0, "{}", print.id);
        }
    }
}

#[test]
fn the_floor_plan_shows_walls_and_whole_machines() {
    let print = HALL_PRINTS.iter().find(|p| p.id == "pack_shop").unwrap();
    let mut hall = site(print);
    let floor = plan(&hall, print, 0).floor(&hall.reg);
    let [w, _, d] = print.last;
    let local = |p: &BlockPos| (p.x + print.terminal[0], p.z + print.terminal[2]);
    let cells: Vec<_> = floor.iter().map(|(p, _)| local(p)).collect();
    let (walls, inside): (Vec<_>, Vec<_>) = cells
        .into_iter()
        .partition(|&(x, z)| x == 0 || z == 0 || x == w || z == d);
    // 35×10 的外墙一圈。
    assert_eq!(walls.len(), 86);
    // 冲框机 5×4、贴片机和键合机各 3×3、塑封机和测试机各 4×4，中间夹着两台控制柜 2×1 和两台配电柜 3×1，
    // 都靠北排开；机身边角有缺口，占不满。
    let rects = [
        (3, 7, 1),
        (8, 9, 4),
        (10, 12, 2),
        (13, 15, 2),
        (16, 18, 4),
        (19, 22, 1),
        (23, 24, 4),
        (25, 28, 1),
        (29, 31, 4),
    ];
    for (x0, x1, z0) in rects {
        let near = |&&(x, z): &&(i32, i32)| (x0..=x1).contains(&x) && (z0..=4).contains(&z);
        let area = ((x1 - x0 + 1) * (5 - z0)) as usize;
        let n = inside.iter().filter(near).count();
        assert!(n <= area && n * 10 > area * 8, "x={x0} 占了 {n} 格");
    }
    let owned = |&(x, z): &(i32, i32)| {
        let mut all = rects.iter();
        all.any(|&(x0, x1, z0)| (x0..=x1).contains(&x) && (z0..=4).contains(&z))
    };
    assert!(inside.iter().all(owned));
    assert!(floor.iter().all(|(_, s)| *s == CellState::Missing));
    raise(&mut hall, print, 0);
    let floor = plan(&hall, print, 0).floor(&hall.reg);
    assert!(floor.iter().all(|(_, s)| *s == CellState::Present));
}

#[test]
fn walls_the_player_changed_are_left_alone() {
    let print = hall_prints_of("base:plant_terminal_wafer")
        .next()
        .unwrap()
        .1;
    let mut hall = site(print);
    raise(&mut hall, print, 0);
    // 普通墙换成玻璃、管道都算数；过滤单元换成墙要补回来。
    let at = |c: [i32; 3]| TERMINAL.offset([0, 1, 2].map(|i| c[i] - print.terminal[i]));
    hall.put(at([20, 7, 0]), "glass");
    hall.put(at([21, 7, 0]), "pipe_t0");
    assert_eq!(plan(&hall, print, 0).gaps().count(), 0);
    let layout = print.layout();
    let filter = layout.iter().find(|(_, n)| n.starts_with("plant_filter"));
    let (&cell, name) = filter.unwrap();
    hall.put(at(cell), "plant_wall");
    let want = hall.reg.lookup(&format!("base:{name}")).unwrap();
    let gaps: Vec<_> = plan(&hall, print, 0).gaps().collect();
    assert_eq!(gaps, [(at(cell), want)]);
}

#[test]
fn ground_in_the_way_of_a_machine_is_counted() {
    let print = hall_prints_of("base:plant_terminal_steel")
        .next()
        .unwrap()
        .1;
    let mut hall = site(print);
    assert_eq!(plan(&hall, print, 0).blocked, 0);
    // 压在焦炉主格上方的一块石墙。
    let oven = print.fixtures[0].0;
    let at = [0, 1, 2].map(|i| oven[i] - print.terminal[i]);
    hall.put(TERMINAL.offset([at[0], at[1] + 1, at[2]]), "concrete");
    assert_eq!(plan(&hall, print, 0).blocked, 1);
}

/// 图纸上每个工位都挨着够用的柜子，搭好就能开工。
#[test]
fn every_station_on_a_print_has_its_cabinets() {
    for print in HALL_PRINTS {
        let mut hall = site(print);
        raise(&mut hall, print, 0);
        for (at, name) in print.layout() {
            let from = [0, 1, 2].map(|i| at[i] - print.terminal[i]);
            let Some(piece) = hall.state.plant_piece(TERMINAL.offset(from)) else {
                continue;
            };
            assert!(
                piece.lacking.is_empty(),
                "{} {name} {at:?}：{piece:?}",
                print.id
            );
        }
    }
}
