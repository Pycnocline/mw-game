//! 联机的库网手持工具：染色器改线缆颜色，探针在聊天栏回答，扳手拆下或开关断面。

use anyhow::{Context, Result};
use mw_network::authority::{
    create_world, hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants,
    AuthorityService, CommandPerm, LiveClient, VaultOp, LOOK_NONE,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_save::{ChunkStore, DirStore};
use mw_session::{OpId, PlayerId};
use mw_world::{Chunk, ChunkPos, Registry, CHUNK_SIZE};

const TICKET: [u8; 32] = [54; 32];

/// 出生点脚下有一条轻型线缆、手上拿着指定工具的玩家。
struct Holding {
    client: LiveClient,
    at: [i32; 3],
    /// 放线缆那次的地形修订。
    placed: u64,
    _home: tempfile::TempDir,
}

async fn holding(tool: &str) -> Result<Holding> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let spawn = create_world(&dir, 11)?.map(|v| v as i32);
    let [x, y, z] = spawn.map(|v| v.div_euclid(CHUNK_SIZE));
    // 授权的区块要已经在存档里。
    let mut store = DirStore::open(&dir, &Registry::new())?;
    store.put(ChunkPos::new(x, y, z), &Chunk::default());
    store.flush()?;
    drop(store);

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, ChunkPos::new(x, y, z))?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give, CommandPerm::SetBlock]);
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());

    // 只授权了出生点所在的区块。
    let at = spawn;
    let line = format!(
        "/setblock {} {} {} base:vault_line_light",
        at[0], at[1], at[2]
    );
    let placed = c
        .submit_server_command(Mode::Tcp, OpId(1), &line)
        .await
        .context("setblock")?;
    // 空背包里发的第一件东西落在快捷栏第一格，正是手上。
    c.submit_server_command(Mode::Tcp, OpId(2), &format!("/give {tool} 1"))
        .await
        .context("give")?;
    // 工厂镜像下一拍才认得新放的方块。
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    Ok(Holding {
        client: c,
        at,
        placed: placed.1.revision,
        _home: home,
    })
}

async fn heard(c: &LiveClient) -> Result<Vec<String>> {
    let (_, chat) = c.fetch_chat(Mode::Tcp, 0, 64).await?;
    Ok(chat.messages.into_iter().map(|m| m.text).collect())
}

/// 手持 `tool` 右键线缆，返回聊天栏里收到的话和右键多写了几次地形。
async fn use_on_line(tool: &str) -> Result<(Vec<String>, u64)> {
    let Holding {
        client: c,
        at,
        placed,
        _home,
    } = holding(tool).await?;
    let click = AuthorityCommand::Use {
        pos: at,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    let clicked = c
        .submit_command(Mode::Tcp, OpId(3), &click)
        .await
        .context("click")?;
    Ok((heard(&c).await?, clicked.1.revision - placed))
}

#[tokio::test]
async fn a_painter_recolors_a_line() -> Result<()> {
    let (heard, _) = use_on_line("vault_tool_painter").await?;
    assert!(heard.iter().any(|t| t.contains("已染成")), "{heard:?}");
    Ok(())
}

#[tokio::test]
async fn a_probe_reads_a_line() -> Result<()> {
    let (heard, _) = use_on_line("vault_tool_probe").await?;
    assert!(heard.iter().any(|t| t.contains("通道已用")), "{heard:?}");
    Ok(())
}

#[tokio::test]
async fn a_wrench_takes_the_block_down() -> Result<()> {
    let (_, writes) = use_on_line("vault_tool_wrench").await?;
    assert_eq!(writes, 1);
    Ok(())
}

#[tokio::test]
async fn a_wrench_cuts_and_rejoins_one_face_of_a_line() -> Result<()> {
    let h = holding("vault_tool_wrench").await?;
    let cut = AuthorityCommand::Vault {
        pos: h.at,
        op: VaultOp::CutFace { face: 0 },
    };
    for op in [3, 4] {
        h.client.submit_command(Mode::Tcp, OpId(op), &cut).await?;
    }
    let lines = heard(&h.client).await?;
    let said = |text: &str| lines.iter().position(|t| t.contains(text));
    assert!(said("已断开这一面") < said("已接回这一面"), "{lines:?}");
    Ok(())
}

#[tokio::test]
async fn a_face_is_not_cut_without_the_wrench() -> Result<()> {
    let h = holding("vault_tool_painter").await?;
    let cut = AuthorityCommand::Vault {
        pos: h.at,
        op: VaultOp::CutFace { face: 0 },
    };
    let done = h.client.submit_command(Mode::Tcp, OpId(3), &cut).await;
    assert!(done.is_err());
    Ok(())
}
