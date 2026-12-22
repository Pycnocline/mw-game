//! 崩溃重放时工厂推进到哪一刻：机器做出来的东西取走以后再崩溃，重开时机器要做到同样多。

use anyhow::{anyhow, Context, Result};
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
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::{path::Path, sync::Arc};

const TICKET: [u8; 32] = [62; 32];
const AT: ChunkPos = ChunkPos::new(0, 0, 0);
/// 烧煤的发电机、中间一格电缆和粉碎机，排成一行。
const POWER: [i32; 3] = [1, 1, 2];
const CABLE: [i32; 3] = [2, 1, 2];
const MILL: [i32; 3] = [3, 1, 2];

fn packs() -> Vec<mw_runtime::PackManifest> {
    let mut all = mw_packs::builtin().manifests();
    all.retain(|m| ["machine", "logistics", "structure", "power", "fluidfield"].contains(&m.id));
    all
}

fn make_save(dir: &Path) -> Result<()> {
    let mut blocks = Registry::new();
    let stone = blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let plan = mw_runtime::PackPlan { ordered: packs() };
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        mw_packs::builtin()
            .register_blocks_at(&plan, stage, &mut blocks)
            .map_err(|e| anyhow!("{e}"))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), stone);
    for (at, name) in [
        (POWER, "base:generator"),
        (CABLE, "base:cable_t1"),
        (MILL, "base:crusher"),
    ] {
        let block = blocks.lookup(name).context(name)?;
        let [x, y, z] = at.map(|v| v as u8);
        chunk.set(LocalPos::new(x, y, z), block);
    }
    store.begin_batch();
    store.put(AT, &chunk);
    store.flush()?;
    Ok(())
}

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

impl Up {
    async fn start(dir: &Path, id: &Identity) -> Result<Self> {
        let mut grants = AuthorityGrants::new();
        grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, AT)?;
        grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
        let mut cfg = AuthorityConfig::new(dir, grants);
        cfg.packs = packs();
        let auth = AuthorityService::open(cfg)?;
        let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
            .await?
            .with_authority(auth.clone());
        let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
        let handle = tokio::spawn(async move {
            let _ = server.run().await;
        });
        client.fetch_spawn(Mode::Tcp).await?;
        Ok(Self {
            auth,
            client,
            handle,
        })
    }

    async fn crash(self) {
        self.handle.abort();
        drop(self.client);
        drop(self.auth);
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }

    fn ticks(&self, n: u32) -> Result<()> {
        for _ in 0..n {
            self.auth.tick()?;
        }
        Ok(())
    }

    /// 往机器里放（`kind` 为 0）、往发电机里加燃料（1）、取成品（2）。
    async fn work(&self, op: u64, at: [i32; 3], kind: u8, item: &str, count: u32) -> Result<()> {
        let cmd = AuthorityCommand::Factory {
            pos: at,
            kind,
            item: item.into(),
            count,
            expect_rev: 0,
        };
        let c = &self.client;
        c.submit_command(Mode::Tcp, OpId(op), &cmd).await?;
        Ok(())
    }

    /// 粉碎机里还没动的煤和做好的煤粉。
    async fn mill(&self) -> Result<(u32, u32)> {
        let (_, snap) = self.client.fetch_machine(Mode::Tcp, MILL).await?;
        let bytes = snap.data.context("没有机器")?;
        let w = MachineWindow::decode(&bytes).map_err(|e| anyhow!(e))?;
        let sum = |list: &[(String, u32)]| list.iter().map(|(_, n)| n).sum::<u32>();
        Ok((sum(&w.inputs), sum(&w.outputs)))
    }
}

#[tokio::test]
async fn a_product_taken_before_the_crash_is_made_again_on_replay() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = Up::start(&dir, &id).await?;
    up.ticks(2)?;
    let give = "/give coal 30";
    up.client
        .submit_server_command(Mode::Tcp, OpId(1), give)
        .await?;
    up.work(2, POWER, 1, "coal", 10).await?;
    up.work(3, MILL, 0, "coal", 12).await?;
    // 一口气推进十秒世界时间，墙上的钟走得少，两个时钟在这里明显不同。
    up.ticks(200)?;
    let (_, made) = up.mill().await?;
    assert!(made > 1, "崩溃前先做出几份");
    up.work(4, MILL, 2, "powder_coal", made).await?;
    let before = up.mill().await?;
    up.crash().await;

    let up = Up::start(&dir, &id).await?;
    assert_eq!(up.mill().await?, before, "机器不多做也不少做");
    up.handle.abort();
    Ok(())
}
