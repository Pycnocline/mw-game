//! 生命系统接线：伤害入口、创造免伤、死亡进遗物箱、重生。
#[allow(dead_code)]
mod common;
use common::cfg;
use mw_items::{ItemStack, PlayerInv};
use mw_play::default_items;
use mw_play::{DamageSource, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};
use std::time::{Duration, Instant};

fn settle(g: &mut VoxelGame) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let loaded = |g: &VoxelGame| {
        let p = g.player().body.pos;
        let cell = BlockPos::new(
            p.x.floor() as i32,
            p.y.floor() as i32 - 1,
            p.z.floor() as i32,
        );
        g.block(cell).is_some()
    };
    while Instant::now() < deadline && !(g.player().body.on_ground && !g.teleporting() && loaded(g))
    {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn damage_goes_through_one_entry_and_creative_ignores_it() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let max = g.vitals_view().max_health;
    assert_eq!(g.vitals_view().health, max);
    let hit = g.apply_damage(DamageSource::Turret, 5).unwrap();
    assert_eq!(hit.amount, 5);
    assert_eq!(g.vitals_view().health, max - 5);

    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    assert!(g.apply_damage(DamageSource::Lava, 5).is_none(), "创造免伤");
    assert!(g.apply_damage(DamageSource::Command, 1).is_some());
}

#[test]
fn death_moves_the_inventory_into_a_relic_chest_then_respawn_restores() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let stone = items.id("stone").expect("物品表里有石头");
    *inv.inv.slot_mut(0) = Some(ItemStack::new(stone, 40));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.apply_damage(DamageSource::Command, 999);
    let out = g.frame_with(&FrameInput::default(), 0.016, &mut s);
    let death = out.died.expect("本帧死亡");
    assert!(out.vitals.dead);
    assert_eq!(death.source, DamageSource::Command);
    let relic = death.relic.expect("放了遗物箱");
    let chest = g
        .registry()
        .lookup("base:chest_iron")
        .or_else(|| g.registry().lookup("base:chest"))
        .unwrap();
    assert_eq!(g.block(relic), Some(chest));
    assert!(s.inv.inv.slots().iter().all(Option::is_none), "背包已清空");
    let held = g.chest_at(relic).unwrap().read().unwrap().slots()[0];
    assert_eq!(held.map(|h| (h.item, h.count)), Some((stone, 40)));

    // 死着不能走动，也不会再死一次。
    let walk = FrameInput {
        movement: mw_player::MoveInput {
            forward: 1.0,
            ..Default::default()
        },
        ..FrameInput::default()
    };
    let before = g.player().body.pos;
    assert!(g.frame_with(&walk, 0.2, &mut s).died.is_none());
    let now = g.player().body.pos;
    assert!((now.x - before.x).hypot(now.z - before.z) < 0.05);

    assert!(g.respawn());
    assert!(!g.vitals_view().dead);
    assert_eq!(g.vitals_view().health, g.vitals_view().max_health);
    assert!(!g.respawn(), "没死时重生无效");
}

#[test]
fn falling_into_the_void_kills() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let at = g.player().body.pos;
    // 传送落在方块里时游戏会把人抬出来（最多几百格），取足够深的位置，抬升后仍在虚空线以下。
    g.teleport(glam::Vec3::new(at.x, -4000.0, at.z));
    let mut dead = false;
    for _ in 0..600 {
        dead |= g.frame(&FrameInput::default(), 0.05).vitals.dead;
        if dead {
            break;
        }
        // 传送后要等区块流入，给后台线程时间。
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(dead, "掉出世界应当致死");
}

#[test]
fn a_full_bag_of_distinct_tools_fills_one_relic_and_keeps_the_rest_without_duplication() {
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        7,
        cfg(),
        mw_play::WorldProfile::stable(),
        mw_play::PackConfig::sandbox_only(),
    )
    .unwrap();
    settle(&mut g);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    let n = inv.inv.len();
    assert!(n > 27);
    let tool = ItemStack::new(items.id("wooden_pick").unwrap(), 1);
    for i in 0..n {
        inv.inv.set(
            i,
            Some(items.with_entry(tool, "stamp", Some(vec![i as u8]))),
        );
    }
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.apply_damage(DamageSource::Command, 999);
    let death = g
        .frame_with(&FrameInput::default(), 0.016, &mut s)
        .died
        .unwrap();
    let relic = death.relic.expect("放了遗物箱");
    // 只放一个遗物箱：装满为止，放不下的留在身上（不再接连放第二个箱）。
    assert_eq!(g.chests().len(), 1);
    let chest = g.chest_at(relic).unwrap();
    let capacity = chest.read().unwrap().slots().len();
    let moved = chest.read().unwrap().total() as usize;
    assert_eq!(moved, capacity.min(n), "箱子装满或装下全部");
    let mut seen = vec![];
    let pick = g.items().id("wooden_pick").unwrap();
    for stack in chest.read().unwrap().slots().iter().flatten() {
        assert_eq!((stack.count, stack.item), (1, pick));
        seen.push(g.items().entry(*stack, "stamp").unwrap()[0]);
    }
    for stack in s.inv.inv.slots().iter().flatten() {
        seen.push(items.entry(*stack, "stamp").unwrap()[0]);
    }
    seen.sort_unstable();
    assert_eq!(
        seen,
        (0..n as u8).collect::<Vec<_>>(),
        "箱里加身上，不丢不重"
    );
    assert_eq!(
        s.inv.inv.slots().iter().flatten().count(),
        n - moved,
        "留在身上的恰是放不下的"
    );
}
