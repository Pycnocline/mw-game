//! 机器造型联机测试的场地：一台加热炉、一套发电机带粉碎机，和一个照桌面端走帧的客户端。
use mw_items::PlayerInv;
use mw_net::{NetSession, PlayerPose, SessionCmd, SessionEvent};
use mw_network::authority::AuthorityService;
use mw_play::{default_items, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::{models::Models, parts_spec::Templates, rig::Look};
use mw_world::body::fill_name;
use mw_world::{BlockPos, BlockRegistry, Body, Chunk, ChunkPos, Registry};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const FLOOR: i32 = 4;
/// 加热炉的主格，在出生点正南三格。
pub const FURNACE: BlockPos = BlockPos::new(8, FLOOR + 1, 11);
pub const GENERATOR: BlockPos = BlockPos::new(5, FLOOR + 1, 5);
pub const CRUSHER: BlockPos = BlockPos::new(7, FLOOR + 1, 5);

/// 工厂窗口命令的操作编号：放入、加燃料。
pub const INSERT: u8 = 0;
pub const FUEL: u8 = 1;

/// 有编辑权的区块：东边到 x = 31 为止。
pub fn owned() -> Vec<ChunkPos> {
    let column = |x| (-1..=2).flat_map(move |z| (0..=1).map(move |y| ChunkPos::new(x, y, z)));
    (-1..=1).flat_map(column).collect()
}

pub fn terrain(blocks: &Registry) -> BTreeMap<ChunkPos, Chunk> {
    let id = |name: &str| blocks.lookup(name).unwrap();
    let mut all: BTreeMap<ChunkPos, Chunk> = BTreeMap::new();
    let mut put = |p: BlockPos, block| all.entry(p.chunk()).or_default().set(p.local(), block);
    for x in -16..64 {
        for z in -16..48 {
            put(BlockPos::new(x, FLOOR, z), id("base:stone"));
            // 上面一层区块也要有。
            put(BlockPos::new(x, 31, z), id("base:stone"));
        }
    }
    let furnace = id("base:mill_furnace");
    put(FURNACE, furnace);
    let Some(Body::Home(cells)) = blocks.body(furnace) else {
        panic!("加热炉应当占很多格");
    };
    for c in cells.iter() {
        put(FURNACE.offset(c.at), id(&fill_name(c.link)));
    }
    put(GENERATOR, id("base:generator"));
    put(GENERATOR.offset([1, 0, 0]), id("base:cable"));
    put(CRUSHER, id("base:crusher"));
    all
}

pub fn models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let blocks = read("blocks.json");
    let mut models = Models::from_pack(&templates, &blocks, &mw_play::conduit_group).unwrap();
    let rigs = mw_scene::voxel::rig::book::topics(dir.as_ref()).unwrap();
    models.add_rigs(&blocks, &rigs).unwrap();
    models
}

pub struct Player {
    pub game: VoxelGame,
    pub session: NetSession,
    pub bus: Arc<AuthorityService>,
    pub inv: PlayerInv,
    pub last: Instant,
    pub due: Duration,
    pub given: u32,
    pub refused: u32,
    /// 上一次接线件时点了哪一格的哪一面。
    pub clicked: Option<([i32; 3], u8)>,
}

impl Player {
    /// 和桌面端每帧做的一样，另外替服务端走钟。
    pub fn frame(&mut self, input: &FrameInput) {
        std::thread::sleep(Duration::from_millis(8));
        let dt = self.last.elapsed();
        self.last = Instant::now();
        self.due += dt;
        while self.due >= Duration::from_millis(50) {
            self.due -= Duration::from_millis(50);
            self.bus.tick().unwrap();
        }
        for ev in self.session.poll_events() {
            match ev {
                SessionEvent::Spawn { feet } => self.game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated {
                    pos,
                    revision,
                    chunk,
                    ..
                } => self.game.apply_remote_scene(pos, revision, chunk, []),
                SessionEvent::Motions(told) => self.game.tell_motions(&told),
                SessionEvent::ServerCommandResult { ok, message, .. } => {
                    assert!(ok, "{message}");
                    self.given += 1;
                }
                SessionEvent::CommandErr {
                    prediction, error, ..
                } => {
                    println!("被拒：{error}");
                    self.refused += 1;
                    self.game.reject_remote_edit(prediction.0);
                }
                SessionEvent::CommandAck { prediction, .. } => {
                    self.game.await_remote_snapshot(prediction.0)
                }
                SessionEvent::StateChanged(state) => println!("{state:?}"),
                _ => {}
            }
        }
        let (items, _) = default_items().unwrap();
        let mut own = Survival {
            inv: &mut self.inv,
            items: &items,
            mode: mw_play::Mode::Survival,
        };
        for note in self
            .game
            .frame_with(input, dt.as_secs_f32(), &mut own)
            .notices
        {
            println!("提示：{note}");
        }
        let session = &self.session;
        let clicked = &mut self.clicked;
        self.game.send_remote_edits(|_, _, click| {
            let c = click.expect("接线件要报点了哪一格");
            *clicked = Some((c.pos, c.face));
            session
                .send(SessionCmd::UseBlock {
                    pos: c.pos,
                    face: c.face,
                    look: c.look,
                })
                .map(|key| key.0)
        });
        if let Some(cells) = self.game.motion_ask(mw_net::MAX_MOTIONS) {
            session.ask_motions(cells);
        }
        let player = self.game.player();
        let pose = self.game.remote_ready().then(|| PlayerPose {
            feet: player.body.pos.as_vec3().to_array(),
            yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.look.pitch,
            crouching: player.body.crouching,
            ..PlayerPose::default()
        });
        session.set_pose(pose);
    }

    pub fn run(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < Duration::from_secs(30), "等不到：{what}");
            self.frame(&FrameInput::default());
        }
    }

    pub fn give(&mut self, item: &str, count: u32) {
        let before = self.given;
        self.session
            .send_server_command(format!("/give {item} {count}"));
        self.run("发到物品", |p| p.given > before);
    }

    pub fn load(&self, pos: BlockPos, kind: u8, item: &str) {
        self.session.send(SessionCmd::Factory {
            pos: [pos.x, pos.y, pos.z],
            kind,
            item: item.into(),
            count: 2,
            expect_rev: 0,
        });
    }

    /// 不经本机预测，直接报“拿着主手的东西又点了同一处”。
    pub fn click_again(&self) {
        let (pos, face) = self.clicked.unwrap();
        self.session.send(SessionCmd::UseBlock {
            pos,
            face,
            look: mw_world::LOOK_NONE,
        });
    }

    pub fn look_of(&mut self, at: BlockPos) -> Option<Look> {
        let at = [at.x, at.y, at.z].map(|v| v as f32);
        let stands = self.game.rig_stands();
        let stand = stands.iter().find(|s| s.placed.at == at)?;
        Some(stand.placed.look)
    }
}
