//! 铭刻附魔权威命令编解码、幂等重复提交与单机/服务端逐位一致测试。

use super::command::AuthorityCommand;
use super::command_enchant::EnchantCmd;
use super::state::AuthorityState;
use super::terrain::{TerrainModule, TERRAIN_ID};
use mw_actions::enchant::{preview_at, run_enchant, EnchantOp};
use mw_items::ItemStack;
use mw_mod_player::{PlayerCore, PlayersState, Pose};
use mw_mod_terrain::{BlockPos, BreakSpec, TerrainRead};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn sample_cmds() -> Vec<AuthorityCommand> {
    vec![
        AuthorityCommand::Enchant(EnchantCmd::Inscribe {
            table_pos: [1, 64, -2],
            slot: 3,
            route_index: 1,
        }),
        AuthorityCommand::Enchant(EnchantCmd::Retune {
            table_pos: [4, 65, 5],
        }),
        AuthorityCommand::Enchant(EnchantCmd::Transfer {
            forge_pos: [2, 64, 0],
            dst_slot: 0,
            src_slot: 1,
            entry_id: "quick_hand".into(),
        }),
        AuthorityCommand::Enchant(EnchantCmd::Upgrade {
            forge_pos: [2, 64, 0],
            dst_slot: 0,
            src_slot: 1,
            entry_id: "fortune_ore".into(),
        }),
        AuthorityCommand::Enchant(EnchantCmd::Imprint {
            forge_pos: [2, 64, 0],
            src_slot: 0,
            entry_id: "vein_chain".into(),
        }),
        AuthorityCommand::Enchant(EnchantCmd::Cleanse {
            basin_pos: [4, 64, 0],
            slot: 0,
            entry_id: "curse_unstable".into(),
        }),
        AuthorityCommand::Enchant(EnchantCmd::Extract {
            basin_pos: [4, 64, 0],
            src_slot: 0,
            entry_id: "silk_shape".into(),
        }),
    ]
}

#[test]
fn enchant_commands_round_trip_and_reject_malformed() {
    for cmd in sample_cmds() {
        let bytes = cmd.encode().unwrap();
        assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), cmd);
        assert!(AuthorityCommand::decode(&[&bytes[..], &[0]].concat()).is_err());
        assert!(AuthorityCommand::decode(&bytes[..bytes.len() - 1]).is_err());
        assert_eq!(cmd.grant_chunk(), Some(cmd.chunk_pos()));
    }
    // 非法路线/子类型与空词条名被拒绝。
    let bad_kind = [29u8, 99, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    assert!(AuthorityCommand::decode(&bad_kind).is_err());
    let empty_id = AuthorityCommand::Enchant(EnchantCmd::Cleanse {
        basin_pos: [0; 3],
        slot: 0,
        entry_id: String::new(),
    });
    assert!(empty_id.encode().is_err());
}

struct MirrorTerrain {
    table: Arc<super::block_table::BlockTable>,
    cells: BTreeMap<BlockPos, BlockId>,
}

impl TerrainRead for MirrorTerrain {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.cells.get(&pos).copied().or(Some(BlockId(0)))
    }
    fn chunk_rev(&self, _chunk: [i32; 3]) -> Option<u64> {
        Some(0)
    }
    fn break_spec(&self, block: BlockId) -> Option<BreakSpec> {
        self.table.spec(block)
    }
    fn solid(&self, pos: BlockPos) -> bool {
        self.cells.contains_key(&pos)
    }
    fn block_id(&self, name: &str) -> Option<BlockId> {
        self.table.id(name)
    }
}

#[test]
fn server_and_shared_singleplayer_path_match_bit_for_bit_and_reject_duplicates() {
    let names = NameTable::from_names(vec![
        "base:air".into(),
        mw_sandbox::enchant::INSCRIPTION_TABLE.into(),
        mw_sandbox::enchant::ARCHIVE_SHELF.into(),
    ]);
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(1, 0, 1), BlockId(1)); // [1, 64, 1]
    chunk.set(LocalPos::new(3, 0, 1), BlockId(2)); // [3, 64, 1]
    let chunk_pos = ChunkPos::new(0, 4, 0);
    let mut chunks = BTreeMap::new();
    chunks.insert(chunk_pos, chunk);

    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(names.clone(), chunks));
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
    st.world_seed = 987_654_321;

    let player = PlayerId(7);
    let ticket = [0x42u8; 32];
    st.grants
        .grant(super::grants::hash_ticket(&ticket), player, 1, chunk_pos)
        .unwrap();
    st.players.admit(player, None, [1.5, 64.0, 1.5], 0);
    st.ensure_player(player, &ticket, 0).unwrap();

    // 初始化一致的玩家背包、位姿与历练。
    let reg = st.players.reg.clone();
    let mut core = PlayerCore::new(Pose {
        pos: [1.5, 64.0, 1.5],
        yaw: 0.0,
        pitch: 0.0,
    });
    core.survival
        .inv
        .set(0, Some(ItemStack::new(reg.id("iron_pick").unwrap(), 1)));
    core.survival
        .inv
        .set(1, Some(ItemStack::new(reg.id("fiber").unwrap(), 16)));
    core.survival
        .inv
        .set(2, Some(ItemStack::new(reg.id("quartz").unwrap(), 16)));
    core.survival
        .inv
        .set(3, Some(ItemStack::new(reg.id("coal").unwrap(), 16)));
    core.survival
        .inv
        .set(4, Some(ItemStack::new(reg.id("copper_ingot").unwrap(), 16)));
    core.progress.award_xp(200);
    st.players.state.insert(player.0, core.clone(), 0);

    // 单机共用路径参照结果。
    let mut local_players = PlayersState::new(reg.clone());
    local_players.insert(player.0, core, 0);
    let mut mirror_cells = BTreeMap::new();
    mirror_cells.insert([1, 64, 1], BlockId(1));
    mirror_cells.insert([3, 64, 1], BlockId(2));
    let mirror = MirrorTerrain {
        table: st.block_table.clone(),
        cells: mirror_cells,
    };
    let (sp_res, sp_offers) = preview_at(
        &local_players,
        player.0,
        &mirror,
        [1, 64, 1],
        0,
        st.world_seed,
    )
    .unwrap();
    let sp_out = run_enchant(
        &local_players,
        player.0,
        &mirror,
        &EnchantOp::Inscribe {
            table_pos: [1, 64, 1],
            slot: 0,
            route_index: 0,
            world_seed: st.world_seed,
        },
        None,
    )
    .unwrap();
    mw_mod_player::commit(&mut local_players, sp_out.stage, 1);
    assert_eq!(sp_res.total_power, 3);
    assert!(!sp_offers.is_empty());

    // 服务端经完整 execute_command（含会话幂等去重）执行同一条铭刻命令。
    let cmd = AuthorityCommand::Enchant(EnchantCmd::Inscribe {
        table_pos: [1, 64, 1],
        slot: 0,
        route_index: 0,
    });
    let raw = cmd.encode().unwrap();
    let scope = crate::dimension::DimScope::main();
    let r1 = super::exec::execute_command(&mut st, &ticket, OpId(1), &scope, &raw, &cmd, chunk_pos)
        .unwrap();
    // 重复提交相同 OpId 返回原回执，不重复扣料或推进 nonce。
    let r2 = super::exec::execute_command(&mut st, &ticket, OpId(1), &scope, &raw, &cmd, chunk_pos)
        .unwrap();
    assert_eq!(r1, r2);

    let srv_core = st.players.core(player).unwrap();
    let sp_core = local_players.core(player.0).unwrap();
    let srv_pick = srv_core.active().inv.get(0).unwrap();
    let sp_pick = sp_core.active().inv.get(0).unwrap();
    assert_eq!(
        reg.entry(srv_pick, "ench.v1"),
        reg.entry(sp_pick, "ench.v1")
    );
    assert_eq!(srv_core.progress, sp_core.progress);
    assert_eq!(srv_core.progress.ench_nonce, 1);
    assert_eq!(srv_core.active().inv.slots(), sp_core.active().inv.slots());
    let _ = TERRAIN_ID;
}
