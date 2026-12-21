//! 大型发电设备的蓝图（暂定布局）：成形、朝向、缺格与口位置。期望值按各文件开头的布局说明手算，不取自被测实现。

use mw_structure::power_plants::*;
use mw_structure::{check, Blueprint, Check, Facing, PortKind};
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};

fn registry(bp: &PlantBlueprint) -> Registry {
    let mut reg = Registry::new();
    for (i, n) in bp.blocks.iter().enumerate() {
        reg.register(BlockDef::solid(n, i as u32 + 1)).unwrap();
    }
    reg
}

fn world() -> World {
    let mut w = World::new();
    for cx in -2..=2 {
        for cz in -2..=2 {
            w.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
        }
    }
    w.drain_events();
    w
}

fn plant(id: &str) -> PlantBlueprint {
    power_plant_blueprints()
        .into_iter()
        .find(|p| p.id == id)
        .unwrap()
}

/// 把蓝图每一格按第一个允许的方块搭出来（朝北），再放控制器。
fn build(reg: &Registry, w: &mut World, bp: &Blueprint, at: BlockPos, controller: &str) {
    for c in mw_structure::industry_structures_2::preview(bp, at, Facing::North, 0) {
        w.set_block(c.pos, c.allowed[0]);
    }
    w.set_block(at, reg.lookup(controller).unwrap());
}

const CENTRE: BlockPos = BlockPos::new(2, 10, 2);

fn formed(id: &str, controller: &str) -> (Registry, World, Blueprint, mw_structure::Formed) {
    let p = plant(id);
    let reg = registry(&p);
    let bp = Blueprint::from_json(&p.json, &reg).unwrap();
    let mut w = world();
    build(&reg, &mut w, &bp, CENTRE, controller);
    let Check::Formed(f) = check(&bp, CENTRE, &w) else {
        panic!("{id} 应成形");
    };
    (reg, w, bp, f)
}

/// 一张用例：蓝图、控制器、总格数、各口种类的期望数。
type Case = (&'static str, &'static str, usize, Vec<(PortKind, usize)>);

fn count(f: &mw_structure::Formed, kind: PortKind) -> usize {
    f.ports.iter().filter(|(_, k)| *k == kind).count()
}

#[test]
fn every_blueprint_parses_and_forms_with_its_ports() {
    // 期望的口数按各文件开头的布局说明：(蓝图, 控制器, 总格数含控制器, [(口种类, 数)])。
    let cases: [Case; 6] = [
        // 3×3×3 表面 26 格，加三格烟囱共 29 格（含控制器）。
        (
            INCINERATOR_ID,
            "base:incinerator_large_controller_t3",
            29,
            vec![
                (PortKind::ItemIn, 1),
                (PortKind::FluidIn, 1),
                (PortKind::ItemOut, 1),
                (PortKind::Power, 2),
            ],
        ),
        // 3×3×6 表面：3·3·6 − 1·1·4 = 50 格。
        (
            TURBINE_ID,
            "base:turbine_controller_t3",
            50,
            vec![
                (PortKind::FluidIn, 1),
                (PortKind::FluidOut, 1),
                (PortKind::Power, 2),
            ],
        ),
        // 底 49，中层外圈 24，顶层外圈 24，另有四根角柱 4。
        (
            FISSION_ID,
            "base:fission_core_controller_t3",
            49 + 24 + 24 + 4,
            vec![(PortKind::Power, 2)],
        ),
        (
            ENRICHED_ID,
            "base:enriched_reactor_controller_t4",
            30,
            vec![
                (PortKind::FluidIn, 3),
                (PortKind::FluidOut, 1),
                (PortKind::Power, 3),
            ],
        ),
        // 方环外圈 7·4 − 4 = 24 格，三层共 72 格。
        (
            FUSION_ID,
            "base:fusion_ring_controller_t5",
            72,
            vec![
                (PortKind::FluidIn, 2),
                (PortKind::FluidOut, 1),
                (PortKind::Power, 2),
            ],
        ),
        (
            PLASMA_ID,
            "base:plasma_turbine_controller_t5",
            26,
            vec![
                (PortKind::FluidIn, 1),
                (PortKind::FluidOut, 1),
                (PortKind::Power, 2),
            ],
        ),
    ];
    for (id, controller, cells, ports) in cases {
        let (_, _, _, f) = formed(id, controller);
        assert_eq!(f.cells.len(), cells, "{id} 的格数");
        for (kind, n) in ports {
            assert_eq!(count(&f, kind), n, "{id} 的 {kind:?} 口数");
        }
        assert_eq!(f.facing, Facing::North);
    }
}

#[test]
fn a_structure_forms_in_every_horizontal_facing() {
    let p = plant(TURBINE_ID);
    let reg = registry(&p);
    let bp = Blueprint::from_json(&p.json, &reg).unwrap();
    for facing in Facing::ALL {
        let mut w = world();
        for c in mw_structure::industry_structures_2::preview(&bp, CENTRE, facing, 0) {
            w.set_block(c.pos, c.allowed[0]);
        }
        w.set_block(CENTRE, reg.lookup("base:turbine_controller_t3").unwrap());
        match check(&bp, CENTRE, &w) {
            Check::Formed(f) => assert_eq!(f.facing, facing),
            Check::Broken(r) => panic!("{facing:?} 应成形：{r:?}"),
        }
    }
}

#[test]
fn a_missing_cell_breaks_the_structure() {
    for (id, controller) in [
        (INCINERATOR_ID, "base:incinerator_large_controller_t3"),
        (TURBINE_ID, "base:turbine_controller_t3"),
        (FISSION_ID, "base:fission_core_controller_t3"),
        (ENRICHED_ID, "base:enriched_reactor_controller_t4"),
        (FUSION_ID, "base:fusion_ring_controller_t6"),
        (PLASMA_ID, "base:plasma_turbine_controller_t5"),
    ] {
        let (_, mut w, bp, f) = formed(id, controller);
        let victim = *f.cells.iter().find(|&&p| p != CENTRE).unwrap();
        w.set_block(victim, AIR);
        assert!(
            matches!(check(&bp, CENTRE, &w), Check::Broken(_)),
            "{id} 缺一格应不成形"
        );
    }
}

#[test]
fn a_port_cell_takes_the_port_block_or_the_shell() {
    let (reg, mut w, bp, f) = formed(TURBINE_ID, "base:turbine_controller_t3");
    // 默认搭出来的是口方块；换成外壳也成形，只是口位置上不再是口方块。
    let inlet = f
        .ports
        .iter()
        .find(|(_, k)| *k == PortKind::FluidIn)
        .unwrap()
        .0;
    assert_eq!(w.block(inlet), reg.lookup(INLET_BLOCK));
    w.set_block(inlet, reg.lookup("base:shell_t3").unwrap());
    assert!(matches!(check(&bp, CENTRE, &w), Check::Formed(_)));
}

#[test]
fn the_fission_well_is_not_part_of_the_blueprint() {
    let (reg, mut w, bp, f) = formed(FISSION_ID, "base:fission_core_controller_t3");
    // 25 个堆芯井格都不在蓝图里，里面放什么都不影响成形。
    for row in 0..FISSION_ROWS {
        for col in 0..FISSION_ROWS {
            let [x, y, z] = well_cell(row, col);
            let p = CENTRE.offset([x, y, z]);
            assert!(!f.cells.contains(&p), "堆芯井格 {row},{col} 不应是蓝图格");
            w.set_block(p, reg.lookup(FISSION_ROD_BLOCK).unwrap());
        }
    }
    assert!(matches!(check(&bp, CENTRE, &w), Check::Formed(_)));
    // 井口朝上敞开：顶层里面一圈不是蓝图格。
    assert!(!f.cells.contains(&CENTRE.offset([0, 1, 3])));
}

#[test]
fn every_block_a_blueprint_names_is_listed_with_it() {
    for p in power_plant_blueprints() {
        let reg = registry(&p);
        Blueprint::from_json(&p.json, &reg)
            .unwrap_or_else(|e| panic!("{} 里有未列出的方块：{e}", p.id));
    }
}

/// 观察窗是外壳墙格的可选替身：方块表里有它，墙格换成窗照样成形；方块表里没有，蓝图照常解析，
/// 窗不被收。预期：裂变堆芯墙是外壳表面格（见 fission.rs 开头的布局），换一格墙成窗不改格数。
#[test]
fn a_wall_cell_may_be_an_observation_window_when_the_block_exists() {
    let p = plant(FISSION_ID);
    let mut reg = registry(&p);
    let window = reg
        .register(BlockDef::solid("base:shell_window", 900))
        .unwrap();
    let bp = Blueprint::from_json(&p.json, &reg).unwrap();
    let mut w = world();
    build(&reg, &mut w, &bp, CENTRE, "base:fission_core_controller_t3");
    // 找一格允许观察窗的外壳墙，换成观察窗。
    let cells = mw_structure::industry_structures_2::preview(&bp, CENTRE, Facing::North, 0);
    let wall = cells
        .iter()
        .find(|c| c.allowed.contains(&window))
        .expect("有外壳墙格")
        .pos;
    w.set_block(wall, window);
    assert!(matches!(check(&bp, CENTRE, &w), Check::Formed(_)));

    // 方块表里没有观察窗：蓝图照样解析，窗不是允许的方块，这一格不成形。
    let plain = registry(&p);
    let bp2 = Blueprint::from_json(&p.json, &plain).unwrap();
    let mut w2 = world();
    build(
        &plain,
        &mut w2,
        &bp2,
        CENTRE,
        "base:fission_core_controller_t3",
    );
    w2.set_block(wall, BlockId(500));
    assert!(!matches!(check(&bp2, CENTRE, &w2), Check::Formed(_)));
}
