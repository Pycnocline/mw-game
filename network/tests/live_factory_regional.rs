//! 区域模式下重启：机器所在区块没人走近，开服时也要先登记为常驻，窗口里的库存才读得到、工厂才不会停转。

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
use mw_world::{BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

const TICKET: [u8; 32] = [61; 32];
const AT: ChunkPos = ChunkPos::new(0, 0, 0);
/// 粉碎机所在坐标，与玩家出生点同区块、视线畅通。
/// 出生点旁边但不在出生区块里的区块：开服时不会自动载入，机器离出生点只有几格，够得着。
const FAR_CHUNK: ChunkPos = ChunkPos::new(-1, 0, 0);
/// 机器在该区块的局部 (13,1,1)。
const MACHINE: [i32; 3] = [-3, 1, 1];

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
    // 区域模式的区块来源要用生成器，所以方块表先放生成器的方块。
    mw_worldgen::Palette::register(&mut blocks).map_err(anyhow::Error::msg)?;
    let stone = blocks.lookup("base:stone").unwrap();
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
    chunk.set(LocalPos::new(0, 0, 0), stone);
    let crusher = blocks.lookup("base:crusher").expect("crusher block");
    store.begin_batch();
    store.put(AT, &chunk);
    let mut far = Chunk::default();
    far.set(LocalPos::new(0, 0, 0), stone);
    far.set(LocalPos::new(13, 1, 1), crusher);
    store.put(FAR_CHUNK, &far);
    let mut modules = mw_runtime::ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(mw_runtime::WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

fn grants() -> Result<AuthorityGrants> {
    use std::fmt::Write as _;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("access.txt");
    let mut digest = String::new();
    for b in hash_ticket(&TICKET) {
        write!(digest, "{b:02x}")?;
    }
    std::fs::write(
        &path,
        format!("revision 1\n{digest} 7 1 0 0 0\nregion 7 edit -1 0 0 4 0 0\n"),
    )?;
    let mut g = AuthorityGrants::from_access_file(&path)?.1;
    // 区域内的区块只在主机记录的视距中心附近可见。
    g.track_position(PlayerId(7), [0.5, 1.0, 0.5]);
    g.grant_commands(PlayerId(7), [CommandPerm::Give]);
    Ok(g)
}

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

async fn start(dir: &Path, id: &Identity) -> Result<Up> {
    let mut cfg = AuthorityConfig::new(dir, grants()?);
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

async fn machine_ore(up: &Up) -> Result<Option<u32>> {
    let (_, snap) = up.client.fetch_machine(Mode::Tcp, MACHINE).await?;
    Ok(match snap.data {
        None => None,
        Some(bytes) => {
            let w = MachineWindow::decode(&bytes).map_err(|e| anyhow::anyhow!(e))?;
            Some(
                w.inputs
                    .iter()
                    .filter(|(k, _)| k.ends_with("copper_ore"))
                    .map(|&(_, n)| n)
                    .sum(),
            )
        }
    })
}

#[tokio::test]
async fn a_far_machine_chunk_is_resident_again_after_a_restart_without_visitors() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    // 存档里还没有工厂区块清单（单机存档第一次交给服务端）：开服扫描补上，
    // 没人走近远处区块，机器也已登记为常驻。
    assert_eq!(machine_ore(&up).await?, Some(0));
    up.client.prepare_chunk(Mode::Tcp, FAR_CHUNK).await?;
    for _ in 0..2 {
        up.auth.tick()?;
    }
    up.client
        .submit_server_command(Mode::Tcp, OpId(1), "/give copper_ore 10")
        .await?;
    let cmd = AuthorityCommand::Factory {
        pos: MACHINE,
        kind: 0,
        item: "copper_ore".into(),
        count: 4,
        expect_rev: 0,
    };
    up.client.submit_command(Mode::Tcp, OpId(2), &cmd).await?;
    assert_eq!(machine_ore(&up).await?, Some(4));
    up.auth.save_at_boundary(&dir)?;
    up.handle.abort();
    drop(up);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    // 重启后没有人请求远处区块：清单让它先登记为常驻，库存从存档读回。
    let up = start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    assert_eq!(machine_ore(&up).await?, Some(4));
    up.handle.abort();
    Ok(())
}
