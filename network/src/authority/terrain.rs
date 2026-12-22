//! 实时权威服务端使用的地形系统：以稳定方块名受理放置命令并输出只读快照。

pub(super) mod bulk;
mod mount;
use mw_runtime::{BuildError, Builder, Context, Module, Reader, Stage, System, Wake, Writer};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable, CHUNK_SIZE, CHUNK_VOLUME};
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
}

fn parse_place(line: &str) -> Result<(i32, i32, i32, &str), String> {
    let mut parts = line.split_ascii_whitespace();
    let op = parts.next().ok_or("地形命令不能为空")?;
    if op != "place" {
        return Err(format!("未知地形命令：{op}"));
    }
    let mut coord = |axis: &str| -> Result<i32, String> {
        parts
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("缺少或非法坐标 {axis}"))
    };
    let (x, y, z) = (coord("x")?, coord("y")?, coord("z")?);
    let block = parts.next().ok_or("缺少方块名称")?;
    if parts.next().is_some() {
        return Err("地形命令包含多余参数".into());
    }
    Ok((x, y, z, block))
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
        })
    }
}

/// 持有权威区块数据与放置计数的实时运行时系统。
pub struct TerrainSystem {
    names: NameTable,
    chunks: BTreeMap<ChunkPos, Chunk>,
    placements: u64,
    snapshot_dirty: BTreeSet<ChunkPos>,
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
        chunk.set(local, block);
        self.placements = next_placements;
        self.snapshot_dirty.insert(pos);
        let mut out = Vec::with_capacity(20);
        for coord in [pos.x, pos.y, pos.z] {
            out.extend_from_slice(&coord.to_le_bytes());
        }
        out.extend_from_slice(&self.placements.to_le_bytes());
        Ok(out)
    }

    fn encode_state(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u64(self.placements);
        let names = self.names.names();
        w.u32(names.len() as u32);
        for name in names {
            w.str(name);
        }
        w.u32(self.chunks.len() as u32);
        for (pos, chunk) in &self.chunks {
            w.u32(pos.x as u32).u32(pos.y as u32).u32(pos.z as u32);
            let edits: Vec<(u16, u32)> = chunk
                .iter()
                .filter_map(|(at, id)| (id.0 != 0).then_some((at.index() as u16, id.0)))
                .collect();
            w.u32(edits.len() as u32);
            for (idx, block) in edits {
                w.u32(u32::from(idx)).u32(block);
            }
        }
        w.finish()
    }

    fn decode_state(expected: u32, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != expected {
            return Err(format!("不支持的地形域版本 {version}"));
        }
        let mut r = Reader::new(bytes);
        let placements = r.u64()?;
        let name_len = r.u32()? as usize;
        let mut names = Vec::with_capacity(name_len.min(1024));
        for _ in 0..name_len {
            names.push(r.str()?.to_owned());
        }
        let table = NameTable::from_names(names);
        let chunk_count = r.u32()? as usize;
        let mut chunks = BTreeMap::new();
        for _ in 0..chunk_count {
            let pos = ChunkPos::new(r.u32()? as i32, r.u32()? as i32, r.u32()? as i32);
            let edit_count = r.u32()? as usize;
            let mut chunk = Chunk::default();
            for _ in 0..edit_count {
                let idx = r.u32()?;
                let block = r.u32()?;
                if idx >= (CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE) as u32 {
                    return Err("区块局部下标越界".into());
                }
                if block as usize >= table.names().len() {
                    return Err("方块槽位越界".into());
                }
                chunk.set(LocalPos::from_index(idx as usize), BlockId(block));
            }
            chunks.insert(pos, chunk);
        }
        if !r.is_empty() {
            return Err("地形存档存在多余字节".into());
        }
        Ok(Self {
            names: table,
            chunks,
            placements,
            snapshot_dirty: BTreeSet::new(),
        })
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

    /// 每行一条 `place x y z 名称`，多行（门的两半）整体生效：先逐行预检，任何一行不成立都不改状态。
    fn command(&mut self, _now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(payload).map_err(|_| "地形命令须为 UTF-8")?;
        let lines = text
            .split('\n')
            .map(parse_place)
            .collect::<Result<Vec<_>, _>>()?;
        for &(x, y, z, name) in &lines {
            self.resolve_block(name)?;
            let pos = ChunkPos::new(
                x.div_euclid(CHUNK_SIZE),
                y.div_euclid(CHUNK_SIZE),
                z.div_euclid(CHUNK_SIZE),
            );
            if !self.chunks.contains_key(&pos) {
                return Err(format!("区块未加载：{pos:?}"));
            }
        }
        if self.placements.checked_add(lines.len() as u64).is_none() {
            return Err("放置计数溢出".into());
        }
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
        }
    }

    fn refresh_snapshot(&mut self, previous: &mut TerrainSnapshot) {
        previous.placements = self.placements;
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
        let mut restored = Self::decode_state(self.version(), version, bytes)?;
        if restored.names.names() != self.names.names() {
            return Err("地形域与存档方块表不一致".into());
        }
        // 驻留集依据当前开服授权重建。远行块再次进入时从实际区域文件读取。
        for (pos, initial) in &self.chunks {
            if restored
                .chunks
                .get(pos)
                .is_some_and(|c| !c.iter().eq(initial.iter()))
            {
                return Err("地形域与区块文件不一致".into());
            }
        }
        restored.chunks.clone_from(&self.chunks);
        Ok(restored)
    }
}

#[cfg(test)]
mod tests;
