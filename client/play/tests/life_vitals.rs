//! 进食、帧率无关的体征推进、摔落伤害与体征饮食存读档的验收。
#[allow(dead_code)]
mod common;
#[allow(dead_code)]
mod life_kit;
use glam::Vec3;
use life_kit::{bag, sandbox, settle, temp_dir};
use mw_items::ItemStack;
use mw_play::{DamageSource, Mode, PlayerRecord, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_world::{BlockPos, BlockRegistry, AIR};

#[test]
fn eating_consumes_one_and_fills_the_bar_by_the_foods_satiety() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    assert_eq!(g.diet(), mw_play::Intensity::Standard);
    g.restore_hunger("standard 3");
    let (items, mut inv) = bag();
    let berry = items.id("berry").unwrap();
    let satiety = items.get(berry).food.as_ref().unwrap().satiety;
    assert!(satiety > 0);
    inv.inv.set(0, Some(ItemStack::new(berry, 5)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let hold = FrameInput {
        use_held: true,
        ..FrameInput::default()
    };
    for _ in 0..40 {
        g.frame_with(&hold, 0.05, &mut s);
    }
    assert_eq!(s.inv.inv.count(berry), 4, "吃完一件，只扣一件");
    let bar = g.hunger_view().bar;
    assert!(bar > 3, "饱腹增加");
    assert!(bar <= g.hunger_view().max);
}

/// 在水里闷头 `total_ms` 毫秒，按 `frame_ms` 一帧推进，返回 (生命, 氧气)。
fn drown(frame_ms: u32, total_ms: u32) -> (u32, u32) {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    let step = frame_ms as f32 / 1000.0;
    let mut left = total_ms;
    // 把玩家放进一池水里难以稳定复现，改用同样按时间计伤的窒息：头埋进实心方块。
    let feet = g.player().body.pos;
    let head = BlockPos::new(
        feet.x.floor() as i32,
        feet.y.floor() as i32 + 1,
        feet.z.floor() as i32,
    );
    let stone = g.registry().lookup("base:stone").unwrap();
    while left > 0 {
        g.set_block(head, stone);
        g.frame(&FrameInput::default(), step);
        left = left.saturating_sub(frame_ms);
    }
    let v = g.vitals_view();
    (v.health, v.air_ms)
}

#[test]
fn suffocation_damage_does_not_depend_on_the_frame_rate() {
    // 同样的 4 秒游戏时间，30、60、120 帧每秒得到同样的体征。
    let a = drown(32, 4000);
    let b = drown(16, 4000);
    let c = drown(8, 4000);
    assert!(a.0 < 20, "头埋在方块里会受伤：{a:?}");
    assert_eq!(a, b);
    assert_eq!(b, c);
}

/// 把人传送到 `at` 的水平位置、`y` 高度处。
fn drop_to(g: &mut VoxelGame, at: Vec3, y: f32) {
    g.player_mut().teleport(Vec3::new(at.x, y, at.z).as_dvec3());
}

fn cell(p: Vec3) -> (i32, i32, i32) {
    (p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)
}

fn clear_col(g: &mut VoxelGame, x: i32, z: i32, lo: i32, hi: i32) {
    let stone = g.registry().lookup("base:stone").unwrap();
    g.set_block(BlockPos::new(x, lo - 1, z), stone);
    for y in lo..=hi {
        g.set_block(BlockPos::new(x, y, z), AIR);
    }
}

/// 推进生存帧直到经历离地、实际落地，再跑 10 帧确认不补扣；返回 `(落地 y, 损失生命)`。
fn settle_fall(g: &mut VoxelGame, s: &mut Survival<'_>, fwd: bool) -> (f32, u32) {
    let before = g.vitals_view().health;
    let move_in = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    };
    let (mut air, mut landed) = (false, false);
    for _ in 0..400 {
        let inp = if fwd && !air {
            &move_in
        } else {
            &FrameInput::default()
        };
        g.frame_with(inp, 0.016, s);
        if !g.player().body.on_ground {
            air = true;
        } else if air {
            landed = true;
            break;
        }
    }
    assert!(air && landed, "应经历离地并实际落地");
    let to_y = g.player().body.pos.y as f32;
    for _ in 0..10 {
        g.frame_with(&FrameInput::default(), 0.016, s);
    }
    (to_y, before - g.vitals_view().health)
}

#[test]
fn falling_damage_is_the_fixed_formula_of_the_drop_height() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    let cfg = mw_vitals::VitalsConfig::default();
    let max = g.vitals_view().max_health;
    let (items, mut inv) = bag();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let at = g.player().body.pos.as_vec3();
    let (x, y, z) = cell(at);
    // 清出头顶 11 格的空气柱，再从 9.5 格高处落下。
    clear_col(&mut g, x, z, y + 1, y + 11);
    let apex = at.y + 9.5;
    drop_to(&mut g, at, apex);
    let (to_y, loss) = settle_fall(&mut g, &mut s, false);
    let fall = apex - to_y;
    assert!(fall > cfg.safe_fall + 1.0, "落下的高度 {fall}");
    assert_eq!(loss, (fall - cfg.safe_fall).ceil() as u32);
    assert_eq!(max - g.vitals_view().health, loss);
}

#[test]
fn vitals_and_diet_survive_a_save_and_reload_byte_for_byte() {
    let dir = temp_dir("save");
    let (vitals, diet) = {
        let mut g = sandbox(Some(dir.clone()), 7);
        assert_eq!(g.diet(), mw_play::Intensity::Standard);
        g.restore_hunger("standard 7");
        g.restore_vitals("13 4000");
        assert_eq!(g.vitals_text(), "13 4000");
        assert_eq!(g.hunger_text(), "standard 7");
        let record = PlayerRecord {
            player: None,
            vitals: Some(g.vitals_text()),
            diet: Some(g.hunger_text()),
        };
        g.stage_player_record(&record);
        g.save().unwrap();
        (g.vitals_text(), g.hunger_text())
    };
    let mut g = sandbox(Some(dir.clone()), 8);
    let loaded = g.player_record().record.clone();
    assert_eq!(loaded.vitals.as_deref(), Some(vitals.as_str()));
    assert_eq!(loaded.diet.as_deref(), Some(diet.as_str()));
    g.restore_vitals(loaded.vitals.as_deref().unwrap());
    g.restore_hunger(loaded.diet.as_deref().unwrap());
    assert_eq!(g.vitals_view().health, 13);
    assert_eq!(g.vitals_view().air_ms, 4000);
    assert_eq!((g.vitals_text(), g.hunger_text()), (vitals, diet));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn flight_permission_controls_fall_damage_and_keeps_other_rules() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    let cfg = mw_vitals::VitalsConfig::default();
    let max = g.vitals_view().max_health;
    let (items, mut inv) = bag();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let at = g.player().body.pos.as_vec3();
    let (x, y, z) = cell(at);
    let stone = g.registry().lookup("base:stone").unwrap();
    for dz in 0..=2 {
        clear_col(&mut g, x, z - dz, y, y + 12);
    }
    let apex = y as f32 + 9.5;
    let formula = |f: f32, t: f32| {
        assert!(f - t > cfg.safe_fall + 1.0, "下落高度 {}", f - t);
        (f - t - cfg.safe_fall).ceil() as u32
    };
    // 无权限对照组。
    drop_to(&mut g, at, apex);
    let (to_y, plain) = settle_fall(&mut g, &mut s, false);
    assert_eq!(plain, formula(apex, to_y));
    // 有权限 + 空中 /fly off：落地无伤，后续帧不补扣。
    g.heal(max);
    g.allow_flight(true);
    assert!(g.set_flying(true));
    drop_to(&mut g, at, apex);
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    assert!(g.flying() && !g.player().body.on_ground);
    assert!(g.set_flying(false) && g.player().body.can_fly && !g.flying());
    let (to_y, loss) = settle_fall(&mut g, &mut s, false);
    assert!(apex - to_y > cfg.safe_fall + 1.0 && loss == 0 && g.vitals_view().health == max);
    // 有权限 + 从未起飞直接走下高台：落地无伤。
    g.set_block(BlockPos::new(x, y + 9, z), stone);
    let ledge = Vec3::new(x as f32 + 0.5, y as f32 + 10.0, z as f32 + 0.5);
    g.player_mut().teleport(ledge.as_dvec3());
    g.player_mut().look.yaw = 0.0;
    for _ in 0..10 {
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
    }
    assert!(g.player().body.on_ground && !g.flying());
    let ledge_y = g.player().body.pos.y as f32;
    let (to_y, loss) = settle_fall(&mut g, &mut s, true);
    assert!(!g.flying() && ledge_y - to_y > cfg.safe_fall + 1.0 && loss == 0);
    // 地面撤销权限后再次跌落：恢复原伤害。
    g.set_block(BlockPos::new(x, y + 9, z), AIR);
    g.allow_flight(false);
    drop_to(&mut g, at, apex);
    let (to_y, revoked) = settle_fall(&mut g, &mut s, false);
    assert_eq!(revoked, formula(apex, to_y));
    assert_eq!(revoked, plain);
    // 有权限时无受击保护、战斗/熔岩伤害与弹跳垫照常。
    g.heal(max);
    g.allow_flight(true);
    drop_to(&mut g, at, apex);
    assert_eq!(settle_fall(&mut g, &mut s, false).1, 0);
    assert!(g.apply_damage(DamageSource::Turret, 2).is_some());
    assert_eq!(g.vitals_view().health, max - 2);
    let lava = g.registry().lookup("base:lava").unwrap();
    g.set_block(BlockPos::new(x, y, z), lava);
    for _ in 0..30 {
        g.frame_with(&FrameInput::default(), 0.05, &mut s);
    }
    assert!(g.vitals_view().health < max - 2, "熔岩仍应扣血");
    let pad = g.registry().lookup("base:bounce_pad").unwrap();
    g.set_block(BlockPos::new(x, y, z), pad);
    drop_to(&mut g, at, y as f32 + 10.5);
    let mut bounced = false;
    for _ in 0..200 {
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        if g.player().body.vel.y > 0.0 {
            bounced = true;
            break;
        }
    }
    assert!(bounced, "有飞行权限时弹跳垫仍应弹起玩家");
}

#[test]
fn flight_permission_skips_lethal_fall_and_preserves_shield() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    let cfg = mw_vitals::VitalsConfig::default();
    let max = g.vitals_view().max_health;
    let (items, mut inv) = bag();
    #[cfg(feature = "factory")]
    {
        let charm = items.id("charm_shield").expect("护符已登记");
        inv.cursor.0 = Some(ItemStack::new(charm, 1));
        inv.click_trinket(&items, 5);
        assert!(inv.loadout(&items).shielded());
    }
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let at = g.player().body.pos.as_vec3();
    let (x, y, z) = cell(at);
    clear_col(&mut g, x, z, y, y + 28);
    let lethal = y as f32 + 26.0;
    g.allow_flight(true);
    drop_to(&mut g, at, lethal);
    let (to_y, loss) = settle_fall(&mut g, &mut s, false);
    assert!(mw_vitals::fall_damage(&cfg, lethal - to_y) >= max);
    assert!(loss == 0 && g.vitals_view().health == max && !g.vitals_view().dead);
    #[cfg(feature = "factory")]
    {
        assert!(g.apply_damage(DamageSource::Turret, 15).is_none());
        assert_eq!(g.vitals_view().health, max);
        assert!(g.apply_damage(DamageSource::Turret, 8).is_some());
        assert_eq!(g.vitals_view().health, max - 3);
    }
}
