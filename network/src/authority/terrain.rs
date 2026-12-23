//! 实时权威服务端使用的地形系统：以稳定方块名受理放置命令并输出只读快照。

pub(super) mod bulk;
mod log;
mod mount;
mod place_line;
pub use log::{TerrainEvent, TerrainLog};
use mw_runtime::{BuildError, Builder, Context, Module, Reader, Stage, System, Wake, Writer};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, LocalPos, NameTable, CHUNK_SIZE, CHUNK_VOLUME};
use place_line::parse_and_check;
use std::collections::{BTreeMap, BTreeSet};

/// 实时权威地形模块与系统的稳定标识。
pub const TERRAIN_ID: &str = "base:terrain";

/// 地形系统对外发布的不可变只读快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerrainSnapshot {
    /// 累计成功执行的方块放置命令次数。
    pub placements: u64,
    /// 当前已加载且可授权同步的区块集合。
    pub chunks: BTreeMap<ChunkPos, Chunk>,
    /// 最近的变化，供按变化推进的宿主补读。不进存档。
    pub log: TerrainLog,
}

/// 将 [`TerrainSystem`] 装配进 `mw_runtime::World` 的模块入口。
pub struct TerrainModule {
    names: NameTable,
    chunks: BTreeMap<ChunkPos, Chunk>,
}

impl TerrainModule {
    /// 使用初始区块集合与方块名称表构造地形模块。
    pub fn new(names: NameTable, chunks: BTreeMap<ChunkPos, Chunk>) -> Self {
        Self { names, chunks }
    }
}

impl Module for TerrainModule {
    fn id(&self) -> &'static str {
        TERRAIN_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(TerrainSystem {
            names: self.names.clone(),
            chunks: self.chunks.clone(),
            placements: 0,
            snapshot_dirty: BTreeSet::new(),
            fresh: Vec::new(),
        })
    }
}

/// 持有权威区块数据与放置计数的实时运行时系统。
pub struct TerrainSystem {
    names: NameTable,
    chunks: BTreeMap<ChunkPos, Chunk>,
    placements: u64,
    snapshot_dirty: BTreeSet<ChunkPos>,
    /// 还没并进快照的变化。
    fresh: Vec<TerrainEvent>,
}

impl TerrainSystem {
    fn resolve_block(&self, name: &str) -> Result<BlockId, String> {
        let idx = self
            .names
            .names()
            .iter()
            .position(|entry| entry == name)
            .ok_or_else(|| format!("未知方块名称：{name}"))?;
        Ok(BlockId(idx as u32))
    }

    fn place(&mut self, x: i32, y: i32, z: i32, block_name: &str) -> Result<Vec<u8>, String> {
        let block = self.resolve_block(block_name)?;
        let pos = ChunkPos::new(
            x.div_euclid(CHUNK_SIZE),
            y.div_euclid(CHUNK_SIZE),
            z.div_euclid(CHUNK_SIZE),
        );
        let next_placements = self
            .placements
            .checked_add(1)
            .ok_or_else(|| "放置计数溢出".to_owned())?;
        let chunk = self
            .chunks
            .get_mut(&pos)
            .ok_or_else(|| format!("区块未加载：{pos:?}"))?;
        let local = LocalPos::new(
            x.rem_euclid(CHUNK_SIZE) as u8,
            y.rem_euclid(CHUNK_SIZE) as u8,
            z.rem_euclid(CHUNK_SIZE) as u8,
        );
        let old = chunk.set(local, block);
        if old != block {
            let at = BlockPos::new(x, y, z);
            self.fresh.push(TerrainEvent::Edited {
                at,
                old,
                new: block,
            });
        }
        self.placements = next_placements;
        self.snapshot_dirty.insert(pos);
        let mut out = Vec::with_capacity(20);
        for coord in [pos.x, pos.y, pos.z] {
            out.extend_from_slice(&coord.to_le_bytes());
        }
        out.extend_from_slice(&self.placements.to_le_bytes());
        Ok(out)
    }

    fn parse_and_check<'a>(
        &self,
        payload: &'a [u8],
    ) -> Result<Vec<(i32, i32, i32, &'a str)>, String> {
        parse_and_check(
            payload,
            self.placements,
            |n| self.resolve_block(n),
            |p| self.chunks.contains_key(&p),
        )
    }

    /// 只含放置计数与方块表。方块内容在区域文件里，不在这里另存一份。
    fn encode_state(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u64(self.placements);
        let names = self.names.names();
        w.u32(names.len() as u32);
        for name in names {
            w.str(name);
        }
        w.finish()
    }

    /// 读回放置计数，并核对方块表与本次开服一致。
    fn decode_placements(&self, version: u32, bytes: &[u8]) -> Result<u64, String> {
        if version != self.version() {
            return Err(format!("不支持的地形域版本 {version}"));
        }
        let mut r = Reader::new(bytes);
        let placements = r.u64()?;
        let names = self.names.names();
        let mut same = r.u32()? as usize == names.len();
        for name in names {
            same = same && r.str()? == name;
        }
        if !same {
            return Err("地形域与存档方块表不一致".into());
        }
        // 早先的存档后面还跟着一份驻留区块，内容以区域文件为准，不读。
        Ok(placements)
    }
}

impl System for TerrainSystem {
    type Snapshot = TerrainSnapshot;

    fn name(&self) -> &'static str {
        TERRAIN_ID
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    fn wake_after_command(&self, _now_ms: u64) -> Option<Wake> {
        Some(Wake::Idle)
    }

    fn tick(&mut self, _ctx: &mut Context<'_>) -> Wake {
        Wake::Idle
    }

    fn command_as(&mut self, player: u64, now: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        if player == 0 && matches!(payload.first(), Some(0 | 1)) {
            self.mount(payload)
        } else if player == bulk::HOST_WRITER && payload.first() == Some(&bulk::TAG) {
            self.bulk(&payload[1..])
        } else {
            self.command(now, payload)
        }
    }

    fn preflight_command(&self, player: u64, _now: u64, payload: &[u8]) -> Result<(), String> {
        if (player == 0 && matches!(payload.first(), Some(0 | 1)))
            || (player == bulk::HOST_WRITER && payload.first() == Some(&bulk::TAG))
        {
            return Ok(());
        }
        self.parse_and_check(payload).map(|_| ())
    }

    /// 每行一条 `place x y z 名称`，多行（门的两半）整体生效：先逐行预检，任何一行不成立都不改状态。
    fn command(&mut self, _now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let lines = self.parse_and_check(payload)?;
        let mut out = Vec::new();
        for (x, y, z, name) in lines {
            out = self.place(x, y, z, name)?;
        }
        Ok(out)
    }

    fn snapshot(&self) -> TerrainSnapshot {
        TerrainSnapshot {
            placements: self.placements,
            chunks: self.chunks.clone(),
            log: TerrainLog::default(),
        }
    }

    fn refresh_snapshot(&mut self, previous: &mut TerrainSnapshot) {
        previous.placements = self.placements;
        previous.log.append(&mut self.fresh);
        for pos in std::mem::take(&mut self.snapshot_dirty) {
            if let Some(chunk) = self.chunks.get(&pos) {
                previous.chunks.insert(pos, chunk.clone());
            } else {
                previous.chunks.remove(&pos);
            }
        }
    }

    fn save(&self) -> Vec<u8> {
        self.encode_state()
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        // 驻留集依据当前开服授权重建，内容已从区域文件读好。
        Ok(Self {
            names: self.names.clone(),
            chunks: self.chunks.clone(),
            placements: self.decode_placements(version, bytes)?,
            snapshot_dirty: BTreeSet::new(),
            fresh: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests;
