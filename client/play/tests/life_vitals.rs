//! 进食、帧率无关的体征推进、摔落伤害与体征饮食存读档的验收。
#[allow(dead_code)]
mod common;
#[allow(dead_code)]
mod life_kit;
use glam::Vec3;
use life_kit::{bag, sandbox, settle, temp_dir};
use mw_items::ItemStack;
use mw_play::{Intensity, Mode, PlayerRecord, Survival};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, AIR};

#[test]
fn eating_consumes_one_and_fills_the_bar_by_the_foods_satiety() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    assert!(g.set_diet(Intensity::Standard, true));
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

#[test]
fn falling_damage_is_the_fixed_formula_of_the_drop_height() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    let cfg = mw_vitals::VitalsConfig::default();
    let max = g.vitals_view().max_health;
    let at = g.player().body.pos;
    let (x, y, z) = (
        at.x.floor() as i32,
        at.y.floor() as i32,
        at.z.floor() as i32,
    );
    // 清出头顶 11 格的空气柱，再从 9.5 格高处落下。
    for dy in 1..=11 {
        g.set_block(BlockPos::new(x, y + dy, z), AIR);
    }
    let apex = at.y + 9.5;
    g.player_mut().teleport(Vec3::new(at.x, apex, at.z));
    for _ in 0..400 {
        g.frame(&FrameInput::default(), 0.016);
        if g.vitals_view().health < max {
            break;
        }
    }
    // 实际落点决定下落高度：超出安全高度的部分向上取整。
    let fall = apex - g.player().body.pos.y;
    assert!(fall > cfg.safe_fall + 1.0, "落下的高度 {fall}");
    let expected = (fall - cfg.safe_fall).ceil() as u32;
    assert_eq!(
        max - g.vitals_view().health,
        expected,
        "从 {fall} 格高处落下"
    );
}

#[test]
fn vitals_and_diet_survive_a_save_and_reload_byte_for_byte() {
    let dir = temp_dir("save");
    let (vitals, diet) = {
        let mut g = sandbox(Some(dir.clone()), 7);
        assert!(g.set_diet(Intensity::Standard, true));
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
