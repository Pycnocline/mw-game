//! G3 验收：`/time set day` 不影响 305s 时的模拟时钟/熔炉/工场，
//! `/gamemode creative` 与 `/gamemode survival` 背包隔离且创造模式无伤无饥饿。

use super::tests::{rig, say};
use crate::survival::Mode;
use mw_play::{DamageSource, FurnaceStack, Intensity, FURNACE_FUEL_SLOT};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};

fn advance_to_ms(game: &mut mw_play::VoxelGame, target_ms: u64) {
    while game.base_snapshot().now_ms < target_ms {
        let left = target_ms - game.base_snapshot().now_ms;
        let dt = if left >= 500 {
            0.5
        } else if left >= 100 {
            0.1
        } else {
            0.001
        };
        game.frame(&FrameInput::default(), dt);
    }
}

#[test]
fn time_set_day_at_305s_keeps_simulation_and_furnace_unchanged() {
    let (mut o, mut g, mut u) = rig();
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let f = g.player().body.pos;
    let at = BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    );
    let stone = g.registry().lookup("base:stone").unwrap();
    let furnace_block = g.registry().lookup("base:furnace").unwrap();
    g.set_block(at.offset([0, -1, 0]), stone);
    g.set_block(at, furnace_block);
    let ore = g.items().id("copper_ore").unwrap().0;
    let coal = g.items().id("coal").unwrap().0;
    // 在 291s 装料，305s 时刚好烧了 14s（4 锭完成、第 5 锭 2000/3000ms、燃料余 18000ms）。
    advance_to_ms(&mut g, 291_000);
    let furnace = g.furnace_at(at).unwrap();
    {
        let mut guard = furnace.write().unwrap();
        guard.set_slot(
            0,
            Some(FurnaceStack {
                item: ore,
                count: 64,
            }),
            64,
        );
        guard.set_slot(
            FURNACE_FUEL_SLOT,
            Some(FurnaceStack {
                item: coal,
                count: 4,
            }),
            64,
        );
    }
    advance_to_ms(&mut g, 305_000);
    let now_before = g.base_snapshot().now_ms;
    let furnace_before = furnace.read().unwrap().clone();
    #[cfg(feature = "factory")]
    let prod_before = g.production_snapshot();
    assert_eq!(now_before, 305_000);
    assert_eq!(
        (furnace_before.progress_ms, furnace_before.fuel_left_ms),
        (2_000, 18_000)
    );
    assert_eq!(furnace_before.output.map(|s| s.count), Some(4));
    say(&mut o, &mut g, &mut u, "/cheats on");
    say(&mut o, &mut g, &mut u, "/time set day");
    assert_eq!(g.base_snapshot().now_ms, now_before);
    assert_eq!(*furnace.read().unwrap(), furnace_before);
    #[cfg(feature = "factory")]
    assert_eq!(g.production_snapshot(), prod_before);
}

#[test]
fn gamemode_separates_inventories_and_protects_creative_mode() {
    let (mut o, mut g, mut u) = rig();
    say(&mut o, &mut g, &mut u, "/cheats on");
    say(&mut o, &mut g, &mut u, "/give stone 7");
    let stone_id = g.items().id("stone").unwrap();
    assert_eq!(u.player.inv.count(stone_id), 7);
    assert!(g.set_diet(Intensity::Standard, true));
    g.restore_hunger("standard 3");

    say(&mut o, &mut g, &mut u, "/gamemode creative");
    assert_eq!(u.mode(), Mode::Creative);
    assert_eq!(u.player.inv.count(stone_id), 0, "切到创造应切换到独立背包");
    say(&mut o, &mut g, &mut u, "/clear");
    u.with_survival(|s| {
        g.frame_with(&FrameInput::default(), 0.016, s);
    });
    assert!(g.apply_damage(DamageSource::Fall, 50).is_none());
    assert_eq!(g.vitals_view().health, g.vitals_view().max_health);
    assert_eq!(g.hunger_view().bar, g.hunger_view().max);

    say(&mut o, &mut g, &mut u, "/cheats off");
    say(&mut o, &mut g, &mut u, "/gamemode survival");
    assert_eq!(u.mode(), Mode::Survival);
    assert_eq!(u.player.inv.count(stone_id), 7, "切回生存应恢复生存背包");
    assert!(!g.player().body.can_fly);
    assert!(say(&mut o, &mut g, &mut u, "/gamemode creative").contains("/cheats on"));
}
