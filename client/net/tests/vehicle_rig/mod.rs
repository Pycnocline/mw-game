//! 载具联机测试的场地：一辆车、两个客户端和按墙钟推进的服务端。
mod trunk;

use glam::{Quat, Vec3};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_net::{
    Aboard, NetSession, PlayerPose, RemoteChunkSource, RemoteConfig, SessionCmd, SessionEvent,
    VisiblePlayer,
};
use mw_network::authority::AuthorityService;
use mw_play::{default_items, Mode, PackConfig, RemoteCmd, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_scene::voxel::models::Models;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use trunk::{trunk_bytes, MILL, TRUNK};

pub const FLOOR: i32 = 4;
pub const CORE: BlockPos = BlockPos { x: 8, y: 7, z: 9 };

pub fn chunks() -> Vec<ChunkPos> {
    let row = |z| (-1..=1).map(move |x| ChunkPos::new(x, 0, z));
    (-6..=1).flat_map(row).collect()
}

/// 石头平地上停着一辆朝北的小车，后半截是能站人的平板。
pub fn terrain(blocks: &Registry) -> BTreeMap<ChunkPos, Chunk> {
    let id = |name: &str| blocks.lookup(name).unwrap();
    let mut all: BTreeMap<ChunkPos, Chunk> = BTreeMap::new();
    for c in chunks() {
        let chunk = all.entry(c).or_default();
        for x in 0..16 {
            for z in 0..16 {
                chunk.set(BlockPos::new(x, FLOOR, z).local(), id("base:stone"));
            }
        }
    }
    let mut put = |d: [i32; 3], block| {
        let p = CORE.offset(d);
        all.entry(p.chunk()).or_default().set(p.local(), block);
    };
    for x in -1..=1 {
        for z in -3..=3 {
            put([x, -1, z], id("base:planks"));
        }
    }
    for x in [-2, 2] {
        for z in [-3, 3] {
            put([x, -1, z], id("base:planks"));
            put([x, -2, z], id("base:vehicle_wheel"));
        }
    }
    put(TRUNK, id("base:chest"));
    put(MILL, id("base:crusher"));
    put([0, 0, -2], id("base:vehicle_engine"));
    put(
        [0, 0, 0],
        blocks.variant(id("base:vehicle_core"), 2).unwrap(),
    );
    all
}

pub struct Client {
    pub game: VoxelGame,
    pub session: NetSession,
    pub others: Vec<VisiblePlayer>,
    pub corrected: u32,
    /// 手里的东西。为空时用固定的快捷栏。
    pub bag: Option<(PlayerInv, ItemRegistry)>,
    pub ready: bool,
    /// 最近一次右键打开的箱子。
    pub opened: Option<BlockPos>,
    /// 右键的机器，服务端已经答话。这里的服务端不带工厂，内容在服务端自己的测试里核对。
    pub machine: Option<BlockPos>,
}

impl Client {
    pub fn join(cfg: RemoteConfig) -> Self {
        let (source, requests) = RemoteChunkSource::pair();
        let game = VoxelGame::open_remote(
            &Models::default(),
            source.clone(),
            Vec3::ZERO,
            Default::default(),
            PackConfig::default(),
        )
        .unwrap();
        let registry: Arc<_> = game.registry_arc();
        let session = NetSession::connect_with_source(cfg, registry, source, requests);
        session.set_loaded_chunks(chunks());
        Self {
            game,
            session,
            others: Vec::new(),
            corrected: 0,
            bag: None,
            ready: false,
            opened: None,
            machine: None,
        }
    }

    /// 和桌面端每帧做的一样：收事件、走一帧、交出位置和命令。
    pub fn frame(&mut self, input: &FrameInput, dt: f32) {
        let game = &mut self.game;
        for ev in self.session.poll_events() {
            match ev {
                SessionEvent::Spawn { feet } => game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated {
                    pos,
                    revision,
                    chunk,
                    ..
                } => game.apply_remote_scene(pos, revision, chunk, []),
                SessionEvent::Vehicles(frame) => {
                    let stirred = game.apply_remote_vehicles(&frame);
                    self.session.refresh_chunks(stirred);
                }
                SessionEvent::Presence {
                    correction,
                    players,
                    ..
                } => {
                    self.others = players;
                    if let Some(c) = correction {
                        self.corrected += 1;
                        match c.pose.aboard {
                            Some(a) => {
                                game.correct_position(c.pose.feet, Some((a.space, a.feet)));
                            }
                            None => {
                                let feet = game.replay_walk(c.pose.feet, &c.after);
                                self.session.retrace(&feet);
                            }
                        }
                    }
                }
                SessionEvent::ChestContents { pos, data, .. } => {
                    let at = BlockPos::new(pos[0], pos[1], pos[2]);
                    let data = data.expect("箱子在");
                    game.install_remote_chest(at, &data).unwrap();
                }
                SessionEvent::MachineContents { pos, .. } => {
                    let at = BlockPos::new(pos[0], pos[1], pos[2]);
                    self.machine = Some(at);
                }
                SessionEvent::MachineQueryFailed { error, .. } => println!("机器打不开：{error}"),
                SessionEvent::ChestQueryFailed { error, .. } => println!("打不开：{error}"),
                SessionEvent::CommandErr { error, .. } => println!("被拒：{error}"),
                _ => {}
            }
        }
        let out = match &mut self.bag {
            Some((inv, items)) => {
                let mode = Mode::Survival;
                let mut hands = Survival { inv, items, mode };
                game.frame_with(input, dt, &mut hands)
            }
            None => game.frame(input, dt),
        };
        for note in out.notices {
            println!("提示：{note}");
        }
        // 桌面端也是右键时要一次内容，到了再开窗。
        if let Some(at) = out.chest {
            self.opened = Some(at);
            self.session.query_chest([at.x, at.y, at.z]);
        }
        if let Some(at) = out.opened {
            self.session.query_machine([at.x, at.y, at.z]);
        }
        self.ready = game.remote_ready();
        for cmd in game.remote_use_cmds() {
            let cmd = match cmd {
                RemoteCmd::Vehicle { op, id, pos } => SessionCmd::Vehicle { op, id, pos },
                RemoteCmd::Deck(edit) => SessionCmd::Deck(edit),
                _ => continue,
            };
            self.session.send(cmd);
        }
        let player = game.player();
        let pose = self.ready.then(|| PlayerPose {
            feet: player.body.pos.as_vec3().to_array(),
            yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.look.pitch,
            aboard: game.deck_pose().map(|d| Aboard {
                space: d.space,
                feet: d.feet,
                yaw: d.yaw,
                pitch: d.pitch,
            }),
            lift: None,
            crouching: player.body.crouching,
        });
        self.session.set_pose(pose);
        self.session.ask_vehicles(game.vehicle_ask());
    }

    /// 手里拿上一件 `item`，和服务端背包里的一样。
    #[allow(dead_code)]
    pub fn hold(&mut self, item: &str) {
        let (items, _) = default_items().unwrap();
        let stack = ItemStack::new(items.id(item).unwrap(), 1);
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        inv.inv.set(0, Some(stack));
        self.bag = Some((inv, items));
    }

    pub fn look_at(&mut self, at: Vec3) {
        let to = (at.as_dvec3() - self.game.player().camera().eye).as_vec3();
        let look = &mut self.game.player_mut().look;
        look.yaw = to.x.atan2(-to.z);
        look.pitch = to.y.atan2(to.x.hypot(to.z));
    }

    /// 这个客户端看到的载具上有几格方块。
    #[allow(dead_code)]
    pub fn cells(&self) -> usize {
        let Some(&key) = self.game.vehicles().first() else {
            return 0;
        };
        let around = (-6..=6).flat_map(|x| (-6..=6).map(move |z| (x, z)));
        around
            .flat_map(|(x, z)| (-4..=4).map(move |y| BlockPos::new(x, y, z)))
            .filter(|p| self.game.space_block(key, *p).is_some_and(|b| b.0 != 0))
            .count()
    }

    /// 这个客户端看到的载具，和它画在哪。
    pub fn car(&self) -> Option<(Vec3, Quat)> {
        let pose = self.game.vehicle_pose(*self.game.vehicles().first()?)?;
        let at = Vec3::from(pose.at.map(|v| v as f32));
        Some((at, Quat::from_array(pose.turn.0.map(|v| v as f32))))
    }
}

pub struct Stage {
    pub bus: Arc<AuthorityService>,
    pub all: [Client; 2],
    pub last: Instant,
    pub due: Duration,
}

impl Stage {
    /// 按墙钟一起往前走，直到 `done`。第一个客户端用 `input`，第二个站着看。
    pub fn run(&mut self, what: &str, input: FrameInput, done: impl Fn(&[Client; 2]) -> bool) {
        let start = Instant::now();
        let mut input = input;
        while start.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(12));
            let dt = self.last.elapsed();
            self.last = Instant::now();
            self.due += dt;
            while self.due >= Duration::from_millis(50) {
                self.due -= Duration::from_millis(50);
                self.bus.tick().unwrap();
            }
            let [a, b] = &mut self.all;
            a.frame(&input, dt.as_secs_f32());
            b.frame(&FrameInput::default(), dt.as_secs_f32());
            // 右键只按一下。
            (input.use_pressed, input.use_held) = (false, false);
            if done(&self.all) {
                return;
            }
        }
        panic!("等不到：{what}");
    }

    pub fn wait(&mut self, input: FrameInput, seconds: f32) {
        let start = Instant::now();
        self.run("时间到", input, |_| {
            start.elapsed().as_secs_f32() > seconds
        });
    }
}

pub fn press(forward: f32, sneak: bool, click: bool) -> FrameInput {
    FrameInput {
        movement: MoveInput {
            forward,
            sneak,
            ..MoveInput::default()
        },
        use_pressed: click,
        use_held: click,
        ..FrameInput::default()
    }
}
