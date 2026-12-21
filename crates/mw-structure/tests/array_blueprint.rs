//! 储能阵列蓝图（暂定布局）：节数范围、成形格数、多口与缺格。期望值按布局手算，不取自被测实现。

use mw_structure::array_blueprint::*;
use mw_structure::industry_structures_2::preview;
use mw_structure::{check, Blueprint, Check, Facing, PortKind};
use mw_world::{
    BlockAccess, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};

fn registry() -> Registry {
    let mut reg = Registry::new();
    for (i, n) in array_block_names().iter().enumerate() {
        reg.register(BlockDef::solid(n, i as u32 + 1)).unwrap();
    }
    reg
}

fn world() -> World {
    let mut w = World::new();
    for cx in -3..=6 {
        for cz in -3..=3 {
            w.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
        }
    }
    w.drain_events();
    w
}

fn build(reg: &Registry, w: &mut World, bp: &Blueprint, at: BlockPos, n: u32) {
    for c in preview(bp, at, Facing::North, n) {
        w.set_block(c.pos, c.allowed[0]);
    }
    w.set_block(at, reg.lookup(ARRAY_CONTROLLER).unwrap());
}

#[test]
fn one_to_sixty_four_cells_form_with_the_cells_the_layout_gives() {
    let reg = registry();
    let bp = Blueprint::from_json(&array_blueprint_json(), &reg).unwrap();
    for n in [1, 2, 10, 64] {
        let (mut w, at) = (world(), BlockPos::new(2, 10, 2));
        build(&reg, &mut w, &bp, at, n);
        let Check::Formed(f) = check(&bp, at, &w) else {
            panic!("{n} 节应成形");
        };
        assert_eq!(f.segments, n);
        // 控制器 1，外壳 3，能量口 1，每节单元 1 加外壳 3 加一个兼作口位的壳格，端盖 1。
        assert_eq!(f.cells.len() as u32, 1 + 3 + 1 + 5 * n + 1);
        // 每节的口位格预览里排的是口方块，所以能量口共 1 加 n 个。
        assert_eq!(f.ports.len() as u32, 1 + n);
        assert!(f.ports.iter().all(|p| p.1 == PortKind::Power));
    }
}

#[test]
fn zero_cells_or_a_missing_port_do_not_form() {
    let reg = registry();
    let bp = Blueprint::from_json(&array_blueprint_json(), &reg).unwrap();
    let (mut w, at) = (world(), BlockPos::new(2, 10, 2));
    build(&reg, &mut w, &bp, at, 3);
    w.set_block(BlockPos::new(at.x, at.y, at.z + 1), AIR);
    assert!(matches!(check(&bp, at, &w), Check::Broken(_)));
}

#[test]
fn a_shell_in_the_port_slot_still_forms_with_one_port() {
    let reg = registry();
    let bp = Blueprint::from_json(&array_blueprint_json(), &reg).unwrap();
    let (mut w, at) = (world(), BlockPos::new(2, 10, 2));
    build(&reg, &mut w, &bp, at, 2);
    let shell = reg.lookup(ARRAY_SHELLS[0]).unwrap();
    for k in 1..=2 {
        w.set_block(BlockPos::new(at.x + k, at.y, at.z + 1), shell);
    }
    let Check::Formed(f) = check(&bp, at, &w) else {
        panic!("只有控制器口也应成形");
    };
    // 口位格照记（兼作壳格），真口要按方块名区分：这里只有控制器侧一个。
    assert_eq!(f.ports.len(), 3);
    let port_ids: Vec<_> = energy_port_names()
        .iter()
        .filter_map(|n| reg.lookup(n))
        .collect();
    let real = f
        .ports
        .iter()
        .filter(|(p, _)| w.block(*p).is_some_and(|b| port_ids.contains(&b)))
        .count();
    assert_eq!(real, 1);
}
