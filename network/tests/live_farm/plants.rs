//! 服务端树苗多阶段成长、堆肥催熟、自然植物（仙人掌）与 `farm_plots` 字节一致性测试。

use anyhow::Result;
use mw_mod_farm::host::{FarmHost, WildPlantKind, FARM_PLOTS_DOMAIN, SAPLING_STAGES};
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{ModuleSet, StateStore, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, LocalPos};

use crate::rig::{Rig, POS, SEED, TICKET, TICK_MS};

const SAPLING_GROUND: [i32; 3] = [1, 0, 0];
const SAPLING_AT: [i32; 3] = [1, 1, 0];
const SAND_GROUND: [i32; 3] = [2, 0, 2];

async fn async_plant_rig() -> Result<(Rig, BlockId, BlockId)> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let mut blocks = crate::rig::registry();
    let sand = blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    let mut cactus_def = BlockDef::solid("base:cactus", 1);
    cactus_def.opaque = false;
    let cactus = blocks.register(cactus_def).unwrap();
    mw_mod_farm::host::register_blocks(&mut blocks).unwrap();
    let sapling_oak = blocks.lookup("base:sapling_oak").unwrap();

    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: SEED,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(&dir, &blocks, meta)?;
    let mut chunk: Chunk = crate::rig::ground();
    chunk.set(LocalPos::new(2, 0, 2), sand);
    store.begin_batch();
    store.put(POS, &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    store.flush()?;

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(&dir, grants);
    cfg.tick_ms = TICK_MS;
    cfg.packs = vec![mw_mod_farm::MANIFEST];
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    let rig = Rig {
        _home: home,
        dir,
        blocks,
        auth,
        client,
        op: 2000.into(),
    };
    Ok((rig, sapling_oak, cactus))
}

fn load_host(bytes: &[u8]) -> Result<FarmHost> {
    let mut host = FarmHost::new();
    host.load(Some(bytes)).map_err(anyhow::Error::msg)?;
    Ok(host)
}

#[tokio::test]
async fn sapling_planting_compost_and_break_match_shared_host() -> Result<()> {
    let (r, sapling_oak, _) = async_plant_rig().await?;
    r.give("sapling_oak", 1).await?;
    r.give("compost", 1).await?;
    r.select(0).await?;
    r.use_block(SAPLING_GROUND).await?;
    assert_eq!(r.block((1, 1, 0)).await?, sapling_oak);

    let (bytes, count) = r.saved()?;
    assert_eq!(count("sapling_oak"), 0);
    let mut expected = FarmHost::new();
    expected.plant_sapling_seeded(BlockPos::new(1, 1, 0), 0, SEED);
    assert_eq!(bytes, expected.save(), "树苗种植字节应与单机共享宿主一致");
    let before = load_host(&bytes)?
        .sapling(BlockPos::new(1, 1, 0))
        .expect("树苗已登记");
    assert_eq!(before.stage, 0);

    // 堆肥催熟树苗：消耗 1 份堆肥，推进阶段或缩短到期时间。
    r.select(1).await?;
    r.use_block(SAPLING_AT).await?;
    let (after_bytes, count) = r.saved()?;
    assert_eq!(count("compost"), 0);
    let _ = expected.feed_sapling(BlockPos::new(1, 1, 0), 0, SEED);
    assert_eq!(
        after_bytes,
        expected.save(),
        "堆肥催熟后树苗字节应与共享宿主一致"
    );
    let after = load_host(&after_bytes)?
        .sapling(BlockPos::new(1, 1, 0))
        .expect("树苗仍在");
    assert!(
        after.stage > before.stage
            || after.due_ms < before.due_ms
            || after.stage == SAPLING_STAGES - 1
    );

    // 拆除树苗后撤销宿主跟踪。
    r.cmd(AuthorityCommand::Break {
        pos: SAPLING_AT,
        face: 2,
        expect_chunk_rev: 0,
    })
    .await?;
    let (cleared_bytes, _) = r.saved()?;
    assert_eq!(
        load_host(&cleared_bytes)?.sapling(BlockPos::new(1, 1, 0)),
        None
    );
    Ok(())
}

#[tokio::test]
async fn wild_cactus_plants_saves_and_grows_upward_like_shared_host() -> Result<()> {
    let (r, _, cactus) = async_plant_rig().await?;
    r.give("cactus", 1).await?;
    r.select(0).await?;
    r.use_block(SAND_GROUND).await?;
    assert_eq!(r.block((2, 1, 2)).await?, cactus);

    let (bytes, count) = r.saved()?;
    assert_eq!(count("cactus"), 0);
    let mut expected = FarmHost::new();
    expected.plant_wild(BlockPos::new(2, 1, 2), WildPlantKind::Cactus, 0, SEED);
    assert_eq!(bytes, expected.save(), "仙人掌种植字节应与共享宿主一致");

    let due_ms = load_host(&bytes)?
        .wild_plant(BlockPos::new(2, 1, 2))
        .expect("仙人掌已登记")
        .due_ms;
    let ticks = (due_ms.div_ceil(u64::from(TICK_MS)) + 1) as u32;
    r.tick(ticks)?;
    assert_eq!(
        r.block((2, 2, 2)).await?,
        cactus,
        "到期后应向上长出第二节仙人掌"
    );

    let (grown_bytes, _) = r.saved()?;
    let grown = load_host(&grown_bytes)?
        .wild_plant(BlockPos::new(2, 1, 2))
        .expect("未达上限或已重排");
    assert!(grown.due_ms > due_ms, "生长后应重新安排下一节时间");

    // 读回存档，确认仙人掌域字节稳定无误。
    let mut store = DirStore::open_readonly(&r.dir, &r.blocks)?;
    let persisted = store.read_state(FARM_PLOTS_DOMAIN)?.unwrap_or_default();
    assert_eq!(persisted, grown_bytes);
    Ok(())
}
