//! 场地：单机搭好的熔星炉存档，和一个照桌面端做事的客户端。
use crate::voxel_app::players::*;
use mw_items::{ItemRegistry, PlayerInv};
use mw_net::{Mode, RemoteChunkSource, RemoteConfig, SessionCmd, SessionEvent, Trust};
use mw_net_glue::scene_drop;
use mw_network::authority::AuthorityService;
use mw_network::identity::Identity;
use mw_play::{PackConfig, RemoteCmd, Survival, WorldProfile};
use mw_player::FrameInput;
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_space_store::SpaceKey;
use mw_stream::StreamConfig;
use mw_world::{BlockId, Chunk, ChunkPos};
use std::path::Path;

pub(super) const DT: f32 = 1.0 / 60.0;
/// 平坦世界的地面高度。
pub(super) const SURFACE: i32 = 64;
/// 控制器。炉心在它北边 50 格。
const AT: BlockPos = BlockPos::new(8, SURFACE + 2, 58);
/// 登环桥上多放的一块石头，玩家从这里进服。环在它北边几格。
const START: BlockPos = BlockPos::new(AT.x, AT.y + 42, AT.z - 34);

/// 盖住整座熔星炉的区块。
pub(super) fn area() -> impl Iterator<Item = ChunkPos> {
    let columns = (-7..=7).flat_map(|x| (-7..=7).map(move |z| (x, z)));
    columns.flat_map(|(x, z)| (3..=18).map(move |y| ChunkPos::new(x, y, z)))
}

/// 单机里搭好一座熔星炉存盘。
pub(super) fn build(dir: &Path) {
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

pub(super) struct Client {
    pub(super) game: VoxelGame,
    pub(super) peers: Peers,
    pub(super) session: NetSession,
    pub(super) corrections: usize,
    items: std::sync::Arc<ItemRegistry>,
    /// 服务端给的背包。
    pub(super) bag: PlayerInv,
    /// 最近一次右键打开的箱子。
    pub(super) opened: Option<BlockPos>,
    /// 最近一次右键打开的机器。
    pub(super) window: Option<BlockPos>,
    /// 刚问到的机器内容。
    pub(super) machine: Option<(BlockPos, mw_play::MachineWindow)>,
}

impl Client {
    pub(super) fn join(
        auth: &AuthorityService,
        addr: std::net::SocketAddr,
        id: &Identity,
        me: u8,
    ) -> Self {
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
        let items = game.shared_catalog().0;
        Self {
            game,
            peers: Peers::default(),
            session,
            corrections: 0,
            items,
            bag: PlayerInv::new(),
            opened: None,
            window: None,
            machine: None,
        }
    }

    pub(super) fn frame(&mut self, input: &FrameInput) {
        for event in self.session.poll_events() {
            match event {
                SessionEvent::StateChanged(state) => self.peers.connection(&state),
                SessionEvent::Spawn { feet } => self.game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated {
                    pos,
                    revision,
                    chunk,
                    drops,
                    ..
                } => {
                    let drops = drops.into_iter().map(scene_drop);
                    self.game.apply_remote_scene(pos, revision, chunk, drops)
                }
                SessionEvent::ChunkRevoked { pos } => self.game.revoke_remote_scene(pos),
                SessionEvent::DeckBlocks { space, change } => {
                    let done = match &change {
                        mw_net::DeckChange::Whole(all) => {
                            self.game.apply_remote_deck_blocks(space, all)
                        }
                        mw_net::DeckChange::Cells(cells) => {
                            self.game.apply_remote_deck_cells(space, cells)
                        }
                    };
                    done.unwrap()
                }
                SessionEvent::Decks { list, received } => {
                    let decks = mw_play::RemoteDecks {
                        now_ms: list.now_ms,
                        received,
                        rings: list.rings.into_iter().map(|r| (r.key, r.note)).collect(),
                        forges: list.forges,
                    };
                    self.game.apply_remote_decks(&decks).unwrap()
                }
                SessionEvent::Presence {
                    correction,
                    players,
                    received,
                    ..
                } => {
                    if let Some(c) = &correction {
                        self.corrections += 1;
                        correct(&mut self.game, &self.session, c);
                    }
                    self.peers.apply(&self.game, players, received)
                }
                SessionEvent::Helm(tell) => self.game.apply_helm(&tell),
                SessionEvent::Vehicles(frame) => {
                    self.game.apply_remote_vehicles(&frame);
                }
                SessionEvent::Inventory { data, .. } => {
                    self.bag = mw_play::decode_server_inventory(&self.items, &data).unwrap();
                }
                SessionEvent::ChestContents { pos, data, .. } => {
                    let at = BlockPos::new(pos[0], pos[1], pos[2]);
                    self.game.install_remote_chest(at, &data.unwrap()).unwrap();
                }
                SessionEvent::MachineContents { pos, data, .. } => {
                    let win = data.and_then(|d| mw_play::MachineWindow::decode(&d).ok());
                    let at = BlockPos::new(pos[0], pos[1], pos[2]);
                    self.machine = win.map(|w| (at, w));
                }
                SessionEvent::MachineQueryFailed { error, .. } => eprintln!("问不到：{error}"),
                SessionEvent::ChestQueryFailed { error, .. } => eprintln!("打不开：{error}"),
                SessionEvent::CommandErr { error, .. } => eprintln!("被拒：{error}"),
                _ => {}
            }
        }
        let mut hands = Survival {
            inv: &mut self.bag,
            items: &self.items,
            mode: mw_play::Mode::Survival,
        };
        let out = self.game.frame_with(input, DT, &mut hands);
        for note in out.notices {
            eprintln!("提示：{note}");
        }
        if let Some(at) = out.chest {
            self.opened = Some(at);
            self.look_inside(at);
        }
        self.window = out.opened.or(self.window);
        let mut cmds = self.game.remote_use_cmds();
        cmds.extend(self.game.remote_pickups((DT * 1000.0) as u32));
        for cmd in cmds {
            let cmd = match cmd {
                RemoteCmd::Deck(edit) => SessionCmd::Deck(edit),
                RemoteCmd::Pickup { drop_id } => SessionCmd::Pickup { drop_id },
                _ => continue,
            };
            self.session.send(cmd);
        }
        self.session.ask_vehicles(self.game.vehicle_ask());
        self.session.steer(self.game.helm_ask());
        self.peers.send(&self.game, Some(&self.session));
        self.session.set_loaded_chunks(self.game.loaded_chunks());
    }

    /// 向服务端要一次箱子的内容。
    pub(super) fn look_inside(&self, at: BlockPos) {
        self.session.query_chest([at.x, at.y, at.z]);
    }

    /// 箱子里一共几件；内容还没到时为 `None`。
    pub(super) fn inside(&mut self, at: BlockPos) -> Option<u32> {
        let chest = self.game.chest_at(at)?;
        let chest = chest.read().unwrap();
        Some(chest.slots().iter().flatten().map(|s| s.count).sum())
    }

    pub(super) fn item(&self, name: &str) -> mw_items::ItemId {
        self.items.id(name).unwrap()
    }

    /// 脚下那座环上的一格。
    pub(super) fn cell(&self, space: u32, at: BlockPos) -> Option<BlockId> {
        self.game.space_block(SpaceKey(space), at)
    }
}
