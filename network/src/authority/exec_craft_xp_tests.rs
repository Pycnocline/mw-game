//! 首次合成里程碑历练原子合并回归测试：确认回执修订与玩家表修订一致，后续带 `expect_rev` 命令不误判 `Stale`。

use super::command::AuthorityCommand;
use super::state::AuthorityState;
use super::terrain::TerrainModule;
use mw_items::ItemStack;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::{OpId, PlayerId};
use mw_world::{ChunkPos, NameTable};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

#[test]
fn first_craft_xp_keeps_receipt_revision_aligned_for_chained_inv() {
    let names = NameTable::from_names(vec!["base:air".into()]);
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(names.clone(), BTreeMap::new()));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        Arc::new(names),
        Arc::new(NameTable::from_names(Vec::new())),
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    let dir = tempfile::tempdir().unwrap();
    st.save_dir = dir.path().to_path_buf();
    let player = PlayerId(9);
    let ticket = [0x99u8; 32];
    st.grants
        .grant(
            super::grants::hash_ticket(&ticket),
            player,
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    st.players.admit(player, None, [0.5, 64.0, 0.5], 0);
    st.ensure_player(player, &ticket, 0).unwrap();

    // 在 3×3 合成格摆出 wooden_pick（3 plank + 2 stick）。
    let reg = st.players.reg.clone();
    let plank = ItemStack::new(reg.id("plank").unwrap(), 1);
    let stick = ItemStack::new(reg.id("stick").unwrap(), 1);
    let mut core = st.players.core(player).unwrap().clone();
    for slot in [0, 1, 2] {
        core.survival.grid.set(slot, Some(plank));
    }
    for slot in [4, 7] {
        core.survival.grid.set(slot, Some(stick));
    }
    st.players.state.insert(player.0, core, 0);

    let scope = crate::dimension::DimScope::main();
    let craft = AuthorityCommand::Craft { dim: 3, mode: 0 };
    let r_craft = super::exec::execute_command(
        &mut st,
        &ticket,
        OpId(1),
        &scope,
        &craft.encode().unwrap(),
        &craft,
        ChunkPos::new(0, 0, 0),
    )
    .unwrap();
    assert!(st.players.core(player).unwrap().progress.xp > 0);
    assert_eq!(r_craft.revision, st.players.rev(player));

    // 用回执修订立即链式发送 Inv 命令，不得被判 Stale。
    let inv = AuthorityCommand::Inv {
        kind: 3,
        slot: 1,
        slot2: 0,
        button: 0,
        expect_rev: r_craft.revision,
    };
    let r_inv = super::exec::execute_command(
        &mut st,
        &ticket,
        OpId(2),
        &scope,
        &inv.encode().unwrap(),
        &inv,
        ChunkPos::new(0, 0, 0),
    )
    .unwrap();
    assert_eq!(r_inv.revision, st.players.rev(player));
}
