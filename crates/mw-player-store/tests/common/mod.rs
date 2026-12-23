//! 每个测试使用独立的真实世界目录和主维度物品表。

use mw_items::{ItemRegistry, PlayerInv};
use mw_player_store::{LocalPlayers, Mode, PlayerError, PlayerState, PlayerStore, Respawn};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::Registry;
use std::fs;
use std::path::PathBuf;

pub struct World(pub PathBuf);

impl World {
    pub fn create(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("mw-players-{}-{name}", std::process::id()));
        fs::create_dir(&path).unwrap();
        DirStore::create(&path, &Registry::new(), WorldMeta::default()).unwrap();
        Self(path)
    }

    pub fn open(&self) -> DirStore {
        DirStore::open(&self.0, &Registry::new()).unwrap()
    }

    pub fn save(&self, items: &ItemRegistry, changes: &[PlayerState]) -> Result<(), PlayerError> {
        let mut world = self.open();
        let base = world.generation().unwrap();
        world.begin_batch();
        if let Err(e) = LocalPlayers::open(&mut world, items)?.stage(base, changes) {
            world.abort_batch();
            return Err(e);
        }
        world.flush()?;
        Ok(())
    }

    pub fn load(&self, items: &ItemRegistry, id: u64) -> Result<Option<PlayerState>, PlayerError> {
        let mut world = DirStore::open_readonly(&self.0, &Registry::new())?;
        LocalPlayers::open(&mut world, items)?.load(PlayerId(id))
    }
}

impl Drop for World {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

pub fn player(id: u64, revision: u64) -> PlayerState {
    PlayerState {
        player: PlayerId(id),
        revision,
        position: [11.125, 16.75, -3.25],
        yaw: 2.5,
        pitch: -1.125,
        respawn: Some(Respawn {
            position: [1.5, 6.0, -9.5],
            bed: Some([1, 5, -10]),
        }),
        mode: Mode::Survival,
        survival: PlayerInv::new(),
        creative: PlayerInv::new(),
        health: 9,
        air_ms: 3125,
        diet: vec![1, 0, 255],
        dimension: "base:overworld".into(),
        at: Vec::new(),
        progress: mw_items::PlayerProgress::default(),
    }
}
