//! Map tile service: caches tiles, tracks dirty ones, masks fog per account.
//! It only reads through [`MapProvider`]; it never asks the world to generate.
use mw_map::{Column, MapSource};
use mw_maptile::{
    build_level0, mask_unexplored, merge, DirtyQueue, FogMap, Tile, TileKey, MAX_LEVEL,
};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};

/// What the host exposes to the map. Implementations lock internally and must
/// only read already loaded or saved chunks.
pub trait MapProvider: Send + Sync {
    /// Names of the dimensions that have a map.
    fn dimensions(&self) -> Vec<String>;
    /// Surface column at block `(x, z)` of `dim`, or `None` if not loaded.
    fn column(&self, dim: &str, x: i32, z: i32) -> Option<Column>;
    /// Height hint for searching down for the surface.
    fn surface_hint(&self, _dim: &str) -> i32 {
        64
    }
    /// Chunks `account` may see. `None` means no fog (everything loaded shows).
    fn fog(&self, _account: u64, _dim: &str) -> Option<FogMap> {
        None
    }
    /// Markers of one layer (`claims`, `waypoints`, ...) that `account` may
    /// see, as a JSON array, or `None` for an unknown layer.
    fn layer(&self, _account: u64, _dim: &str, _kind: &str) -> Option<Value> {
        None
    }
}

/// One cache entry: revision and unmasked tile.
struct Entry {
    rev: u64,
    tile: Arc<Tile>,
}

/// A tile changed event, for WebSocket subscribers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileUpdate {
    /// Sequence number, strictly increasing.
    pub seq: u64,
    /// Dimension name.
    pub dim: String,
    /// Which tile.
    pub key: TileKey,
    /// New revision.
    pub rev: u64,
}

struct Inner {
    cache: BTreeMap<(String, TileKey), Entry>,
    dirty: BTreeMap<String, DirtyQueue>,
    log: VecDeque<TileUpdate>,
    next_rev: u64,
    next_seq: u64,
}

const LOG_LIMIT: usize = 1024;

/// A served tile.
pub struct Served {
    /// Entity tag: changes when the tile or the viewer's fog changes.
    pub etag: String,
    /// Tile bytes ([`Tile::encode`]), fog already applied.
    pub bytes: Vec<u8>,
}

/// Tile cache and dirty tracking over a [`MapProvider`].
pub struct MapService {
    provider: Arc<dyn MapProvider>,
    per_second: u32,
    inner: Mutex<Inner>,
}

struct Adapter<'a>(&'a dyn MapProvider, &'a str);
impl MapSource for Adapter<'_> {
    fn column(&self, x: i32, z: i32, _near_y: i32) -> Option<Column> {
        self.0.column(self.1, x, z)
    }
}

impl MapService {
    /// `per_second` caps how many dirty tiles are invalidated per second.
    pub fn new(provider: Arc<dyn MapProvider>, per_second: u32) -> Self {
        Self {
            provider,
            per_second,
            inner: Mutex::new(Inner {
                cache: BTreeMap::new(),
                dirty: BTreeMap::new(),
                log: VecDeque::new(),
                next_rev: 1,
                next_seq: 1,
            }),
        }
    }

    /// The provider, for layer and dimension queries.
    pub fn provider(&self) -> &dyn MapProvider {
        &*self.provider
    }

    /// Tells the service a chunk changed. Tiles are rebuilt lazily after
    /// [`MapService::refresh`] releases them.
    pub fn invalidate_chunk(&self, dim: &str, cx: i32, cz: i32) {
        let mut i = self.inner.lock().unwrap();
        let rate = self.per_second;
        i.dirty
            .entry(dim.to_owned())
            .or_insert_with(|| DirtyQueue::new(rate))
            .mark_chunk(cx, cz);
    }

    /// Releases the dirty tiles allowed at `now_ms`: drops their cache entry,
    /// bumps the revision and logs an update for subscribers.
    pub fn refresh(&self, now_ms: u64) -> usize {
        let mut guard = self.inner.lock().unwrap();
        let i = &mut *guard;
        let mut n = 0;
        for (dim, q) in i.dirty.iter_mut() {
            for key in q.pop_due(now_ms) {
                i.cache.remove(&(dim.clone(), key));
                let rev = i.next_rev;
                i.next_rev += 1;
                let seq = i.next_seq;
                i.next_seq += 1;
                i.log.push_back(TileUpdate {
                    seq,
                    dim: dim.clone(),
                    key,
                    rev,
                });
                if i.log.len() > LOG_LIMIT {
                    i.log.pop_front();
                }
                n += 1;
            }
        }
        n
    }

    /// Updates after `seq` for `dim`, oldest first, and the latest sequence.
    pub fn updates_since(&self, dim: &str, seq: u64) -> (Vec<TileUpdate>, u64) {
        let i = self.inner.lock().unwrap();
        let out = i
            .log
            .iter()
            .filter(|u| u.seq > seq && u.dim == dim)
            .cloned()
            .collect();
        (out, i.next_seq - 1)
    }

    fn built(&self, dim: &str, key: TileKey) -> (u64, Arc<Tile>) {
        if let Some(e) = self.inner.lock().unwrap().cache.get(&(dim.to_owned(), key)) {
            return (e.rev, e.tile.clone());
        }
        let tile = if key.level == 0 {
            let near = self.provider.surface_hint(dim);
            build_level0(&Adapter(&*self.provider, dim), key.tx, key.tz, near)
        } else {
            // Children first, outside the lock: a level-4 tile reads 256 level-0 tiles.
            let kids = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dz)| {
                self.built(
                    dim,
                    TileKey {
                        level: key.level - 1,
                        tx: key.tx * 2 + dx,
                        tz: key.tz * 2 + dz,
                    },
                )
                .1
            });
            merge(
                key.level - 1,
                key.tx,
                key.tz,
                kids.each_ref().map(|k| Some(&**k)),
            )
            .expect("level checked by the caller")
        };
        let mut i = self.inner.lock().unwrap();
        let rev = i.next_rev;
        let e = i
            .cache
            .entry((dim.to_owned(), key))
            .or_insert_with(|| Entry {
                rev,
                tile: Arc::new(tile),
            });
        if e.rev == rev {
            i.next_rev += 1;
        }
        let e = &i.cache[&(dim.to_owned(), key)];
        (e.rev, e.tile.clone())
    }

    /// The tile as `account` may see it. `None` for an unknown dimension or a
    /// level above [`MAX_LEVEL`].
    pub fn tile(&self, account: u64, dim: &str, key: TileKey) -> Option<Served> {
        if key.level > MAX_LEVEL || !self.provider.dimensions().iter().any(|d| d == dim) {
            return None;
        }
        let (rev, tile) = self.built(dim, key);
        let mut tile = (*tile).clone();
        let mut fog_tag = 0;
        if let Some(fog) = self.provider.fog(account, dim) {
            mask_unexplored(&mut tile, &fog);
            fog_tag = fog.count();
        }
        Some(Served {
            etag: format!("\"{rev}-{fog_tag}\""),
            bytes: tile.encode(),
        })
    }
}

#[cfg(test)]
mod tests;
