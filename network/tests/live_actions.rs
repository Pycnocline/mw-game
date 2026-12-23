//! 权威挖掘、放置与拾取：触达、工具、库存、抢拾与同号重放，双传输一致。

use anyhow::Result;
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandOutcome, CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::{give, stored_count, POS};

const A: [u8; 32] = [41; 32];
const B: [u8; 32] = [42; 32];
const STONE: BlockId = BlockId(1);
const SAND: BlockId = BlockId(2);

/// 出生点地面在 (0,0,0)，脚底 (0.5,1,0.5)。沙在 (2,1,0) 与超出触达的 (12,1,0)，石头在 (1,1,2)。
/// 掉落堆在 (1.0,1.5,1.5) 米，5 件铁矿。
fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:copper_ore,base:iron_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    for (op, id) in [
        ((0, 0, 0), STONE),
        ((2, 1, 0), SAND),
        ((1, 1, 2), STONE),
        ((0, 1, 2), STONE),
        ((12, 1, 0), SAND),
    ] {
        chunk.set(LocalPos::new(op.0, op.1, op.2), id);
    }
    store.begin_batch();
    store.put(POS, &chunk);
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: b"spawn 1000 1500 1500 0 0 0 1 5 0".to_vec(),
        })
        .unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

struct Rig {
    _home: tempfile::TempDir,
    dir: std::path::PathBuf,
    blocks: Registry,
    auth: Arc<AuthorityService>,
    a: LiveClient,
    b: LiveClient,
    scenes: std::sync::atomic::AtomicU64,
}

async fn rig() -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    for (ticket, player) in [(A, 7), (B, 8)] {
        grants.grant(hash_ticket(&ticket), PlayerId(player), 1, POS)?;
        grants.grant_commands(PlayerId(player), [CommandPerm::Give]);
    }
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let trust = Trust::Pinned(id.fingerprint());
    let (a, b) = (
        LiveClient::new(server.local_addr(), trust.clone(), A),
        LiveClient::new(server.local_addr(), trust, B),
    );
    tokio::spawn(server.run());
    Ok(Rig {
        _home: home,
        dir,
        blocks,
        auth,
        a,
        b,
        scenes: 100.into(),
    })
}

impl Rig {
    async fn scene(&self) -> Result<mw_network::sync::View> {
        // 取场景的操作号也是幂等键，每次换新的。
        let op = OpId(
            self.scenes
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        );
        let (_, _, view) = self
            .a
            .fetch_scene(Mode::Tcp, op, POS, None, &self.blocks, None)
            .await?;
        Ok(view)
    }

    async fn block(&self, at: (u8, u8, u8)) -> Result<BlockId> {
        let view = self.scene().await?;
        Ok(view.scene().chunk.get(LocalPos::new(at.0, at.1, at.2)))
    }

    fn count(&self, player: u64, item: &str) -> Result<u32> {
        self.auth.save_at_boundary(&self.dir)?;
        Ok(stored_count(&self.dir, &self.blocks, player, item).unwrap_or(0))
    }
}

fn dig(pos: [i32; 3], rev: u64) -> AuthorityCommand {
    AuthorityCommand::Break {
        pos,
        face: 2,
        expect_chunk_rev: rev,
    }
}

#[tokio::test]
async fn break_checks_reach_tool_and_revision_then_drops_exactly_once() -> Result<()> {
    let r = rig().await?;
    // 超出触达：拒绝，结论封存为未执行，方块还在。
    let far = dig([12, 1, 0], 0);
    assert!(r.a.submit_command(Mode::Quic, OpId(1), &far).await.is_err());
    assert_eq!(
        r.a.query_command(Mode::Tcp, OpId(1), &far).await?,
        CommandOutcome::NotExecuted
    );
    assert_eq!(r.block((12, 1, 0)).await?, SAND);
    // 行为变更（#2658）：空手挖石头允许破坏，但零掉落。
    let (_, bare) =
        r.a.submit_command(Mode::Tcp, OpId(2), &dig([1, 1, 2], 0))
            .await?;
    assert_eq!(bare.placements, 1);
    assert_eq!(r.block((1, 1, 2)).await?, BlockId(0));
    assert_eq!(r.count(7, "cobble")?, 0);
    // 过期的区块修订：整条拒绝。
    assert!(r
        .a
        .submit_command(Mode::Tcp, OpId(3), &dig([2, 1, 0], 999))
        .await
        .is_err());
    assert_eq!(r.block((2, 1, 0)).await?, SAND);
    // 空手挖沙：方块变空气，背包恰好多一份掉落；同号经另一传输重放得到原回执。
    let (_, first) =
        r.a.submit_command(Mode::Quic, OpId(4), &dig([2, 1, 0], 0))
            .await?;
    assert_eq!(first.chunk, POS);
    assert_eq!(first.placements, 2);
    let (_, again) =
        r.a.submit_command(Mode::Tcp, OpId(4), &dig([2, 1, 0], 0))
            .await?;
    assert_eq!(again, first);
    assert_eq!(r.block((2, 1, 0)).await?, BlockId(0));
    assert_eq!(r.count(7, "base:sand")?, 1);
    // 同一格已空：新操作号被拒，不会再掉东西。
    assert!(r
        .a
        .submit_command(Mode::Tcp, OpId(5), &dig([2, 1, 0], 0))
        .await
        .is_err());
    assert_eq!(r.count(7, "base:sand")?, 1);
    // 持镐挖石头，掉落按配置是圆石。
    give(&r.a, 1, "wooden_pick", 1).await?;
    let sel = AuthorityCommand::Inv {
        kind: 3,
        slot: 1,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    };
    r.a.submit_command(Mode::Tcp, OpId(60), &sel).await?;
    let (_, stone) =
        r.a.submit_command(Mode::Tcp, OpId(6), &dig([0, 1, 2], 0))
            .await?;
    assert_eq!(stone.placements, 3);
    assert_eq!(r.block((0, 1, 2)).await?, BlockId(0));
    assert_eq!((r.count(7, "cobble")?, r.count(7, "base:sand")?), (1, 1));
    Ok(())
}

fn place(at: [i32; 3]) -> AuthorityCommand {
    AuthorityCommand::PlaceBlock {
        pos: at,
        block: "base:stone".into(),
    }
}

#[tokio::test]
async fn place_needs_stock_and_costs_exactly_one() -> Result<()> {
    let r = rig().await?;
    // 没有库存：拒绝且不放。
    assert!(r
        .a
        .submit_command(Mode::Quic, OpId(1), &place([1, 1, 1]))
        .await
        .is_err());
    assert_eq!(r.block((1, 1, 1)).await?, BlockId(0));
    assert_eq!(r.auth.placements()?, 0);
    give(&r.a, 1, "stone", 2).await?;
    // 够不着的位置：拒绝，库存不动。
    assert!(r
        .a
        .submit_command(Mode::Tcp, OpId(2), &place([14, 1, 14]))
        .await
        .is_err());
    let (_, done) =
        r.a.submit_command(Mode::Tcp, OpId(3), &place([1, 1, 1]))
            .await?;
    assert_eq!(done.placements, 1);
    // 同号重放得原回执，不再扣料。
    let (_, again) =
        r.a.submit_command(Mode::Quic, OpId(3), &place([1, 1, 1]))
            .await?;
    assert_eq!(again, done);
    assert_eq!(r.block((1, 1, 1)).await?, STONE);
    assert_eq!(r.count(7, "base:stone")?, 1);
    // 第二块用完库存，第三块被拒。
    r.a.submit_command(Mode::Tcp, OpId(4), &place([0, 1, 1]))
        .await?;
    assert!(r
        .a
        .submit_command(Mode::Tcp, OpId(5), &place([0, 1, 2]))
        .await
        .is_err());
    assert_eq!(r.count(7, "base:stone")?, 0);
    assert_eq!(r.auth.placements()?, 2);
    Ok(())
}

#[tokio::test]
async fn two_players_racing_for_one_pile_only_one_gets_it() -> Result<()> {
    let r = rig().await?;
    let (_, _, view) =
        r.a.fetch_scene(Mode::Tcp, OpId(901), POS, None, &r.blocks, None)
            .await?;
    let pile = view.drops().next().expect("one pile").id;
    let take = AuthorityCommand::Pickup {
        drop_id: pile,
        expect_drop_rev: 0,
    };
    let (ra, rb) = tokio::join!(
        r.a.submit_command(Mode::Quic, OpId(1), &take),
        r.b.submit_command(Mode::Tcp, OpId(1), &take)
    );
    assert_eq!(ra.is_ok() as u8 + rb.is_ok() as u8, 1, "{ra:?} {rb:?}");
    let (winner, loser, won) = match (ra, rb) {
        (Ok((_, receipt)), _) => ((&r.a, 7), (&r.b, 8), receipt),
        (_, Ok((_, receipt))) => ((&r.b, 8), (&r.a, 7), receipt),
        _ => unreachable!(),
    };
    assert_eq!(won.chunk, POS, "回执给出掉落所在区块");
    assert_eq!(
        r.count(7, "base:iron_ore")? + r.count(8, "base:iron_ore")?,
        5
    );
    assert_eq!(r.count(winner.1, "base:iron_ore")?, 5);
    assert_eq!(r.count(loser.1, "base:iron_ore")?, 0);
    // 赢家同号重放得到原回执，输家换号再抢仍被拒，也不会多出物品。
    let (_, replay) = winner.0.submit_command(Mode::Tcp, OpId(1), &take).await?;
    assert_eq!(replay, won);
    assert!(loser
        .0
        .submit_command(Mode::Quic, OpId(2), &take)
        .await
        .is_err());
    assert_eq!(r.count(winner.1, "base:iron_ore")?, 5);
    assert_eq!(r.count(loser.1, "base:iron_ore")?, 0);
    let (_, _, view) =
        r.a.fetch_scene(Mode::Quic, OpId(902), POS, None, &r.blocks, None)
            .await?;
    assert_eq!(view.drops().count(), 0, "地面上的掉落随之消失");
    Ok(())
}
