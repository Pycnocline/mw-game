//! 回执字节预算：共享回复体只计一次，淘汰后重发得到“需要重新同步”而不是重新执行。
use anyhow::Result;
use mw_network::{
    identity::Identity,
    sync::{Client, Entity, Publication, Scene, SyncService},
    trust::Trust,
    Mode, RequestError, Server,
};
use mw_session::{LedgerConfig, OpId, PlayerId, ReceiptLedger};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, NameTable, Registry};
use std::{
    collections::BTreeMap,
    net::SocketAddr,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

const POS: ChunkPos = ChunkPos::new(-7, 1, 3);

fn blocks() -> Registry {
    let mut r = Registry::new();
    for key in ["base:sand", "base:stone"] {
        r.register(BlockDef::solid(key, 1)).unwrap();
    }
    r
}

fn publication() -> Result<Publication> {
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::from_index(9), BlockId(1));
    let entity = Entity {
        kind: 2,
        pos: [1, 2, 3],
        data: vec![10; 64],
    };
    let scene = Scene {
        pos: POS,
        revision: 12,
        chunk,
        entities: BTreeMap::from([(7, entity)]),
        tones: None,
    };
    Publication::new(
        scene,
        Arc::new(NameTable::from_names(vec![
            "base:air".into(),
            "base:stone".into(),
            "base:sand".into(),
        ])),
    )
}

struct Fixture {
    addr: SocketAddr,
    trust: Trust,
    ledger: Arc<ReceiptLedger>,
    reads: Arc<AtomicUsize>,
    _home: tempfile::TempDir,
}

impl Fixture {
    fn client(&self, n: u8) -> Client {
        Client::new(self.addr, self.trust.clone(), [n; 32])
    }
}

async fn start(cfg: LedgerConfig) -> Result<Fixture> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id).await?;
    let addr = server.local_addr();
    let ledger = ReceiptLedger::new(cfg);
    let reads = Arc::new(AtomicUsize::new(0));
    let (count, shared) = (reads.clone(), publication()?);
    let service = SyncService::with_ledger(
        |ticket, pos| match (ticket, pos) {
            (x, POS) if *x == [1; 32] => Some((PlayerId(3), 11)),
            (x, POS) if *x == [2; 32] => Some((PlayerId(6), 11)),
            _ => None,
        },
        move |_, _| {
            count.fetch_add(1, Ordering::SeqCst);
            Some(shared.clone())
        },
        ledger.clone(),
    );
    tokio::spawn(server.with_sync(service).run());
    Ok(Fixture {
        addr,
        trust: Trust::Pinned(id.fingerprint()),
        ledger,
        reads,
        _home: home,
    })
}

#[tokio::test]
async fn players_share_one_reply_body() -> Result<()> {
    let f = start(LedgerConfig::default()).await?;
    let blocks = blocks();
    f.client(1)
        .fetch(Mode::Quic, OpId(1), POS, None, &blocks)
        .await?;
    f.client(2)
        .fetch(Mode::Quic, OpId(1), POS, None, &blocks)
        .await?;
    let (a, b) = (
        f.ledger.player_bytes(PlayerId(3)),
        f.ledger.player_bytes(PlayerId(6)),
    );
    assert!(a > 0 && b > 0);
    assert!(f.ledger.shared_hits() >= 1, "第二个玩家复用了同一份回复体");
    assert!(f.ledger.total_bytes() < a + b, "全服只计一份回复体");
    Ok(())
}

#[tokio::test]
async fn evicted_receipt_asks_for_resync_on_both_transports_and_never_rereads() -> Result<()> {
    // 先量出一条回执的大小，再把每玩家上限设成“放得下一条半”。
    let probe = start(LedgerConfig::default()).await?;
    probe
        .client(1)
        .fetch(Mode::Quic, OpId(1), POS, None, &blocks())
        .await?;
    let one = probe.ledger.player_bytes(PlayerId(3));
    let f = start(LedgerConfig {
        per_player: one + one / 2,
        total: usize::MAX,
        entry_overhead: 48,
    })
    .await?;
    let blocks = blocks();
    let a = f.client(1);
    a.fetch(Mode::Quic, OpId(1), POS, None, &blocks).await?;
    a.fetch(Mode::Quic, OpId(2), POS, None, &blocks).await?;
    assert_eq!(f.ledger.evictions(), 1, "第二条回执挤掉第一条");
    let reads = f.reads.load(Ordering::SeqCst);
    for mode in [Mode::Quic, Mode::Tcp] {
        let error = a
            .fetch(mode, OpId(1), POS, None, &blocks)
            .await
            .expect_err("被淘汰的操作号不能再重放");
        assert_eq!(
            RequestError::of(&error),
            Some(RequestError::ResyncRequired),
            "{mode:?}"
        );
    }
    assert_eq!(f.reads.load(Ordering::SeqCst), reads, "没有重新读取发布源");
    // 未被淘汰的最新回执仍然原样重放。
    a.fetch(Mode::Tcp, OpId(2), POS, None, &blocks).await?;
    assert_eq!(f.reads.load(Ordering::SeqCst), reads);
    // 新操作号照常工作。
    a.fetch(Mode::Tcp, OpId(3), POS, None, &blocks).await?;
    Ok(())
}

#[tokio::test]
async fn shared_scene_bytes_are_charged_once_but_player_budgets_are_independent() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id).await?;
    let addr = server.local_addr();
    let names = Arc::new(NameTable::from_names(vec!["base:air".into()]));
    let mut scene = Scene {
        pos: POS,
        revision: 1,
        chunk: Chunk::default(),
        entities: [(
            7,
            Entity {
                kind: 2,
                pos: [1, 2, 3],
                data: vec![3; 1024],
            },
        )]
        .into(),
        tones: None,
    };
    let full = Publication::new(scene.clone(), names.clone())?;
    scene.entities.clear();
    let hidden = Publication::new(scene, names)?;
    let ledger = ReceiptLedger::new(LedgerConfig::default());
    let service = SyncService::with_ledger(
        |ticket, pos| {
            (pos == POS && *ticket == [ticket[0]; 32]).then_some((PlayerId(ticket[0].into()), 1))
        },
        move |p, _| {
            Some(if p == PlayerId(3) {
                hidden.clone()
            } else {
                full.clone()
            })
        },
        ledger.clone(),
    );
    let metrics = service.reply_metrics();
    let locks = service.lock_metrics();
    let task = tokio::spawn(server.with_sync(service).run());
    let client = |n| Client::new(addr, Trust::Pinned(id.fingerprint()), [n; 32]);
    let blocks = Registry::new();
    let a = client(1);
    let (_, _, first) = a.fetch(Mode::Quic, OpId(1), POS, None, &blocks).await?;
    let charged = ledger.total_bytes();
    assert!(charged > 1024);
    let (_, _, other) = client(2)
        .fetch(Mode::Tcp, OpId(2), POS, None, &blocks)
        .await?;
    assert_eq!(first, other);
    assert_eq!(ledger.player_bytes(PlayerId(1)), charged);
    assert_eq!(ledger.player_bytes(PlayerId(2)), charged);
    assert_eq!(ledger.shared_hits(), 1);
    assert!(ledger.total_bytes() > charged && ledger.total_bytes() < charged * 2);

    // 同一坐标、同一修订号，授权可见内容不同，不得命中前两位玩家的帧。
    let (_, _, limited) = client(3)
        .fetch(Mode::Tcp, OpId(1), POS, None, &blocks)
        .await?;
    assert!(limited.scene().entities.is_empty());
    assert_eq!(ledger.shared_hits(), 1);
    let (_, _, hidden_replay) = client(3)
        .fetch(Mode::Quic, OpId(1), POS, None, &blocks)
        .await?;
    assert_eq!(hidden_replay, limited);
    let (_, _, replay) = a.fetch(Mode::Tcp, OpId(1), POS, None, &blocks).await?;
    assert_eq!(first, replay);
    assert_eq!(metrics.outcomes(), (3, 2, 0));
    assert_eq!(locks.snapshot().0, 8);
    // 同号异载荷的冲突不计为回放命中或退役。
    let err = a
        .fetch(Mode::Tcp, OpId(1), POS, Some(&first), &blocks)
        .await
        .unwrap_err();
    assert_eq!(RequestError::of(&err), Some(RequestError::Rejected));
    assert_eq!(metrics.outcomes(), (3, 2, 0));
    task.abort();
    Ok(())
}

#[tokio::test]
async fn shared_budget_evicts_the_heaviest_player_across_session_shards() -> Result<()> {
    // 玩家 3 和 6 落在不同会话分组。同一份整帧加两份请求头恰好占满全服预算。
    let blocks = blocks();
    let probe = start(LedgerConfig::default()).await?;
    let reader = probe.client(1);
    for n in [1, 2] {
        reader.fetch(Mode::Tcp, OpId(n), POS, None, &blocks).await?;
    }
    let total = probe.ledger.total_bytes();
    let f = start(LedgerConfig {
        total,
        ..LedgerConfig::default()
    })
    .await?;
    let (a, b) = (f.client(1), f.client(2));
    // 倒序完成，最小操作号与最早写入的记录不同。
    let (_, _, original) = a.fetch(Mode::Quic, OpId(2), POS, None, &blocks).await?;
    a.fetch(Mode::Tcp, OpId(1), POS, None, &blocks).await?;
    assert_eq!(f.ledger.total_bytes(), total);
    assert_eq!(f.ledger.evictions(), 0);
    b.fetch(Mode::Tcp, OpId(1), POS, None, &blocks).await?;
    assert_eq!(f.ledger.evictions(), 1);
    assert_eq!(f.ledger.total_bytes(), total);
    assert_eq!(
        f.ledger.player_bytes(PlayerId(3)),
        f.ledger.player_bytes(PlayerId(6))
    );

    let err = a
        .fetch(Mode::Quic, OpId(1), POS, None, &blocks)
        .await
        .unwrap_err();
    assert_eq!(RequestError::of(&err), Some(RequestError::ResyncRequired));
    // 另一名玩家的同号回执和被淘汰玩家的后续回执仍可跨协议回放。
    for (client, mode, op) in [(&b, Mode::Quic, 1), (&a, Mode::Tcp, 2)] {
        let (_, _, view) = client.fetch(mode, OpId(op), POS, None, &blocks).await?;
        assert_eq!(view, original);
    }
    assert_eq!(f.reads.load(Ordering::SeqCst), 3);
    Ok(())
}
