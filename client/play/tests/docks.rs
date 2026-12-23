#![cfg(feature = "factory")]
//! 停靠点随熔星炉控制器出现；没成形时生存身份去不了，创造身份可以。
#[allow(dead_code)]
mod common;
use common::{cfg, pump_pos, run};
use mw_mod_structure::STAR_FORGE_DOCKS;
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

#[test]
fn an_unfinished_forge_lists_its_dock_but_only_creative_may_travel() {
    let mut g = VoxelGame::open(None, 7, cfg()).unwrap();
    run(&mut g, 300);
    assert!(g.docks().is_empty());
    let p = pump_pos(&g);
    let at = BlockPos::new(p.x, p.y + 6, p.z);
    let id = g
        .registry()
        .lookup("base:star_forge_core_controller")
        .unwrap();
    g.set_block(at, id).unwrap();
    g.frame(&Default::default(), 0.);

    let docks = g.docks();
    assert_eq!(docks.len(), STAR_FORGE_DOCKS.len());
    let dock = &docks[0];
    assert!(!dock.powered, "只有控制器，没成形");
    let [dx, _, dz] = STAR_FORGE_DOCKS[0].at;
    let (x, z) = (
        dock.feet.x - at.x as f32 - 0.5,
        dock.feet.z - at.z as f32 - 0.5,
    );
    assert_eq!(
        x * x + z * z,
        (dx * dx + dz * dz) as f32,
        "按朝向旋转，距离不变"
    );

    let before = g.player().body.pos;
    assert!(!g.visit_dock(dock, false));
    assert_eq!(g.player().body.pos, before);
    assert!(g.visit_dock(dock, true));
    assert_eq!(g.player().body.pos, dock.feet.as_dvec3());
}
