//! Cameras: one shared encoded stream per watched camera.
//!
//! The host implements [`CameraProvider`] (which cameras an account may see)
//! and, on its own simulation thread, feeds [`CameraHub`]: ask
//! [`CameraHub::watched`], and for each one that is [`CameraHub::due`] call
//! [`CameraHub::update`] or [`CameraHub::dark`]. Every frame is encoded once
//! however many browsers watch; cameras nobody watches cost nothing.

use mw_camera::{Blocks, Publisher, Scene, Volume};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// A camera as listed to the browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraInfo {
    /// Stable id, unique within the host.
    pub id: String,
    /// Player-given name, possibly empty.
    pub name: String,
    /// Block position.
    pub pos: [i32; 3],
    /// Whether it currently has power.
    pub powered: bool,
}

/// A camera that was listed and is gone (broken or taken down).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostCamera {
    /// The id it had.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Where it stood.
    pub pos: [i32; 3],
    /// Game time it was noticed missing.
    pub game_ms: u64,
}

/// Why an alert was raised.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    /// The camera was broken or taken down.
    Removed,
    /// The camera lost power.
    PowerLost,
}

/// One alert with the picture taken when it was noticed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraAlert {
    /// Grows by one per alert while the host runs.
    pub seq: u64,
    /// What happened.
    pub kind: AlertKind,
    /// The camera's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Where it stands or stood.
    pub pos: [i32; 3],
    /// Game time it was noticed.
    pub game_ms: u64,
    /// An encoded `mw-camera` key frame of what it looked at.
    pub frame: Arc<Vec<u8>>,
}

/// What the host tells the gateway about cameras.
pub trait CameraProvider: Send + Sync {
    /// Cameras `account` is allowed to watch. This is the only permission
    /// check: a camera that is not listed cannot be opened.
    fn cameras(&self, account: u64) -> Vec<CameraInfo>;
    /// Recently removed cameras, newest first, for accounts allowed to see
    /// them.
    fn lost(&self, _account: u64) -> Vec<LostCamera> {
        Vec::new()
    }
    /// Alerts newer than `after` for accounts allowed to see them, oldest
    /// first.
    fn alerts(&self, _account: u64, _after: u64) -> Vec<CameraAlert> {
        Vec::new()
    }
    /// Block names, indexed by the block ids used in frames.
    fn block_names(&self) -> Vec<String>;
}

type Bytes = Arc<Vec<u8>>;

#[derive(Default)]
struct Channel {
    viewers: usize,
    publisher: Publisher,
    rev: u32,
    delta: Option<Bytes>,
    key: Option<Bytes>,
}

/// Shared state between the host and the viewer connections.
pub struct CameraHub {
    provider: Arc<dyn CameraProvider>,
    channels: Mutex<BTreeMap<String, Channel>>,
    encodes: AtomicU64,
}

impl CameraHub {
    /// A hub over the host's camera list.
    pub fn new(provider: Arc<dyn CameraProvider>) -> Self {
        Self {
            provider,
            channels: Mutex::default(),
            encodes: AtomicU64::new(0),
        }
    }

    fn channels(&self) -> MutexGuard<'_, BTreeMap<String, Channel>> {
        self.channels.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Ids of cameras with at least one viewer.
    pub fn watched(&self) -> Vec<String> {
        self.channels().keys().cloned().collect()
    }

    /// Whether `id` is watched and wants a new frame at `game_ms`.
    pub fn due(&self, id: &str, game_ms: u64) -> bool {
        self.channels()
            .get(id)
            .is_some_and(|c| c.publisher.due(game_ms))
    }

    /// Publishes what camera `id` sees now. Ignored if nobody watches it.
    /// See [`Publisher::update`] for the arguments.
    pub fn update(
        &self,
        id: &str,
        game_ms: u64,
        volume: Volume,
        block: impl Fn([i32; 3]) -> u16,
        visible: impl Fn([i32; 3]) -> bool,
        scene: Scene,
    ) {
        let mut channels = self.channels();
        let Some(c) = channels.get_mut(id) else {
            return;
        };
        let frame = c.publisher.update(game_ms, volume, block, visible, scene);
        c.rev = frame.rev;
        let bytes = self.encode(&frame);
        // A first frame (or a changed view) already is a key frame.
        let is_key = frame
            .view
            .as_ref()
            .is_some_and(|v| matches!(v.blocks, Blocks::Runs(_)));
        c.key = is_key.then(|| bytes.clone());
        c.delta = Some(bytes);
    }

    /// Camera `id` has no power or is gone; `last_on_ms` is the game time of
    /// the last picture.
    pub fn dark(&self, id: &str, last_on_ms: u64) {
        let mut channels = self.channels();
        let Some(c) = channels.get_mut(id) else {
            return;
        };
        let already = c.delta.is_some() && c.publisher.key_frame().is_none();
        if already {
            return;
        }
        let frame = c.publisher.dark(last_on_ms);
        c.rev = frame.rev;
        let bytes = self.encode(&frame);
        c.delta = Some(bytes.clone());
        c.key = Some(bytes);
    }

    /// Alerts newer than `after` that `account` may see, oldest first.
    pub fn alerts(&self, account: u64, after: u64) -> Vec<CameraAlert> {
        self.provider.alerts(account, after)
    }

    /// Number of frames encoded so far.
    pub fn encodes(&self) -> u64 {
        self.encodes.load(Ordering::Relaxed)
    }

    fn encode(&self, frame: &mw_camera::Frame) -> Bytes {
        self.encodes.fetch_add(1, Ordering::Relaxed);
        Arc::new(frame.encode())
    }

    /// The camera list and block names for `account`.
    pub(crate) fn listing(&self, account: u64) -> Value {
        let cameras: Vec<Value> = self
            .provider
            .cameras(account)
            .into_iter()
            .map(|c| json!({"id": c.id, "name": c.name, "pos": c.pos, "powered": c.powered}))
            .collect();
        let lost: Vec<Value> = self
            .provider
            .lost(account)
            .into_iter()
            .map(|c| json!({"name": c.name, "pos": c.pos, "game_ms": c.game_ms}))
            .collect();
        json!({"cameras": cameras, "lost": lost, "blocks": self.provider.block_names()})
    }

    pub(crate) fn allowed(&self, account: u64, id: &str) -> bool {
        self.provider.cameras(account).iter().any(|c| c.id == id)
    }

    /// Registers a viewer of `id` until the returned value is dropped.
    pub(crate) fn join(self: &Arc<Self>, id: &str) -> Viewer {
        self.channels().entry(id.to_owned()).or_default().viewers += 1;
        Viewer {
            hub: self.clone(),
            id: id.to_owned(),
            seen: None,
        }
    }
}

/// One browser watching one camera.
pub(crate) struct Viewer {
    hub: Arc<CameraHub>,
    id: String,
    seen: Option<u32>,
}

impl Viewer {
    /// The frame to send next: the delta if this viewer saw the previous one,
    /// otherwise a key frame. `None` if nothing is new.
    pub(crate) fn next(&mut self) -> Option<Bytes> {
        let mut channels = self.hub.channels();
        let c = channels.get_mut(&self.id)?;
        c.delta.as_ref()?;
        if self.seen == Some(c.rev) {
            return None;
        }
        let out = if self.seen.is_some_and(|s| s.wrapping_add(1) == c.rev) {
            c.delta.clone()
        } else {
            if c.key.is_none() {
                c.key = c.publisher.key_frame().map(|f| self.hub.encode(&f));
            }
            c.key.clone()
        };
        self.seen = Some(c.rev);
        out
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        let mut channels = self.hub.channels();
        if let Some(c) = channels.get_mut(&self.id) {
            c.viewers -= 1;
            if c.viewers == 0 {
                channels.remove(&self.id);
            }
        }
    }
}
