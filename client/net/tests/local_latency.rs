//! 本地会话里从发出操作到看见结果要等多久。推进线程照常每 50 毫秒走一拍。
use mw_net::{
    LocalConfig, NetSession, PackRequirements, PlayerId, PlayerPose, PredictionId,
    RemoteChunkSource, SessionCmd, SessionEvent, SessionState, ENGINE_VERSION,
};
use mw_network::authority::{
    hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, Chunk, ChunkPos, ChunkSource, LocalPos, Registry, AIR};
use std::{
    collections::BTreeSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

const HOME: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };
/// 三个区块外，另一名玩家待的地方。
const AWAY: ChunkPos = ChunkPos { x: 3, y: 0, z: 0 };
const ME: [u8; 32] = [7; 32];
const OTHER: [u8; 32] = [8; 32];
const CHEST: [i32; 3] = [2, 1, 0];
/// 从按下到看见结果的上限（#2828）。
const LIMIT: Duration = Duration::from_millis(50);

/// 一格 60 个 `cobble` 的箱子，`chests` 域 v4：版本、记录数、坐标、格数、格容量覆盖、各格。
fn chest() -> Vec<u8> {
    let mut out = vec![4];
    out.extend(1u32.to_le_bytes());
    out.extend(CHEST.iter().flat_map(|v| v.to_le_bytes()));
    out.extend(1u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(6u16.to_le_bytes());
    out.extend(b"cobble");
    out.extend(60u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out
}

/// 按发出到看见的耗时排好序，打印，返回第二慢的：偶尔一次被别的进程挤住不算。
fn spread(what: &str, mut took: Vec<Duration>) -> Duration {
    took.sort();
    let [mid, high, max] = [took.len() / 2, took.len() - 2, took.len() - 1].map(|i| took[i]);
    println!("{what}：中位 {mid:.1?}，第二慢 {high:.1?}，最慢 {max:.1?}");
    high
}

/// 发一个操作，等到 `seen`，返回耗时。
fn time(
    session: &NetSession,
    cmd: SessionCmd,
    seen: impl FnMut(&SessionEvent) -> bool,
) -> Duration {
    let since = Instant::now();
    let sent = session.send(cmd);
    until(session, since, sent, seen)
}

fn until(
    eye: &NetSession,
    since: Instant,
    sent: Option<PredictionId>,
    mut seen: impl FnMut(&SessionEvent) -> bool,
) -> Duration {
    while since.elapsed() < Duration::from_secs(20) {
        for event in eye.poll_events() {
            if let SessionEvent::CommandErr {
                prediction, error, ..
            } = &event
            {
                assert_ne!(Some(*prediction), sent, "操作被拒：{error}");
            }
            if seen(&event) {
                return since.elapsed();
            }
        }
        std::thread::sleep(Duration::from_micros(500));
    }
    panic!("二十秒内没看见结果");
}

/// 服务端推进线程，丢弃时停下。
struct Ticker(Arc<AtomicBool>, Option<std::thread::JoinHandle<()>>);

impl Ticker {
    fn start(auth: Arc<AuthorityService>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let seen = stop.clone();
        let thread = std::thread::spawn(move || {
            while !seen.load(Ordering::Relaxed) {
                auth.tick().unwrap();
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        Self(stop, Some(thread))
    }
}

impl Drop for Ticker {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
        let _ = self.1.take().map(|t| t.join());
    }
}

/// 存一个四块区块长的平台，家里放一只箱子。返回目录、方块表和两名玩家的服务。
fn world() -> (tempfile::TempDir, Arc<Registry>, Arc<AuthorityService>) {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("world");
    let mut blocks = Registry::new();
    let stone = blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let chest_block = blocks.register(BlockDef::solid("base:chest", 1)).unwrap();
    let mut store = DirStore::create(&dir, &blocks, WorldMeta::default()).unwrap();
    for cx in 0..=AWAY.x {
        let mut floor = Chunk::default();
        for x in 0..16 {
            for z in 0..16 {
                floor.set(LocalPos::new(x, 0, z), stone);
            }
        }
        if cx == 0 {
            floor.set(LocalPos::new(2, 1, 0), chest_block);
        }
        store.put(ChunkPos::new(cx, 0, 0), &floor);
    }
    store.write_state("chests", &chest()).unwrap();
    store.flush().unwrap();
    drop(store);
    let mut grants = AuthorityGrants::new();
    for (ticket, id, spawn) in [(ME, 1, HOME), (OTHER, 2, AWAY)] {
        for cx in 0..=AWAY.x {
            let pos = ChunkPos::new(cx, 0, 0);
            if pos != spawn {
                grants
                    .grant(hash_ticket(&ticket), PlayerId(id), 1, pos)
                    .unwrap();
            }
        }
        grants
            .grant(hash_ticket(&ticket), PlayerId(id), 1, spawn)
            .unwrap();
    }
    grants.grant_commands(PlayerId(2), [CommandPerm::SetBlock]);
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants)).unwrap();
    (home, Arc::new(blocks), auth)
}

/// 进世界，等到有落点、背包和全部区块。返回会话、落点和背包修订。
fn enter(
    auth: &Arc<AuthorityService>,
    blocks: &Arc<Registry>,
    ticket: [u8; 32],
) -> (NetSession, [f32; 3], u64) {
    let (source, wanted) = RemoteChunkSource::pair();
    let cfg = LocalConfig {
        service: auth.clone(),
        ticket,
        expected_packs: PackRequirements::empty(ENGINE_VERSION),
    };
    let session = NetSession::connect_local(cfg, blocks.clone(), source.clone(), wanted);
    let since = Instant::now();
    let (mut feet, mut rev, mut have) = (None, None, BTreeSet::new());
    let all: Vec<_> = (0..=AWAY.x).map(|x| ChunkPos::new(x, 0, 0)).collect();
    while feet.is_none() || rev.is_none() || have.len() < all.len() {
        assert!(
            since.elapsed() < Duration::from_secs(10),
            "没进世界：{feet:?} {rev:?} {have:?}"
        );
        for event in session.poll_events() {
            match event {
                SessionEvent::Spawn { feet: at } => {
                    feet = Some(at);
                    session.set_pose(Some(PlayerPose {
                        feet: at,
                        ..Default::default()
                    }));
                }
                SessionEvent::ChunkUpdated { pos, .. } => {
                    have.insert(pos);
                }
                SessionEvent::Inventory { revision, .. } => rev = Some(revision),
                SessionEvent::StateChanged(SessionState::Disconnected { reason }) => {
                    panic!("{reason}")
                }
                _ => {}
            }
        }
        for pos in &all {
            if !have.contains(pos) {
                let _ = source.try_generate(*pos);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    session.set_loaded_chunks(all);
    (session, feet.unwrap(), rev.unwrap())
}

#[test]
fn results_show_within_a_tick() {
    let (_home, blocks, auth) = world();
    let _ticker = Ticker::start(auth.clone());
    let (me, _, mut rev) = enter(&auth, &blocks, ME);
    let (other, _, _) = enter(&auth, &blocks, OTHER);
    let (mut dig, mut take, mut open, mut far) = (vec![], vec![], vec![], vec![]);
    for i in 0..12u64 {
        // 错开和各种定时器的相位。
        let pause = |step| std::thread::sleep(Duration::from_millis(40 + step * i));
        let [x, z] = [1 + i as i32 % 4, 1 + i as i32 / 4];
        let gone = move |chunk: &Chunk| chunk.get(LocalPos::new(x as u8, 0, z as u8)) == AIR;
        pause(13);
        dig.push(time(&me, SessionCmd::BreakBlock { pos: [x, 0, z] }, |e| {
            matches!(e, SessionEvent::ChunkUpdated { pos, chunk, .. } if *pos == HOME && gone(chunk))
        }));
        pause(11);
        // 别人在三个区块外用指令改一格，我多久看见。
        let since = Instant::now();
        other.send_server_command(format!("/setblock {} 0 {z} air", AWAY.x * 16 + x));
        far.push(until(&me, since, None, |e| {
            matches!(e, SessionEvent::ChunkUpdated { pos, chunk, .. } if *pos == AWAY && gone(chunk))
        }));
        other.poll_events();
        pause(17);
        for event in me.poll_events() {
            if let SessionEvent::Inventory { revision, .. } = event {
                rev = revision;
            }
        }
        let cmd = SessionCmd::Container {
            pos: CHEST,
            kind: 2,
            slot: 0,
            count: 1,
            expect_rev: 0,
        };
        let old = rev;
        take.push(time(&me, cmd, |e| match e {
            SessionEvent::Inventory { revision, .. } if *revision > old => {
                rev = *revision;
                true
            }
            _ => false,
        }));
        pause(7);
        let since = Instant::now();
        me.query_chest(CHEST);
        open.push(until(&me, since, None, |e| {
            matches!(e, SessionEvent::ChestContents { .. })
        }));
    }
    let worst = [
        spread("挖掉一格到区块更新", dig),
        spread("点箱格到背包更新", take),
        spread("开箱到看见内容", open),
        spread("别人在三个区块外改一格到我看见", far),
    ];
    assert!(worst.iter().all(|t| *t <= LIMIT), "超过 {LIMIT:?}");
}
