//! 世界扩展。宿主显式 `open 1` 继续旧档或 `open 2` 建立新档，之后禁止切换。
//! `generate home|near|far|deep|reef|belt 区块x 区块y 区块z` 产出一个新块的只读预览。
//! 已保存的区块和出生地保底覆盖仍由宿主读回，生成器不能回写已经存在的地形。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod generators;
pub use generators::{Generators, EXTENDED, LEGACY};
use mw_runtime::{BuildError, Builder, Context, Module, Reader, System, Wake, Writer};
use mw_world::{Chunk, ChunkPos};
use mw_worldgen::digest;
use std::sync::Arc;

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
        b.registry().kind("block");
        b.registry().ids("block", gen.extra.iter().cloned())?;
        b.system(Generation {
            gen: Arc::new(gen),
            seed,
            world: Default::default(),
            pending: false,
        })
    }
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

/// 只读预览。保存时只记坐标与摘要，不写第二份世界区块。
#[derive(Clone, Default)]
pub struct WorldExtSnapshot {
    /// 没有收到版本选择时禁止生成。
    pub version: Option<u32>,
    /// 最近一次请求的结果。
    pub latest: Option<(Generated, Arc<Chunk>)>,
}
struct Generation {
    gen: Arc<Generators>,
    seed: u64,
    world: WorldExtSnapshot,
    pending: bool,
}
impl Generation {
    fn generate(&mut self, region: &str, pos: ChunkPos) -> Result<u64, String> {
        let version = self.world.version.ok_or("请先选择存档生成器")?;
        let chunk = self.gen.load_or_generate(version, region, pos, None)?;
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
        Ok(digest)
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
        Wake::Idle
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
                Ok(self.generate(name, pos)?.to_le_bytes().to_vec())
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
        let mut out = Self {
            gen: self.gen.clone(),
            seed: self.seed,
            world: WorldExtSnapshot {
                version: v,
                latest: None,
            },
            pending: false,
        };
        let pending = r.u8()?;
        if !r.is_empty() {
            let actual = out.generate(r.str()?, ChunkPos::new(r.i32()?, r.i32()?, r.i32()?))?;
            if actual != r.u64()? {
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
