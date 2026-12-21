//! 分层储能塔蓝图（暂定布局）：成形、可空格与缺格。期望值按蓝图文件头的布局手算，不取自被测实现：
//! 核心 1，角壳 4，稳定器格 4（可空），储能层格 8（第 1 层必须，其余可空），口格 5（正下方必须，其余可空），
//! 所以成形时格数恒为 1 + 4 + 4 + 8 + 5 = 22，口位格里真有方块的才算口。

use mw_structure::vault_blueprint::*;
use mw_structure::{check, Blueprint, Check, PortKind};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn registry() -> Registry {
    let mut reg = Registry::new();
    for (i, n) in vault_block_names().iter().enumerate() {
        reg.register(BlockDef::solid(n, i as u32 + 1)).unwrap();
    }
    reg
}

fn world() -> World {
    let mut w = World::new();
    for cx in -1..=1 {
        for cz in -1..=1 {
            w.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
        }
    }
    w.drain_events();
    w
}

const AT: BlockPos = BlockPos::new(2, 5, 2);

fn put(reg: &Registry, w: &mut World, d: [i32; 3], name: &str) {
    w.set_block(AT.offset(d), reg.lookup(name).unwrap());
}

/// 最小结构：核心、四个角壳、第 1 层与正下方一个口。
fn minimal(reg: &Registry, w: &mut World) {
    put(reg, w, [0, 0, 0], VAULT_CORE);
    for d in [[1, 0, 1], [1, 0, -1], [-1, 0, 1], [-1, 0, -1]] {
        put(reg, w, d, VAULT_SHELL);
    }
    put(reg, w, [0, 1, 0], &vault_layer_name(1));
    put(reg, w, [0, -1, 0], &vault_port_name(3));
}

fn bp(reg: &Registry) -> Blueprint {
    Blueprint::from_json(&vault_blueprint_json(), reg).unwrap()
}

#[test]
fn the_minimal_tower_forms_with_twenty_two_cells_and_one_port() {
    let reg = registry();
    let (mut w, bp) = (world(), bp(&reg));
    minimal(&reg, &mut w);
    let Check::Formed(f) = check(&bp, AT, &w) else {
        panic!("最小结构应成形");
    };
    assert_eq!(f.cells.len(), 22);
    assert_eq!(f.ports, vec![(AT.offset([0, -1, 0]), PortKind::Power)]);
}

#[test]
fn a_full_tower_with_eight_layers_four_stabilizers_and_five_ports_forms() {
    let reg = registry();
    let (mut w, bp) = (world(), bp(&reg));
    minimal(&reg, &mut w);
    for n in 2..=8u8 {
        put(&reg, &mut w, [0, n as i32, 0], &vault_layer_name(n));
    }
    for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        put(&reg, &mut w, d, VAULT_STABILIZER);
    }
    for (i, d) in [[1, -1, 0], [-1, -1, 0], [0, -1, 1], [0, -1, -1]]
        .into_iter()
        .enumerate()
    {
        put(&reg, &mut w, d, &vault_port_name(4 + i as u8));
    }
    let Check::Formed(f) = check(&bp, AT, &w) else {
        panic!("满配应成形");
    };
    assert_eq!((f.cells.len(), f.ports.len()), (22, 5));
}

#[test]
fn a_missing_stabilizer_does_not_break_the_structure() {
    let reg = registry();
    let (mut w, bp) = (world(), bp(&reg));
    minimal(&reg, &mut w);
    // 四个稳定器格都是空气，结构仍然成形：停止输入输出由接线处理。
    assert!(matches!(check(&bp, AT, &w), Check::Formed(_)));
}

#[test]
fn a_missing_core_ring_shell_layer_one_or_bottom_port_breaks_it() {
    let reg = registry();
    for gone in [[1, 0, 1], [-1, 0, -1], [0, 1, 0], [0, -1, 0]] {
        let (mut w, bp) = (world(), bp(&reg));
        minimal(&reg, &mut w);
        w.set_block(AT.offset(gone), AIR);
        assert!(
            matches!(check(&bp, AT, &w), Check::Broken(_)),
            "缺 {gone:?} 不应成形"
        );
    }
}

#[test]
fn the_blueprint_is_withheld_when_a_block_is_unknown() {
    let reg = registry();
    assert!(vault_blueprint(&reg).is_some());
    let mut partial = Registry::new();
    partial.register(BlockDef::solid(VAULT_CORE, 1)).unwrap();
    assert!(vault_blueprint(&partial).is_none());
    assert!(partial.lookup(VAULT_SHELL).is_none());
}
