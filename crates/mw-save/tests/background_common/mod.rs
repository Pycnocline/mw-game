//! 后台写盘测试共用：区块构造与可卡住、可注入失败的真实目录 I/O。
#![allow(dead_code)]

use mw_coord::coord;
use mw_save::generation::{DirIo, SaveIo};
use mw_save::SaveError;
use mw_world::{BlockId, BlockRegistry, Chunk, ChunkPos, LocalPos};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

pub fn chunk(v: u32) -> Arc<Chunk> {
    let mut c = Chunk::filled(BlockId(1));
    c.set(LocalPos::from_index(v as usize), BlockId(2));
    Arc::new(c)
}

fn names() -> mw_world::Registry {
    let mut r = mw_world::Registry::new();
    for n in ["a", "b", "c"] {
        r.register(mw_world::BlockDef::solid(n, 1)).unwrap();
    }
    r
}

/// 存档编号与当前编号一一对应（恒等映射表）。
pub fn to_saved() -> Arc<[BlockId]> {
    let n = names().len() as u32;
    Arc::from((0..n).map(BlockId).collect::<Vec<_>>())
}

pub fn identity() -> mw_world::IdRemap {
    let r = names();
    let all = (0..r.len() as u32)
        .map(|i| r.def(BlockId(i)).unwrap().name.clone())
        .collect();
    mw_world::NameTable::from_names(all).remap_to(&r)
}

pub fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-bg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

pub fn pos(x: i32) -> ChunkPos {
    ChunkPos::new(coord(x), 0, 0)
}

/// 控制开关：卡住 fsync、让写操作失败、记录是否已进入写盘。
#[derive(Clone, Default)]
pub struct Switches {
    pub hold: Arc<(Mutex<bool>, Condvar)>,
    pub fail: Arc<AtomicBool>,
    pub entered: Arc<AtomicBool>,
}

impl Switches {
    pub fn set_hold(&self, on: bool) {
        if on {
            self.entered.store(false, Ordering::SeqCst);
        }
        *self.hold.0.lock().unwrap() = on;
        self.hold.1.notify_all();
    }

    pub fn wait_entered(&self) {
        while !self.entered.load(Ordering::SeqCst) {
            std::thread::yield_now();
        }
    }
}

pub struct GateIo {
    pub inner: DirIo,
    pub sw: Switches,
}

impl SaveIo for GateIo {
    fn list(&self) -> Result<Vec<String>, SaveError> {
        self.inner.list()
    }
    fn read(&self, n: &str) -> Result<Vec<u8>, SaveError> {
        self.inner.read(n)
    }
    fn len(&self, n: &str) -> Result<Option<u64>, SaveError> {
        self.inner.len(n)
    }
    fn write_file(&mut self, n: &str, b: &[u8]) -> Result<(), SaveError> {
        if self.sw.fail.load(Ordering::SeqCst) {
            return Err(SaveError::Corrupt("注入的写失败".into()));
        }
        self.inner.write_file(n, b)
    }
    fn fsync_file(&mut self, n: &str) -> Result<(), SaveError> {
        self.sw.entered.store(true, Ordering::SeqCst);
        let mut g = self.sw.hold.0.lock().unwrap();
        while *g {
            g = self.sw.hold.1.wait(g).unwrap();
        }
        drop(g);
        self.inner.fsync_file(n)
    }
    fn rename(&mut self, a: &str, b: &str) -> Result<(), SaveError> {
        self.inner.rename(a, b)
    }
    fn remove(&mut self, n: &str) -> Result<(), SaveError> {
        self.inner.remove(n)
    }
    fn fsync_dir(&mut self) -> Result<(), SaveError> {
        self.inner.fsync_dir()
    }
}
