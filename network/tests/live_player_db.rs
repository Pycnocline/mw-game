//! 绑定玩家数据库的独服：玩家分片进库，停服备份恢复后取回备份时刻的那份。
#![cfg(feature = "player-db")]

use anyhow::Result;
use mw_network::{
    authority::{
        enable_player_db, hash_ticket, load_saved_player, stage_saved_player, AuthorityCommand,
        AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_player_db::PlayerDb;
use mw_player_store::{BlobPlayers, PlayerStore, BACKEND_DOMAIN};
use mw_save::{ChunkStore, StateStore};
use mw_session::{OpId, PlayerId};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::{create_save, POS};

const TICKET: [u8; 32] = [44; 32];

fn selected(dir: &Path, blocks: &mw_world::Registry) -> Result<usize> {
    let (items, _) = mw_sandbox::builtin().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let mut store = mw_save::DirStore::open_readonly(dir, blocks)?;
    let mut db = PlayerDb::open(&mut store)?;
    let players = BlobPlayers::open(&mut store, &items, &mut db)?;
    let state = players.load(PlayerId(9))?;
    Ok(state
        .ok_or_else(|| anyhow::anyhow!("no shard"))?
        .survival
        .selected)
}

/// 起一次独服，选中一个快捷栏格并存档。
async fn play(home: &Path, save_dir: &Path, op: u64, slot: u16) -> Result<()> {
    let id = Identity::load_or_create(&home.join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(9), 1, POS)?;
    grants.grant_commands(PlayerId(9), [CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::new(save_dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());
    let client = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), TICKET);
    let rev = client.fetch_inventory(Mode::Quic).await?.1.revision;
    let select = AuthorityCommand::Inv {
        kind: 3,
        slot,
        slot2: 0,
        button: 0,
        expect_rev: rev,
    };
    client.submit_command(Mode::Quic, OpId(op), &select).await?;
    auth.save_at_boundary(save_dir)?;
    handle.abort();
    Ok(())
}

#[tokio::test]
async fn database_players_survive_restart_and_backup_restore() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    let blocks = create_save(&save_dir)?;
    // 新世界第一次开服就绑定数据库；之后手动再绑只核对。
    play(home.path(), &save_dir, 1, 3).await?;
    enable_player_db(&save_dir)?;
    assert_eq!(selected(&save_dir, &blocks)?, 3);
    assert!(!save_dir.join("players").exists(), "不该再写文件分片");

    let backup = mw_save::backup::create_backup(&save_dir, 1, 0)?;
    play(home.path(), &save_dir, 2, 5).await?;
    assert_eq!(selected(&save_dir, &blocks)?, 5);

    mw_save::backup::restore_backup(&save_dir, &backup, 2)?;
    assert_eq!(selected(&save_dir, &blocks)?, 3);
    Ok(())
}

/// 已经在用文件分片的世界不静默改存储方式。
#[tokio::test]
async fn worlds_with_file_shards_keep_using_files() -> Result<()> {
    let home = tempfile::tempdir()?;
    let (donor, save_dir) = (home.path().join("donor"), home.path().join("save"));
    let donor_blocks = create_save(&donor)?;
    let blocks = create_save(&save_dir)?;
    let (items, _) = mw_sandbox::builtin().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    play(home.path(), &donor, 1, 3).await?;
    let mut store = mw_save::DirStore::open_readonly(&donor, &donor_blocks)?;
    let state = load_saved_player(&mut store, &items, PlayerId(9))?.expect("donor player");

    // 在开服之前先用文件分片写进一份玩家。
    let mut store = mw_save::DirStore::open(&save_dir, &blocks)?;
    let base = store.generation().expect("generational save");
    store.begin_batch();
    stage_saved_player(&mut store, &items, base, &[state])?;
    store.flush()?;
    drop(store);

    play(home.path(), &save_dir, 2, 5).await?;
    let mut store = mw_save::DirStore::open_readonly(&save_dir, &blocks)?;
    assert!(store.read_state(BACKEND_DOMAIN)?.is_none());
    let state = load_saved_player(&mut store, &items, PlayerId(9))?;
    assert_eq!(state.expect("player").survival.selected, 5);
    Ok(())
}
