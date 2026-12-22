//! 两个真实客户端连一台真实服务端：两边都看到熔星炉的环，一人走上去，另一人看着他跟着环转。
use super::*;
use mw_net::{Mode, PlayerId, RemoteChunkSource, RemoteConfig, SessionEvent, Trust};
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_network::{identity::Identity, Server};
use mw_play::{PackConfig, WorldProfile};
use mw_player::{FrameInput, MoveInput};
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_stream::StreamConfig;
use mw_world::{Chunk, ChunkPos};
use std::path::Path;

const DT: f32 = 1.0 / 60.0;
/// 平坦世界的地面高度。
const SURFACE: i32 = 64;
/// 控制器。炉心在它北边 50 格。
const AT: BlockPos = BlockPos::new(8, SURFACE + 2, 58);
/// 登环桥上多放的一块石头，玩家从这里进服。环在它北边几格。
const START: BlockPos = BlockPos::new(AT.x, AT.y + 42, AT.z - 34);

/// 盖住整座熔星炉的区块。
fn area() -> impl Iterator<Item = ChunkPos> {
    let columns = (-7..=7).flat_map(|x| (-7..=7).map(move |z| (x, z)));
    columns.flat_map(|(x, z)| (3..=18).map(move |y| ChunkPos::new(x, y, z)))
}

/// 单机里搭好一座熔星炉存盘。
fn build(dir: &Path) {
    let cfg = StreamConfig {
        radius_h: 8,
        radius_v: 13,
        threads: 4,
        ..Default::default()
    };
    let models = crate::voxel_pack::models().0;
    let profile = WorldProfile::stable();
    let packs = PackConfig::default();
    let dir = Some(dir.to_path_buf());
    let mut game =
        VoxelGame::open_with_preset(&models, dir, 5, cfg, profile, packs, "flat").unwrap();
    let far = [-90, 90].map(|d| BlockPos::new(AT.x + d, AT.y + 190, AT.z - 50));
    let end = Instant::now() + Duration::from_secs(300);
    let wait = |game: &mut VoxelGame, done: &mut dyn FnMut(&mut VoxelGame) -> bool| {
        while !done(game) {
            assert!(Instant::now() < end, "单机搭不完");
            game.frame(&FrameInput::default(), DT);
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    wait(&mut game, &mut |g| {
        far.iter().chain([&AT]).all(|&p| g.block(p).is_some())
    });
    let id = |g: &VoxelGame, name| g.registry().lookup(name).unwrap();
    let controller = id(&game, "base:star_forge_core_controller");
    game.set_block(AT, controller).unwrap();
    game.frame(&FrameInput::default(), DT);
    assert!(game.megabuild_start(AT) > 100_000);
    wait(&mut game, &mut |g| {
        g.megabuild_tick();
        g.megabuild_remaining() == 0
    });
    let stone = id(&game, "base:stone");
    game.set_block(START, stone).unwrap();
    game.save().unwrap();
    let spawn = [START.x, START.y, START.z].map(i64::from);
    let edit = |s: &mut DirStore| {
        // 单机建好的环不带过去，让服务端自己认出成形、自己建。
        s.remove_state("spaces").unwrap();
        // 服务端只认存过的区块，没动过的补成空的。
        for pos in area() {
            if s.get(pos).unwrap().is_none() {
                s.put(pos, &Chunk::default());
            }
        }
        s.update_meta(|m| m.spawn = Some(spawn)).unwrap();
        s.flush().unwrap();
    };
    game.with_save_store(edit).unwrap();
}

struct Client {
    game: VoxelGame,
    peers: Peers,
    session: NetSession,
    corrections: usize,
}

impl Client {
    fn join(auth: &AuthorityService, addr: std::net::SocketAddr, id: &Identity, me: u8) -> Self {
        let (source, requests) = RemoteChunkSource::pair();
        let need = auth.requirements().clone();
        let cfg = StreamConfig {
            radius_h: 2,
            radius_v: 2,
            threads: 1,
            ..Default::default()
        };
        let game = VoxelGame::open_remote(
            &crate::voxel_pack::models().0,
            source.clone(),
            Vec3::new(0.5, 4.0, 0.5),
            cfg,
            mw_play::pack_config_from_requirements(&need).unwrap(),
        )
        .unwrap();
        let config = RemoteConfig {
            addr,
            trust: Trust::Pinned(id.fingerprint()),
            ticket: [me; 32],
            mode: Mode::Tcp,
            expected_packs: need,
            appearance_pack: None,
        };
        let session =
            NetSession::connect_with_source(config, game.registry_arc(), source, requests);
        Self {
            game,
            peers: Peers::default(),
            session,
            corrections: 0,
        }
    }

    fn frame(&mut self, input: &FrameInput) {
        for event in self.session.poll_events() {
            match event {
                SessionEvent::StateChanged(state) => self.peers.connection(&state),
                SessionEvent::Spawn { feet } => self.game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated { pos, chunk, .. } => {
                    self.game.apply_remote_chunk(pos, chunk)
                }
                SessionEvent::DeckBlocks { space, blocks } => {
                    self.game.apply_remote_deck_blocks(space, &blocks).unwrap()
                }
                SessionEvent::Decks { list, received } => {
                    let decks = mw_play::RemoteDecks {
                        now_ms: list.now_ms,
                        received,
                        rings: list.rings,
                        forges: list.forges,
                    };
                    self.game.apply_remote_decks(&decks).unwrap()
                }
                SessionEvent::Presence {
                    correction,
                    players,
                    received,
                } => {
                    self.corrections += usize::from(correction.is_some());
                    self.peers
                        .apply(&mut self.game, correction, players, received)
                }
                _ => {}
            }
        }
        self.game.frame(input, DT);
        self.peers.send(&self.game, Some(&self.session));
        self.session.set_loaded_chunks(self.game.loaded_chunks());
    }
}

/// 两边一起按真实时间推进，直到 `done`。
fn run(
    pair: &mut [Client; 2],
    what: &str,
    seconds: u64,
    input: impl Fn(&mut Client) -> FrameInput,
    mut done: impl FnMut(&mut [Client; 2]) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(seconds);
    while !done(pair) {
        let state = pair.each_ref().map(|c| {
            let me = c.game.player();
            (me.body.pos, c.game.deck_pose(), c.corrections)
        });
        assert!(Instant::now() < end, "等不到：{what}；{state:?}");
        let next = Instant::now() + Duration::from_secs_f32(DT);
        let walk = input(&mut pair[0]);
        pair[0].frame(&walk);
        pair[1].frame(&FrameInput::default());
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
}

fn still(_: &mut Client) -> FrameInput {
    FrameInput::default()
}

#[test]
fn one_walks_onto_the_turning_ring_and_the_other_sees_it() {
    let home = tempfile::tempdir().unwrap();
    let save = home.path().join("save");
    build(&save);

    let mut grants = AuthorityGrants::new();
    for me in [1, 2] {
        for pos in area() {
            let ticket = hash_ticket(&[me; 32]);
            grants.grant(ticket, PlayerId(me.into()), 1, pos).unwrap();
        }
    }
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&save, grants)).unwrap();
    let id = Identity::load_or_create(&home.path().join("id")).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let bind = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id);
    let server = rt.block_on(bind).unwrap().with_authority(auth.clone());
    let addr = server.local_addr();
    rt.spawn(server.run());
    let clock = {
        let _inside = rt.enter();
        auth.spawn_ticker(Duration::from_millis(50))
    };

    let mut pair = [1, 2].map(|me| Client::join(&auth, addr, &id, me));
    run(&mut pair, "两边都看到环", 120, still, |pair| {
        pair.iter()
            .all(|c| c.game.remote_ready() && c.game.ring_landing().is_some())
    });

    // 一直朝北走，踏上环为止。
    let north = |c: &mut Client| {
        c.game.player_mut().look.yaw = 0.0;
        FrameInput {
            movement: MoveInput {
                forward: 1.0,
                ..Default::default()
            },
            ..Default::default()
        }
    };
    run(&mut pair, "走上环", 60, north, |pair| {
        pair[0].game.deck_pose().is_some()
    });

    // 站着不动十秒：一直在环上，环带着人走，服务端没有往回拉。
    let first = pair[0].game.player().body.pos;
    let before = pair[0].corrections;
    let start = Instant::now();
    let mut worst = 0.0f32;
    let mut seen = 0;
    run(&mut pair, "站着", 30, still, |pair| {
        assert!(pair[0].game.deck_pose().is_some(), "从环上掉下来了");
        let on = pair[0].game.deck_pose().unwrap();
        let there = pair[0].game.deck_point(on.space, on.feet).unwrap();
        let eye = pair[1].game.player().camera().eye;
        let shown = pair[1].peers.avatars(&pair[1].game, eye);
        if let Some(him) = shown.iter().find(|a| a.id == 1) {
            if start.elapsed() > Duration::from_secs(3) {
                seen += 1;
                worst = worst.max(him.feet.distance(there));
            }
        }
        start.elapsed() > Duration::from_secs(10)
    });
    assert!(seen > 100, "另一人没看到他：{seen}");
    assert!(worst < 0.4, "两边看到的位置差 {worst} 格");
    assert_eq!(pair[0].corrections, before, "站着不动不该被拉回");
    let rode = pair[0].game.player().body.pos.distance(first);
    assert!(rode > 8.0, "十秒只被带走 {rode} 格");
    eprintln!("被带走 {rode} 格，两边差 {worst} 格，看到 {seen} 帧");
    clock.abort();
}
