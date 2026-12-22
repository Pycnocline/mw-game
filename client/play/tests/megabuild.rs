//! 一键搭建：按搭建清单把缺的格子铺上，结构随即成形。

#![cfg(feature = "factory")]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, megabuild::MegaNotice, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn settle(g: &mut VoxelGame, frames: u32) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn a_multiblock_is_filled_in_over_several_frames() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    settle(&mut g, 200);
    let feet = g.player().body.pos;
    let at = BlockPos::new(
        feet.x.floor() as i32 + 8,
        feet.y.floor() as i32 + 6,
        feet.z.floor() as i32,
    );
    let controller = g
        .registry()
        .lookup("base:incinerator_large_controller_t3")
        .unwrap();
    g.set_block(at, controller).unwrap();
    settle(&mut g, 30);
    let cells = g.megabuild_start(at);
    assert!(cells > 0);
    assert_eq!(g.megabuild_remaining(), cells);
    let done = (0..200).any(|_| g.megabuild_tick() == Some(MegaNotice::Finished));
    assert!(done, "剩 {} 格", g.megabuild_remaining());
    settle(&mut g, 30);
    assert_eq!(g.structure_plan(at), None, "结构应已成形");
}

#[test]
fn drones_haul_materials_from_the_depot_in_batches() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    settle(&mut g, 200);
    let feet = g.player().body.pos;
    let [x, y, z] = [feet.x, feet.y, feet.z].map(|v| v.floor() as i32);
    let at = BlockPos::new(x + 8, y + 6, z);
    let id = |g: &VoxelGame, name: &str| g.registry().lookup(name).unwrap();
    let controller = id(&g, "base:incinerator_large_controller_t3");
    g.set_block(at, controller).unwrap();
    settle(&mut g, 30);
    let depot = BlockPos::new(at.x, at.y, at.z - 6);
    let depot_block = id(&g, mw_crew::DEPOT_BLOCK);
    g.set_block(depot, depot_block).unwrap();

    let plan = g.structure_plan(at).unwrap();
    let missing: Vec<String> = plan
        .iter()
        .filter(|c| !c.ok)
        .map(|c| g.registry().def(c.expected[0]).unwrap().name.clone())
        .collect();
    let (items, _) = default_items().unwrap();
    let chest = g.chest_at(depot).unwrap();
    {
        let mut chest = chest.write().unwrap();
        let mut names = missing.clone();
        names.sort();
        names.dedup();
        for (slot, name) in names.iter().enumerate() {
            let item = items.id(name.trim_start_matches("base:")).unwrap();
            let count = missing.iter().filter(|n| *n == name).count() as u32;
            chest.set_slot(slot, Some(ItemStack::new(item, count)));
        }
    }
    let mut inv = PlayerInv::new();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    assert_eq!(
        g.megabuild_haul(at, [depot.x, depot.y, depot.z]),
        missing.len()
    );
    g.crew_tick(100, &mut s);
    assert_eq!(g.megabuild_remaining(), missing.len(), "不是瞬间完成");
    let done = (0..3000).any(|_| {
        g.crew_tick(100, &mut s);
        g.megabuild_tick() == Some(MegaNotice::Finished)
    });
    assert!(done, "剩 {} 格", g.megabuild_remaining());
    assert!(chest.read().unwrap().slots().iter().all(Option::is_none));
    settle(&mut g, 30);
    assert_eq!(g.structure_plan(at), None, "结构应已成形");
}

#[cfg(feature = "vault")]
#[test]
fn drones_take_from_the_vault_and_report_what_is_missing() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    settle(&mut g, 200);
    let feet = g.player().body.pos;
    let [x, y, z] = [feet.x, feet.y, feet.z].map(|v| v.floor() as i32);
    let at = BlockPos::new(x + 8, y + 6, z);
    let id = |g: &VoxelGame, name: &str| g.registry().lookup(name).unwrap();
    let controller = id(&g, "base:incinerator_large_controller_t3");
    g.set_block(at, controller).unwrap();
    settle(&mut g, 30);
    let depot = BlockPos::new(at.x, at.y, at.z - 6);
    let rack = BlockPos::new(depot.x - 3, depot.y, depot.z);
    let term = BlockPos::new(depot.x - 1, depot.y, depot.z);
    for (pos, name) in [
        (depot, mw_crew::DEPOT_BLOCK),
        (rack, "base:vault_rack"),
        (
            BlockPos::new(depot.x - 2, depot.y, depot.z),
            "base:vault_line_light",
        ),
        (term, "base:vault_term"),
    ] {
        let block = id(&g, name);
        g.set_block(pos, block).unwrap();
    }
    settle(&mut g, 5);
    let disk = mw_play::disk_for("vault_disk_2").unwrap();
    g.vault().unwrap().racks().insert(rack, 0, disk).unwrap();

    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let count = g.megabuild_haul(at, [depot.x, depot.y, depot.z]);
    for _ in 0..50 {
        g.crew_tick(100, &mut s);
    }
    assert_eq!(g.megabuild_remaining(), count, "没料不施工");
    let missing = g.megabuild_missing();
    assert_eq!(missing.iter().map(|m| m.1 as usize).sum::<usize>(), count);

    let plan = g.structure_plan(at).unwrap();
    for cell in plan.iter().filter(|c| !c.ok) {
        let name = g.registry().def(cell.expected[0]).unwrap().name.clone();
        let item = items.id(name.trim_start_matches("base:")).unwrap();
        assert_eq!(g.vault_put_item(term, item.0, 1), 1);
    }
    let done = (0..3000).any(|_| {
        g.crew_tick(100, &mut s);
        g.megabuild_tick() == Some(MegaNotice::Finished)
    });
    assert!(done, "剩 {} 格", g.megabuild_remaining());
    assert!(g.megabuild_missing().is_empty());
    let left = g.vault_lines(
        term,
        &mw_play::VaultFilter {
            items: true,
            ..Default::default()
        },
    );
    assert_eq!(left.unwrap().iter().map(|l| l.count).sum::<u64>(), 0);
}
