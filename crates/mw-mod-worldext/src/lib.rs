//! 世界扩展。独立运行时显式选择生成器，存档宿主从元数据恢复并锁定已选版本。
//! `generate home|near|far|deep|reef|belt 区块x 区块y 区块z` 先查已有区块，再按需生成。
//! 宿主提供已保存区块与出生地保底记录，生成器不能回写玩家编辑。
//! `compass x z` 回执为空或一个方位字节；`archive x y z` 打开遗迹档案柜，回执用
//! [`decode_marks`] 解读，并发 [`ArchiveMarked`]。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod generators;
mod late;
mod open;
mod ruins;
pub use generators::{Generators, EXTENDED, LEGACY};
use mw_runtime::{BuildError, Builder, Context, Module, Reader, System, Wake, Writer};
use mw_world::{Chunk, ChunkPos};
use mw_worldgen::digest;
pub use ruins::{archive_marks, compass, decode_marks, ArchiveMark, ArchiveMarked};
use std::{collections::BTreeMap, sync::Arc};

/// 区域生成模块的稳定名称。
pub const WORLDEXT_ID: &str = "base:worldext";
/// 装配本土、近远深外域、浮礁与碎石带。
pub struct WorldExtModule;
impl Module for WorldExtModule {
    fn id(&self) -> &'static str {
        WORLDEXT_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let seed = b.seed();
        let gen = Generators::new(seed as i64).map_err(BuildError::Invalid)?;
        install(b, Arc::new(gen), None, None)
    }
}

type Source = Arc<dyn Fn(&str, ChunkPos) -> Result<Option<Chunk>, String> + Send + Sync>;

struct StoredWorld {
    gen: Arc<Generators>,
    pinned: Option<u32>,
    source: Source,
}

impl WorldExtModule {
    /// 绑定当前存档的只读区块源。已有地形永远优先于按种子生成的区块。
    pub fn with_source(
        gen: Arc<Generators>,
        pinned: Option<u32>,
        source: impl Fn(&str, ChunkPos) -> Result<Option<Chunk>, String> + Send + Sync + 'static,
    ) -> impl Module {
        StoredWorld {
            gen,
            pinned,
            source: Arc::new(source),
        }
    }
}
impl Module for StoredWorld {
    fn id(&self) -> &'static str {
        WORLDEXT_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        install(b, self.gen.clone(), self.pinned, Some(self.source.clone()))
    }
}
fn install(
    b: &mut Builder,
    gen: Arc<Generators>,
    pinned: Option<u32>,
    source: Option<Source>,
) -> Result<(), BuildError> {
    let seed = b.seed();
    if gen
        .region(pinned.unwrap_or(EXTENDED), "home")
        .is_none_or(|g| g.seed != seed as i64)
    {
        return Err(BuildError::Invalid("生成器版本或种子不符".into()));
    }
    b.registry().kind("block");
    b.registry().ids("block", gen.extra.iter().cloned())?;
    b.system(Generation {
        gen,
        seed,
        pinned,
        source,
        world: WorldExtSnapshot {
            version: pinned,
            latest: None,
        },
        pending: false,
        marks: Default::default(),
        opened: Vec::new(),
    })
}

/// 一次确定性生成的坐标及方块摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generated {
    /// 区域名称。
    pub region: String,
    /// 区块坐标。
    pub pos: ChunkPos,
    /// 顺序方块摘要。
    pub digest: u64,
}

/// 当前区块。保存时只记坐标与摘要，不写第二份世界区块。
#[derive(Clone, Default)]
pub struct WorldExtSnapshot {
    /// 独立运行时需要显式选择版本。
    pub version: Option<u32>,
    /// 最近一次请求的结果。
    pub latest: Option<(Generated, Arc<Chunk>)>,
}
struct Generation {
    gen: Arc<Generators>,
    seed: u64,
    pinned: Option<u32>,
    source: Option<Source>,
    world: WorldExtSnapshot,
    pending: bool,
    /// 按遗迹与柜子种类缓存的矿床清单，可随时重算，不存档。
    marks: BTreeMap<([i64; 2], u8), Vec<ArchiveMark>>,
    /// 本步打开过的档案柜，下一步发通知。回执已带同样内容，不存档。
    opened: Vec<ArchiveMarked>,
}
impl Generation {
    fn generate(&mut self, region: &str, pos: ChunkPos) -> Result<(u64, bool), String> {
        let version = self.version_in_use()?;
        self.gen
            .region(version, region)
            .ok_or("区域或生成器版本不受支持")?;
        let existing = match &self.source {
            Some(read) => read(region, pos)?,
            None => None,
        };
        let saved = existing.is_some();
        let chunk = self.gen.load_or_generate(version, region, pos, existing)?;
        self.world.version = Some(version);
        let digest = digest(&chunk);
        self.world.latest = Some((
            Generated {
                region: region.into(),
                pos,
                digest,
            },
            Arc::new(chunk),
        ));
        self.pending = true;
        Ok((digest, saved))
    }
}
impl System for Generation {
    type Snapshot = WorldExtSnapshot;
    fn name(&self) -> &'static str {
        WORLDEXT_ID
    }
    fn writes(&self) -> &[&'static str] {
        &["base:region_generation"]
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        if std::mem::take(&mut self.pending) {
            if let Some((g, _)) = &self.world.latest {
                ctx.emit(g.clone());
            }
        }
        for opened in std::mem::take(&mut self.opened) {
            ctx.emit(opened);
        }
        Wake::Idle
    }
    fn command_as(&mut self, player: u64, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(payload).map_err(|_| "生成命令编码无效")?;
        match text.split_ascii_whitespace().collect::<Vec<_>>().as_slice() {
            ["archive", x, y, z] => self.archive(player, [x, y, z]),
            ["compass", x, z] => self.compass(x, z),
            _ => self.command(now_ms, payload),
        }
    }
    fn command(&mut self, _: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let args: Vec<_> = std::str::from_utf8(payload)
            .map_err(|_| "生成命令编码无效")?
            .split_ascii_whitespace()
            .collect();
        match args.as_slice() {
            ["open", v] if self.world.version.is_none() => {
                let version = match *v {
                    "1" => LEGACY,
                    "2" => EXTENDED,
                    _ => return Err("生成器版本不可用".into()),
                };
                self.world.version = Some(version);
                Ok(version.to_le_bytes().to_vec())
            }
            ["generate", name, x, y, z] => {
                let number = |n: &str| n.parse().map_err(|_| "区块坐标格式无效");
                let pos = ChunkPos::new(number(x)?, number(y)?, number(z)?);
                Ok(self.generate(name, pos)?.0.to_le_bytes().to_vec())
            }
            _ => Err("生成命令无效，已选生成器不得切换".into()),
        }
    }
    fn snapshot(&self) -> WorldExtSnapshot {
        self.world.clone()
    }
    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u64(self.seed)
            .u32(self.world.version.unwrap_or(0))
            .u8(self.pending as u8);
        if let Some((g, _)) = &self.world.latest {
            w.str(&g.region)
                .i32(g.pos.x)
                .i32(g.pos.y)
                .i32(g.pos.z)
                .u64(g.digest);
        }
        w.finish()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if version != self.version() || r.u64()? != self.seed {
            return Err("生成器存档版本或种子不符".into());
        }
        let v = match r.u32()? {
            0 => None,
            n @ (LEGACY | EXTENDED) => Some(n),
            _ => return Err("无法读取此生成器版本".into()),
        };
        if self.pinned.is_some() && v.is_some() && self.pinned != v {
            return Err("地形版本与存档不符".into());
        }
        let mut out = Self {
            source: self.source.clone(),
            pinned: self.pinned,
            gen: self.gen.clone(),
            seed: self.seed,
            world: WorldExtSnapshot {
                version: v.or(self.pinned),
                latest: None,
            },
            pending: false,
            marks: Default::default(),
            opened: Vec::new(),
        };
        let pending = r.u8()?;
        if !r.is_empty() {
            let (actual, saved) =
                out.generate(r.str()?, ChunkPos::new(r.i32()?, r.i32()?, r.i32()?))?;
            // 从上次运行到现在，玩家可能已在桌面端编辑过此区块。
            if actual != r.u64()? && !saved {
                return Err("地形摘要不符，不覆盖旧档".into());
            }
        }
        if !r.is_empty() || pending > 1 || pending == 1 && out.world.latest.is_none() {
            return Err("生成状态无效".into());
        }
        out.pending = pending == 1;
        Ok(out)
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "worldext",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["worldext"],
    domains: &[WORLDEXT_ID],
};
