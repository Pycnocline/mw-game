//! 厂房尺寸的两种发电设备：池式大堆芯与整机汽轮机组的格数、口数、朝向与缺格。
//!
//! 手算格数：
//! - 大堆芯：离中心距离平方在 75 到 92 之间的格一圈 52 格，不超过 74 的有 241 格。
//!   池壁 52×14 = 728，池底 52+241 = 293，格架三层每层 64+5 = 69 共 207，合计 1,228。
//! - 机组：每一层外圈 3×3 有 8 格、5×5 切角 12 格、7×7 切角 20 格、9×9 切角 24 格，
//!   外圈合计 5×8 + 9×12 + 19×20 + 21×24 = 1,032。各段接头处还露出端面：
//!   控制器端 1，发电机两头各 16，第一级低压缸前 36，其余低压缸端面 5×24，高压缸前 4、末端 25，
//!   共 218。合计 1,250。

use mw_structure::power_plants::*;
use mw_structure::{check, Blueprint, Check, Facing, Formed, PortKind};
use mw_world::{
    BlockAccess, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};

const CENTRE: BlockPos = BlockPos::new(2, 20, 2);

struct Built {
    reg: Registry,
    world: World,
    bp: Blueprint,
}

fn build(id: &str, controller: &str, facing: Facing) -> Built {
    let plant = power_plant_blueprints()
        .into_iter()
        .find(|p| p.id == id)
        .unwrap();
    let mut reg = Registry::new();
    for (i, n) in plant.blocks.iter().enumerate() {
        reg.register(BlockDef::solid(n, i as u32 + 1)).unwrap();
    }
    let bp = Blueprint::from_json(&plant.json, &reg).unwrap();
    let mut world = World::new();
    for cx in -4..=4 {
        for cy in 0..=1 {
            for cz in -4..=4 {
                world.insert_chunk(ChunkPos::new(cx, cy, cz), Chunk::filled(AIR));
            }
        }
    }
    for c in mw_structure::industry_structures_2::preview(&bp, CENTRE, facing, 0) {
        world.set_block(c.pos, c.allowed[0]);
    }
    world.set_block(CENTRE, reg.lookup(controller).unwrap());
    Built { reg, world, bp }
}

fn formed(b: &Built) -> Formed {
    match check(&b.bp, CENTRE, &b.world) {
        Check::Formed(f) => f,
        Check::Broken(r) => panic!("应成形：{r:?}"),
    }
}

const POOL: (&str, &str) = (POOL_ID, "base:pool_core_controller_t6");
const GRAND: (&str, &str) = (GRAND_TURBINE_ID, "base:grand_turbine_controller_t6");

fn count(f: &Formed, kind: PortKind) -> usize {
    f.ports.iter().filter(|(_, k)| *k == kind).count()
}

#[test]
fn both_form_in_every_facing_with_their_ports() {
    for facing in Facing::ALL {
        let f = formed(&build(POOL.0, POOL.1, facing));
        assert_eq!((f.cells.len(), f.facing), (1_228, facing));
        assert_eq!(
            [
                PortKind::FluidOut,
                PortKind::FluidIn,
                PortKind::ItemIn,
                PortKind::ItemOut,
                PortKind::Power
            ]
            .map(|k| count(&f, k)),
            [4, 4, 1, 1, 0]
        );
        let f = formed(&build(GRAND.0, GRAND.1, facing));
        assert_eq!((f.cells.len(), f.facing), (1_250, facing));
        assert_eq!(
            [PortKind::FluidIn, PortKind::FluidOut, PortKind::Power].map(|k| count(&f, k)),
            [7, 9, 4]
        );
    }
}

#[test]
fn the_pool_grid_has_one_cell_per_assembly_on_every_layer() {
    let b = build(POOL.0, POOL.1, Facing::North);
    let grid = b.reg.lookup(POOL_GRID_BLOCK).unwrap();
    let cells = formed(&b).cells;
    for y in [-13, -12, -11] {
        let n = cells
            .iter()
            .filter(|p| p.y == CENTRE.y + y && b.world.block(**p) == Some(grid))
            .count();
        assert_eq!(n, 64);
    }
}

#[test]
fn pipes_on_neighbouring_ports_do_not_touch() {
    for (id, controller) in [POOL, GRAND] {
        let f = formed(&build(id, controller, Facing::North));
        for (i, (a, _)) in f.ports.iter().enumerate() {
            for (b, _) in &f.ports[i + 1..] {
                let gap = (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs();
                assert!(gap >= 2, "{id} 的口 {a:?} 与 {b:?} 挨着");
            }
        }
    }
}

#[test]
fn water_in_the_pool_is_optional_but_the_grid_is_not() {
    let mut b = build(POOL.0, POOL.1, Facing::North);
    // 格架上方是空的也成形，随便放一格别的方块也不影响。
    let shell = b.reg.lookup("base:shell_t1").unwrap();
    let above = CENTRE.offset([0, -5, 9]);
    assert_eq!(b.world.block(above), Some(AIR));
    b.world.set_block(above, shell);
    formed(&b);
    // 少一格格架就不成形。
    b.world.set_block(CENTRE.offset([3, -12, 9]), AIR);
    assert!(matches!(check(&b.bp, CENTRE, &b.world), Check::Broken(_)));
}

/// 手算：池壁外沿 13×11 一圈 44 格，九层共 396；池底 13×11 = 143；格架 64。合计 603。
#[test]
fn the_fuel_basin_forms_in_every_facing_with_one_rack_per_assembly() {
    for facing in Facing::ALL {
        let b = build(BASIN_ID, "base:fuel_basin_controller_t6", facing);
        let f = formed(&b);
        assert_eq!((f.cells.len(), f.facing), (603, facing));
        assert_eq!(
            [PortKind::ItemIn, PortKind::ItemOut, PortKind::FluidIn].map(|k| count(&f, k)),
            [1, 1, 2]
        );
        let grid = b.reg.lookup(POOL_GRID_BLOCK).unwrap();
        let racks = f.cells.iter().filter(|p| b.world.block(**p) == Some(grid));
        assert_eq!(racks.count(), 64);
    }
}

/// 手算：台面 9×9 = 81；四排四列、三格高的储运桶 48；台面上控制器 1、口 4、吊机的部件格 1。合计 135。
#[test]
fn the_dry_store_forms_in_every_facing_with_sixteen_casks() {
    for facing in Facing::ALL {
        let b = build(DRY_STORE_ID, "base:dry_store_controller_t6", facing);
        let f = formed(&b);
        assert_eq!((f.cells.len(), f.facing), (135, facing));
        assert_eq!(
            [PortKind::ItemIn, PortKind::ItemOut, PortKind::Power].map(|k| count(&f, k)),
            [1, 1, 2]
        );
        let cask = b.reg.lookup(CASK_BLOCK).unwrap();
        let casks = f.cells.iter().filter(|p| b.world.block(**p) == Some(cask));
        assert_eq!(casks.count(), 48);
    }
}
