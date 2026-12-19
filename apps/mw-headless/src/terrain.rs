//! 无窗口宿主。一份只读地形源供世界生成和勘探使用，玩家修改仍归目录存档。
mod survey;

use mw_mod_claims::{sync_local_home, ClaimsSnapshot, LOCAL_PLAYER};
use mw_mod_survey::{SurveyModule, SurveySnapshot};
use mw_mod_worldext::{Generators, WorldExtModule, WorldExtSnapshot, EXTENDED, LEGACY};
use mw_runtime::{ModuleSet, RawCmd, World};
use mw_save::{DirStore, WorldMeta};
use mw_survey::SiteKind;
use mw_world::{Chunk, ChunkPos, Registry};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const GENERATOR: &str = "generator_version";

#[derive(Clone)]
struct Source {
    gen: Arc<Generators>,
    store: Option<Arc<DirStore>>,
}

impl Source {
    fn saved(&self, region: &str, pos: ChunkPos) -> Result<Option<Chunk>, String> {
        // 当前目录的区域文件只存本土修改，不能把同坐标的家园覆盖到外域。
        match (&self.store, region) {
            (Some(store), "home") => store.read_checked(pos).map_err(|e| e.to_string()),
            _ => Ok(None),
        }
    }
}

pub(crate) struct Terrain {
    source: Source,
    survey: survey::Query,
    path: Option<PathBuf>,
    meta: WorldMeta,
    pinned: Option<u32>,
}

impl Terrain {
    pub(crate) fn open(
        seed: u64,
        path: Option<&Path>,
        input: Option<&DirStore>,
    ) -> Result<Self, String> {
        let meta = input.map_or_else(
            || WorldMeta {
                seed: seed as i64,
                ..Default::default()
            },
            |s| s.meta().clone(),
        );
        let pinned = match meta.records.get(GENERATOR).map(String::as_str) {
            Some("1") => Some(LEGACY),
            Some("2") => Some(EXTENDED),
            Some("0") => None,
            Some(v) => return Err(format!("不支持的地形生成器版本 {v}")),
            // 早期桌面档没有版本号。试点运行器只有空气编号，没有生成过地形。
            None if meta.spawn.is_some()
                || meta.records.contains_key("overrides")
                || meta.names.names().len() > 1 =>
            {
                Some(LEGACY)
            }
            None => None,
        };
        let gen = Generators::for_host(
            seed as i64,
            meta.records.get("overrides").map(String::as_str),
            &mw_mod_structure::KILN_BLOCKS,
        )?;
        // 先前为取得种子打开的句柄只有空气编号。区块查询使用完整名称表重新映射。
        let store = path
            .map(|p| DirStore::open_readonly(p, gen.blocks()).map(Arc::new))
            .transpose()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            source: Source {
                gen: Arc::new(gen),
                store,
            },
            survey: Default::default(),
            path: path.map(Path::to_owned),
            meta,
            pinned,
        })
    }

    pub(crate) fn install(&self, set: &mut ModuleSet) {
        let source = self.source.clone();
        set.add(WorldExtModule::with_source(
            source.gen.clone(),
            self.pinned,
            move |name, pos| source.saved(name, pos),
        ));
        set.add(SurveyModule::with_world(self.survey.clone()));
    }

    pub(crate) fn prepare(&self, world: &World, cmd: &RawCmd) -> Result<(), String> {
        let version = world
            .snapshot::<WorldExtSnapshot>()
            .and_then(|(_, s)| s.version)
            .or(self.pinned)
            .unwrap_or(EXTENDED);
        self.survey.prepare(&self.source, version, world, cmd)
    }

    pub(crate) fn metadata(&self) -> WorldMeta {
        self.meta.clone()
    }

    pub(crate) fn blocks(&self) -> &Registry {
        self.source.gen.blocks()
    }

    pub(crate) fn import_home(&self, world: &mut World) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let Some((_, snapshot)) = world.snapshot::<ClaimsSnapshot>() else {
            return Ok(());
        };
        if snapshot.homes.contains_key(&LOCAL_PLAYER) {
            return Ok(());
        }
        let text = match std::fs::read_to_string(path.join("waypoints.txt")) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("旧回家点无法读取，{e}")),
        };
        sync_local_home(world, &text, None)?;
        Ok(())
    }

    pub(crate) fn save(
        &self,
        world: &World,
        output: &mut DirStore,
        dir: &Path,
    ) -> Result<(), String> {
        if let Some((_, snapshot)) = world.snapshot::<WorldExtSnapshot>() {
            output
                .update_meta(|meta| {
                    meta.records
                        .insert(GENERATOR.into(), snapshot.version.unwrap_or(0).to_string());
                })
                .map_err(|e| e.to_string())?;
        }
        if let Some(from) = self.path.as_deref().filter(|from| *from != dir) {
            let file = from.join("waypoints.txt");
            if file.try_exists().map_err(|e| e.to_string())? {
                let data = std::fs::read(file).map_err(|e| e.to_string())?;
                let mut dst = std::fs::File::create_new(dir.join("waypoints.txt"))
                    .map_err(|e| e.to_string())?;
                std::io::Write::write_all(&mut dst, &data).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub(crate) fn report(&self, world: &World) {
        if let Some((_, s)) = world.snapshot::<WorldExtSnapshot>() {
            if let Some((g, _)) = &s.latest {
                println!(
                    "terrain version={} region={} chunk={},{},{} digest={:016x}",
                    s.version.unwrap_or(0),
                    g.region,
                    g.pos.x,
                    g.pos.y,
                    g.pos.z,
                    g.digest
                );
            }
        }
        if let Some((revision, s)) = world.snapshot::<ClaimsSnapshot>() {
            for (player, (p, _)) in &s.homes {
                println!(
                    "claims revision={revision} player={player} home={},{},{}",
                    p.x, p.y, p.z
                );
            }
        }
        if let Some((revision, s)) = world.snapshot::<SurveySnapshot>() {
            for player in s.players() {
                println!(
                    "survey revision={revision} player={player} deposits={} fields={}",
                    s.count(player, SiteKind::Deposit),
                    s.count(player, SiteKind::FluidField)
                );
            }
        }
    }
}
