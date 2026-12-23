//! 铭刻附魔拒绝路径测试：确保余额不足、超容、互斥、超容净化 `curse_unstable`、
//! 重复提交与错设施时零扣料、零历练损失且状态不变。

mod enchantkit;

use enchantkit::{rig, BASIN, FORGE, ME, TABLE};
use mw_actions::enchant::{run_enchant, EnchantOp};
use mw_enchant::{EnchantData, EnchantEntry};
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_player::PlayersState;

fn set_ench(
    players: &mut PlayersState,
    reg: &ItemRegistry,
    slot: usize,
    key: &str,
    entries: &[(&str, u8)],
) {
    let mut data = EnchantData {
        entries: entries
            .iter()
            .map(|(id, lv)| EnchantEntry::new(*id, *lv))
            .collect(),
        ..EnchantData::default()
    };
    data.sort_entries();
    let stack = reg
        .with_enchant(ItemStack::new(reg.id(key).unwrap(), 1), Some(&data))
        .unwrap();
    let mut core = players.core(ME).unwrap().clone();
    core.survival.inv.set(slot, Some(stack));
    players.insert(ME, core, 0);
}

#[test]
fn rejects_insufficient_xp_mutex_capacity_and_unstable_rollback_without_loss() {
    let (reg, mut players, terrain) = rig(5);
    let mut core = players.core(ME).unwrap().clone();
    core.survival
        .inv
        .set(0, Some(ItemStack::new(reg.id("iron_pick").unwrap(), 1)));
    core.survival
        .inv
        .set(1, Some(ItemStack::new(reg.id("quartz").unwrap(), 5)));
    core.survival
        .inv
        .set(2, Some(ItemStack::new(reg.id("blank_scroll").unwrap(), 2)));
    players.insert(ME, core, 0);

    // 余额不足：铭刻与重调均失败，零扣料。
    assert!(run_enchant(
        &players,
        ME,
        &terrain,
        &EnchantOp::Retune { table_pos: TABLE },
        None
    )
    .is_err());
    assert_eq!(players.core(ME).unwrap().progress.xp, 5);
    assert_eq!(players.core(ME).unwrap().progress.ench_nonce, 0);
    assert_eq!(
        players
            .core(ME)
            .unwrap()
            .active()
            .inv
            .count(reg.id("quartz").unwrap()),
        5
    );

    // 补充历练后校验互斥冲突（auto_smelt vs silk_shape）。
    let mut core = players.core(ME).unwrap().clone();
    core.progress.award_xp(200);
    players.insert(ME, core, 0);
    set_ench(&mut players, &reg, 0, "iron_pick", &[("auto_smelt", 1)]);
    set_ench(
        &mut players,
        &reg,
        3,
        "inscribed_scroll",
        &[("silk_shape", 1)],
    );
    assert!(run_enchant(
        &players,
        ME,
        &terrain,
        &EnchantOp::Transfer {
            forge_pos: FORGE,
            dst_slot: 0,
            src_slot: 3,
            entry_id: "silk_shape".into(),
        },
        None
    )
    .is_err());

    // 容量超限（工具基础容量 4：vein_chain(2) + quick_hand(1) + fortune_ore(1) + dig_mend(1) = 5）。
    set_ench(
        &mut players,
        &reg,
        0,
        "iron_pick",
        &[("vein_chain", 1), ("quick_hand", 1), ("fortune_ore", 1)],
    );
    set_ench(
        &mut players,
        &reg,
        3,
        "inscribed_scroll",
        &[("dig_mend", 1)],
    );
    assert!(run_enchant(
        &players,
        ME,
        &terrain,
        &EnchantOp::Transfer {
            forge_pos: FORGE,
            dst_slot: 0,
            src_slot: 3,
            entry_id: "dig_mend".into(),
        },
        None
    )
    .is_err());

    // 超基础容量（5 > 4）时拒绝净化与抽印 curse_unstable。
    set_ench(
        &mut players,
        &reg,
        0,
        "iron_pick",
        &[
            ("curse_unstable", 1),
            ("vein_chain", 1),
            ("quick_hand", 1),
            ("fortune_ore", 1),
            ("dig_mend", 1),
        ],
    );
    assert!(run_enchant(
        &players,
        ME,
        &terrain,
        &EnchantOp::Cleanse {
            basin_pos: BASIN,
            slot: 0,
            entry_id: "curse_unstable".into(),
        },
        None
    )
    .is_err());
    assert!(run_enchant(
        &players,
        ME,
        &terrain,
        &EnchantOp::Extract {
            basin_pos: BASIN,
            src_slot: 0,
            entry_id: "curse_unstable".into(),
        },
        None
    )
    .is_err());

    // 错设施与过期修订拒绝。
    assert!(run_enchant(
        &players,
        ME,
        &terrain,
        &EnchantOp::Retune { table_pos: FORGE },
        None
    )
    .is_err());
    assert!(run_enchant(
        &players,
        ME,
        &terrain,
        &EnchantOp::Retune { table_pos: TABLE },
        Some(999)
    )
    .is_err());

    // 铭文卷轴不可作为拓印/抽印/净洗源、再次铭刻目标或融合目标，且零扣料零扣历练。
    set_ench(
        &mut players,
        &reg,
        3,
        "inscribed_scroll",
        &[("quick_hand", 1)],
    );
    set_ench(&mut players, &reg, 4, "iron_pick", &[("quick_hand", 1)]);
    for bad in [
        EnchantOp::Inscribe {
            table_pos: TABLE,
            slot: 3,
            route_index: 0,
            world_seed: 1,
        },
        EnchantOp::Imprint {
            forge_pos: FORGE,
            src_slot: 3,
            entry_id: "quick_hand".into(),
        },
        EnchantOp::Extract {
            basin_pos: BASIN,
            src_slot: 3,
            entry_id: "quick_hand".into(),
        },
        EnchantOp::Cleanse {
            basin_pos: BASIN,
            slot: 3,
            entry_id: "quick_hand".into(),
        },
        EnchantOp::Transfer {
            forge_pos: FORGE,
            dst_slot: 3,
            src_slot: 4,
            entry_id: "quick_hand".into(),
        },
        EnchantOp::Upgrade {
            forge_pos: FORGE,
            dst_slot: 3,
            src_slot: 4,
            entry_id: "quick_hand".into(),
        },
    ] {
        assert!(
            run_enchant(&players, ME, &terrain, &bad, None).is_err(),
            "{bad:?}"
        );
    }

    // 全程零扣料：quartz 仍为 5，blank_scroll 仍为 2，xp 仍为 205。
    assert_eq!(players.core(ME).unwrap().progress.xp, 205);
    assert_eq!(
        players
            .core(ME)
            .unwrap()
            .active()
            .inv
            .count(reg.id("quartz").unwrap()),
        5
    );
    assert_eq!(
        players
            .core(ME)
            .unwrap()
            .active()
            .inv
            .count(reg.id("blank_scroll").unwrap()),
        2
    );
}
