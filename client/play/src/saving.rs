//! 一局游戏的存档：新建或读取世界、卸载区块写回、定时落盘。
//!
//! 只存玩家改过的区块和元数据（种子、出生点、保底点、玩家位置），其余区块读档后
//! 由种子重新生成。没有存档目录时整个模块不起作用，世界只存在于内存。

use crate::saving_meta::{
    generator_catalog, migrate_report_notices, migrate_stamp, parse_pos, parse_vec,
    validate_world_pin, SaveNotice,
};
use glam::Vec3;
use mw_migrate::{builtin, current_targets, open_or_upgrade, Options as MigrateOptions, SaveLock};
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_runtime::WorldWorkers;
use mw_save::{ChunkStore, DirStore, SaveError, SavedSource, WorldMeta};
use mw_world::{BlockPos, Chunk, ChunkPos, ChunkSource, Registry};
use mw_worldgen::versioning::{read_pin, write_pin, GeneratorPin};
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
    pending: Vec<SaveNotice>,
    _lock: SaveLock,
}

/// 起局所需：区块来源、玩家脚底位置，以及存档（有存档目录时）。
pub struct Opened {
    /// 这一局实际用的种子：读档时是存档里的，新开时是传入的。
    pub seed: i64,
    pub source: Arc<dyn ChunkSource + Send + Sync>,
    pub feet: Vec3,
    /// 出生点的脚底位置，/spawn 回到这里。
    pub spawn: Vec3,
    /// 存档里的玩家自定义重生点（没有时为 `None`）。
    pub respawn: Option<Vec3>,
    /// 存档里绑定的床铺坐标（没有时为 `None`）。
    pub respawn_bed: Option<BlockPos>,
    pub saving: Option<Saving>,
    /// 这个世界的类型：读档时是存档里的（没有记录视为稳定），新开时是传入的。
    pub profile: WorldProfile,
    /// 按实际世界配置建立，后续步骤继续复用。
    pub workers: WorldWorkers,
    /// 存档钉选的生成器版本与预设；新世界用当前默认。
    pub pin: GeneratorPin,
}

/// 新开一局，或在 `dir` 里已有存档时接着玩。
pub fn open(
    dir: Option<PathBuf>,
    seed: i64,
    registry: &Registry,
    palette: Palette,
    profile: WorldProfile,
    requested: mw_runtime::ThreadBudget,
) -> Result<Opened, String> {
    if let Some(d) = dir.as_ref().filter(|d| d.join("world.txt").exists()) {
        let probe_catalog = generator_catalog(palette.clone(), Vec::new());
        let opts = MigrateOptions {
            stamp: migrate_stamp(),
            ..MigrateOptions::default()
        };
        let opened = open_or_upgrade(
            d,
            &builtin(),
            &current_targets(),
            &opts,
            |path| DirStore::open_writable(path, registry),
            |meta| validate_world_pin(meta, &probe_catalog),
        )
        .map_err(|e| e.to_string())?;
        let mut pending = opened
            .upgrade
            .as_ref()
            .map(migrate_report_notices)
            .unwrap_or_default();
        if let Some(layout) = &opened.layout {
            if let Some(backup) = layout.backup.as_deref() {
                eprintln!("已将存档布局升级为代文件，备份位置：{backup}");
            }
        }
        let store = opened.store;
        let meta = store.meta().clone();
        let pin = read_pin(&meta.records)?;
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
        let respawn = meta.records.get("respawn").and_then(|t| parse_vec(t));
        let respawn_bed = meta.records.get("respawn_bed").and_then(|t| parse_pos(t));
        pending.extend(
            store
                .missing_blocks()
                .iter()
                .cloned()
                .map(SaveNotice::MissingBlock),
        );
        let profile = match meta.records.get(RECORD_KEY) {
            Some(t) => {
                WorldProfile::decode(t).map_err(|e| format!("存档里的世界配置无法读取：{e}"))?
            }
            None => WorldProfile::stable(),
        };
        let world_seed = meta.seed;
        let catalog = generator_catalog(palette, overrides);
        let gen = catalog.create(&pin, meta.seed)?;
        let source = Arc::new(SavedSource::new(gen, store));
        let saving = Some(Saving {
            source: source.clone(),
            since: 0.,
            reported_problems: 0,
            pending,
            _lock: opened.lock,
        });
        return Ok(Opened {
            seed: world_seed,
            source,
            feet,
            spawn: at_spawn,
            respawn,
            respawn_bed,
            saving,
            workers: WorldWorkers::new(&profile, requested)?,
            profile,
            pin,
        });
    }
    let workers = WorldWorkers::new(&profile, requested)?;
    let world = crate::game_budget::generate(seed, palette, &workers)?;
    let s = world.spawn;
    let feet = Vec3::new(s.x as f32 + 0.5, s.y as f32 + 1.0, s.z as f32 + 0.5);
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
                meta.records.insert(RECORD_KEY.into(), profile.encode());
                write_pin(&mut meta.records, &GeneratorPin::default());
                let store =
                    DirStore::create(d.clone(), registry, meta).map_err(|e| e.to_string())?;
                let source = Arc::new(SavedSource::new(world.gen, store));
                Ok((
                    source.clone() as Arc<dyn ChunkSource + Send + Sync>,
                    Saving {
                        source,
                        since: 0.,
                        reported_problems: 0,
                        pending: Vec::new(),
                        _lock: lock,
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
        None => (Arc::new(world.gen), None),
    };
    Ok(Opened {
        seed,
        source,
        feet,
        spawn: feet,
        respawn: None,
        respawn_bed: None,
        saving,
        profile,
        workers,
        pin: GeneratorPin::default(),
    })
}

impl Saving {
    /// 被卸载的改动区块立刻交给存储，之后再读到的是改后的内容。
    pub fn evicted(&self, list: Vec<(ChunkPos, Chunk)>) -> Result<(), SaveError> {
        if list.is_empty() {
            return Ok(());
        }
        // 改动区块出了内存就必须落盘，否则崩溃后这些改动会丢。
        self.source.with_store(|s| {
            list.iter().for_each(|(p, c)| s.put(*p, c));
            s.flush()
        })
    }

    /// 先发出开档提示，再取出新增的存储问题，不清空诊断列表。
    pub fn take_notices(&mut self) -> Vec<SaveNotice> {
        let mut notices = std::mem::take(&mut self.pending);
        let start = self.reported_problems;
        self.reported_problems = self.source.with_store(|s| {
            let all = s.problems();
            notices.extend(all.iter().skip(start).cloned().map(SaveNotice::ReadProblem));
            all.len()
        });
        notices
    }

    /// 累计时间，到了间隔返回 `true`。
    pub fn due(&mut self, dt: f32) -> bool {
        self.since += dt;
        self.since >= AUTOSAVE_SECONDS
    }

    /// 在存档存储上做一件事，如读档时还原工业状态。
    pub fn with_store<R>(&self, f: impl FnOnce(&mut DirStore) -> R) -> R {
        self.source.with_store(f)
    }

    /// 写入仍在世界里的改动区块和玩家位置，并落盘。`extra` 趁同一次落盘写别的状态，
    /// 返回没写成的说明，只提示不中断。
    pub fn save(
        &mut self,
        modified: Vec<(ChunkPos, Chunk)>,
        feet: Vec3,
        respawn: Option<Vec3>,
        respawn_bed: Option<BlockPos>,
        extra: impl FnOnce(&mut DirStore) -> Vec<String>,
    ) -> Result<(), String> {
        self.since = 0.;
        self.source.with_store(|s| {
            s.begin_batch();
            modified.iter().for_each(|(p, c)| s.put(*p, c));
            let problems = extra(s);
            if !problems.is_empty() {
                s.abort_batch();
                return Err(format!("存档状态没写成：{}", problems.join("、")));
            }
            let res = s
                .update_meta(|m| {
                    m.records
                        .insert("player".into(), format!("{} {} {}", feet.x, feet.y, feet.z));
                    let set = |m: &mut WorldMeta, k: &str, v: Option<String>| match v {
                        Some(val) => {
                            m.records.insert(k.into(), val);
                        }
                        None => {
                            m.records.remove(k);
                        }
                    };
                    set(
                        m,
                        "respawn",
                        respawn.map(|p| format!("{} {} {}", p.x, p.y, p.z)),
                    );
                    set(
                        m,
                        "respawn_bed",
                        respawn_bed.map(|b| format!("{} {} {}", b.x, b.y, b.z)),
                    );
                })
                .and_then(|()| s.flush());
            if res.is_err() {
                s.abort_batch();
            }
            res.map_err(|e| e.to_string())
        })
    }
}
