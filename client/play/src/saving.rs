//! 一局游戏的存档：新建或读取世界、卸载区块写回、定时落盘。
//!
//! 只存玩家改过的区块和元数据（种子、出生点、保底点、玩家位置），其余区块读档后
//! 由种子重新生成。没有存档目录时整个模块不起作用，世界只存在于内存。

pub(crate) mod item_order;
mod opened;
mod respawn;
mod scope;

pub use opened::Opened;

use crate::player_motion::{PlayerMotionSave, PLAYER_MOTION_KEY};
use crate::player_record::{self, PlayerRecordLoad};
use crate::saving_meta::{generator_catalog, main_pin, parse_vec, validate_world_pin, SaveNotice};
use crate::saving_packs::{PackSnapshot, SavePath};
use glam::Vec3;
use mw_migrate::SaveLock;
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_runtime::{PackPlan, WorldWorkers};
use mw_save::{ChunkStore, DirStore, SaveError, SavedSource, WorldMeta};
use mw_world::{BlockPos, Chunk, ChunkPos, ChunkSource, Registry};
use mw_worldgen::versioning::{write_pin, GeneratorPin};
use mw_worldgen::{decode_overrides, encode_overrides, Palette, WorldGen};
use std::path::PathBuf;
use std::sync::Arc;

/// 自动存档间隔，秒。
const AUTOSAVE_SECONDS: f32 = 30.;

type Source = SavedSource<WorldGen, DirStore>;

pub struct Saving {
    source: Arc<Source>,
    since: f32,
    reported_problems: usize,
    pub(crate) pending: Vec<SaveNotice>,
    pub(crate) dir: PathBuf,
    retry_snapshot: bool,
    _lock: Option<SaveLock>,
    /// 非主维度的视图：读写都落在该维度的命名空间，`None` 是主维度。
    scope: Option<String>,
}

/// 新开一局，或在持锁的存档目录里接着玩。
#[allow(clippy::too_many_arguments)]
pub(super) fn open(
    path: SavePath,
    seed: i64,
    registry: &Registry,
    palette: Palette,
    mut profile: WorldProfile,
    requested: mw_runtime::ThreadBudget,
    pack_plan: &PackPlan,
    preset: &str,
) -> Result<Opened, String> {
    let (saved_packs, mut pending) = path.verify(pack_plan)?;
    let dir = path.dir;
    if let (Some(d), Some(lock)) = (&dir, path.lock) {
        let probe_catalog = generator_catalog(palette.clone(), Vec::new());
        let mut store = DirStore::open_readonly(d, registry).map_err(|e| e.to_string())?;
        validate_world_pin(store.meta(), &probe_catalog)?;
        let meta = store.meta().clone();
        let pin = main_pin(&meta)?;
        let overrides = meta
            .records
            .get("overrides")
            .and_then(|t| decode_overrides(t))
            .ok_or("存档里的保底记录无法读取")?;
        let spawn = meta.spawn.ok_or("存档里没有出生点")?;
        let at_spawn = Vec3::new(
            spawn[0] as f32 + 0.5,
            spawn[1] as f32 + 1.0,
            spawn[2] as f32 + 0.5,
        );
        let feet = meta
            .records
            .get("player")
            .and_then(|t| parse_vec(t))
            .unwrap_or(at_spawn);
        let player_motion = match meta.records.get(PLAYER_MOTION_KEY) {
            Some(raw) => Some(PlayerMotionSave::decode(raw)?),
            None => {
                let dim = meta
                    .records
                    .get(crate::dimension_save::PLAYER_DIMENSION)
                    .map_or_else(
                        || {
                            mw_worldgen::dimension::DimensionId::main()
                                .as_str()
                                .to_owned()
                        },
                        Clone::clone,
                    );
                Some(PlayerMotionSave::from_legacy_feet(&dim, feet))
            }
        };
        let player_record = player_record::load(&mut store, d)?;
        let (respawn, respawn_bed) = respawn::read(&meta, d, &player_record.source, &mut pending);
        pending.extend(
            store
                .missing_blocks()
                .iter()
                .cloned()
                .map(SaveNotice::MissingBlock),
        );
        profile = match meta.records.get(RECORD_KEY) {
            Some(t) => {
                WorldProfile::decode(t).map_err(|e| format!("存档里的世界配置无法读取：{e}"))?
            }
            None => WorldProfile::stable(),
        };
        profile.packs = mw_pack_host::profile_packs(pack_plan);
        let catalog = generator_catalog(palette, overrides);
        let gen = catalog.create(&pin, meta.seed)?;
        #[cfg(feature = "factory")]
        let gen = crate::expedition::dress(gen, &pin.preset, registry)?;
        let gen = crate::hamlets::dress(gen, &pin.preset, registry);
        let source = Arc::new(SavedSource::new(gen, store));
        let saving = Some(Saving {
            source: source.clone(),
            since: 0.,
            reported_problems: 0,
            pending,
            _lock: Some(lock),
            dir: d.clone(),
            retry_snapshot: false,
            scope: None,
        });
        return Ok(Opened {
            seed: meta.seed,
            source,
            feet,
            player_motion,
            spawn: at_spawn,
            respawn,
            respawn_bed,
            saving,
            player_record,
            workers: WorldWorkers::new(&profile, requested)?,
            profile,
            pin,
            saved_packs,
        });
    }
    profile.packs = mw_pack_host::profile_packs(pack_plan);
    let workers = WorldWorkers::new(&profile, requested)?;
    let world = crate::game_budget::generate_preset(seed, palette, &workers, preset)?;
    #[cfg(feature = "factory")]
    let world = {
        let mut world = world;
        world.gen = crate::expedition::dress(world.gen, preset, registry)?;
        world
    };
    let s = world.spawn;
    let feet = Vec3::new(s.x as f32 + 0.5, s.y as f32 + 1.0, s.z as f32 + 0.5);
    let pin = GeneratorPin::new(GeneratorPin::default().version, preset)?;
    let (source, saving): (Arc<dyn ChunkSource + Send + Sync>, Option<Saving>) = match dir {
        Some(d) => {
            let existed = d.exists();
            let init = (|| -> Result<_, String> {
                std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
                let lock = SaveLock::acquire(&d).map_err(|e| e.to_string())?;
                let mut meta = WorldMeta {
                    seed,
                    spawn: Some([s.x, s.y, s.z]),
                    ..WorldMeta::default()
                };
                meta.records
                    .insert("overrides".into(), encode_overrides(&world.overrides));
                respawn::write(&mut meta, None, None);
                write_pin(&mut meta.records, &pin);
                PackSnapshot {
                    history: &saved_packs,
                    plan: pack_plan,
                    profile: &profile,
                }
                .write(&mut meta);
                let store =
                    DirStore::create(d.clone(), registry, meta).map_err(|e| e.to_string())?;
                let gen = crate::hamlets::dress(world.gen, preset, registry);
                let source = Arc::new(SavedSource::new(gen, store));
                Ok((
                    source.clone() as Arc<dyn ChunkSource + Send + Sync>,
                    Saving {
                        source,
                        since: 0.,
                        reported_problems: 0,
                        pending: Vec::new(),
                        _lock: Some(lock),
                        dir: d.clone(),
                        retry_snapshot: false,
                        scope: None,
                    },
                ))
            })();
            match init {
                Ok((src, sav)) => (src, Some(sav)),
                Err(e) => {
                    if !existed {
                        let _ = std::fs::remove_dir_all(&d);
                    }
                    return Err(e);
                }
            }
        }
        None => (
            Arc::new(crate::hamlets::dress(world.gen, preset, registry)),
            None,
        ),
    };
    Ok(Opened {
        seed,
        source,
        feet,
        player_motion: None,
        spawn: feet,
        respawn: None,
        respawn_bed: None,
        saving,
        player_record: PlayerRecordLoad::default(),
        profile,
        workers,
        pin,
        saved_packs,
    })
}

impl Saving {
    /// 失败的快照须完整重试，不能先单独刷出新地形。
    pub fn defer_eviction_flush(&mut self) {
        self.retry_snapshot = true;
    }

    /// 被卸载的改动区块立刻交给存储，之后再读到的是改后的内容。
    pub fn evicted(&self, list: Vec<(ChunkPos, Chunk)>) -> Result<(), SaveError> {
        if list.is_empty() {
            return Ok(());
        }
        self.source.with_store(|s| {
            list.iter().for_each(|(p, c)| s.put(*p, c));
            if self.retry_snapshot {
                return Ok(());
            }
            s.flush()
        })
    }

    /// 写入仍在世界里的改动区块和玩家位置，并落盘。`extra` 趁同一次落盘写别的状态，
    /// 返回错误时等待整批重试，同时保留脏区块。
    #[cfg(test)]
    pub fn save(
        &mut self,
        modified: Vec<(ChunkPos, Chunk)>,
        feet: Vec3,
        respawn: Option<Vec3>,
        respawn_bed: Option<BlockPos>,
        extra: impl FnOnce(&mut DirStore) -> Vec<String>,
    ) -> Result<(), String> {
        self.save_with_packs(modified, feet, None, respawn, respawn_bed, None, extra)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn save_with_packs(
        &mut self,
        modified: Vec<(ChunkPos, Chunk)>,
        feet: Vec3,
        motion: Option<&PlayerMotionSave>,
        respawn: Option<Vec3>,
        respawn_bed: Option<BlockPos>,
        packs: Option<PackSnapshot<'_>>,
        extra: impl FnOnce(&mut DirStore) -> Vec<String>,
    ) -> Result<(), String> {
        self.since = 0.;
        let result = self.source.with_store(|s| {
            s.begin_batch();
            modified.iter().for_each(|(p, c)| s.put(*p, c));
            let problems = extra(s);
            if !problems.is_empty() {
                s.abort_batch();
                return Err(format!("存档状态没写成：{}", problems.join("、")));
            }
            let res = s
                .update_meta(|m| {
                    crate::saving_packs::update_player_meta(m, feet, motion, packs);
                    respawn::write(m, respawn, respawn_bed);
                })
                .and_then(|()| s.flush());
            if res.is_err() {
                s.abort_batch();
            }
            res.map_err(|e| e.to_string())
        });
        self.retry_snapshot = result.is_err();
        result
    }
}

mod notices;
#[cfg(test)]
mod retry;
