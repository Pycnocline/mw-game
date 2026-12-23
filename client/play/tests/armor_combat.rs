//! 单机护甲战斗集成测试：减伤、属性快照、耐久损耗与损毁、穿透来源、无敌帧与爆炸击退抗性。

#[allow(dead_code)]
mod common;
#[allow(dead_code)]
mod life_kit;

use life_kit::{sandbox, settle};
use mw_items::{ItemStack, PlayerInv};
use mw_play::{DamageSource, Mode, Survival};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};

fn armor_bag() -> (mw_items::ItemRegistry, PlayerInv) {
    let (items, _) = mw_play::default_items().unwrap();
    let inv = PlayerInv::new();
    (items, inv)
}

fn equip_set(items: &mw_items::ItemRegistry, inv: &mut PlayerInv, prefix: &str) {
    let parts = ["helmet", "chestplate", "leggings", "boots"];
    for (slot, part) in parts.iter().enumerate() {
        let key = format!("{prefix}_{part}");
        let id = items.id(&key).unwrap_or_else(|| panic!("missing {key}"));
        inv.armor.set(slot, Some(ItemStack::new(id, 1)));
    }
}

#[test]
fn heavy_iron_armor_reduces_damage_exposes_stats_and_wears_durability() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    let (items, mut inv) = armor_bag();
    equip_set(&items, &mut inv, "heavy_iron");
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };

    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    let view = g.vitals_view();
    assert_eq!(view.armor, 20);
    assert_eq!(view.armor_toughness, 8);
    assert_eq!(view.knockback_resistance_permille, 600);

    let full = view.health;
    let raw = 10u32;
    let expected_taken = s.inv.armor_stats(s.items).reduce_damage(raw);
    assert!(expected_taken < raw, "重铁全套应显著减伤: {expected_taken}");

    let hit = g.apply_damage(DamageSource::Mob(1), raw);
    assert!(hit.is_some());
    assert_eq!(g.vitals_view().health, full - expected_taken);

    // 同一帧（无敌时间内）再挨打：被吞掉，不额外排入磨损。
    assert!(g.apply_damage(DamageSource::Mob(1), raw).is_none());

    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    let expected_wear = mw_items::ArmorStats::durability_wear(raw);
    for slot in 0..4 {
        let st = s.inv.armor.get(slot).expect("护甲仍在槽内");
        let (rem, max) = s.items.armor_durability(st).unwrap();
        assert_eq!(max - rem, expected_wear, "槽位 {slot} 应只损耗一次");
    }
}

#[test]
fn bypass_damage_sources_skip_armor_and_cause_no_wear() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    let (items, mut inv) = armor_bag();
    equip_set(&items, &mut inv, "heavy_iron");
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.frame_with(&FrameInput::default(), 0.016, &mut s);

    let full = g.vitals_view().health;
    assert!(g.apply_damage(DamageSource::Fall, 6).is_some());
    assert_eq!(g.vitals_view().health, full - 6);
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    for slot in 0..4 {
        let st = s.inv.armor.get(slot).unwrap();
        assert_eq!(s.items.armor_wear(st), 0, "坠落穿透护甲不应磨损");
    }

    // 等待无敌时间过去后测试 Command 穿透。
    for _ in 0..40 {
        g.frame_with(&FrameInput::default(), 0.02, &mut s);
    }
    let before_cmd = g.vitals_view().health;
    assert!(g.apply_damage(DamageSource::Command, 4).is_some());
    assert_eq!(g.vitals_view().health, before_cmd - 4);
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    for slot in 0..4 {
        let st = s.inv.armor.get(slot).unwrap();
        assert_eq!(s.items.armor_wear(st), 0, "命令穿透护甲不应磨损");
    }
}

#[test]
fn armor_breaks_when_wear_reaches_max_and_refreshes_vitals_view() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    let (items, mut inv) = armor_bag();
    let helm = items.id("fiber_helmet").unwrap();
    let max_dur = items.get(helm).armor.unwrap().max_durability;
    let worn = items
        .damage_armor(ItemStack::new(helm, 1), max_dur - 1)
        .unwrap();
    inv.armor.set(0, Some(worn));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    assert_eq!(g.vitals_view().armor, 1);

    assert!(g.apply_damage(DamageSource::Mob(2), 4).is_some());
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    assert!(s.inv.armor.get(0).is_none(), "耐久归零后头盔应碎裂");
    assert_eq!(g.vitals_view().armor, 0, "碎裂后护甲快照应归零");
}

#[test]
fn knockback_resistance_scales_explosion_shove_velocity() {
    fn peak_speed(armored: bool) -> f32 {
        let mut g = sandbox(None, 7);
        settle(&mut g);
        let (items, mut inv) = armor_bag();
        if armored {
            equip_set(&items, &mut inv, "heavy_iron");
        }
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        let feet = g.player().body.pos.floor().as_ivec3();
        let charge = BlockPos::new(feet.x + 2, feet.y, feet.z);
        let tnt = g.registry().lookup("base:tnt").unwrap();
        g.set_block(charge, tnt);
        g.ignite_charges(&[[charge.x, charge.y, charge.z]], 50);
        let mut peak = 0.0f32;
        for _ in 0..80 {
            g.frame_with(&FrameInput::default(), 0.016, &mut s);
            peak = peak.max(g.player().body.vel.length());
            if !g.blast_active() && peak > 0.0 {
                break;
            }
        }
        peak
    }

    let bare = peak_speed(false);
    let clad = peak_speed(true);
    assert!(bare > 1.0, "无甲爆炸应产生明显击退速度: {bare}");
    assert!(
        clad < bare * 0.65,
        "重铁全套（60% 击退抗性）应大幅减弱击退: bare={bare}, clad={clad}"
    );
}
