//! 联机生存采集门槛与无掉落对照测试：空手、错类、低档、达标、高档与地面掉落绕过防护。

use anyhow::Result;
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
use mw_world::{BlockId, BlockRegistry, Chunk, LocalPos, Registry, AIR};
use std::path::Path;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::{give, stored_count, POS};

const TICKET: [u8; 32] = [61; 32];

fn find(blocks: &Registry, name: &str) -> Result<BlockId> {
    blocks
        .lookup(name)
        .ok_or_else(|| anyhow::anyhow!("missing {name}"))
}

struct Rig {
    _home: tempfile::TempDir,
    dir: std::path::PathBuf,
    blocks: Registry,
    auth: Arc<AuthorityService>,
    client: LiveClient,
    op: u64,
    _task: tokio::task::JoinHandle<Result<()>>,
}

impl Rig {
    async fn open(cells: &[((u8, u8, u8), &str)]) -> Result<Self> {
        let home = tempfile::tempdir()?;
        let dir = home.path().join("save");
        let blocks = make_save(&dir, cells)?;
        let id = Identity::load_or_create(&home.path().join("id"))?;
        let mut grants = AuthorityGrants::new();
        grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
        grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
        let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
        let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
            .await?
            .with_authority(auth.clone());
        let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
        let _task = tokio::spawn(server.run());
        Ok(Self {
            _home: home,
            dir,
            blocks,
            auth,
            client,
            op: 1,
            _task,
        })
    }

    fn next(&mut self) -> OpId {
        let id = OpId(self.op);
        self.op += 1;
        id
    }

    async fn dig(&mut self, pos: [i32; 3], face: u8) -> Result<()> {
        let op = self.next();
        self.client
            .submit_command(
                Mode::Tcp,
                op,
                &AuthorityCommand::Break {
                    pos,
                    face,
                    expect_chunk_rev: 0,
                },
            )
            .await?;
        Ok(())
    }

    async fn select(&mut self, slot: u16) -> Result<()> {
        let op = self.next();
        self.client
            .submit_command(
                Mode::Tcp,
                op,
                &AuthorityCommand::Inv {
                    kind: 3,
                    slot,
                    slot2: 0,
                    button: 0,
                    expect_rev: 0,
                },
            )
            .await?;
        Ok(())
    }

    async fn block(&mut self, at: (u8, u8, u8)) -> Result<BlockId> {
        let op = self.next();
        let (_, _, view) = self
            .client
            .fetch_scene(Mode::Tcp, op, POS, None, &self.blocks, None)
            .await?;
        Ok(view.scene().chunk.get(LocalPos::new(at.0, at.1, at.2)))
    }

    async fn drop_count(&mut self) -> Result<usize> {
        let op = self.next();
        let (_, _, view) = self
            .client
            .fetch_scene(Mode::Tcp, op, POS, None, &self.blocks, None)
            .await?;
        Ok(view.drops().count())
    }

    async fn drop_sum(&mut self, item: &str) -> Result<u32> {
        let op = self.next();
        let (_, _, view) = self
            .client
            .fetch_scene(Mode::Tcp, op, POS, None, &self.blocks, None)
            .await?;
        let full = format!("base:{item}");
        Ok(view
            .drops()
            .filter(|d| d.item == item || d.item == full)
            .map(|d| d.count)
            .sum())
    }

    fn count(&self, item: &str) -> Result<u32> {
        self.auth.save_at_boundary(&self.dir)?;
        Ok(stored_count(&self.dir, &self.blocks, 7, item).unwrap_or(0))
    }
}

fn make_save(dir: &Path, cells: &[((u8, u8, u8), &str)]) -> Result<Registry> {
    let mut blocks = Registry::new();
    let palette = mw_worldgen::Palette::register(&mut blocks).map_err(|e| anyhow::anyhow!(e))?;
    mw_sandbox::blocks::register_basic_blocks(&mut blocks).map_err(|e| anyhow::anyhow!(e))?;
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), palette.stone);
    for &(at, name) in cells {
        chunk.set(LocalPos::new(at.0, at.1, at.2), find(&blocks, name)?);
    }
    store.begin_batch();
    store.put(POS, &chunk);
    store.flush()?;
    Ok(blocks)
}

#[tokio::test]
async fn server_matches_harvest_table_and_blocks_face_bypass() -> Result<()> {
    let mut r = Rig::open(&[
        ((1, 1, 0), "base:dirt"),
        ((2, 1, 0), "base:log"),
        ((0, 1, 1), "base:snow"),
        ((0, 1, 2), mw_world::SNOW_LAYER),
        ((1, 1, 1), "base:stone"),
        ((1, 1, 2), "base:stone"),
        ((2, 1, 1), "base:stone"),
        ((2, 1, 2), "base:ore_iron"),
        ((3, 1, 0), "base:ore_iron"),
        ((3, 1, 1), "base:ore_nickel"),
        ((3, 1, 2), "base:ore_nickel"),
    ])
    .await?;
    let ground = mw_actions::BREAK_TO_GROUND;

    // 1. 原木、泥土、普通雪块：空手可回收（落在方块位置，背包不直接增加）。
    r.dig([1, 1, 0], 2).await?;
    r.dig([2, 1, 0], 2).await?;
    r.dig([0, 1, 1], 2).await?;
    assert_eq!(r.count("dirt")?, 0);
    assert_eq!(r.count("log")?, 0);
    assert_eq!(r.count("snow")?, 0);
    assert_eq!(r.drop_sum("dirt").await?, 1);
    assert_eq!(r.drop_sum("log").await?, 1);
    assert_eq!(r.drop_sum("snow").await?, 1);

    // 2. 空手挖石（含伪造 BREAK_TO_GROUND）：方块破碎，背包与地面皆零产物。
    r.dig([1, 1, 1], ground).await?;
    assert_eq!(r.block((1, 1, 1)).await?, AIR);
    assert_eq!(r.count("cobble")?, 0);
    assert_eq!(r.drop_sum("cobble").await?, 0);

    // 3. 发放工具（前三次挖掘产物已落地，背包为空）：铁斧（槽 0）、木镐（槽 1）、铜镐（槽 2）、铁镐（槽 3）。
    for (i, tool) in ["iron_axe", "wooden_pick", "copper_pick", "iron_pick"]
        .iter()
        .enumerate()
    {
        give(&r.client, 10 + i as u64, tool, 1).await?;
    }

    // 4. 高级铁斧挖石：错类工具照常破坏但零产物。
    r.select(0).await?;
    r.dig([1, 1, 2], ground).await?;
    assert_eq!(r.block((1, 1, 2)).await?, AIR);
    assert_eq!(r.count("cobble")?, 0);
    assert_eq!(r.drop_sum("cobble").await?, 0);

    // 5. 木镐 T1：挖石出圆石（落地）；挖铁矿（T2）零产物，即使传 BREAK_TO_GROUND。
    r.select(1).await?;
    r.dig([2, 1, 1], 2).await?;
    assert_eq!(r.count("cobble")?, 0);
    assert_eq!(r.drop_sum("cobble").await?, 1);
    r.dig([2, 1, 2], ground).await?;
    assert_eq!(r.block((2, 1, 2)).await?, AIR);
    assert_eq!(r.count("iron_ore")?, 0);
    assert_eq!(r.drop_sum("iron_ore").await?, 0);

    // 6. 铜镐 T2：挖铁矿出铁矿（落地）；挖镍矿（T3）零产物。
    r.select(2).await?;
    r.dig([3, 1, 0], 2).await?;
    assert_eq!(r.count("iron_ore")?, 0);
    assert_eq!(r.drop_sum("iron_ore").await?, 1);
    r.dig([3, 1, 1], ground).await?;
    assert_eq!(r.block((3, 1, 1)).await?, AIR);
    assert_eq!(r.count("nickel_ore")?, 0);
    assert_eq!(r.drop_sum("nickel_ore").await?, 0);

    // 7. 铁镐 T3：挖镍矿出镍矿（落地）；挖积雪薄层仍零产物。
    r.select(3).await?;
    r.dig([3, 1, 2], 2).await?;
    assert_eq!(r.count("nickel_ore")?, 0);
    assert_eq!(r.drop_sum("nickel_ore").await?, 1);
    r.dig([0, 1, 2], ground).await?;
    assert_eq!(r.block((0, 1, 2)).await?, AIR);
    assert_eq!(r.drop_sum("snow_layer").await?, 0);
    assert_eq!(r.drop_count().await?, 6);
    Ok(())
}
