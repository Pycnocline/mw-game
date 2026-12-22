//! 联机工厂：真实连接发窗口命令（tag 18）再用 `MWF1` 读回，崩溃重放与存档边界之后机器库存仍在。

use anyhow::Result;
use mw_factory_host::MachineWindow;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

const TICKET: [u8; 32] = [61; 32];
const AT: ChunkPos = ChunkPos::new(0, 0, 0);
/// 粉碎机所在坐标，与玩家出生点同区块、视线畅通。
const MACHINE: [i32; 3] = [2, 1, 1];
/// 没搭完的窑体控制器。
const KILN: [i32; 3] = [4, 1, 1];

fn plan_ids() -> Vec<mw_runtime::PackManifest> {
    mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| ["machine", "logistics", "structure", "power", "fluidfield"].contains(&m.id))
        .collect()
}

/// 带机器方块的存档：方块表按装配计划注册，粉碎机放在 `MACHINE`。
fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let plan = mw_runtime::PackPlan {
        ordered: plan_ids(),
    };
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        mw_packs::builtin()
            .register_blocks_at(&plan, stage, &mut blocks)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), BlockId(1));
    let crusher = blocks.lookup("base:crusher").expect("crusher block");
    chunk.set(LocalPos::new(2, 1, 1), crusher);
    let ctrl = blocks.lookup("base:kiln_ctrl").expect("kiln controller");
    chunk.set(LocalPos::new(4, 1, 1), ctrl);
    store.begin_batch();
    store.put(AT, &chunk);
    let mut modules = mw_runtime::ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(mw_runtime::WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

async fn start(dir: &Path, id: &Identity) -> Result<Up> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, AT)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(dir, grants);
    cfg.packs = plan_ids();
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok(Up {
        auth,
        client,
        handle,
    })
}

async fn crash(up: Up) {
    up.handle.abort();
    drop(up.client);
    drop(up.auth);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

/// 推进两刻，让工厂镜像登记世界里的机器。
fn settle(up: &Up) {
    for _ in 0..2 {
        up.auth.tick().unwrap();
    }
}

/// 机器窗口里某输入物品的件数，同时返回工厂域修订。
async fn window(up: &Up) -> Result<(u64, MachineWindow)> {
    let (_, snap) = up.client.fetch_machine(Mode::Tcp, MACHINE).await?;
    let bytes = snap.data.expect("机器窗口有内容");
    let w = MachineWindow::decode(&bytes).map_err(|e| anyhow::anyhow!(e))?;
    Ok((snap.revision, w))
}

fn ore(w: &MachineWindow) -> u32 {
    w.inputs
        .iter()
        .filter(|(k, _)| k.ends_with("copper_ore"))
        .map(|&(_, n)| n)
        .sum()
}

async fn insert(
    up: &Up,
    op: u64,
    n: u32,
    expect_rev: u64,
) -> Result<impl PartialEq + std::fmt::Debug> {
    let cmd = AuthorityCommand::Factory {
        pos: MACHINE,
        kind: 0,
        item: "copper_ore".into(),
        count: n,
        expect_rev,
    };
    let (_, receipt) = up.client.submit_command(Mode::Tcp, OpId(op), &cmd).await?;
    Ok(receipt)
}

async fn faces(up: &Up, op: u64, spec: &str) -> Result<()> {
    let cmd = AuthorityCommand::Factory {
        pos: MACHINE,
        kind: 6,
        item: spec.into(),
        count: 1,
        expect_rev: 0,
    };
    up.client.submit_command(Mode::Tcp, OpId(op), &cmd).await?;
    Ok(())
}

#[tokio::test]
async fn window_commands_survive_crash_replay_and_boundary_saves() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    settle(&up);
    up.client
        .submit_server_command(Mode::Tcp, OpId(1), "/give copper_ore 10")
        .await?;
    let (rev0, w) = window(&up).await?;
    assert_eq!(ore(&w), 0);
    // 修订 0 表示不核对；放入后修订前进。
    let first = insert(&up, 2, 4, 0).await?;
    let (rev1, w) = window(&up).await?;
    assert_eq!((ore(&w), rev1 > rev0, w.faces), (4, true, 0));
    // 各面进出走设置命令；超出六个面的值拒绝。
    assert!(faces(&up, 20, "faces:4096").await.is_err());
    faces(&up, 21, "faces:6").await?;
    let (rev1, w) = window(&up).await?;
    assert_eq!(w.faces, 6);
    // 修订对不上的命令被拒，机器库存不变。
    assert!(insert(&up, 3, 1, rev1 + 7).await.is_err(), "过期修订被拒");
    assert_eq!(ore(&window(&up).await?.1), 4);
    crash(up).await;

    // 崩溃重放：窗口命令已记入日志，机器里仍是 4 件，原号重试得到原回执。
    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    settle(&up);
    let (rev2, w) = window(&up).await?;
    assert_eq!((ore(&w), rev2, w.faces), (4, rev1, 6));
    assert_eq!(insert(&up, 2, 4, 0).await?, first);
    assert_eq!(ore(&window(&up).await?.1), 4, "原号重试不重复放入");
    up.auth.save_at_boundary(&dir)?;
    crash(up).await;

    // 存档边界之后重启：工厂域与玩家背包一起读回。
    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    settle(&up);
    let (rev3, w) = window(&up).await?;
    assert_eq!((ore(&w), rev3, w.faces), (4, rev1, 6));
    assert!(insert(&up, 4, 6, rev3).await.is_ok());
    assert_eq!(ore(&window(&up).await?.1), 10, "背包里的 10 件全部转入机器");
    up.handle.abort();
    Ok(())
}

/// 联机查没搭完的控制器，服务端回搭建清单。
#[tokio::test]
async fn an_unfinished_controller_answers_with_its_build_list() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    settle(&up);
    let (_, snap) = up.client.fetch_machine(Mode::Tcp, KILN).await?;
    let sheet = mw_factory_host::PlanSheet::decode(&snap.data.expect("控制器有清单"))
        .map_err(|e| anyhow::anyhow!(e))?;
    assert!(sheet.need.iter().any(|&(_, n)| n > 0), "还缺方块");
    assert!(sheet
        .cells
        .iter()
        .any(|c| c.0 == mw_world::BlockPos::new(4, 1, 1)));
    up.handle.abort();
    Ok(())
}

/// 换档：背包里的二档机换下一档机，库存留在机器里；崩溃重放后仍然如此。
#[tokio::test]
async fn an_upgrade_keeps_the_stock_and_survives_replay() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    settle(&up);
    for (op, line) in [(1, "/give copper_ore 4"), (2, "/give crusher_t2 1")] {
        up.client
            .submit_server_command(Mode::Tcp, OpId(op), line)
            .await?;
    }
    insert(&up, 3, 4, 0).await?;
    let upgrade = |item: &str| AuthorityCommand::Factory {
        pos: MACHINE,
        kind: 7,
        item: item.into(),
        count: 1,
        expect_rev: 0,
    };
    // 不是更高档的同种机器：拒绝。
    let wrong = upgrade("crusher");
    assert!(up
        .client
        .submit_command(Mode::Tcp, OpId(4), &wrong)
        .await
        .is_err());
    let cmd = upgrade("crusher_t2");
    let (_, first) = up.client.submit_command(Mode::Tcp, OpId(5), &cmd).await?;
    settle(&up);
    assert_eq!(ore(&window(&up).await?.1), 4, "库存跟到新机器");
    // 背包里的二档机用掉了，再换一次只能被拒。
    assert!(up
        .client
        .submit_command(Mode::Tcp, OpId(6), &cmd)
        .await
        .is_err());
    crash(up).await;

    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    settle(&up);
    assert_eq!(ore(&window(&up).await?.1), 4, "重放后库存还在");
    let (_, again) = up.client.submit_command(Mode::Tcp, OpId(5), &cmd).await?;
    assert_eq!(again, first, "原号重试得到原回执");
    up.handle.abort();
    Ok(())
}
