//! 进程内服务那一边：按桌面端的收发方式接会话，世界由测试逐拍推进。

use glam::Vec3;
use mw_items::{ItemRegistry, PlayerInv};
use mw_net::{CommandFailure, SessionEvent};
use mw_net::{LocalConfig, NetSession, PlayerPose, PredictionId, RemoteChunkSource};
use mw_net_glue::{edit_cmd, remote_actor, scene_drop, session_cmd};
use mw_network::authority::{
    AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient, OWNER,
};
use mw_play::{PackConfig, RemoteCmd, VoxelGame};
use mw_scene::voxel::models::Models;
use mw_world::BlockPos;
use std::{collections::BTreeSet, path::Path, sync::Arc};

const TICKET: [u8; 32] = [7; 32];

pub struct Hosted {
    pub auth: Arc<AuthorityService>,
    session: NetSession,
    pub pending: BTreeSet<PredictionId>,
}

impl Hosted {
    pub fn open(dir: &Path) -> (Self, VoxelGame) {
        let floor = mw_save::read_world_meta(dir).unwrap().spawn.unwrap();
        let [x, y, z] = floor.map(|v| v as i32);
        let near = [-1, 0, 2].map(|dy| BlockPos::new(x, y + dy, z).chunk());
        let grants = AuthorityGrants::for_owner(&TICKET, "me", near.into()).unwrap();
        // 场地靠作弊命令搭。
        grants.set_host(OWNER, true);
        let auth = AuthorityService::open(AuthorityConfig::from_saved(dir, grants)).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let asks = LiveClient::local(auth.clone(), TICKET);
        let (_, packs) = rt
            .block_on(asks.fetch_requirements(mw_net::Mode::Auto, None))
            .unwrap();
        let (source, wanted) = RemoteChunkSource::pair();
        let game = VoxelGame::open_remote(
            &Models::default(),
            source.clone(),
            Vec3::ZERO,
            crate::side::cfg(),
            PackConfig::default(),
        )
        .unwrap();
        let config = LocalConfig {
            service: auth.clone(),
            ticket: TICKET,
            expected_packs: packs,
        };
        let session = NetSession::connect_local(config, game.registry_arc(), source, wanted);
        let hosted = Self {
            auth,
            session,
            pending: BTreeSet::new(),
        };
        (hosted, game)
    }

    pub fn command(&self, line: String) {
        self.session.send_server_command(line);
    }

    pub fn receive(&mut self, game: &mut VoxelGame, items: &ItemRegistry, inv: &mut PlayerInv) {
        for event in self.session.poll_events() {
            match event {
                SessionEvent::Spawn { feet } => game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated {
                    pos,
                    revision,
                    chunk,
                    drops,
                    ..
                } => {
                    game.apply_remote_scene(pos, revision, chunk, drops.into_iter().map(scene_drop))
                }
                SessionEvent::Wildlife(view) => game.apply_remote_wildlife(
                    view.serial,
                    view.revision,
                    view.env,
                    view.actors.into_iter().map(remote_actor),
                ),
                SessionEvent::ChunkRevoked { pos } => game.revoke_remote_scene(pos),
                SessionEvent::Inventory { data, .. } => {
                    *inv = mw_play::decode_server_inventory(items, &data).unwrap();
                    game.adopt_server_selection(inv.selected);
                }
                // 和桌面端一样收尾预测：确认后等下一份区块，没执行就撤掉。
                SessionEvent::CommandAck { prediction, .. } => {
                    self.pending.remove(&prediction);
                    game.await_remote_snapshot(prediction.0);
                }
                SessionEvent::CommandErr {
                    prediction,
                    failure,
                    error,
                    ..
                } => {
                    self.pending.remove(&prediction);
                    match failure {
                        CommandFailure::Unknown => game.await_remote_snapshot(prediction.0),
                        _ => game.reject_remote_edit(prediction.0),
                    }
                    println!("服务端拒绝 {}：{error}", prediction.0);
                }
                _ => {}
            }
        }
    }

    /// 一帧之后：上报位姿，把这一帧的改动和操作发出去，世界走一拍。
    pub fn send(&mut self, game: &mut VoxelGame, dt: f32) {
        if game.remote_ready() {
            let player = game.player();
            self.session.set_pose(Some(PlayerPose {
                feet: player.body.pos.as_vec3().to_array(),
                yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
                pitch: player.look.pitch,
                crouching: player.body.crouching,
                ..Default::default()
            }));
            self.session.set_loaded_chunks(game.loaded_chunks());
            let (session, pending) = (&self.session, &mut self.pending);
            game.send_remote_edits(|pos, block, click| {
                let pos = [pos.x, pos.y, pos.z];
                let cmd = edit_cmd(pos, block, click);
                let key = session.send(cmd)?;
                pending.insert(key);
                Some(key.0)
            });
            let mut cmds: Vec<RemoteCmd> = game.remote_select_cmd().into_iter().collect();
            cmds.extend(game.remote_use_cmds());
            cmds.extend(game.remote_attack_cmd());
            cmds.extend(game.remote_pickups((dt * 1000.) as u32));
            for cmd in cmds {
                if let Some(key) = self.session.send(session_cmd(cmd)) {
                    self.pending.insert(key);
                }
            }
        }
        self.auth.tick().unwrap();
    }
}
