//! 接近玩家可见的读档边界，逐次核对存量与在制。
use super::{place, pump_pos, Save};
use crate::common::{place_pump, water_in_tank};
use mw_items::{ItemStack, PlayerInv};
use mw_play::default_items;
use mw_play::{disk_for, stack_disk, Mode, Survival, VoxelGame};
use mw_world::AIR;

#[test]
fn fluid_cargo_keeps_partial_tick_then_is_returned_exactly_once() {
    let (dir, mut g) = Save::create("waterline");
    let p = pump_pos(&g).offset([1, 2, 0]);
    let at = |x| p.offset([x, 0, 0]);
    for (i, key) in ["tank", "fluid_pipe_t0", "fluid_pipe_t0", "tank"]
        .iter()
        .enumerate()
    {
        place(&mut g, at(i as i32), key);
    }
    g.frame(&Default::default(), 0.);
    let tank = |g: &mut VoxelGame, i| g.tank_at(at(i)).unwrap().read().unwrap().amount();
    let stock = |g: &mut VoxelGame| {
        (
            tank(g, 0),
            g.production_snapshot().fluid_in_transit,
            tank(g, 3),
        )
    };
    g.tank_at(at(0))
        .unwrap()
        .write()
        .unwrap()
        .fill(1, 1000)
        .unwrap();
    g.frame(&Default::default(), 0.082);
    assert_eq!(stock(&mut g), (950, 50, 0));
    g.save().unwrap();
    drop(g);
    let mut g = dir.reopen(at(1));
    assert_eq!(stock(&mut g), (950, 50, 0));
    g.frame(&Default::default(), 0.017);
    assert_eq!(stock(&mut g), (950, 50, 0));
    g.frame(&Default::default(), 0.001);
    assert_eq!(stock(&mut g), (900, 100, 0));
    g.set_block(at(1), AIR);
    for _ in 0..3 {
        g.frame(&Default::default(), 0.05);
    }
    assert_eq!(stock(&mut g), (1000, 0, 0));
}

#[test]
fn pump_reserve_cooldown_and_machine_output_resume_from_the_same_instant() {
    // 抽水机要架在水田上，出生点随地形变化，种子现找。
    let (_, seed) = crate::common::game_where(|f| f == Some("water"));
    let (dir, mut g) = Save::create_seeded("well", seed);
    let p = place_pump(&mut g);
    for _ in 0..200 {
        g.frame(&Default::default(), 0.05);
    }
    // 工厂按拍推进，存档把它补齐到世界时刻，之后读到的才是盘上那一刻。
    g.save().unwrap();
    let before = g.production_snapshot();
    let water = water_in_tank(&mut g, p);
    assert!(water > 0);
    assert_eq!(before.fields.pumps.len(), 1);
    assert_eq!(before.fields.now_ms, before.now_ms);
    assert!(before.fields.pumps[0].reserve < before.fields.pumps[0].field.reserve);
    let copy_path = dir.0.with_file_name(format!(
        "{}-copy",
        dir.0.file_name().unwrap().to_string_lossy()
    ));
    let _ = std::fs::remove_dir_all(&copy_path);
    std::fs::create_dir_all(&copy_path).unwrap();
    for entry in std::fs::read_dir(&dir.0).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name() == ".mw-lock" {
            continue;
        }
        std::fs::copy(entry.path(), copy_path.join(entry.file_name())).unwrap();
    }
    let copy_dir = Save(copy_path, dir.1);
    let mut resumed = copy_dir.reopen(p);
    assert_eq!(resumed.production_snapshot().fields, before.fields);
    assert_eq!(water_in_tank(&mut resumed, p), water);
    for _ in 0..220 {
        g.frame(&Default::default(), 0.05);
        resumed.frame(&Default::default(), 0.05);
    }
    assert_eq!(
        g.production_snapshot().fields,
        resumed.production_snapshot().fields
    );
    assert_eq!(water_in_tank(&mut g, p), water_in_tank(&mut resumed, p));
    assert_eq!(
        g.production_snapshot().fuel,
        resumed.production_snapshot().fuel
    );
}

#[test]
fn full_inventory_keeps_detached_disk_until_pickup_across_restart() {
    let (dir, mut g) = Save::create("disk");
    let pos = pump_pos(&g);
    place(&mut g, pos, "vault_rack");
    g.frame(&Default::default(), 0.);
    let (items, _) = default_items().unwrap();
    let ore = items.id("copper_ore").unwrap().0;
    let mut disk = disk_for("vault_disk_2").unwrap();
    disk.insert(ore, 321);
    g.vault().unwrap().racks().insert(pos, 3, disk).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    for i in 0..inv.inv.len() {
        inv.inv
            .set(i, Some(ItemStack::new(items.id("iron_pick").unwrap(), 1)));
    }
    let mut s = Survival {
        items: &items,
        inv: &mut inv,
        mode: Mode::Survival,
    };
    g.set_block(pos, AIR);
    g.frame_with(&Default::default(), 0.016, &mut s);
    assert_eq!(g.vault().unwrap().racks().disks_in(pos), 0);
    g.save().unwrap();
    drop(g);
    let mut g = dir.reopen(pos);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        items: &items,
        inv: &mut inv,
        mode: Mode::Survival,
    };
    for _ in 0..4 {
        g.frame_with(&Default::default(), 0.016, &mut s);
    }
    let stacks: Vec<_> = s.inv.inv.slots().iter().flatten().collect();
    assert_eq!(stacks.len(), 1);
    assert_eq!(stack_disk(&items, *stacks[0]).unwrap().count(ore), 321);
}

#[test]
fn survival_can_recover_and_replace_every_kiln_part() {
    use mw_player::{FrameInput, MiningEvent};
    use mw_world::{BlockPos, BlockRegistry};
    let (_dir, mut g) = Save::create("kiln-drops");
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        items: &items,
        inv: &mut inv,
        mode: Mode::Survival,
    };
    g.allow_flight(true);
    assert!(g.set_flying(true));
    let look = FrameInput {
        mouse_delta: glam::Vec2::new(0., 4000.),
        ..Default::default()
    };
    let target = g.frame_with(&look, 0.016, &mut s).target.unwrap().cell;
    let p = BlockPos::new(target.x, target.y, target.z);
    let attack = FrameInput {
        attack_held: true,
        ..Default::default()
    };
    for name in mw_mod_structure::KILN_BLOCKS {
        let id = g.registry().lookup(name).unwrap();
        let item = items.id(name.strip_prefix("base:").unwrap()).unwrap();
        assert_eq!(g.bindings().block_of(item), Some(id));
        assert_eq!(g.bindings().item_of(id), Some(item));
        g.set_block(p, id).unwrap();
        g.frame_with(&Default::default(), 0.016, &mut s);
        for _ in 0..80 {
            let result = g.frame_with(&attack, 0.05, &mut s);
            if let MiningEvent::Break(cell) = result.mining {
                assert_eq!(cell, target);
                break;
            }
        }
        assert_eq!(g.block(p), Some(AIR));
        // 掉落经 `mw-actions` 的挖掘操作直接入包；放不下时才落在地上。
        let on_ground: u32 = g
            .loose_items()
            .filter(|d| d.item == item.0)
            .map(|d| d.count)
            .sum();
        assert_eq!(s.inv.inv.count(item) + on_ground, 1);
        s.inv.inv.remove(item, 1);
    }
}
